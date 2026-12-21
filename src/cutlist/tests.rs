use super::*;

fn measure() -> Value {
    let body = |name: &str, max: [f64; 3]| json!({"name": name, "material": "Default", "bbox": {"min": [0, 0, 0], "max": max}});
    json!({"bodies": [
        body("Side L", [19.05, 558.8, 762.0]),
        body("Side R", [19.05, 558.8, 762.0]),
        body("Back", [582.0, 6.0, 702.0]),
    ]})
}

#[test]
fn an_empty_design_is_refused_not_listed_as_nothing() {
    let empty = json!({"bodies": []});
    let refused = cutlist(&empty, &BTreeMap::new(), false, &json!({}));
    assert_eq!(refused, Err("the design has no boards to list".into()));
}

#[test]
fn groups_equal_boards() {
    let list = cutlist(&measure(), &BTreeMap::new(), false, &json!({})).unwrap();
    assert_eq!(list["boards"], 3);
    // 6 mm: 0.41 m2, 18 mm: 0.85 m2, one sheet each
    assert_eq!(list["sheets"][0]["thickness"], 6.0);
    assert_eq!(list["sheets"][1]["sheets"], 1);
    assert_eq!(list["parts"][0]["thickness"], 6.0); // thinnest first
    assert_eq!(list["parts"][1]["qty"], 2);
    assert_eq!(list["parts"][1]["length"], 762.0);
    let csv = list["csv"].as_str().unwrap();
    assert!(
        csv.contains("2,762,558.8,19.1,\"Default\",,,\"Side L, Side R\""),
        "{csv}"
    );
}

/// The names of the bodies, in the order they are given.
fn names_of<'a>(bodies: &'a [&'a Value]) -> Vec<&'a str> {
    bodies.iter().filter_map(|b| b["name"].as_str()).collect()
}

#[test]
fn only_our_own_parts_are_boards() {
    // #334: a plain box body, not made by Woodwork (a stand-in for a table saw), is not a
    // board. A cabinet's part is, and so are a worktop's pieces and a base's boards.
    let body = |name: &str, max: [f64; 3]| json!({"name": name, "material": "Default", "bbox": {"min": [0, 0, 0], "max": max}});
    let design = json!({"bodies": [
        body("A Side L", [18.0, 560.0, 400.0]),
        body("Table saw", [300.0, 200.0, 18.0]),
    ]});
    assert_eq!(names_of(&our_bodies(&design, &[])), ["A Side L"]);
    // a worktop's pieces and a base's boards are ours too, by the files the plugin wrote for them
    let design = json!({"bodies": [
        body("Worktop 1", [1000.0, 600.0, 38.0]),
        body("Bench Frame front", [1200.0, 45.0, 70.0]),
        body("Table saw", [300.0, 200.0, 18.0]),
    ]});
    let ours = our_bodies(&design, &["worktop/Worktop.json", "base/Bench.json"]);
    assert_eq!(names_of(&ours), ["Worktop 1", "Bench Frame front"]);
    // without the files, the worktop is ours by its name (#340) and the base's board is not
    assert_eq!(names_of(&our_bodies(&design, &[])), ["Worktop 1"]);
    // a worktop named otherwise is ours only by its file: with it in, without it out
    let design = json!({"bodies": [
        body("Bench top", [1000.0, 600.0, 38.0]),
        body("Bench top Wing", [400.0, 600.0, 38.0]),
    ]});
    let files = ["worktop/Bench_top.json"];
    assert_eq!(
        names_of(&our_bodies(&design, &files)),
        ["Bench top", "Bench top Wing"]
    );
    assert!(names_of(&our_bodies(&design, &[])).is_empty());
}

#[test]
fn a_worktop_without_a_file_is_a_board() {
    // #340: a worktop counts as Woodwork's when the plugin wrote a file for it, and it does
    // that now: every worktop made under v0.6.0 or earlier drops out of the cut list, of the
    // bought-to-length list and of the cost. A body whose name starts with `Worktop` is one
    // anyway, so the old ones under the default name come back and a worktop the user drew is
    // in the list too.
    let body = |name: &str, max: [f64; 3]| json!({"name": name, "material": "Default", "bbox": {"min": [0, 0, 0], "max": max}});
    let design = json!({"bodies": [
        body("Worktop 1", [1000.0, 600.0, 38.0]),
        body("Worktop Wing", [400.0, 600.0, 38.0]),
        body("Worktop Tool shelf", [600.0, 400.0, 18.0]),
        body("Table saw", [300.0, 200.0, 18.0]),
    ]});
    // no file for the worktop: it is ours by its name
    assert_eq!(
        names_of(&our_bodies(&design, &[])),
        ["Worktop 1", "Worktop Wing", "Worktop Tool shelf"]
    );
}

#[test]
fn the_bodies_left_out_are_named() {
    // #340: the cut list's reply names the bodies it left out, so that nothing disappears
    // without notice: a body the user added is not one of ours.
    let body = |name: &str| json!({"name": name, "bbox": {"min": [0, 0, 0], "max": [10, 10, 10]}});
    let design = json!({"bodies": [
        body("A Side L"),
        body("Table saw"),
        body("Fridge Front"),
    ]});
    assert_eq!(left_out(&design, &[]), ["Table saw", "Fridge Front"]);
    // a cabinet's part is ours, and so is a worktop by its name
    let design = json!({"bodies": [
        body("A Side L"),
        body("Worktop 1"),
        body("Table saw"),
    ]});
    assert_eq!(left_out(&design, &[]), ["Table saw"]);
}

#[test]
fn a_design_with_only_the_users_own_bodies_is_listed_and_names_them() {
    // #340: a design whose bodies are none of Woodwork's own has no boards to list, but the
    // bodies it left out are named, so that nothing disappears without notice. A design with
    // no bodies at all is still refused.
    let body = |name: &str| json!({"name": name, "bbox": {"min": [0, 0, 0], "max": [10, 10, 10]}});
    let design = json!({"bodies": [body("Table saw"), body("Fridge Front")]});
    let ours = json!({"bodies": our_bodies(&design, &[])});
    assert!(ours["bodies"].as_array().unwrap().is_empty());
    let params = json!({"_left_out": left_out(&design, &[])});
    let list = cutlist(&ours, &BTreeMap::new(), false, &params).unwrap();
    // no boards, and the bodies left out are named
    assert_eq!(list["boards"], 0);
    assert_eq!(list["parts"], json!([]));
    assert_eq!(list["sheets"], json!([]));
    assert_eq!(list["left_out"], json!(["Table saw", "Fridge Front"]));
    assert_eq!(
        list["message"],
        "2 bodies left out of the cut list: Table saw, Fridge Front"
    );
    // a design with no bodies at all is refused, as before
    let empty = json!({"bodies": []});
    let refused = cutlist(&empty, &BTreeMap::new(), false, &json!({}));
    assert_eq!(refused, Err("the design has no boards to list".into()));
}

#[test]
fn the_board_filter_does_not_silence_the_clash_check() {
    // #334: the cut list lists Woodwork's own boards, but the clash check sees every body: the
    // front beside a cabinet is often a panel of the user's own, and that is what the door
    // swings into. The end-to-end case (tests/test_cutlist.py) pins the wiring.
    let body = |name: &str, min: [f64; 3], max: [f64; 3]| json!({"name": name, "bbox": {"min": min, "max": max}});
    let measure = json!({"bodies": [
        body("A Side L", [-300.0, -280.0, 0.0], [-282.0, 280.0, 720.0]),
        body("A Side R", [282.0, -280.0, 0.0], [300.0, 280.0, 720.0]),
        body("A Door", [-298.0, -300.0, 2.0], [298.0, -282.0, 718.0]),
        body("Fridge Front", [302.0, -300.0, 400.0], [898.0, -282.0, 718.0]),
    ]});
    // the panel is not one of ours: it is no board
    assert_eq!(
        names_of(&our_bodies(&measure, &[])),
        ["A Side L", "A Side R", "A Door"]
    );
    // but the door still meets it
    let design = json!({"timeline": [{"name": "A Side R hinge plate 1.1"}]});
    assert_eq!(
        clashes(&measure, &design),
        ["A Door (open) meets Fridge Front (open)"]
    );
}

#[test]
fn an_open_door_is_measured_in_its_own_component() {
    let body = |name: &str, max: [f64; 3], volume: f64| json!({"name": name, "volume_mm3": volume, "bbox": {"min": [0, 0, 0], "max": max}});
    let board = 397.0 * 18.0 * 716.0;
    let measured = json!({"bodies": [
        body("Closed", [397.0, 18.0, 716.0], board - 25000.0), // two hinge cups
        body("Ajar", [397.4, 31.9, 716.0], board),             // 2 degrees open
        body("Open", [296.0, 355.0, 716.0], board),
        // a leg is round, so fills pi/4 of its box: not a board, never measured
        body("A Leg 1", [40.0, 40.0, 100.0], 125_664.0),
        body("A Caster 1", [80.0, 80.0, 100.0], 100_000.0),
        // a worktop is bought at its box, mitred or cut out, so not measured either
        body("Worktop 1", [2800.0, 600.0, 38.0], 2800.0 * 600.0 * 38.0 * 0.9),
        // but a fold-down wing half way down is a board turned on its hinge: measured
        body("Worktop Wing", [309.7, 600.0, 309.7], 400.0 * 600.0 * 38.0),
    ]});
    assert_eq!(turned(&measured), ["Ajar", "Open", "Worktop Wing"]);
    // a few tenths of a degree off level it still fills 97 % of its box: measured all the same
    let barely = json!({"bodies": [body("Bench Worktop Wing", [400.0, 600.0, 39.05], 400.0 * 600.0 * 38.0)]});
    assert_eq!(turned(&barely), ["Bench Worktop Wing"]);
    // and bought at its own size, not its box
    let wing = json!({"bodies": [{"name": "Worktop Wing", "material": "Oak", "volume_mm3": 400.0 * 600.0 * 38.0,
                                  "bbox": {"min": [0, 0, 0], "max": [309.7, 600.0, 309.7]}}]});
    let local = BTreeMap::from([("Worktop Wing".to_string(), [400.0, 600.0, 38.0])]);
    let list = cutlist(&wing, &local, false, &json!({})).unwrap();
    assert_eq!(
        list["worktops"][0]["thickness"], 38.0,
        "{}",
        list["worktops"]
    );

    let mesh = json!({"positions": [[0, 0, 0], [397, 18, 716], [397, 0, 0]]});
    let local = BTreeMap::from([("Side L".to_string(), extents(&mesh))]);
    let list = cutlist(&measure(), &local, false, &json!({})).unwrap();
    assert!(list["csv"]
        .as_str()
        .unwrap()
        .contains("1,716,397,18,\"Default\",,,\"Side L\""));
}

/// A box mesh of the given size turned `degrees` about Z: 8 corners, 12 triangles.
fn box_mesh(size: [f64; 3], degrees: f64) -> Value {
    let (s, c) = degrees.to_radians().sin_cos();
    let corners: Vec<[f64; 3]> = (0..8)
        .map(|i| {
            let [x, y, z] = [0, 1, 2].map(|k| if i >> k & 1 == 1 { size[k] } else { 0.0 });
            [x * c - y * s, x * s + y * c, z]
        })
        .collect();
    let triangles = [
        [0, 1, 3],
        [0, 3, 2],
        [4, 5, 7],
        [4, 7, 6],
        [0, 1, 5],
        [0, 5, 4],
        [2, 3, 7],
        [2, 7, 6],
        [0, 2, 6],
        [0, 6, 4],
        [1, 3, 7],
        [1, 7, 5],
    ];
    json!({"positions": corners, "triangles": triangles})
}

#[test]
fn a_board_turned_in_its_own_component_is_measured_by_its_smallest_box() {
    // issue 39: a 150 x 800 sketch turned 15 degrees, extruded 18 mm, was 351.9 x 811.6
    let mut size = extents(&box_mesh([150.0, 800.0, 18.0], 15.0));
    size.sort_by(f64::total_cmp);
    for (got, want) in size.iter().zip([18.0, 150.0, 800.0]) {
        assert!((got - want).abs() < 0.1, "{size:?}");
    }
    // square to the axes: the axis sizes, in X, Y, Z order
    assert_eq!(
        extents(&box_mesh([397.0, 18.0, 716.0], 0.0)),
        [397.0, 18.0, 716.0]
    );
    // square to the axes with a corner cut off at 45 degrees: fills under 99 % of its box,
    // but no turned box is smaller, so still the axis sizes in X, Y, Z order
    let outline = [
        [0.0, 0.0],
        [400.0, 0.0],
        [400.0, 500.0],
        [300.0, 600.0],
        [0.0, 600.0],
    ];
    let positions: Vec<[f64; 3]> = [0.0, 18.0]
        .iter()
        .flat_map(|&z| outline.map(|[x, y]| [x, y, z]))
        .collect();
    let mut triangles = vec![];
    for i in 0..5 {
        let j = (i + 1) % 5;
        triangles.extend([[i, j, j + 5], [i, j + 5, i + 5]]);
    }
    for k in 1..4 {
        triangles.extend([[0, k, k + 1], [5, k + 5, k + 6]]);
    }
    let mesh = json!({"positions": positions, "triangles": triangles});
    assert_eq!(extents(&mesh), [400.0, 600.0, 18.0]);
}

#[test]
fn hardware_is_counted_from_names() {
    let named =
        |names: &[&str]| -> Vec<Value> { names.iter().map(|n| json!({"name": n})).collect() };
    let design = json!({"timeline": named(&[
        "A Door hinge cup 1", "A Door hinge cup 2",
        "A Door 2 hinge cup 1 (half overlay)", "A Door 2 hinge cup 2 (half overlay)", "A Door handle 1", "A Door handle 2",
        "A Side L pins", "A Side R pins", "A 2 Drawer 1 Front handle 1",
        "A joint Side L Bottom pilot", "A joint Side L Bottom row",
        "C Bottom return dowel 1", "C Bottom return dowel 2",
        // slides by length: a drawer's left box side's first screw hole
        "A 3 Drawer 1 Left slide 1 (450 mm, full extension)",
        "A 3 Drawer 1 Left slide 2 (450 mm, full extension)",
        "A 3 Drawer 1 Right slide 1 (450 mm, full extension)",
        "A 3 Drawer 2 Left slide 1 (18 in, partial extension)",
        // a connector bolt is counted at its first side
        "A Side R connector bolt 1 to B Side L", "B Side L connector hole 1 to A Side R",
        "A Side R connector counterbore 1 to B Side L", "B Side L connector counterbore 1 to A Side R",
        // drilled before the counterbores (#260): still two washers
        "C Side R connector bolt 1 to D Side L", "D Side L connector hole 1 to C Side R",
        "A Bottom frame screw 1 into Bench Frame front",
    ])});
    let mut bodies = named(&[
        "A Shelf 1",
        "A Shelf 2",
        "A 2 Shelf 1",
        "A Shelf 1 return", // half of a split shelf: not a shelf of its own
        "A 2 Drawer 1 Front",
        "A 3 Drawer 1 Front",
        "A 3 Drawer 2 Front",
        "A Leg 1",
        "A Leg 2",
        "A 2 Leg 1",
        "Table Leg rail", // not a leg: no number
        "A 3 Caster 1",
        "A 3 Caster 2",
        // the cabinet bodies the ownership of a feature or a board is read from
        "A Side L",
        "A 2 Side L",
        "A 3 Side L",
        "B Side L",
        "C Side L",
        "D Side L",
    ]);
    bodies.push(json!({"name": "A Bottom", "face_types": {"cylinder": 6}}));
    bodies.push(json!({"name": "A Top", "face_types": {"cylinder": 6}}));
    bodies.push(json!({"name": "A 2 Top", "face_types": {"cylinder": 3}}));
    let list = hardware(&json!({"bodies": bodies}), &BTreeMap::new(), &design);
    let expected = json!([
        {"item": "Hinge, cup", "qty": 2}, {"item": "Hinge, cup, half overlay", "qty": 2}, {"item": "Drawer slide, partial extension, 18 in, pair", "qty": 1},
        {"item": "Drawer slide, full extension, 450 mm, pair", "qty": 1}, {"item": "Drawer slide, pair", "qty": 1},
        {"item": "Shelf pin, 5 mm", "qty": 8}, {"item": "Confirmat screw, 7 x 50 mm", "qty": 12},
        {"item": "Dowel, 8 x 60 mm", "qty": 2}, {"item": "Adjustable leg", "qty": 3},
        {"item": "Connector bolt, M6", "qty": 2}, {"item": "Washer, M6", "qty": 4}, {"item": "Frame screw, 4 x 50 mm", "qty": 1}, {"item": "Caster, locking", "qty": 2},
        {"item": "Knob", "qty": 1}, {"item": "Pull, 128 mm", "qty": 1},
    ]);
    assert_eq!(list, expected);
}

#[test]
fn a_handle_of_the_users_own_body_is_not_hardware() {
    // #334: the hardware is Woodwork's, so a body the user made is not counted. The ownership of a
    // feature is read from the cabinets the plugin named (`<Cabinet> Side L`), the same rule the
    // cut list uses for a board.
    let named =
        |names: &[&str]| -> Vec<Value> { names.iter().map(|n| json!({"name": n})).collect() };
    let design = json!({"timeline": named(&[
        "A Door handle 1", "A Door handle 2",
        "Fridge Front handle 1", "Fridge Front handle 2",
    ])});
    let bodies = named(&["A Side L"]); // `measure` carries Woodwork's bodies only
    let list = hardware(&json!({"bodies": bodies}), &BTreeMap::new(), &design);
    let expected = json!([{"item": "Pull, 128 mm", "qty": 1}]);
    assert_eq!(list, expected);
}

#[test]
fn a_handle_of_a_body_named_like_a_cabinets_part_is_hardware() {
    // #334: a body the user made that is named like a cabinet's part (`A Fridge` beside cabinet
    // A) still counts as ours, until the app gives bodies an owner (#301): its handle is under
    // the cabinet's name, so it is counted. A guard, not a fix: a later change to
    // `select::owner_of` must not move it silently.
    let named =
        |names: &[&str]| -> Vec<Value> { names.iter().map(|n| json!({"name": n})).collect() };
    // a pull is two holes: `handle 1` and `handle 2`
    let design = json!({"timeline": named(&["A Fridge handle 1", "A Fridge handle 2"])});
    let bodies = named(&["A Side L"]); // `measure` carries Woodwork's bodies only
    let list = hardware(&json!({"bodies": bodies}), &BTreeMap::new(), &design);
    let expected = json!([{"item": "Pull, 128 mm", "qty": 1}]);
    assert_eq!(list, expected);
}

#[test]
fn a_feature_named_after_one_of_ours_is_hardware() {
    // #334: the ownership rule has two halves: a name under one of ours is ours, and a name
    // that is one of ours is ours too. This is the second half, the one the cabinet's own name
    // and the bodies' names answer. The cabinet is named `Kitchen handle 1` so that the feature
    // named exactly after it is also a name the list counts (a knob's hole is `... handle 1`):
    // only the exact-match half can own that feature. A guard, not a fix: a later change to the
    // rule must not move it silently.
    let named =
        |names: &[&str]| -> Vec<Value> { names.iter().map(|n| json!({"name": n})).collect() };
    let design = json!({"timeline": named(&["Kitchen handle 1"])});
    let bodies = named(&["Kitchen handle 1 Side L"]); // `measure` carries Woodwork's bodies only
    let list = hardware(&json!({"bodies": bodies}), &BTreeMap::new(), &design);
    let expected = json!([{"item": "Knob", "qty": 1}]);
    assert_eq!(list, expected);
}

#[test]
fn a_handle_of_the_users_own_body_is_not_hardware_without_a_cabinet() {
    // #334: with no cabinet named, the old fallback kept every feature, so a design of a worktop
    // alone counted a handle of the user's own body. The ownership is by name with or without a
    // cabinet: a feature under none of Woodwork's own bodies is dropped.
    let named =
        |names: &[&str]| -> Vec<Value> { names.iter().map(|n| json!({"name": n})).collect() };
    let design = json!({"timeline": named(&[
        "Fridge Front handle 1", "Fridge Front handle 2", "Worktop cut-out",
    ])});
    // the worktop is Woodwork's (its name starts with `Worktop`); the fridge front is not
    let bodies = named(&["Worktop"]); // `measure` carries Woodwork's bodies only
    let list = hardware(&json!({"bodies": bodies}), &BTreeMap::new(), &design);
    assert_eq!(list, json!([]));
}

#[test]
fn steel_wall_rails_are_bought_to_length() {
    let design = json!({"params": [
        {"name": "A_wall_rail", "value": 600.0}, {"name": "B_wall_rail", "value": 600.0},
        {"name": "C_2_wall_rail", "value": 800.4},
        {"name": "D_wall_rail", "value": 0.0}, // an edit took its rail away
        {"name": "E_wall_rail", "value": 500.0}, // a deleted cabinet's
        {"name": "A_width", "value": 600.0},
        // a corner cabinet: one on each wall
        {"name": "F_wall_rail", "value": 900.0}, {"name": "F_wall_rail_return", "value": 800.0},
    ]});
    let bodies: Vec<Value> = ["A Side L", "B Side L", "C 2 Side L", "D Side L", "F Side L"]
        .iter()
        .map(|n| json!({"name": n}))
        .collect();
    let list = hardware(&json!({"bodies": bodies}), &BTreeMap::new(), &design);
    let expected = json!([
        {"item": "Steel wall rail, 600 mm", "qty": 2},
        {"item": "Steel wall rail, 800 mm", "qty": 2},
        {"item": "Steel wall rail, 900 mm", "qty": 1},
        {"item": "Cabinet hanger", "qty": 10},
    ]);
    assert_eq!(list, expected);
}

#[test]
fn notched_sides_are_noted_and_legs_are_not_boards() {
    let mut m = measure();
    let leg = json!({"name": "A Leg 1", "material": "Default",
                     "bbox": {"min": [0, 0, 0], "max": [40, 40, 100]}});
    m["bodies"].as_array_mut().unwrap().push(leg);
    let caster = json!({"name": "A Caster 1", "material": "Default",
                        "bbox": {"min": [0, 0, 0], "max": [80, 80, 100]}});
    m["bodies"].as_array_mut().unwrap().push(caster);
    let mut m2 = m.clone();
    m2["bodies"][0]["name"] = json!("A Side L");
    m2["bodies"][1]["name"] = json!("A Side R");
    let design = json!({"timeline": [{"name": "A Side L notch"}, {"name": "A Side R notch"},
                                     {"name": "A Bottom notch"}, {"name": "A Side L pins"}]});
    assert_eq!(notched(&design), ["A Side L", "A Side R"]);
    let list = cutlist(
        &m2,
        &BTreeMap::new(),
        false,
        &json!({"_notched": notched(&design)}),
    );
    let list = list.unwrap();
    assert_eq!(list["boards"], 3); // the leg and the caster are hardware
    assert_eq!(list["parts"][1]["note"], NOTCHED);
    assert!(list["parts"][0].get("note").is_none());
    let csv = list["csv"].as_str().unwrap();
    assert!(
        csv.contains(&format!("\"A Side L, A Side R ({NOTCHED})\"")),
        "{csv}"
    );
    // one notched and one plain side of the same size are two lines
    let list = cutlist(
        &m,
        &BTreeMap::new(),
        false,
        &json!({"_notched": ["Side L"]}),
    )
    .unwrap();
    assert_eq!(list["parts"].as_array().unwrap().len(), 3);
}

#[test]
fn inches_as_fractions() {
    assert_eq!(inches(19.05), "3/4");
    assert_eq!(inches(609.6), "24");
    assert_eq!(inches(590.55), "23 1/4");
    let list = cutlist(&measure(), &BTreeMap::new(), true, &json!({})).unwrap();
    let csv = list["csv"].as_str().unwrap();
    assert!(
        csv.contains("2,30,22,3/4,\"Default\",,,\"Side L, Side R\""),
        "{csv}"
    );
    assert_eq!(list["parts"][1]["length"], "30");
}

#[test]
fn the_file_to_save_as() {
    let name = |entry: &str, file: &str| file_name(entry, &json!({"file": file}));
    assert_eq!(name("cutlist", ""), Ok(None));
    assert_eq!(name("cutlist", "  "), Ok(None));
    assert_eq!(file_name("cutlist", &json!({})), Ok(None));
    assert_eq!(name("cabinet", "a"), Ok(None)); // only the cut list saves
    let saved = |file: &str, format: &str| {
        file_name("cutlist", &json!({"file": file, "format": format})).map(Option::unwrap)
    };
    // PDF unless the format says CSV; the format gives the ending, whatever was typed
    assert_eq!(name("cutlist", "kitchen"), Ok(Some("kitchen.pdf".into())));
    assert_eq!(saved("kitchen", "csv"), Ok("kitchen.csv".into()));
    assert_eq!(saved("kitchen.PDF", "csv"), Ok("kitchen.csv".into()));
    assert_eq!(
        saved(" My kitchen 2.csv ", "pdf"),
        Ok("My kitchen 2.pdf".into())
    );
    assert_eq!(saved("kitchen.txt", "pdf"), Ok("kitchen.txt.pdf".into()));
    assert_eq!(saved("kitchen.csv", "labels"), Ok("kitchen.pdf".into()));
    assert_eq!(saved("kitchen.pdf", "dxf"), Ok("kitchen.dxf".into()));
    assert_eq!(saved("kitchen.DXF", "csv"), Ok("kitchen.csv".into()));
    assert!(saved("kitchen", "xlsx").is_err());
    // a name only: the folder is the one the user approved
    for bad in ["../a", "a/b", r"a\b", "C:a", ".hidden"] {
        assert!(name("cutlist", bad).is_err(), "{bad}");
    }
}

/// A cabinet `A` in oak, 400 high and 560 deep, with an MDF divider: bodies as
/// `inspect.measure` has them. `turned` sets a quarter turn (width along Y).
fn cabinet(turned: bool) -> Value {
    let body = |name: &str, material: &str, max: [f64; 3]| {
        let max = if turned {
            [max[1], max[0], max[2]]
        } else {
            max
        };
        json!({"name": name, "material": material, "bbox": {"min": [0, 0, 0], "max": max}})
    };
    json!({"bodies": [
        body("A Side L", "Oak", [18.0, 560.0, 400.0]),
        body("A Side R", "Oak", [18.0, 560.0, 400.0]),
        body("A Divider 1", "MDF", [18.0, 560.0, 400.0]),
        body("A Shelf 1", "Oak", [500.0, 542.0, 18.0]),
        body("A Door", "Oak", [600.0, 18.0, 400.0]),
        body("A Back", "Oak", [564.0, 6.0, 382.0]),
        body("A Plinth", "Oak", [564.0, 18.0, 100.0]),
        body("A Drawer 1 Bottom", "Oak", [500.0, 400.0, 6.0]),
        body("A Drawer 1 Left", "Oak", [12.0, 500.0, 150.0]),
    ]})
}

fn row<'a>(list: &'a Value, part: &str) -> &'a Value {
    let parts = list["parts"].as_array().unwrap();
    parts.iter().find(|p| p["parts"][0] == part).unwrap()
}

#[test]
fn banding_and_grain_by_part() {
    for turned in [false, true] {
        let list = cutlist(&cabinet(turned), &BTreeMap::new(), false, &json!({})).unwrap();
        let size = |part: &str| {
            let r = row(&list, part);
            (
                r["length"].clone(),
                r["width"].clone(),
                r["banding"].clone(),
                r["grain"].clone(),
            )
        };
        let band = |l: u64, w: u64| json!({"length": l, "width": w});
        // oak sides: grain up, so the length is the 400 height; the front edge is a length edge
        assert_eq!(
            size("A Side L"),
            (json!(400.0), json!(560.0), band(1, 0), json!(true))
        );
        // MDF has no grain: the longest side is the length, and the front edge a width edge
        assert_eq!(
            size("A Divider 1"),
            (json!(560.0), json!(400.0), band(0, 1), json!(false))
        );
        // a shelf's grain runs along the cabinet's width, turned or not; its front edge too
        assert_eq!(
            size("A Shelf 1"),
            (json!(500.0), json!(542.0), band(1, 0), json!(true))
        );
        assert_eq!(
            size("A Door"),
            (json!(400.0), json!(600.0), band(2, 2), json!(true))
        );
        assert_eq!(
            size("A Back"),
            (json!(382.0), json!(564.0), band(0, 0), json!(true))
        );
        assert_eq!(
            size("A Plinth"),
            (json!(564.0), json!(100.0), band(0, 0), json!(true))
        );
        assert_eq!(size("A Drawer 1 Bottom").0, json!(500.0), "turned {turned}");
        // a drawer box side runs its grain along the box, not up
        assert_eq!(
            size("A Drawer 1 Left"),
            (json!(500.0), json!(150.0), band(0, 0), json!(true))
        );
        // oak, 18 mm: two sides 400, the shelf 500, the door 2 x 400 + 2 x 600; plus 10 %
        assert_eq!(
            list["banding"],
            json!([
                {"material": "MDF", "thickness": 18.0, "metres": 0.44},
                {"material": "Oak", "thickness": 18.0, "metres": 3.63},
            ])
        );
        assert_eq!(
            (list["size"].clone(), list["banding_mm"].clone()),
            (json!("finished"), json!(1.0))
        );
        let csv = list["csv"].as_str().unwrap();
        assert!(
            csv.contains("1,400,600,18,\"Oak\",yes,L2 W2,\"A Door\""),
            "{csv}"
        );
        assert!(
            csv.contains(
                "\nEdge banding 1 mm,Thickness (mm),Metres with 10 % waste\n\"MDF\",18,0.44\n"
            ),
            "{csv}"
        );
    }
}

#[test]
fn an_integrated_drawer_front_is_banded_as_a_front() {
    // #163: a box front with no `Drawer 1 Front` is the front; beside one it is the box's
    let mut design = cabinet(false);
    let bodies = design["bodies"].as_array_mut().unwrap();
    let body = |name: &str, max: [f64; 3]| json!({"name": name, "material": "Oak", "bbox": {"min": [0, 0, 0], "max": max}});
    bodies.push(body("A Drawer 1 Box front", [596.0, 18.0, 180.0]));
    bodies.push(body("A Drawer 2 Box front", [476.0, 12.0, 150.0]));
    bodies.push(body("A Drawer 2 Front", [596.0, 18.0, 181.0]));
    let list = cutlist(&design, &BTreeMap::new(), false, &json!({})).unwrap();
    let banding = |part: &str| row(&list, part)["banding"].clone();
    let band = |l: u64, w: u64| json!({"length": l, "width": w});
    assert_eq!(banding("A Drawer 1 Box front"), band(2, 2));
    assert_eq!(banding("A Drawer 2 Box front"), band(0, 0));
    assert_eq!(banding("A Drawer 2 Front"), band(2, 2));
    // a cabinet whose name holds the words keeps them
    let design = json!({"bodies": [
        body("A Box front Side L", [18.0, 560.0, 400.0]),
        body("A Box front Drawer 1 Box front", [596.0, 18.0, 180.0]),
    ]});
    let list = cutlist(&design, &BTreeMap::new(), false, &json!({})).unwrap();
    let banded = &row(&list, "A Box front Drawer 1 Box front")["banding"];
    assert_eq!(banded, &band(2, 2));
}

#[test]
fn the_bottom_rails_are_banded_by_where_they_are() {
    // #304: the bottom rail at the front is banded on its front edge, as the top rail is; the
    // one at the back is hidden behind the drawers, and the upright back rails (#306) are banded
    // nowhere.
    let body = |name: &str, max: [f64; 3]| json!({"name": name, "material": "Oak", "bbox": {"min": [0, 0, 0], "max": max}});
    let design = json!({"bodies": [
        body("A Side L", [18.0, 560.0, 400.0]),
        body("A Side R", [18.0, 560.0, 400.0]),
        body("A Rail bottom front", [564.0, 100.0, 18.0]),
        body("A Rail bottom back", [564.0, 100.0, 18.0]),
        body("A Rail back top", [564.0, 18.0, 100.0]),
        body("A Rail back bottom", [564.0, 18.0, 100.0]),
    ]});
    let list = cutlist(&design, &BTreeMap::new(), false, &json!({})).unwrap();
    // the row a part is in: equal boards are listed together, so it may hold others too
    let row_of = |part: &str| {
        list["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["parts"].as_array().unwrap().contains(&json!(part)))
            .unwrap()
    };
    let band = |l: u64, w: u64| json!({"length": l, "width": w});
    // the front rail: its front edge, which runs along its length (the cabinet's width)
    assert_eq!(row_of("A Rail bottom front")["banding"], band(1, 0));
    // the back rails: no band. The rule is what to assert: the fallback for a part we do not
    // know bands nothing either, so the banding alone would pass with or without the rule.
    // The rule keeps their grain along the cabinet's width; the fallback does not.
    for part in ["Rail bottom back", "Rail back top", "Rail back bottom"] {
        let (edges, grain) = role(part, 0);
        assert!(matches!(edges, Edges::None), "{part}");
        assert_eq!(grain, Some(0), "{part}");
    }
}

#[test]
fn cut_size_takes_off_the_banding() {
    let options = json!({"banding": "2", "size": "cut"});
    let list = cutlist(&cabinet(false), &BTreeMap::new(), false, &options).unwrap();
    let size = |part: &str| {
        (
            row(&list, part)["length"].clone(),
            row(&list, part)["width"].clone(),
        )
    };
    assert_eq!(size("A Door"), (json!(396.0), json!(596.0)));
    assert_eq!(size("A Side L"), (json!(400.0), json!(558.0))); // the front edge runs along the length
    assert_eq!(size("A Back"), (json!(382.0), json!(564.0)));
    assert_eq!(list["size"], "cut");
    assert!(list["csv"]
        .as_str()
        .unwrap()
        .starts_with("Qty,Cut length (mm),Cut width (mm),"));
    // no banding: no marks, nothing to buy
    let list = cutlist(
        &cabinet(false),
        &BTreeMap::new(),
        false,
        &json!({"banding": "none", "size": "cut"}),
    )
    .unwrap();
    assert_eq!(
        row(&list, "A Door")["banding"],
        json!({"length": 0, "width": 0})
    );
    assert_eq!(row(&list, "A Door")["length"], 400.0);
    assert_eq!(list["banding"], json!([]));
    assert!(!list["csv"].as_str().unwrap().contains("Edge banding"));
    for bad in [json!({"banding": "3"}), json!({"size": "raw"})] {
        assert!(
            cutlist(&cabinet(false), &BTreeMap::new(), false, &bad).is_err(),
            "{bad}"
        );
    }
    // imperial: feet beside the metres
    let list = cutlist(&cabinet(false), &BTreeMap::new(), true, &json!({})).unwrap();
    assert_eq!(list["banding"][1]["feet"], 11.909);
}

#[test]
fn a_turned_board_is_banded_in_its_own_axes() {
    // An open door and a turned cabinet's shelf, measured in their own components: X is
    // the cabinet's width there, whichever way the cabinet's Side L stands in the world.
    let local = BTreeMap::from([
        ("A Door".to_string(), [600.0, 18.0, 400.0]),
        ("A Shelf 1".to_string(), [500.0, 542.0, 18.0]),
    ]);
    let list = cutlist(&cabinet(true), &local, false, &json!({})).unwrap();
    assert_eq!(row(&list, "A Door")["length"], 400.0);
    assert_eq!(
        row(&list, "A Door")["banding"],
        json!({"length": 2, "width": 2})
    );
    assert_eq!(row(&list, "A Shelf 1")["length"], 500.0);
    assert_eq!(
        row(&list, "A Shelf 1")["banding"],
        json!({"length": 1, "width": 0})
    );
}

#[test]
fn banding_marks() {
    assert_eq!(mark(2, 2), "L2 W2");
    assert_eq!(mark(1, 0), "L1");
    assert_eq!(mark(0, 1), "W1");
    assert_eq!(mark(0, 0), "");
}

#[test]
fn sheets_from_cutting_layouts() {
    let options =
        json!({"banding": "2", "size": "cut", "kerf": 3, "trim": 5, "sheet": "2500x1250"});
    let list = cutlist(&cabinet(false), &BTreeMap::new(), true, &options).unwrap();
    let layouts = list["layouts"].as_array().unwrap();
    // one sheet per material and thickness: MDF 18, Oak 6, 12 and 18
    let counts: Vec<&Value> = list["sheets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["sheets"])
        .collect();
    assert_eq!(counts, [1, 1, 1, 1]);
    assert_eq!(layouts.len(), 4);
    assert_eq!(
        (&list["kerf_mm"], &list["trim_mm"]),
        (&json!(3.0), &json!(5.0))
    );
    assert_eq!(
        (&list["sheet_mm"], &list["layout_units"]),
        (&json!([2500.0, 1250.0]), &json!("mm"))
    );
    // in mm in an inch design, at the cut size, the grain along the sheet
    let oak = layouts
        .iter()
        .find(|l| l["material"] == "Oak" && l["thickness"] == 18.0)
        .unwrap();
    assert_eq!(oak["size"], json!([2500.0, 1250.0]));
    let door = oak["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["part"] == "A Door")
        .unwrap();
    assert_eq!(
        (&door["w"], &door["h"], &door["rotated"]),
        (&json!(396.0), &json!(596.0), &json!(false))
    );
    // Oak 18: 2 x 400 x 558 + 500 x 540 + 396 x 596 + 564 x 100 (no banding on the plinth)
    let used: f64 = 2.0 * 400.0 * 558.0 + 500.0 * 540.0 + 396.0 * 596.0 + 564.0 * 100.0;
    let expected = (used / (2500.0 * 1250.0) * 1000.0).round() / 10.0;
    assert_eq!(oak["yield_pct"], expected);
    let sheet = list["sheets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["material"] == "Oak" && s["thickness"] == "23/32")
        .unwrap();
    assert_eq!(sheet["yield_pct"], expected);
    assert_eq!(list["oversize"], json!([]));

    // a board too big for the sheet is reported with why, and buys no sheet; a worktop is
    // bought to length, not laid out
    let body = |name: &str, material: &str, max: [f64; 3]| json!({"name": name, "material": material, "bbox": {"min": [0, 0, 0], "max": max}});
    let big = json!({"bodies": [
        body("Long", "MDF", [3000.0, 600.0, 18.0]),
        body("Kitchen Worktop", "Oak", [3300.0, 600.0, 38.0]),
        // a worktop's tool shelf is a board, laid out on a sheet
        body("Kitchen Worktop Tool shelf", "MDF", [700.0, 500.0, 18.0]),
    ]});
    let list = cutlist(&big, &BTreeMap::new(), false, &json!({})).unwrap();
    assert_eq!(
        list["oversize"],
        json!([
            {"part": "Long", "material": "MDF", "thickness": 18.0, "length": 3000.0, "width": 600.0,
             "reason": "bigger than the sheet less its trim"},
        ])
    );
    assert_eq!(
        list["worktops"],
        json!([{"part": "Kitchen Worktop", "material": "Oak", "thickness": 38.0, "length": 3300.0, "width": 600.0}])
    );
    let sheets = list["sheets"].as_array().unwrap();
    assert_eq!(sheets.len(), 1, "no sheets for the worktop's 38 mm oak");
    assert_eq!(sheets[0]["material"], "MDF");
    let laid = &list["layouts"][0]["parts"];
    assert_eq!(laid.as_array().unwrap().len(), 1);
    assert_eq!(laid[0]["part"], "Kitchen Worktop Tool shelf");
    // a timber frame is bought by length per section, laid out on no sheet
    let frame = json!({"bodies": [
        body("Base Frame front", "Softwood timber", [1200.0, 45.0, 70.0]),
        body("Base Frame back", "Softwood timber", [1200.0, 45.0, 70.0]),
        body("Base Frame left", "Softwood timber", [45.0, 470.0, 70.0]),
        // a caster block: a piece of its own size, out of the running metres
        body("Base Block 1", "Softwood timber", [90.0, 90.0, 70.0]),
    ]});
    let list = cutlist(&frame, &BTreeMap::new(), false, &json!({})).unwrap();
    assert_eq!(list["sheets"], json!([]));
    assert_eq!(list["timber"].as_array().unwrap().len(), 4);
    assert_eq!(
        list["timber_metres"],
        json!([{"material": "Softwood timber", "section": "45 x 70 mm", "thickness_mm": 45.0,
                "width_mm": 70.0, "metres": 2.87}])
    );
    let block = (list["timber"].as_array().unwrap().iter())
        .find(|p| p["part"] == "Base Block 1")
        .unwrap();
    assert_eq!(block["note"], "caster block");
    // and in the CSV, on a row of its own
    assert!(list["csv"]
        .as_str()
        .unwrap()
        .contains("\"Base Block 1 (caster block)\""));
    assert!(list["csv"]
        .as_str()
        .unwrap()
        .contains("\"Softwood timber\",45 x 70 mm,2.87"));
    // an oak door 400 high and 1300 wide fits the sheet only with its grain across it
    let door = json!({"bodies": [
        body("A Side L", "Oak", [18.0, 560.0, 400.0]),
        body("A Door", "Oak", [1300.0, 18.0, 400.0]),
    ]});
    let list = cutlist(&door, &BTreeMap::new(), false, &json!({})).unwrap();
    assert_eq!(
        list["oversize"][0]["reason"],
        "does not fit with its grain along the sheet"
    );

    for bad in [
        json!({"sheet": "2440"}),
        json!({"kerf": -1}),
        json!({"kerf": 11}),
        json!({"kerf": "4"}),
        json!({"trim": 51}),
        json!({"diagrams": "maybe"}),
    ] {
        let error = cutlist(&cabinet(false), &BTreeMap::new(), false, &bad).unwrap_err();
        let key = bad.as_object().unwrap().keys().next().unwrap().clone();
        assert!(error.starts_with(&key), "{error}");
    }
}

#[test]
fn the_rails_of_a_top_and_a_rail_under_drawers() {
    // the rails: banded at the front, grain along the width, but the back rail, hidden under
    // the worktop
    let body = |name: &str, max: [f64; 3]| json!({"name": name, "material": "Oak", "bbox": {"min": [0, 0, 0], "max": max}});
    let mut measured = cabinet(false);
    let all = measured["bodies"].as_array_mut().unwrap();
    for name in ["A Rail front", "A Rail back"] {
        all.push(body(name, [564.0, 100.0, 18.0]));
    }
    let list = cutlist(&measured, &BTreeMap::new(), false, &json!({})).unwrap();
    let marks = |part: &str| {
        let parts = list["parts"].as_array().unwrap();
        let r = parts.iter().find(|p| p["parts"][0] == part).unwrap();
        (
            r["length"].clone(),
            r["banding"].clone(),
            r["grain"].clone(),
        )
    };
    let band = |l: u64| json!({"length": l, "width": 0});
    assert_eq!(marks("A Rail front"), (json!(564.0), band(1), json!(true)));
    // the rail between drawers and doors is banded at the front as a shelf is
    let mut measured = cabinet(false);
    let all = measured["bodies"].as_array_mut().unwrap();
    all.push(body("A Rail", [564.0, 523.0, 18.0]));
    let mixed = cutlist(&measured, &BTreeMap::new(), false, &json!({})).unwrap();
    assert_eq!(row(&mixed, "A Rail")["banding"], band(1));
    assert_eq!(row(&mixed, "A Rail")["grain"], json!(true));
    // the back rail is as big as the plinth and, like it, not banded: one row
    assert_eq!(row(&list, "A Plinth")["parts"][1], "A Rail back");
    assert_eq!(marks("A Plinth").1, band(0));

    // their joinery holes are screws too
    let design = json!({"timeline": [
        {"name": "S joint Side L Bottom pilot"}, {"name": "O joint Side L Bottom dowel end"},
    ]});
    let drilled = |name: &str, holes: u64| json!({"name": name, "face_types": {"cylinder": holes}});
    // the cabinets are named by their `Side L` bodies, as in every real design
    let bodies = json!({"bodies": [
        drilled("S Side L", 0), drilled("S Bottom", 6), drilled("S Rail front", 2),
        drilled("S Rail back", 2), drilled("O Side L", 0), drilled("O Bottom", 6),
        drilled("O Top", 6),
    ]});
    let expected = json!([
        {"item": "Confirmat screw, 7 x 50 mm", "qty": 10}, {"item": "Dowel, 8 x 35 mm", "qty": 12},
    ]);
    assert_eq!(hardware(&bodies, &BTreeMap::new(), &design), expected);
}

#[test]
fn a_split_corner_board_is_banded_and_grained_along_each_front_edge() {
    // A left corner: its Side L is the return's end, across the back leg, so the width axis
    // is taken along the Back. The return piece's front edge runs front to back.
    let body = |name: &str, max: [f64; 3]| json!({"name": name, "material": "Oak", "bbox": {"min": [0, 0, 0], "max": max}});
    let measured = json!({"bodies": [
        body("C Side L", [560.0, 18.0, 720.0]),
        body("C Side R", [18.0, 560.0, 720.0]),
        body("C Back", [1364.0, 18.0, 720.0]),
        body("C Bottom", [1364.0, 542.0, 18.0]),
        body("C Bottom return", [542.0, 822.0, 18.0]),
        body("C Shelf 1 return", [542.0, 804.0, 18.0]),
    ]});
    let list = cutlist(&measured, &BTreeMap::new(), false, &json!({})).unwrap();
    let parts = [
        ("C Bottom", 1364.0),
        ("C Bottom return", 822.0),
        ("C Shelf 1 return", 804.0),
    ];
    for (part, length) in parts {
        assert_eq!(row(&list, part)["length"], length, "{part}");
        assert_eq!(
            row(&list, part)["banding"],
            json!({"length": 1, "width": 0})
        );
        assert_eq!(row(&list, part)["grain"], json!(true));
    }
}

#[test]
fn panels_beside_a_cabinet() {
    for turned in [false, true] {
        let mut measured = cabinet(turned);
        // an end panel 720 high and 600 deep, a 50 wide filler 600 high and its return
        let sizes = [
            ("A End panel L", [18.0, 600.0, 720.0]),
            ("A Filler R", [50.0, 18.0, 600.0]),
            ("A Filler R return", [18.0, 560.0, 600.0]),
        ];
        for (name, max) in sizes {
            let max = if turned {
                [max[1], max[0], max[2]]
            } else {
                max
            };
            let body =
                json!({"name": name, "material": "Oak", "bbox": {"min": [0, 0, 0], "max": max}});
            measured["bodies"].as_array_mut().unwrap().push(body);
        }
        let list = cutlist(&measured, &BTreeMap::new(), false, &json!({})).unwrap();
        let size = |part: &str| {
            let r = row(&list, part);
            let marks = (
                r["length"].clone(),
                r["width"].clone(),
                r["banding"].clone(),
            );
            (marks, r["grain"].clone())
        };
        let band = |l: u64, w: u64| json!({"length": l, "width": w});
        // all with their grain up: the end panel banded at the front and on top
        let up = json!(true);
        assert_eq!(
            size("A End panel L"),
            ((json!(720.0), json!(600.0), band(1, 1)), up.clone()),
            "turned {turned}"
        );
        assert_eq!(
            size("A Filler R"),
            ((json!(600.0), json!(50.0), band(1, 0)), up.clone())
        );
        assert_eq!(
            size("A Filler R return"),
            ((json!(600.0), json!(560.0), band(0, 0)), up)
        );
    }
}

#[test]
fn a_split_corner_shelfs_dowels_are_their_own_line() {
    let design = json!({"timeline": [{"name": "C Shelf 1 return dowel 1"}]});
    // the corner cabinet `C` is named by its `Side L` body, as in every real design
    let bodies = json!({"bodies": [{"name": "C Side L"}, {"name": "C Shelf 1 return"}]});
    assert_eq!(
        hardware(&bodies, &BTreeMap::new(), &design),
        json!([{"item": "Dowel, 8 x 60 mm", "qty": 1}])
    );
}

#[test]
fn sides_grooved_for_runners_are_noted() {
    let mut m = measure();
    m["bodies"][0]["name"] = json!("A Side L");
    m["bodies"][1]["name"] = json!("A Side R");
    let design = json!({"timeline": [{"name": "A Side L runner 1"}, {"name": "A Side L runner 2"},
                                     {"name": "A Side R runner 1"}, {"name": "A Side L notch"}]});
    assert_eq!(grooved(&design), ["A Side L", "A Side R"]);
    let params = json!({"_notched": notched(&design), "_grooved": grooved(&design)});
    let list = cutlist(&m, &BTreeMap::new(), false, &params).unwrap();
    let notes: Vec<&Value> = list["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["note"])
        .collect();
    assert!(
        notes.contains(&&json!(format!("{NOTCHED}; {GROOVED}"))),
        "{notes:?}"
    );
    assert!(notes.contains(&&json!(GROOVED)), "{notes:?}");
}

#[test]
fn an_l_boards_open_corner_comes_from_its_mesh() {
    // an L 1164 x 864 x 18 with a 622 x 322 corner open at its far corner (x and y high),
    // and a hole's points inside it; a plain board has none
    let outline = [
        [0, 0],
        [1164, 0],
        [1164, 542],
        [542, 542],
        [542, 864],
        [0, 864],
        [300, 300],
    ];
    let positions: Vec<Value> = (outline.iter())
        .flat_map(|[x, y]| [json!([x, y, 0]), json!([x, y, 18])])
        .collect();
    let mesh = json!({"positions": positions});
    assert_eq!(open_corner(&mesh), Some([622.0, 322.0, 0.0]));
    let square = json!({"positions": [[0, 0, 0], [500, 0, 0], [500, 400, 0], [0, 400, 0], [0, 0, 18], [500, 400, 18]]});
    assert_eq!(open_corner(&square), None);
    let design = json!({"timeline": [{"name": "C Bottom notch"}, {"name": "C Side L notch"},
                                     {"name": "C Shelf 1 notch"}]});
    assert_eq!(l_boards(&design), ["C Bottom", "C Shelf 1"]);
}

#[test]
fn finger_jointed_boards_are_noted() {
    let design = json!({"timeline": [{"name": "A Side L finger Bottom"}, {"name": "A Bottom finger Side L"},
                                     {"name": "A Bottom finger Side R"}, {"name": "A fingers 1"}]});
    assert_eq!(fingered(&design), ["A Bottom", "A Side L"]);
}

#[test]
fn shaker_boards_grain() {
    // rails across the cabinet, stiles and the panel upright; the panel's edges in the groove
    assert_eq!(role("Door rail top", 0).1, Some(0));
    assert_eq!(role("Drawer 2 Front rail bottom", 0).1, Some(0));
    assert_eq!(role("Door L stile", 0).1, Some(2));
    // a corner's return door: its rails along the return
    assert_eq!(role("Door return rail top", 0).1, Some(1));
    let panel = role("Drawer 1 Front panel", 0);
    assert!(matches!(panel, (Edges::None, Some(2))));
    assert!(matches!(role("Door rail top", 0).0, Edges::All));
}

#[test]
fn glass_panes_are_bought_by_size() {
    // two panes alike and one smaller, standing or lying; no board line for them
    let pane =
        |name: &str, max: [f64; 3]| json!({"name": name, "bbox": {"min": [0, 0, 0], "max": max}});
    let bodies = json!({"bodies": [
        pane("A Door L glass", [492.0, 4.0, 612.0]),
        pane("A Door R glass", [492.0, 4.0, 612.0]),
        pane("B Door return glass", [4.0, 300.4, 500.0]),
    ]});
    assert_eq!(
        hardware(&bodies, &BTreeMap::new(), &json!({})),
        json!([
            {"item": "Glass, 4 mm, 500 x 300 mm", "qty": 1},
            {"item": "Glass, 4 mm, 612 x 492 mm", "qty": 2},
        ])
    ); // a pane standing open: its own size, not its world box
    let open = json!({"bodies": [pane("A Door glass", [478.0, 350.7, 612.0])]});
    let local = BTreeMap::from([("A Door glass".to_string(), [492.0, 4.0, 612.0])]);
    assert_eq!(
        hardware(&open, &local, &json!({})),
        json!([{"item": "Glass, 4 mm, 612 x 492 mm", "qty": 1}])
    );
}

#[test]
fn drawers_on_strips_or_runners_count_no_slides() {
    let named =
        |names: &[&str]| -> Vec<Value> { names.iter().map(|n| json!({"name": n})).collect() };
    let pairs = |list: &Value| -> u64 {
        (list.as_array().into_iter().flatten())
            .filter(|h| h["item"] == "Drawer slide, pair")
            .filter_map(|h| h["qty"].as_u64())
            .sum()
    };
    // A's drawer 1 on strips, drawer 2 on slides; a cabinet named with ` Drawer ` in it too
    let bodies = named(&[
        "A Drawer 1 Front",
        "A Side L strip 1",
        "A Drawer 2 Front",
        "B Drawer C Drawer 1 Front",
        "B Drawer C Side L strip 1",
    ]);
    let list = hardware(
        &json!({"bodies": bodies}),
        &BTreeMap::new(),
        &json!({"timeline": []}),
    );
    assert_eq!(pairs(&list), 1, "{list}");
    // without the strip it counts again
    let bodies = named(&["A Drawer 1 Front"]);
    assert_eq!(
        pairs(&hardware(
            &json!({"bodies": bodies}),
            &BTreeMap::new(),
            &json!({"timeline": []})
        )),
        1
    );
    // a groove (dado runners) is a feature, also under such a name
    let design = json!({"timeline": named(&["B Drawer C Side L runner 1"])});
    let bodies = named(&["B Drawer C Side L", "B Drawer C Drawer 1 Front"]);
    assert_eq!(
        pairs(&hardware(
            &json!({"bodies": bodies}),
            &BTreeMap::new(),
            &design
        )),
        0
    );
    // on the runners' grid (#259) one pattern up each side cuts every groove, and the drawer
    // has none of its own: the pattern's name counts for all of them
    let design = json!({"timeline": named(&["B Side L runner 1", "B Side L runners"])});
    // (its `Side L` names cabinet B: a feature under no cabinet of ours is not counted, #334)
    let bodies = named(&["B Side L", "B Drawer 1 Front", "B Drawer 2 Front"]);
    assert_eq!(
        pairs(&hardware(
            &json!({"bodies": bodies}),
            &BTreeMap::new(),
            &design
        )),
        0
    );
}

#[test]
fn a_door_hinged_beside_another_cabinets_front_clashes() {
    // #140: A (600 wide, x -300 to 300) has one door hinged on Side R, beside B (300 to 900)
    // with a drawer front; C stands 400 mm on, beyond reach
    let body = |name: &str, min: [f64; 3], max: [f64; 3]| json!({"name": name, "bbox": {"min": min, "max": max}});
    let carcass = |c: &str, x0: f64| {
        vec![
            body(
                &format!("{c} Side L"),
                [x0, -280.0, 0.0],
                [x0 + 18.0, 280.0, 720.0],
            ),
            body(
                &format!("{c} Side R"),
                [x0 + 582.0, -280.0, 0.0],
                [x0 + 600.0, 280.0, 720.0],
            ),
        ]
    };
    let mut bodies = carcass("A", -300.0);
    bodies.extend(carcass("B", 300.0));
    bodies.extend(carcass("C", 1300.0));
    bodies.push(body(
        "A Door",
        [-298.0, -298.0, 2.0],
        [298.0, -280.0, 718.0],
    ));
    bodies.push(body(
        "B Drawer 1 Front",
        [302.0, -298.0, 400.0],
        [898.0, -280.0, 718.0],
    ));
    bodies.push(body(
        "C Door",
        [1302.0, -298.0, 2.0],
        [1898.0, -280.0, 718.0],
    ));
    let measure = json!({ "bodies": bodies });
    let design = |plate: &str| json!({"timeline": [{"name": plate}]});
    assert_eq!(
        clashes(&measure, &design("A Side R hinge plate 1.1")),
        ["A Door (open) meets B Drawer 1 Front (open)"]
    );
    // hinged on its other side, away from B: nothing
    assert!(clashes(&measure, &design("A Side L hinge plate 1.1")).is_empty());
    // a front left open in the design (not thin across the front) is skipped
    let mut opened = measure.clone();
    opened["bodies"][7] = body(
        "B Drawer 1 Front",
        [302.0, -700.0, 400.0],
        [320.0, -280.0, 718.0],
    );
    assert!(clashes(&opened, &design("A Side R hinge plate 1.1")).is_empty());
}

#[test]
fn clashes_take_integrated_fronts_and_quote_names() {
    // an integrated drawer front is the box's `Box front`; a separate front's box front behind
    // it is no front of its own
    let body = |name: &str, min: [f64; 3], max: [f64; 3]| json!({"name": name, "bbox": {"min": min, "max": max}});
    let mut bodies = vec![
        body("A Side L", [-300.0, -280.0, 0.0], [-282.0, 280.0, 720.0]),
        body("A Side R", [282.0, -280.0, 0.0], [300.0, 280.0, 720.0]),
        body("A Door", [-298.0, -298.0, 2.0], [298.0, -280.0, 718.0]),
        body(
            "B \"Tall\" Side L",
            [300.0, -280.0, 0.0],
            [318.0, 280.0, 720.0],
        ),
        body(
            "B \"Tall\" Side R",
            [882.0, -280.0, 0.0],
            [900.0, 280.0, 720.0],
        ),
        // where an integrated front stands: a side and a slide's gap in (18 + 12.7), so 32.7 mm
        // past the door's hinge edge
        body(
            "B \"Tall\" Drawer 1 Box front",
            [330.7, -298.0, 400.0],
            [869.3, -280.0, 718.0],
        ),
    ];
    let design = json!({"timeline": [{"name": "A Side R hinge plate 1.1"}]});
    let found = clashes(&json!({ "bodies": bodies.clone() }), &design);
    assert_eq!(
        found,
        ["A Door (open) meets B \"Tall\" Drawer 1 Box front (open)"]
    );
    assert_eq!(
        clash_csv(&found),
        "Clash,\"A Door (open) meets B \"\"Tall\"\" Drawer 1 Box front (open)\"\n"
    );
    // with a separate front, only the front counts; a cabinet 400 mm on is out of reach (above)
    bodies.push(body(
        "B \"Tall\" Drawer 1 Front",
        [302.0, -316.0, 400.0],
        [898.0, -298.0, 718.0],
    ));
    let found = clashes(&json!({ "bodies": bodies }), &design);
    assert_eq!(
        found,
        ["A Door (open) meets B \"Tall\" Drawer 1 Front (open)"]
    );
}

#[test]
fn pilaster_strips_and_clips_are_counted() {
    // #264: the strips by their length, from the models' names; four clips a shelf
    let named =
        |names: &[&str]| -> Vec<Value> { names.iter().map(|n| json!({"name": n})).collect() };
    let design = json!({"timeline": named(&[
        "A Side L pilaster dado front", "A Side L pilaster front (652 mm)", "A Side L pilaster back (652 mm)",
        "A Side R pilaster front (652 mm)", "A Side R pilaster back (652 mm)", "Oak dado cabinet Side L pilaster front (400 mm)",
    ])}); // a cabinet name with ` dado ` in it still counts its strips
    let measure = json!({"bodies": named(&["A Side L", "A Shelf 1", "A Shelf 2",
                                              "Oak dado cabinet Side L"])});
    let list = hardware(&measure, &BTreeMap::new(), &design);
    let qty = |item: &str| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|h| h["item"] == item)
            .map(|h| h["qty"].clone())
    };
    assert_eq!(qty("Shelf clip"), Some(json!(8)));
    assert_eq!(qty("Shelf pilaster strip, 652 mm"), Some(json!(4)));
    assert_eq!(qty("Shelf pilaster strip, 400 mm"), Some(json!(1)));
    assert_eq!(qty("Shelf pin, 5 mm"), None);
    // a corner cabinet, with strips in its backs too: eight a shelf
    let corner = json!({"timeline": named(&["C Side L pilaster dado front", "C Back return pilaster dado front"])});
    let measure = json!({"bodies": named(&["C Side L", "C Shelf 1", "C Shelf 1 return"])});
    let list = hardware(&measure, &BTreeMap::new(), &corner);
    let clips = list
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["item"] == "Shelf clip")
        .map(|h| h["qty"].clone());
    assert_eq!(clips, Some(json!(8)));
}

#[test]
fn a_bases_frame_joints_are_counted_with_the_cabinets() {
    // #292: Bench (its Frame front there) counts its screws with cabinet A's; Gone's are a
    // deleted base's parameters and count nothing
    let design = json!({"params": [
        {"name": "A_screws", "value": 8.0},
        {"name": "Bench_screws", "value": 24.0},
        {"name": "Bench_dowels", "value": 16.0}, {"name": "Bench_dowel_d", "value": 8.0},
        {"name": "Bench_dowel_length", "value": 35.0},
        {"name": "Gone_screws", "value": 12.0},
    ]});
    let bodies: Vec<Value> = ["A Side L", "Bench Frame front"]
        .iter()
        .map(|n| json!({"name": n}))
        .collect();
    let list = hardware(&json!({"bodies": bodies}), &BTreeMap::new(), &design);
    let expected = json!([
        {"item": "Screw, 4 x 50 mm", "qty": 32},
        {"item": "Dowel, 8 x 35 mm", "qty": 16},
    ]);
    assert_eq!(list, expected);
}

#[test]
fn a_worktop_in_a_sheet_material_is_laid_out_and_oak_is_stock() {
    let body = |name: &str, material: &str, max: [f64; 3]| json!({"name": name, "material": material, "bbox": {"min": [0, 0, 0], "max": max}});
    let ply = json!({"bodies": [
        body("Bench 1", "Birch plywood", [1760.0, 600.0, 18.0]),
        body("Worktop 1", "Birch plywood", [1760.0, 600.0, 18.0]),
        body("Worktop 2", "Birch plywood", [1760.0, 600.0, 18.0]),
    ]});
    let list = cutlist(&ply, &BTreeMap::new(), false, &json!({})).unwrap();
    assert_eq!(list["worktops"], json!([]));
    assert_eq!(list["worktop_stock"], json!([]));
    let laid: Vec<&Value> = (list["layouts"].as_array().unwrap().iter())
        .flat_map(|l| l["parts"].as_array().unwrap())
        .map(|p| &p["part"])
        .collect();
    assert_eq!(laid.len(), 3);
    assert!(laid.contains(&&json!("Worktop 2")), "{laid:?}");
    assert_eq!(list["sheets"][0]["material"], "Birch plywood");
    // oak: bought to length, and the lengths to buy fitted into the stock
    let oak = json!({"bodies": [
        body("Worktop 1", "Oak", [1760.0, 600.0, 38.0]),
        body("Worktop 2", "Oak", [1760.0, 600.0, 38.0]),
        body("Worktop 3", "Oak", [1200.0, 600.0, 38.0]),
        // a wing counts, and a top shallower along its run than deep lies the short way
        body("Worktop Wing", "Oak", [1300.0, 600.0, 38.0]),
        body("Worktop 4", "Oak", [400.0, 600.0, 38.0]),
    ]});
    let list = cutlist(
        &oak,
        &BTreeMap::new(),
        false,
        &json!({"_stock_length": 3000}),
    )
    .unwrap();
    assert_eq!(list["worktops"].as_array().unwrap().len(), 5);
    assert_eq!(list["sheets"], json!([]));
    assert_eq!(
        list["worktop_stock"],
        json!([{"material": "Oak", "thickness_mm": 38.0, "length_mm": 3000.0, "count": 3}])
    );
    let csv = list["csv"].as_str().unwrap();
    assert!(
        csv.contains("Worktop stock,Thickness (mm),Length (mm),Count\n"),
        "{csv}"
    );
    assert!(csv.ends_with(",38,3000,3\n"), "{csv}");
}

#[test]
fn stock_lengths_longest_first_into_the_first_with_room() {
    assert_eq!(stock_count(&[1760.0, 1760.0, 1200.0], 3000.0, 4.0), 2);
    assert_eq!(stock_count(&[1500.0, 1496.0], 3000.0, 4.0), 1);
    assert_eq!(stock_count(&[1500.0, 1500.0], 3000.0, 4.0), 2);
    // 400 along the run, 600 deep, in 610 deep stock: 400 of its length
    assert_eq!(along_stock(600.0, 400.0, 610.0), 400.0);
    assert_eq!(along_stock(1760.0, 600.0, 610.0), 1760.0);
    // longer than the stock: as many lengths as cover it
    assert_eq!(stock_count(&[3300.0, 500.0], 3000.0, 4.0), 3);
}

#[test]
fn the_users_own_boards_are_listed_by_their_material() {
    let body = |name: &str, material: &str, max: [f64; 3], fill: f64| json!({"name": name, "material": material, "volume_mm3": fill * max[0] * max[1] * max[2], "bbox": {"min": [0, 0, 0], "max": max}});
    let design = json!({"bodies": [
        body("Side", "Épicéa 3 plis", [19.0, 625.0, 900.0], 1.0),
        body("Rail", "Chêne", [17.0, 60.0, 934.0], 0.86),
        body("Table saw", "Default", [300.0, 200.0, 18.0], 1.0),
        body("Leg", "Épicéa 3 plis", [40.0, 40.0, 100.0], 0.78),
        body("Drawer box", "Mélaminé blanc", [300.0, 600.0, 890.0], 0.16),
        body("Frame", "Épicéa 3 plis", [25.0, 438.5, 600.0], 0.22),
        // each test on its own, at its limit: 50 mm thick, twice as wide, 80 % solid
        body("Slab", "Chêne", [50.0, 400.0, 600.0], 1.0),
        body("Too thick", "Chêne", [50.5, 400.0, 600.0], 1.0),
        body("Batten", "Chêne", [19.0, 38.0, 900.0], 1.0),
        body("Square batten", "Chêne", [19.0, 37.0, 900.0], 1.0),
        body("Just solid", "Chêne", [19.0, 400.0, 600.0], 0.8),
        body("Hollow", "Chêne", [19.0, 400.0, 600.0], 0.79),
        body("No material", "", [19.0, 400.0, 600.0], 1.0),
        json!({"name": "No box", "material": "Chêne", "volume_mm3": 1.0e6}),
        json!({"name": "No volume", "material": "Chêne", "bbox": {"min": [0, 0, 0], "max": [19, 400, 600]}}),
        // a glass pane and a foot are left out of the list further on, so they stay named
        body("Shelf glass", "Verre", [4.0, 400.0, 600.0], 1.0),
        body("Bench Leg 1", "Chêne", [19.0, 100.0, 700.0], 1.0),
    ]});
    assert_eq!(
        names_of(&their_boards(&design, &left_out(&design, &[]))),
        ["Side", "Rail", "Slab", "Batten", "Just solid"]
    );
    assert!(
        crate::material::grained("Chêne")
            && !crate::material::grained("Mélaminé blanc")
            && !crate::material::grained("Default")
            && !crate::material::grained("Panneau de particules")
            && !crate::material::grained("Verre")
            && !crate::material::grained("Métal")
            && !crate::material::grained("Sheet metal")
            && !crate::material::grained("Inox brossé")
            && !crate::material::grained("HPL laminate")
            && !crate::material::grained("Bilaminé blanc 8 mm")
            && !crate::material::grained("Isorel 3 mm")
            && crate::material::grained("Laminated pine")
    );
}

#[test]
fn the_users_own_battens_round_parts_and_hollow_bodies_are_told_apart() {
    let body = |name: &str, max: [f64; 3], fill: f64| json!({"name": name, "material": "Épicéa 3 plis", "volume_mm3": fill * max[0] * max[1] * max[2], "bbox": {"min": [0, 0, 0], "max": max}});
    let mut foot = body("Foot", [40.0, 40.0, 100.0], 0.785);
    foot["face_types"] = json!({"cylinder": 1, "plane": 2});
    let cavity = |mut body: Value, faces: u64| {
        body["faces"] = json!(faces);
        body["face_types"] = json!({ "plane": faces });
        body
    };
    let mut tapered = body("Tapered leg", [40.0, 40.0, 400.0], 0.45);
    tapered["faces"] = json!(12);
    tapered["face_types"] = json!({"cone": 1, "plane": 11});
    let design = json!({"bodies": [
        body("Side", [19.0, 620.0, 2480.0], 1.0),
        body("Batten", [15.0, 15.0, 600.0], 1.0),
        body("Post", [40.0, 40.0, 301.0], 1.0),
        // too short for a length of timber: a block, left out
        body("Block", [40.0, 40.0, 100.0], 1.0),
        foot,
        // a square foot filling as much of its box, with no curved face, is no round part
        body("Square foot", [40.0, 40.0, 100.0], 0.785),
        cavity(body("Drawer box", [300.0, 600.0, 890.0], 0.16), 11),
        cavity(body("Frame", [25.0, 438.5, 600.0], 0.22), 10),
        // as little of their box, with no cavity: a board at an angle, an L, a tapered leg
        cavity(body("Board at an angle", [300.0, 400.0, 900.0], 0.1), 6),
        cavity(body("L part", [19.0, 300.0, 300.0], 0.5), 8),
        tapered,
        json!({"name": "Stand-in", "material": "Default", "volume_mm3": 1.0, "bbox": {"min": [0, 0, 0], "max": [300, 600, 890]}}),
    ]});
    let out = left_out(&design, &[]);
    let kind = |k: Theirs| names_of(&theirs(&design, &out, k)).join(", ");
    assert_eq!(kind(Theirs::Board), "Side");
    assert_eq!(kind(Theirs::Bar), "Batten, Post");
    assert_eq!(kind(Theirs::Round), "Foot");
    assert_eq!(kind(Theirs::Hollow), "Drawer box, Frame");
    let rounds = theirs(&design, &out, Theirs::Round);
    assert_eq!(
        round_parts(&[rounds[0], rounds[0]]),
        [json!({"item": "Round part, Ø40 x 100 mm, Épicéa 3 plis", "qty": 2})]
    );
}

#[test]
fn a_material_is_laid_out_on_its_own_sheet_size() {
    assert_eq!(
        sheet_sizes("Épicéa 3 plis = 2500x1250;\n mélaminé  BLANC=2070 × 2800 mm"),
        Ok(vec![
            ("épicéa 3 plis".into(), [2500.0, 1250.0]),
            ("mélaminé blanc".into(), [2800.0, 2070.0]),
        ])
    );
    assert_eq!(sheet_sizes(" ; "), Ok(vec![]));
    for wrong in [
        "Oak 2500x1250",
        "Oak = 2500",
        "= 2500x1250",
        "Oak = 50x1250",
        "Oak = 9000x1250",
        // separated by commas, not `;`, and a material given twice
        "Oak = 2500x1250, MDF = 2800x2070",
        "Oak = 2500x1250; oak = 2800x2070",
    ] {
        let error = sheet_sizes(wrong).unwrap_err();
        assert!(error.contains("Sheet size by material"), "{wrong}: {error}");
    }
    let body = |name: &str, material: &str, max: [f64; 3]| json!({"name": name, "material": material, "bbox": {"min": [0, 0, 0], "max": max}});
    let design = json!({"bodies": [
        body("Side L", "Spruce", [19.0, 620.0, 2480.0]),
        body("Side R", "Spruce", [19.0, 620.0, 2480.0]),
        body("Shelf", "MDF", [18.0, 400.0, 600.0]),
    ]});
    // on the dialog's 2440 x 1220 the sides are too long
    let list = cutlist(&design, &BTreeMap::new(), false, &json!({})).unwrap();
    assert_eq!(list["oversize"].as_array().unwrap().len(), 2);
    assert!(list["csv"].as_str().unwrap().starts_with(
        "Not laid out,Material,Thickness (mm),Length (mm),Width (mm),Reason\n\"Side L\",\"Spruce\",19,2480,620,"
    ));
    assert!(list["message"]
        .as_str()
        .unwrap()
        .starts_with("2 parts not laid out, too big for the sheet: Side L, Side R"));
    // on spruce's own 2500 x 1250 they are laid out, two to a sheet with 3 mm trimmed off
    let options = json!({"sheets": "spruce = 2500x1250; Birch = 2500x1250", "trim": 3});
    let list = cutlist(&design, &BTreeMap::new(), false, &options).unwrap();
    assert_eq!(list["oversize"], json!([]));
    let sheet = |material: &str| {
        let sheets = list["sheets"].as_array().unwrap();
        sheets
            .iter()
            .find(|s| s["material"] == material)
            .unwrap()
            .clone()
    };
    assert_eq!(
        (&sheet("Spruce")["sheets"], &sheet("Spruce")["size_mm"]),
        (&json!(1), &json!([2500.0, 1250.0]))
    );
    assert_eq!(sheet("MDF")["size_mm"], json!([2440.0, 1220.0]));
    assert_eq!(list["sheet_mm"], json!([2440.0, 1220.0]));
    let spruce = list["layouts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["material"] == "Spruce")
        .unwrap();
    assert_eq!(spruce["size"], json!([2500.0, 1250.0]));
    // a size for a material none of the boards is in is told, likely a misspelt name
    assert_eq!(list["unused_sheet_sizes"], json!(["birch"]));
    assert!(list["message"]
        .as_str()
        .unwrap()
        .contains("sheet sizes for no material of the boards: birch"));
    assert!(cutlist(
        &design,
        &BTreeMap::new(),
        false,
        &json!({"sheets": "Spruce = big"})
    )
    .is_err());
    // the default list names materials a design need not have, and is not told
    let options = json!({ "sheets": DEFAULT_SHEETS });
    let list = cutlist(&design, &BTreeMap::new(), false, &options).unwrap();
    assert_eq!(list["unused_sheet_sizes"], json!([]));
    let default = sheet_sizes(DEFAULT_SHEETS).unwrap();
    assert!(default.contains(&("épicéa 3 plis".into(), [2500.0, 1250.0])));
    assert!(default.contains(&("mélaminé blanc".into(), [2800.0, 2070.0])));
}

#[test]
fn the_users_battens_are_bought_by_the_metre_of_their_material() {
    let body = |name: &str, max: [f64; 3]| json!({"name": name, "material": "Épicéa 3 plis", "bbox": {"min": [0, 0, 0], "max": max}});
    let design = json!({"bodies": [
        body("Batten 1", [15.0, 15.0, 600.0]),
        body("Batten 2", [15.0, 15.0, 600.0]),
        body("Post", [40.0, 40.0, 301.0]),
        body("Side", [19.0, 620.0, 900.0]),
        // a board that shares a bar's name stays on the sheets, a narrow one too
        body("Post", [19.0, 100.0, 600.0]),
    ]});
    let options = json!({"_bars": ["Batten 1", "Batten 2", "Post"], "_theirs": ["Side", "Post"]});
    let list = cutlist(&design, &BTreeMap::new(), false, &options).unwrap();
    assert_eq!(
        list["timber_metres"],
        json!([
            {"material": "Épicéa 3 plis", "section": "15 x 15 mm", "thickness_mm": 15.0, "width_mm": 15.0, "metres": 1.2},
            {"material": "Épicéa 3 plis", "section": "40 x 40 mm", "thickness_mm": 40.0, "width_mm": 40.0, "metres": 0.301},
        ])
    );
    // only the side is laid out on a sheet
    let laid: Vec<&Value> = (list["layouts"].as_array().unwrap().iter())
        .flat_map(|l| l["parts"].as_array().unwrap())
        .map(|p| &p["part"])
        .collect();
    assert_eq!(laid.len(), 2);
    assert!(laid.contains(&&json!("Side")) && laid.contains(&&json!("Post")));
    assert!(list["csv"]
        .as_str()
        .unwrap()
        .contains("\"Épicéa 3 plis\",15 x 15 mm,1.2\n"));
    // given a sheet size, a bar as thick as the sheets' boards is cut from them; the battens and
    // the post, of no board's thickness, are still bought by length
    let mut design = design;
    design["bodies"]
        .as_array_mut()
        .unwrap()
        .push(body("Rail", [19.0, 30.0, 600.0]));
    let sheets = json!({"sheets": "Épicéa 3 plis = 2500x1250"});
    let options =
        json!({"_bars": ["Batten 1", "Batten 2", "Post", "Rail"], "_theirs": ["Side", "Post"]});
    let mut both = options.clone();
    both.as_object_mut()
        .unwrap()
        .extend(sheets.as_object().unwrap().clone());
    let list = cutlist(&design, &BTreeMap::new(), false, &both).unwrap();
    let sections: Vec<&Value> = (list["timber_metres"].as_array().unwrap().iter())
        .map(|t| &t["section"])
        .collect();
    assert_eq!(sections, [&json!("15 x 15 mm"), &json!("40 x 40 mm")]);
    assert!(
        !list["timber"].to_string().contains("Rail"),
        "{}",
        list["timber"]
    );
    assert!(
        list["layouts"].to_string().contains("Rail"),
        "{}",
        list["layouts"]
    );
    let laid =
        (list["layouts"].as_array().unwrap().iter()).flat_map(|l| l["parts"].as_array().unwrap());
    assert_eq!(
        laid.count(),
        3,
        "the side, the flat post and the rail on the sheets"
    );
}

#[test]
fn hollow_bodies_head_the_csv_and_the_message_stays_under_the_log_limit() {
    // 160 long names with accents, hollow and left out, and 40 boards too long for the sheet
    let names: Vec<String> = (0..160)
        .map(|i| format!("Caisson de tiroir creusé numéro {i} — façade"))
        .collect();
    let mut bodies = vec![
        json!({"name": "Side", "material": "MDF", "bbox": {"min": [0, 0, 0], "max": [18, 400, 600]}}),
    ];
    for i in 0..40 {
        bodies.push(json!({"name": format!("Côté très long numéro {i} — épicéa"), "material": "MDF", "bbox": {"min": [0, 0, 0], "max": [18, 620, 2480]}}));
        bodies.push(json!({"name": format!("Body{i} (2)"), "material": "MDF", "bbox": {"min": [0, 0, 0], "max": [18, 300, 400]}}));
    }
    let design = json!({ "bodies": bodies });
    // #19: with the parts with no material too, every part still says its count
    let bare: Vec<String> = (0..40)
        .map(|i| format!("Panneau sans matériau numéro {i} — chêne"))
        .collect();
    let options = json!({"_hollow": names[..80], "_left_out": names[80..], "_no_material": bare, "sheets": "Épicéa trois plis à lamelles croisées = 2500x1250"});
    let list = cutlist(&design, &BTreeMap::new(), false, &options).unwrap();
    let csv = list["csv"].as_str().unwrap();
    assert!(csv.starts_with("Not laid out,"));
    assert!(csv.contains("\n\nHollow bodies: draw them as separate parts\n\"Caisson de tiroir creusé numéro 0 — façade\"\n"));
    assert_eq!(list["hollow"].as_array().unwrap().len(), 80);
    assert_eq!(list["oversize"].as_array().unwrap().len(), 40);
    let message = list["message"].as_str().unwrap();
    assert!(message.starts_with("40 parts with no material"));
    for part in [
        "80 hollow bodies not split into parts",
        "parts not laid out",
        "sheet sizes for no material",
        "40 parts under a default name",
        "80 bodies left out",
    ] {
        assert!(message.contains(part), "{part}: {message}");
    }
    assert!(message.len() <= crate::LOG_MAX, "{} bytes", message.len());
    assert!(
        !message.ends_with('…') && message.contains("(+"),
        "{message}"
    );
}

#[test]
fn a_board_with_no_material_is_named_apart_from_the_bodies_left_out() {
    let body = |name: &str, material: &str, max: [f64; 3]| json!({"name": name, "material": material, "volume_mm3": max[0] * max[1] * max[2], "bbox": {"min": [0, 0, 0], "max": max}});
    let design = json!({"bodies": [
        body("Side", "Épicéa 3 plis", [19.0, 620.0, 2480.0]),
        // split off a board: a board's shape, no material
        body("Side (2)", "", [19.0, 620.0, 800.0]),
        body("Shelf", "Default", [19.0, 600.0, 800.0]),
        // a stand-in, a foot and a pane with no material are no forgotten boards
        body("Table saw", "Default", [600.0, 600.0, 900.0]),
        body("Base Leg 1", "", [19.0, 40.0, 100.0]),
        body("Door glass", "", [4.0, 400.0, 600.0]),
    ]});
    let out = left_out(&design, &[]);
    let missing = names_of(&without_material(&design, &out)).join(", ");
    assert_eq!(missing, "Side (2), Shelf");
    let params = json!({"_left_out": ["Side (2)", "Shelf", "Table saw"],
        "_no_material": ["Side (2)", "Shelf"], "sheets": "Épicéa 3 plis = 2500x1250"});
    // the entry gives the cut list its own boards only
    let ours = json!({"bodies": [design["bodies"][0]]});
    let list = cutlist(&ours, &BTreeMap::new(), false, &params).unwrap();
    assert!(
        list["oversize"].as_array().is_none_or(|o| o.is_empty()),
        "{list}"
    );
    assert_eq!(list["no_material"], json!(["Side (2)", "Shelf"]));
    let message = list["message"].as_str().unwrap();
    assert!(message.starts_with("2 parts with no material"), "{message}");
    assert!(message.contains("Table saw"), "{message}");
    // the bodies left out name the stand-in, not the boards again
    assert_eq!(message.matches("Shelf").count(), 1, "{message}");
}

#[test]
fn a_board_under_the_default_name_is_named() {
    for name in ["Body1", "Body1 (2)", "Body 7", "Body12 (10)"] {
        assert!(default_name(name), "{name}");
    }
    for name in [
        "Body",
        "Body side",
        "Bodyguard",
        "Body1 (+2)",
        "body1",
        "Side (2)",
        "caisson-dessus",
    ] {
        assert!(!default_name(name), "{name}");
    }
    let board = |name: &str| {
        json!({"name": name, "material": "Épicéa 3 plis", "volume_mm3": 19.0 * 600.0 * 800.0,
        "bbox": {"min": [0, 0, 0], "max": [19.0, 600.0, 800.0]}})
    };
    // only the listed boards: a body left out under a default name is not named again
    let options = json!({"_left_out": ["Body2"]});
    let design = json!({"bodies": [board("Body1 (2)"), board("cote-g")]});
    let list = cutlist(&design, &BTreeMap::new(), false, &options).unwrap();
    assert_eq!(list["unnamed"], json!(["Body1 (2)"]));
    let message = list["message"].as_str().unwrap();
    assert!(
        message.starts_with("1 part under a default name"),
        "{message}"
    );
    assert!(
        message.ends_with("1 body left out of the cut list: Body2"),
        "{message}"
    );
}

#[test]
fn a_supplied_material_is_listed_but_not_bought() {
    let design = json!({"bodies": [
        {"name": "Side", "material": "MDF", "bbox": {"min": [0, 0, 0], "max": [19, 400, 600]}},
        {"name": "Door", "material": "Oak MDF", "bbox": {"min": [0, 0, 0], "max": [19, 400, 600]}},
    ]});
    let opts = json!({"supplied": "oak mdf 19; Shelf"});
    let list = cutlist(&design, &BTreeMap::new(), false, &opts).unwrap();
    let bought: Vec<&Value> = list["sheets"].as_array().unwrap().iter().collect();
    assert_eq!((bought.len(), &bought[0]["material"]), (1, &json!("MDF")));
    assert_eq!(
        (list["supplied"].clone(), list["unused_supplied"].clone()),
        (json!(["Door"]), json!(["Shelf"]))
    );
    assert_eq!(list["parts"].as_array().unwrap().len(), 2);
}

#[test]
fn a_board_standing_at_an_angle_is_measured_by_its_faces_and_edges() {
    // a 600 x 60 x 19 board turned 30° about Z (a frame drawn with its door open): its box
    // is far bigger than the board, its faces and edges give its size back
    let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let turn = |x: f64, y: f64, z: f64| [x * c - y * s, x * s + y * c, z];
    let ends: Vec<[f64; 3]> = [0.0, 600.0]
        .iter()
        .flat_map(|&x| [0.0, 19.0].map(move |y| (x, y)))
        .flat_map(|(x, y)| [0.0, 60.0].map(move |z| turn(x, y, z)))
        .collect();
    let edges =
        json!({"edges": ends.iter().map(|p| json!({"start": p, "end": p})).collect::<Vec<_>>()});
    let face = |n: [f64; 3], area: f64| json!({"plane_normal": n, "area": area});
    let faces = json!({"faces": [
        face(turn(0.0, 1.0, 0.0), 36000.0), face(turn(0.0, -1.0, 0.0), 36000.0),
        face([0.0, 0.0, 1.0], 11400.0), face([0.0, 0.0, -1.0], 11400.0),
    ]});
    let lo = |i: usize| ends.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min);
    let hi = |i: usize| ends.iter().map(|p| p[i]).fold(f64::NEG_INFINITY, f64::max);
    let mut measure = json!({"bodies": [{"name": "frame", "volume_mm3": 600.0 * 60.0 * 19.0,
        "bbox": {"min": [lo(0), lo(1), lo(2)], "max": [hi(0), hi(1), hi(2)]}}]});
    assert!(straighten(&mut measure, "frame", &faces, &edges));
    let bbox = &measure["bodies"][0]["bbox"];
    let mut sizes: Vec<f64> = (0..3)
        .map(|i| bbox["max"][i].as_f64().unwrap() - bbox["min"][i].as_f64().unwrap())
        .collect();
    sizes.sort_by(f64::total_cmp);
    assert!((sizes[0] - 19.0).abs() < 1e-6 && (sizes[1] - 60.0).abs() < 1e-6);
    assert!((sizes[2] - 600.0).abs() < 1e-6, "{sizes:?}");
    // a body that is no board (half its box empty) keeps its box
    measure["bodies"][0]["volume_mm3"] = json!(300.0 * 60.0 * 19.0);
    assert!(!straighten(&mut measure, "frame", &faces, &edges));
}

#[test]
fn a_part_cut_by_hand_is_listed_apart_with_its_rough_size() {
    let design = json!({"bodies": [
        {"name": "Side", "material": "Oak", "bbox": {"min": [0, 0, 0], "max": [19, 400, 600]}},
        {"name": "Stile", "material": "Oak", "bbox": {"min": [0, 0, 0], "max": [22, 50, 700]}},
    ]});
    let opts = json!({"manual": "Stile; Nothing", "manual_length": 30.0});
    let list = cutlist(&design, &BTreeMap::new(), false, &opts).unwrap();
    let m = &list["manual"][0];
    assert_eq!(
        (&m["row"], &m["rough_length"], &m["rough_width"]),
        (&json!(2), &json!(730.0), &json!(53.0))
    );
    assert_eq!(list["manual_metres"][0]["metres"], json!(0.73));
    assert_eq!(list["manual_metres"][0]["metres_with_waste"], json!(0.803));
    assert_eq!(list["unused_manual"], json!(["Nothing"]));
    let laid: usize = (list["layouts"].as_array().unwrap().iter())
        .map(|l| l["parts"].as_array().unwrap().len())
        .sum();
    assert_eq!((laid, list["timber"].as_array().unwrap().len()), (1, 0));
}

#[test]
fn the_shops_thicknesses_are_read_by_material() {
    assert_eq!(
        thicknesses("Épicéa 3 plis = 19;\n Mélaminé  BLANC = 10, 19 mm"),
        Ok(vec![
            ("épicéa 3 plis".into(), vec![19.0]),
            ("mélaminé blanc".into(), vec![10.0, 19.0]),
        ])
    );
    assert_eq!(thicknesses(" ; "), Ok(vec![]));
    assert!(thicknesses(DEFAULT_THICKNESSES).is_ok_and(|t| t.len() == 4));
    for wrong in [
        "Oak 19",
        "= 19",
        "Oak = thick",
        "Oak = 0.5",
        "Oak = 250",
        "Oak = 19; oak = 18",
    ] {
        let error = thicknesses(wrong).unwrap_err();
        assert!(
            error.contains("Thicknesses by material"),
            "{wrong}: {error}"
        );
    }
}

#[test]
fn boards_outside_the_shops_thicknesses_are_to_check() {
    let boards = |list: &[(&str, i64, usize)]| -> Vec<(String, i64, usize)> {
        list.iter()
            .map(|(m, t, r)| (m.to_string(), *t, *r))
            .collect()
    };
    let reasons = |off: &[OffRule]| -> Vec<(String, i64, &'static str)> {
        off.iter().map(|o| (o.0.clone(), o.1, o.4)).collect()
    };
    // named: only a thickness it does not list, with the list allowed
    let allowed = thicknesses("Spruce = 19; Melamine = 10, 19").unwrap();
    let laid = boards(&[
        ("Spruce", 190, 1),
        ("Spruce", 190, 1),
        ("Spruce", 60, 2),
        ("Spruce", 60, 3),
        ("Spruce", 60, 3),
        ("Melamine", 100, 4),
        ("Melamine", 190, 5),
    ]);
    let off = off_rules(&laid, &allowed);
    assert_eq!(reasons(&off), vec![("Spruce".into(), 60, "thickness")]);
    assert_eq!(
        (&off[0].2, off[0].3, &off[0].5),
        (&vec![2, 3], 3, &vec![19.0])
    );
    // not named: a material in three thicknesses, every one of them
    let laid = boards(&[
        ("Oak", 190, 1),
        ("Oak", 190, 1),
        ("Oak", 190, 1),
        ("Oak", 80, 2),
        ("Oak", 80, 2),
        ("Oak", 80, 2),
        ("Oak", 60, 3),
        ("Oak", 60, 3),
        ("Oak", 60, 3),
    ]);
    assert_eq!(
        reasons(&off_rules(&laid, &[])),
        vec![
            ("Oak".into(), 60, "thicknesses"),
            ("Oak".into(), 80, "thicknesses"),
            ("Oak".into(), 190, "thicknesses")
        ]
    );
    // not named, two thicknesses: one or two boards alone in theirs, not three
    let few = |n: usize| {
        let mut laid = boards(&[("Oak", 190, 1), ("Oak", 190, 1), ("Oak", 190, 1)]);
        laid.extend((0..n).map(|_| ("Oak".to_string(), 60, 2)));
        reasons(&off_rules(&laid, &[]))
    };
    assert_eq!(few(1), vec![("Oak".into(), 60, "few")]);
    assert_eq!(few(2), vec![("Oak".into(), 60, "few")]);
    assert_eq!(few(3), vec![]);
    // one thickness alone, however few boards, is never to check
    assert_eq!(reasons(&off_rules(&boards(&[("Oak", 60, 1)]), &[])), vec![]);
    // a thickness in hundredths, as the board is measured to the tenth
    let allowed = thicknesses("Oak = 18.25").unwrap();
    assert_eq!(
        reasons(&off_rules(
            &boards(&[("Oak", 183, 1), ("Oak", 190, 2)]),
            &allowed
        ))
        .len(),
        1
    );
    // `Oak` and `OAK` are one material in three thicknesses
    let laid = boards(&[
        ("Oak", 190, 1),
        ("Oak", 190, 1),
        ("Oak", 190, 1),
        ("oak", 80, 2),
        ("oak", 80, 2),
        ("oak", 80, 2),
        ("OAK", 60, 3),
        ("OAK", 60, 3),
        ("OAK", 60, 3),
    ]);
    assert!(reasons(&off_rules(&laid, &[]))
        .iter()
        .all(|r| r.2 == "thicknesses"));
    assert_eq!(off_rules(&laid, &[]).len(), 3);
    // the material is matched by its key, as the settings write it
    let allowed = thicknesses("spruce  = 19").unwrap();
    assert_eq!(
        reasons(&off_rules(
            &boards(&[("Spruce", 190, 1), ("Spruce", 60, 2)]),
            &allowed
        ))
        .len(),
        1
    );
}

#[test]
fn the_cut_list_names_the_boards_outside_the_shops_thicknesses() {
    let body = |name: &str, t: f64| json!({"name": name, "material": "Spruce", "bbox": {"min": [0, 0, 0], "max": [t, 400.0, 600.0]}});
    let design = json!({"bodies": [
        body("Side L", 19.0), body("Side R", 19.0), body("Top", 19.0), body("Divider", 6.0),
    ]});
    let opts = json!({"thicknesses": "Spruce = 19", "sheets": "Spruce = 2500x1250"});
    let list = cutlist(&design, &BTreeMap::new(), false, &opts).unwrap();
    let off = list["off_rules"].as_array().unwrap();
    assert_eq!(off.len(), 1, "{off:?}");
    assert_eq!(
        (&off[0]["material"], &off[0]["thickness"], &off[0]["parts"]),
        (&json!("Spruce"), &json!(6.0), &json!(["Divider"]))
    );
    assert_eq!(
        (&off[0]["reason"], &off[0]["allowed_mm"], &off[0]["pieces"]),
        (&json!("thickness"), &json!([19.0]), &json!(1))
    );
    let message = list["message"].as_str().unwrap();
    assert!(
        message.contains("off_rules") && message.contains("Spruce 6 mm"),
        "{message}"
    );
    // without the setting, the generic rule: one board alone in its thickness
    let list = cutlist(&design, &BTreeMap::new(), false, &json!({})).unwrap();
    assert_eq!(list["off_rules"][0]["reason"], "few");
    // within the rules: nothing to check, nothing said
    let design = json!({"bodies": [body("Side L", 19.0), body("Side R", 19.0)]});
    let list = cutlist(&design, &BTreeMap::new(), false, &opts).unwrap();
    assert_eq!(list["off_rules"], json!([]));
    assert!(!list["message"]
        .as_str()
        .unwrap_or_default()
        .contains("off_rules"));
    // a setting written wrong stops the cut list with its fix
    let error = cutlist(
        &design,
        &BTreeMap::new(),
        false,
        &json!({"thicknesses": "Spruce"}),
    )
    .unwrap_err();
    assert!(error.contains("Thicknesses by material"), "{error}");
}

// Ten measured bodies per unit. Expected finished dimensions are in cutting order,
// independent of the world axes of the boxes.
fn kitchen(units: usize) -> (Value, BTreeMap<String, (&'static str, [i32; 3])>) {
    let mut bodies = Vec::new();
    let mut expected = BTreeMap::new();
    for i in 0..units {
        let w = [600, 450, 800, 900][i % 4];
        let inner = w - 36;
        let door = (w - 6) / 2;
        let mut add = |label: &str,
                       material: &'static str,
                       [x, y, z]: [i32; 3],
                       [a, b, c]: [i32; 3],
                       size| {
            let name = format!("Base {} {label}", i + 1);
            let x = x + (i as i32 % 10) * 950;
            let y = y + (i as i32 / 10) * 1000;
            bodies.push(json!({"name": name, "material":material, "bbox":{"min":[x,y,z], "max":[x+a,y+b,z+c]}}));
            expected.insert(name, (material, size));
        };
        for (side, x) in [("Side L", 0), ("Side R", w - 18)] {
            add(side, "MDF", [x, 0, 0], [18, 560, 720], [720, 560, 18]);
        }
        for (label, z) in [
            ("Top", 702),
            ("Bottom", 0),
            ("Shelf 1", 180),
            ("Shelf 2", 360),
            ("Shelf 3", 540),
        ] {
            add(
                label,
                "MDF",
                [18, 0, z],
                [inner, 540, 18],
                [inner.max(540), inner.min(540), 18],
            );
        }
        add(
            "Back",
            "MDF",
            [18, 554, 18],
            [inner, 6, 684],
            [inner.max(684), inner.min(684), 6],
        );
        for (label, x) in [("Door L", 2), ("Door R", door + 4)] {
            add(label, "Oak", [x, -18, 2], [door, 18, 716], [716, door, 18]);
        }
    }
    (json!({"bodies":bodies}), expected)
}

fn kitchen_list(measure: &Value) -> Value {
    cutlist(
        measure,
        &BTreeMap::new(),
        false,
        &json!({"sheet":"2440x1220","trim":10,"kerf":3}),
    )
    .unwrap()
}

#[test]
fn kitchen_cutting_contract() {
    for (units, limits) in [(2, [1, 2, 1]), (10, [2, 11, 2]), (50, [11, 56, 10])] {
        let (measure, mut expected) = kitchen(units);
        let list = kitchen_list(&measure);
        let rows = list["parts"].as_array().unwrap();
        let layouts = list["layouts"].as_array().unwrap();
        if units == 2 {
            assert_eq!(
                list["csv"],
                include_str!("../../tests/fixtures/kitchen.csv")
            );
        }
        let stock = list["sheets"].as_array().unwrap();
        assert_eq!(stock.len(), 3);
        for ((material, thickness), limit) in [("MDF", 6.), ("MDF", 18.), ("Oak", 18.)]
            .into_iter()
            .zip(limits)
        {
            let matches = |s: &&Value| s["material"] == material && s["thickness"] == thickness;
            let count = layouts.iter().filter(matches).count();
            assert!(
                count > 0 && count <= limit,
                "{units} units: {count} sheets of {material} {thickness} mm, limit {limit}"
            );
            assert_eq!(stock.iter().find(matches).unwrap()["sheets"], count);
        }
        assert_eq!(list["boards"], units * 10);
        assert_eq!(list["oversize"], json!([]));
        let mut names = BTreeSet::new();
        for row in rows {
            let parts = row["parts"].as_array().unwrap();
            assert_eq!(row["qty"], parts.len());
            for n in parts {
                assert!(names.insert(n.as_str().unwrap()));
            }
        }
        assert_eq!(names.len(), expected.len());
        for sheet in layouts {
            assert_eq!(sheet["size"], json!([2440.0, 1220.0]));
            let parts = sheet["parts"].as_array().unwrap();
            for (i, p) in parts.iter().enumerate() {
                let name = p["part"].as_str().unwrap();
                let (material, [l, w, t]) = expected
                    .remove(name)
                    .unwrap_or_else(|| panic!("unexpected or duplicate {name}"));
                let row = &rows[p["row"].as_u64().unwrap() as usize];
                assert!(
                    row["parts"].as_array().unwrap().contains(&p["part"]),
                    "{name}"
                );
                for entry in [row, sheet] {
                    assert_eq!(entry["material"], material, "{name}");
                    assert_eq!(entry["thickness"], t as f64, "{name}");
                }
                assert_eq!(row["length"], l as f64, "{name}");
                assert_eq!(row["width"], w as f64, "{name}");
                assert_eq!(row["grain"], material == "Oak");
                let rotated = p["rotated"].as_bool().unwrap();
                assert!(!rotated || material != "Oak");
                let [x, y, a, b] = ["x", "y", "w", "h"].map(|k| p[k].as_f64().unwrap());
                assert_eq!(
                    [a, b],
                    if rotated {
                        [w as f64, l as f64]
                    } else {
                        [l as f64, w as f64]
                    }
                );
                assert!(
                    x >= 10. && y >= 10. && x + a <= 2430. && y + b <= 1210.,
                    "{name}"
                );
                for other in &parts[..i] {
                    let [u, v, c, d] = ["x", "y", "w", "h"].map(|k| other[k].as_f64().unwrap());
                    assert!(
                        x + a + 3. <= u || u + c + 3. <= x || y + b + 3. <= v || v + d + 3. <= y,
                        "{name} / {}",
                        other["part"]
                    );
                }
            }
        }
        assert!(expected.is_empty(), "{expected:?}");
    }
}

#[test]
#[ignore = "timings depend on the host; run with --release --ignored --nocapture"]
fn kitchen_benchmark() {
    fn median<T>(run: impl Fn() -> T) -> f64 {
        std::hint::black_box(run());
        let mut times = [0.; 9];
        for t in &mut times {
            let start = std::time::Instant::now();
            let result = std::hint::black_box(run());
            *t = start.elapsed().as_secs_f64() * 1000.;
            drop(result);
        }
        times.sort_by(f64::total_cmp);
        times[4]
    }
    println!("boards,sheets,cutlist_with_nesting_ms,pdf_ms,pdf_bytes");
    for units in [2, 10, 50] {
        let (measure, _) = kitchen(units);
        let mut list = kitchen_list(&measure);
        list["_views"] = crate::pdf::views::of(&measure["bodies"], &Value::Null);
        let render = || crate::pdf::render(&list, "Kitchen", true);
        let pdf = render();
        assert!(pdf.starts_with(b"%PDF-") && pdf.ends_with(b"%%EOF\n"));
        let cut = median(|| kitchen_list(&measure));
        let draw = median(render);
        println!(
            "{},{},{cut:.3},{draw:.3},{}",
            units * 10,
            list["layouts"].as_array().unwrap().len(),
            pdf.len()
        );
    }
}
