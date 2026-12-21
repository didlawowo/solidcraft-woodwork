use super::*;

fn front(name: &str, x: f64) -> Front {
    let r = Rect {
        center: [x, 0.],
        u: [1., 0.],
        half: [10., 5.],
    };
    let travel = Travel {
        axis: [0., -1.],
        sign: 0.,
        pivot: [0.; 2],
        current: 0.,
        limits: [0., 100.],
    };
    Front {
        name: name.into(),
        z: [0., 200.],
        travel,
        poses: vec![r, travel.pose(r, 1.)],
        parent: None,
    }
}

#[test]
fn separate_contact_clearance_and_independent_motion() {
    let a = front("a", 0.);
    assert!(compare(&a, &front("b", 23.)).is_none());
    assert_eq!(compare(&a, &front("b", 22.9)).unwrap()["kind"], "clearance");
    let mut b = front("b", 0.);
    for r in &mut b.poses {
        r.center[1] -= 100.;
    }
    let hit = compare(&a, &b).unwrap();
    assert_eq!(hit["kind"], "collision");
    assert_eq!(hit["at"], json!([100., 0.]));
    b.z = [203., 400.];
    assert!(compare(&a, &b).is_none());
}

#[test]
fn closing_from_an_open_pose_uses_the_world_pivot() {
    let mut door = front("door", 310.);
    door.travel = Travel {
        axis: [0.; 2],
        sign: 1.,
        current: 90.,
        limits: [0., 110.],
        pivot: [300., 0.],
    };
    let r = door.poses[0].turn(door.travel.pivot, 90f64.to_radians());
    let closed = door.travel.pose(r, 0.);
    assert!((closed.center[0] - 310.).abs() < EPS && closed.center[1].abs() < EPS);
    let mut slider = front("drawer", 0.);
    slider.travel.current = 70.;
    assert_eq!(slider.travel.pose(slider.poses[0], 0.).center, [0., 70.]);
}

#[test]
fn opposite_drills_must_leave_material_and_stay_inside() {
    let part = json!({"part":"Shelf","x":100,"y":0,"w":300,"h":400});
    let mut audit = Audit::default();
    let hole = |x, depth, back| json!([x, 100, 8, depth, back]);
    audit.drill(&part, 18., &[hole(110, 8, false), hole(110, 8, true)]);
    assert!(audit.problems.is_empty());
    audit.drill(&part, 18., &[hole(110, 10, false), hole(111, 9, true)]);
    audit.drill(&part, 18., &[hole(102, 8, false)]);
    audit.drill(&part, 18., &[hole(115, 20, false)]);
    assert_eq!(audit.problems.len(), 3);
    assert!(enforce(&json!({"fabrication": audit.report()})).is_err());
    assert!(enforce(&json!({"fabrication":{"unchecked":["Door"]}})).is_ok());
}

#[test]
fn slide_pitch_and_level_must_both_match() {
    let drawer = [[0., 5., 110., 3.], [0., 421., 110., 3.]];
    let mut side = [[12.7, 7., 110., 5.], [12.7, 423., 110., 5.]];
    assert!(compatible(&drawer, &side));
    side[1][1] += 1.;
    assert!(!compatible(&drawer, &side));
    side[1][1] -= 1.;
    side[0][2] += 1.;
    assert!(!compatible(&drawer, &side));
}

#[test]
fn diagnostic_stays_readable_but_blockers_stop_the_writer() {
    let bad =
        json!({"fabrication":{"issues":[{"kind":"collision","parts":["A","B"]}]},"csv":"preview"});
    let mut never = |_: &str, _: &str, _: &[u8]| panic!("unexpected write");
    let mut shown = bad.clone();
    crate::save("cutlist", &json!({}), &mut shown, &mut never).unwrap();
    assert_eq!(shown, bad);
    // a sampled collision is a warning: the file is written
    let mut written = 0;
    let options = json!({"file":"test","format":"csv"});
    crate::save("cutlist", &options, &mut bad.clone(), &mut |_, _, _| {
        written += 1;
        Ok(())
    })
    .unwrap();
    assert_eq!(written, 1);
    let certain = [
        json!({"fabrication":{"issues":[{"kind":"bore","parts":["Shelf"]}]}}),
        json!({"oversize":[{"part":"Shelf"}]}),
        json!({"off_rules":[{"reason":"thickness","parts":["Shelf"]},{"reason":"few"}]}),
    ];
    for (format, mut list) in ["pdf", "csv", "dxf"].into_iter().zip(certain) {
        let options = json!({"file":"test","format":format});
        let err = crate::save("cutlist", &options, &mut list, &mut never).unwrap_err();
        assert!(
            err.contains("Export bloqué") && err.contains("Shelf"),
            "{err}"
        );
    }
    let few = json!({"csv":"ok","off_rules":[{"reason":"few"},{"reason":"thicknesses"}]});
    assert!(enforce(&few).is_ok());
}
