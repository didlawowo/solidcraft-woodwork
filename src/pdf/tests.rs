use super::*;
use serde_json::json;

fn list(rows: usize) -> Value {
    let part = |i: usize| {
        json!({"qty": 2, "length": 720.0, "width": 560.0 - i as f64, "thickness": 18.0,
               "material": "Birch plywood", "parts": [format!("Cabinet Side ({i})"), "Bjørk"]})
    };
    json!({
        "units": "mm", "boards": rows * 2, "area_m2": 2.94,
        "parts": (0..rows).map(part).collect::<Vec<_>>(),
        "sheets": [{"material": "Birch plywood", "thickness": 18.0, "area_m2": 2.53, "sheets": 2, "yield_pct": 41.5}],
        "sheet_mm": [2440.0, 1220.0], "kerf_mm": 4.0, "trim_mm": 10.0, "layouts": [], "oversize": [],
        "hardware": [{"item": "Hinge, cup", "qty": 4}],
    })
}

/// The byte offsets in the xref table point at the objects they name, and startxref at xref.
fn well_formed(pdf: &[u8]) {
    let text = String::from_utf8_lossy(pdf);
    assert!(text.starts_with("%PDF-1.4") && text.ends_with("%%EOF\n"));
    let xref: usize = text
        .rsplit("startxref\n")
        .next()
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(pdf[xref..].starts_with(b"xref\n"));
    let table = String::from_utf8_lossy(&pdf[xref..]);
    let entries: Vec<&str> = (table.lines().skip(3))
        .take_while(|l| l.ends_with(" n "))
        .collect();
    assert!(entries.len() >= 6, "{} objects", entries.len());
    for (i, entry) in entries.iter().enumerate() {
        let at: usize = entry[..10].parse().unwrap();
        assert!(
            pdf[at..].starts_with(format!("{} 0 obj", i + 1).as_bytes()),
            "object {}",
            i + 1
        );
    }
}

#[test]
fn a_cut_list_as_pdf() {
    let pdf = render(&list(3), "Kitchen (draft)", true);
    well_formed(&pdf);
    let has = |bytes: &[u8]| pdf.windows(bytes.len()).any(|w| w == bytes);
    assert!(has(b"/Count 1 "), "one page");
    // brackets escaped; the dash and ø in WinAnsi
    assert!(has(b"(Kitchen \\(draft\\) \x97 Liste de d\xe9bit)"));
    let words: [&[u8]; 6] = [
        b"(Contreplaqu\xe9 bouleau \x97 18 mm)",
        b"(720)",
        b"(558)",
        b"Bj\xf8rk",
        b"(Charni\xe8re \xe0 bo\xeetier)",
        b"(4)",
    ];
    for word in words {
        assert!(has(word), "{}", String::from_utf8_lossy(word));
    }
}

#[test]
fn a_long_list_runs_onto_more_pages() {
    let pdf = render(&list(60), "Kitchen", true);
    well_formed(&pdf);
    let text = String::from_utf8_lossy(&pdf);
    let pages = text.matches("/Type /Page ").count();
    assert!(pages >= 2, "{pages} pages");
    assert!(text.contains(&format!("/Count {pages} ")));
    // each page numbered at its foot, and the table's column titles again on the next page
    assert!(text.contains(&format!("(Kitchen \u{fffd} page {pages} sur {pages})")));
    assert!(
        text.matches("(LONGUEUR)").count() >= 2,
        "column titles repeated"
    );
}

#[test]
fn long_names_wrap_at_spaces() {
    assert_eq!(wrap("Side L, Side R", 9.0, 1000.0), ["Side L, Side R"]);
    assert_eq!(wrap("Side L, Side R", 9.0, 40.0), ["Side L,", "Side R"]);
    // a word longer than the room stays whole on its own line
    assert_eq!(wrap("Countertop x", 9.0, 10.0), ["Countertop", "x"]);
    assert!((width("0123456789", 10.0) - 55.6).abs() < 1e-9);
    assert!((width("— ×", 10.0) - 18.62).abs() < 1e-9); // a dash an em wide
}

#[test]
fn banding_and_grain_marks() {
    let mut banded = list(1);
    banded["parts"][0]["grain"] = json!(true);
    banded["parts"][0]["banding"] = json!({"length": 2, "width": 1});
    banded["size"] = json!("cut");
    banded["banding_mm"] = json!(1.0);
    banded["banding"] = json!([{"material": "Birch plywood", "thickness": 18.0, "metres": 3.63}]);
    let pdf = render(&banded, "Kitchen", true);
    well_formed(&pdf);
    let has = |bytes: &[u8]| pdf.windows(bytes.len()).any(|w| w == bytes);
    let words: [&[u8]; 6] = [
        b"(Lo2 La1)",
        b"(oui)",
        b"cotes de coupe, soit les cotes finies moins 1 mm par chant",
        b"(Chant \xe0 acheter)",
        b"(\\(1 mm, chute de 10 % comprise\\))",
        b"(3,7)", // 3.63 rounded up, with a decimal comma
    ];
    for word in words {
        assert!(has(word), "{}", String::from_utf8_lossy(word));
    }
    // without banding: no section, finished sizes
    let pdf = render(&list(1), "Kitchen", true);
    let has = |bytes: &[u8]| pdf.windows(bytes.len()).any(|w| w == bytes);
    assert!(!has(b"Chant \xe0 acheter") && has(b"cotes finies"));
}

#[test]
fn cutting_diagrams_follow_the_field() {
    let mut listed = list(2);
    let part = |name: &str, row: usize, x: f64, w: f64, h: f64| json!({"part": name, "row": row, "x": x, "y": 10.0, "w": w, "h": h, "rotated": false});
    let sheet = |parts: Vec<Value>| {
        json!({"material": "Birch plywood", "thickness": 18.0, "size": [2440.0, 1220.0],
               "yield_pct": 30.2, "parts": parts})
    };
    listed["layouts"] = json!([
        sheet(vec![
            // both rows have a Bjørk: the label goes by the row, not the name
            part("Bjørk", 0, 10.0, 720.0, 560.0),
            part("Cabinet Side (1)", 1, 734.0, 720.0, 50.0)
        ]),
        sheet(vec![
            part("Bjørk", 1, 10.0, 720.0, 559.0),
            part("Cabinet Side (0)", 0, 734.0, 20.0, 20.0)
        ]),
    ]);
    listed["oversize"] = json!([{"part": "Long", "length": 3000.0, "width": 600.0,
                                 "reason": "bigger than the sheet less its trim"}]);
    listed["worktops"] = json!([{"part": "Kitchen Worktop", "material": "Oak", "thickness": 38.0,
                                 "length": 3300.0, "width": 600.0}]);
    // the worktop's row: a table of its own though no sheet is bought for it
    listed["parts"]
        .as_array_mut()
        .unwrap()
        .push(json!({"qty": 1, "length": 3300.0,
        "width": 600.0, "thickness": 38.0, "material": "Oak", "parts": ["Kitchen Worktop"]}));
    let without = render(&listed, "Kitchen", false);
    let with = render(&listed, "Kitchen", true);
    well_formed(&with);
    let has = |pdf: &[u8], bytes: &[u8]| pdf.windows(bytes.len()).any(|w| w == bytes);
    let pages = |pdf: &[u8]| String::from_utf8_lossy(pdf).matches("/Type /Page ").count();
    assert_eq!((pages(&without), pages(&with)), (1, 2));
    assert!(!has(&without, b"Plans de d\xe9coupe") && has(&with, b"(Plans de d\xe9coupe)"));
    let words: [&[u8]; 8] = [
        b"panneau 1 sur 2",
        b"panneau 2 sur 2",
        b"(2440 \xd7 1220 mm, rendement 30,2 %)",
        b"(1)",            // the first row's number, in the legend and on its part
        b"(720 \xd7 560)", // its size on the part
        b"/F2 7.5 Tf",     // a narrow part gets number and size on one line
        b"0.78 g",         // offcuts
        b"[2 2] 0 d",      // the trim
    ];
    for word in words {
        assert!(has(&with, word), "{}", String::from_utf8_lossy(word));
    }
    // the sheets note on both, with the part too big for a sheet and why; the worktops
    for pdf in [&with, &without] {
        assert!(has(pdf, b"trait de scie de 4 mm"));
        assert!(has(pdf, b"Long \\(3000 \xd7 600 mm\\) : plus grande"));
        assert!(has(pdf, b"(Plans de travail, achet\xe9s \xe0 la longueur)"));
        assert!(has(pdf, b"(Kitchen Worktop)"));
        assert!(has(pdf, b"(Ch\xeane \x97 38 mm)"));
        assert!(has(pdf, b"(2)") && has(pdf, b"(PANNEAUX 2440 \xd7 1220)"));
    }
}

#[test]
fn timber_is_listed_bought_to_length() {
    let mut listed = list(1);
    let piece = |name: &str, length: f64| {
        json!({"part": name, "material": "Softwood timber",
                               "thickness": 48.0, "length": length, "width": 98.0})
    };
    listed["timber"] = json!([
        piece("Base Frame front", 1200.0),
        piece("Rail", 500.0),
        piece("Base Frame back", 1200.0)
    ]);
    let pdf = render(&listed, "Kitchen", false);
    well_formed(&pdf);
    let has = |bytes: &[u8]| pdf.windows(bytes.len()).any(|w| w == bytes);
    assert!(
        has(b"(Bois massif, achet\xe9 \xe0 la longueur)"),
        "timber heading"
    );
    // equal pieces on one line with their count, the others on their own
    assert!(
        has(b"(Base Frame front, Base Frame back)"),
        "equal pieces grouped"
    );
    assert!(has(b"(R\xe9sineux)") && has(b"(Rail)"), "timber part row");
}

#[test]
fn what_is_not_laid_out_heads_the_first_page_a_dozen_names_at_most() {
    let mut listed = list(1);
    listed["oversize"] = json!([{"part": "Long side"}]);
    listed["hollow"] = (0..40).map(|i| format!("Drawer box {i}")).collect();
    listed["unnamed"] = json!(["Body1 (2)"]);
    let pdf = render(&listed, "Kitchen", false);
    well_formed(&pdf);
    let text = String::from_utf8_lossy(&pdf);
    assert!(
        text.contains("son d\u{fffd}lignage : Long side"),
        "oversize"
    );
    assert!(
        text.contains("Corps \u{fffd}vid\u{fffd}s, absents de cette liste : Drawer box 0"),
        "hollow"
    );
    assert!(
        text.contains("Pi\u{fffd}ces au nom par d\u{fffd}faut") && text.contains("Body1 \\(2\\)"),
        "default names"
    );
    assert!(text.contains("et 28 autres"), "the rest counted");
    assert!(!text.contains("Drawer box 12"), "a dozen names at most");
}

/// A cut list of `boards` boards in one row, all laid out on one sheet but the last.
fn boards(boards: usize) -> Value {
    let names: Vec<String> = (0..boards).map(|i| format!("Base Shelf {i}")).collect();
    let placed: Vec<Value> = (names[..boards - 1].iter())
        .map(|n| json!({"part": n, "row": 0, "x": 10.0, "y": 10.0, "w": 500.0, "h": 300.0}))
        .collect();
    json!({
        "units": "mm",
        "parts": [{"qty": boards, "length": 500.0, "width": 300.0, "thickness": 18.0,
                   "material": "Oak", "grain": true, "banding": {"length": 1, "width": 0},
                   "parts": names}],
        "sheets": [{"material": "Oak", "thickness": 18.0, "sheets": 1}],
        "layouts": [{"parts": placed}],
    })
}

#[test]
fn a_label_per_board_24_a_page() {
    let pdf = labels::render(&boards(30));
    well_formed(&pdf);
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/Count 2 "), "two pages");
    assert_eq!(text.matches("(Base Shelf ").count(), 30);
    assert_eq!(text.matches("(n\u{fffd} 1, panneau 1 sur 1)").count(), 29);
    // the one on no sheet comes last
    let last = text.find("(Base Shelf 29)").unwrap();
    assert!(text.rfind("(hors panneau)").unwrap() > last);
    assert!(text.contains("(500 \u{fffd} 300 \u{fffd} 18 mm)")); // × in WinAnsi
    assert!(
        text.contains("2.4 w") && text.contains("(chants Lo1)"),
        "the banded edge"
    );
    assert!(text.contains(" l f\n"), "the grain arrow's head");
    assert_eq!(labels::render(&json!({})), assemble(&[Vec::new()]));
}

#[test]
fn labels_escape_and_shorten_names() {
    let mut list = boards(2);
    list["parts"][0]["parts"] = json!(["Side (L)", "A very long cabinet name Drawer 3 Front"]);
    list["parts"][0]["banding"] = json!({"length": 0, "width": 0});
    list["layouts"] = json!([]);
    list["worktops"] = json!([{"part": "Side (L)"}]);
    let pdf = labels::render(&list);
    let text = String::from_utf8_lossy(&pdf);
    assert!(
        text.contains(r"(Side \(L\))") && text.contains("(achet\u{fffd} \u{fffd} la longueur)")
    );
    assert!(!text.contains("2.4 w"), "no banded edge");
    // a timber part is bought to length too, not "not on a sheet"
    list["parts"][0]["parts"] = json!(["Base Frame front"]);
    list["worktops"] = json!([]);
    list["timber"] = json!([{"part": "Base Frame front"}]);
    let text = String::from_utf8_lossy(&labels::render(&list)).to_string();
    assert!(
        text.contains("(achet\u{fffd} \u{fffd} la longueur)") && !text.contains("(hors panneau)")
    );
    let (size, cut) = labels::fit(&"Drawer ".repeat(10), 11.0, 174.0);
    assert!(size == 7.0 && cut.ends_with("...") && width(&cut, 7.0) * 1.06 <= 174.0);
    assert_eq!(labels::fit("Side L", 11.0, 174.0), (11.0, "Side L".into()));
}

#[test]
fn a_notched_side_says_so() {
    let mut cut = list(1);
    cut["parts"][0]["note"] = json!(crate::cutlist::NOTCHED);
    let pdf = String::from_utf8_lossy(&render(&cut, "Kitchen", false)).to_string();
    assert!(pdf.contains("(entaill\u{fffd} pour la plinthe"), "{pdf}");
    assert!(!pdf.contains("notched"));
    let plain = String::from_utf8_lossy(&render(&list(1), "Kitchen", false)).to_string();
    assert!(!plain.contains("entaill"));
    let mut boards = boards(2);
    boards["parts"][0]["note"] = json!(crate::cutlist::NOTCHED);
    let text = String::from_utf8_lossy(&labels::render(&boards)).to_string();
    assert!(
        text.contains("(n\u{fffd} 1, panneau 1 sur 1)")
            && text.contains(" \u{fffd} entaill\u{fffd})"),
        "{text}"
    );
}

#[test]
fn the_cost_table_shows_whenever_prices_are_given() {
    // Prices filled in, none for this design's lines: the table still shows, its lines saying
    // "sans prix"; with Prices empty there is none
    let mut l = list(1);
    l["cost"] = json!({"given": true, "total": 0.0,
        "lines": [{"item": "Birch plywood 18", "qty": 2, "unit": "sheets"}]});
    let text = String::from_utf8_lossy(&render(&l, "Kitchen", false)).to_string();
    assert!(
        text.contains("(Co\u{fffd}t)") && text.contains("(sans prix)"),
        "{text}"
    );
    l["cost"]["given"] = json!(false);
    assert!(!String::from_utf8_lossy(&render(&l, "Kitchen", false)).contains("(Co\u{fffd}t)"));
}

#[test]
fn an_l_board_is_drawn_as_an_l_in_the_diagram() {
    let mut listed = list(1);
    listed["layouts"] = json!([{"material": "Birch plywood", "thickness": 18.0, "size": [2440.0, 1220.0],
        "yield_pct": 30.0, "parts": [{"part": "C Bottom", "row": 0, "x": 10.0, "y": 10.0,
        "w": 864.0, "h": 864.0, "rotated": false, "corner": [322.0, 322.0]}]}]);
    let pdf = render(&listed, "Corner", true);
    well_formed(&pdf);
    let text = String::from_utf8_lossy(&pdf);
    // a six-point path, not a rectangle
    let path = text
        .lines()
        .find(|l| l.contains(" m ") && l.ends_with(" h B"))
        .expect("an L path");
    assert_eq!(path.matches(" l ").count(), 5, "{path}");
}

#[test]
fn the_french_of_the_cut_list_s_own_words() {
    use crate::cutlist::{FINGERED, GROOVED, NOTCHED};
    // notes that hold a `; ` of their own, alone and together
    let notched = "entaillé pour la plinthe, cote prise au-dessus de l'entaille";
    assert_eq!(fr::note(NOTCHED), notched);
    let both = fr::note(&format!("{NOTCHED}; {GROOVED}"));
    assert_eq!(
        both,
        format!("{notched} ; rainuré pour les coulisses du tiroir")
    );
    assert_eq!(
        fr::note(FINGERED),
        "assemblé à entures, cote prise sur les entures"
    );
    assert_eq!(fr::note("caster block"), "cale de roulette");
    // Woodwork's materials, never a user's name that starts like one
    assert_eq!(fr::material("Oak"), "Chêne");
    assert_eq!(fr::material("Oak veneer"), "Oak veneer");
    assert_eq!(fr::sized("Birch plywood 18"), "Contreplaqué bouleau 18");
    assert_eq!(fr::sized("Timber 48x98"), "Résineux 48x98");
    assert_eq!(fr::sized("Banding"), "Chant");
    assert_eq!(fr::sized("Spruce 15x15"), "Spruce 15x15");
    assert_eq!(fr::mark(NOTCHED), "entaillé");
    assert_eq!(
        fr::mark(&format!("{NOTCHED}; {GROOVED}")),
        "entaillé, rainuré"
    );
    assert_eq!(fr::mark("caster block"), "cale de roulette");
    assert_eq!(fr::sized("Oak veneer 18"), "Oak veneer 18");
    // hardware: whole words, then the words inside, a round part's material last
    assert_eq!(
        fr::item("Glass, 4 mm, 612 x 492 mm"),
        "Verre, 4 mm, 612 × 492 mm"
    );
    assert_eq!(fr::item("Screwdriver"), "Screwdriver");
    assert_eq!(
        fr::item("Drawer slide, full extension, pair"),
        "Coulisse de tiroir, sortie totale, la paire"
    );
    assert_eq!(
        fr::item("Round part, Ø40 x 100 mm, Oak"),
        "Pièce ronde, Ø40 × 100 mm, Chêne"
    );
    assert_eq!(fr::unit("sheets"), "panneaux");
    assert_eq!(fr::unit("pcs"), "pièces");
    assert_eq!(
        fr::reason("bigger than the sheet less its trim"),
        "plus grande que le panneau moins son délignage"
    );
    assert_eq!(fr::edges(2, 1), "Lo2 La1");
    assert_eq!(fr::num(&json!(18.5)), "18,5");
}

#[test]
fn a_long_legend_stays_under_its_diagrams_title() {
    // 30 sizes on one sheet: the legend and its sheet need more than a page, so they start
    // under the title on its own page rather than leave that page with the title alone
    let mut listed = list(30);
    listed["sheets"][0]["sheets"] = json!(1);
    let placed: Vec<Value> = (0..30)
        .map(|i| {
            json!({"part": format!("Cabinet Side ({i})"), "row": i, "x": 10.0,
                        "y": 10.0 + 30.0 * i as f64, "w": 720.0, "h": 20.0, "rotated": false})
        })
        .collect();
    listed["layouts"] = json!([{"material": "Birch plywood", "thickness": 18.0,
        "size": [2440.0, 1220.0], "yield_pct": 30.2, "parts": placed}]);
    let text = String::from_utf8_lossy(&render(&listed, "Kitchen", true)).to_string();
    let pages: Vec<&str> = text.split("endstream").collect();
    let title = (pages.iter())
        .find(|p| p.contains("(Plans de d\u{fffd}coupe)"))
        .expect("a page of diagrams");
    assert!(title.contains("(N\u{fffd})"), "the legend under the title");
    assert!(title.contains("(Contrepl"), "{title}");
}

/// `list(rows)` with each row's board placed in `_views`, side by side 600 mm apart.
fn with_views(rows: usize) -> Value {
    let mut list = list(rows);
    let boards: Vec<Value> = (0..rows)
        .map(|i| {
            let x = i as f64 * 600.0;
            json!({"name": format!("Cabinet Side ({i})"), "min": [x, 0.0, 0.0], "max": [x + 18.0, 560.0, 720.0]})
        })
        .collect();
    list["_views"] = json!(boards);
    list
}

#[test]
fn the_furniture_drawn_and_numbered_before_the_list() {
    let pages = |pdf: &[u8]| String::from_utf8_lossy(pdf).matches("/Type /Page ").count();
    let pdf = render(&with_views(3), "Kitchen", false);
    well_formed(&pdf);
    assert_eq!(pages(&pdf), pages(&render(&list(3), "Kitchen", false)) + 2);
    let at = |bytes: &[u8]| pdf.windows(bytes.len()).position(|w| w == bytes);
    let words: [&[u8]; 5] = [
        b"(Kitchen \x97 Vue d'ensemble)",
        b"(Kitchen \x97 Vue \xe9clat\xe9e)",
        b"(C\xf4t\xe9 gauche)",
        b"(1218)", // the overall width, two gaps of 600 and a side
        b"(Kitchen \x97 Liste de d\xe9bit)",
    ];
    let found: Vec<Option<usize>> = words.iter().map(|w| at(w)).collect();
    assert!(found.iter().all(Option::is_some), "{found:?}");
    assert!(found[1] < found[4], "the views come first");
    // one numbered disc per board, with its row's number
    let text = String::from_utf8_lossy(&pdf);
    assert_eq!(text.matches(" c B\n").count(), 3);
    // the boards listed out of the rows' order still carry their own rows' numbers
    let mut shuffled = with_views(3);
    let views = shuffled["_views"].as_array().cloned().unwrap_or_default();
    shuffled["_views"] = json!([views[2], views[0], views[1]]);
    let discs = |pdf: &[u8]| -> Vec<String> {
        let text = String::from_utf8_lossy(pdf).into_owned();
        let page = text
            .split("Vue \u{fffd}clat\u{fffd}e")
            .nth(1)
            .unwrap_or_default()
            .to_string();
        let mut nums: Vec<String> = (page.lines())
            .filter(|l| l.starts_with("BT /F2 7.5 Tf"))
            .filter_map(|l| Some(l.strip_suffix(") Tj ET")?.rsplit_once('(')?.1.to_string()))
            .collect();
        nums.sort();
        nums
    };
    assert_eq!(discs(&render(&shuffled, "Kitchen", false)), ["1", "2", "3"]);
}

#[test]
fn each_row_is_numbered_as_in_the_whole_list() {
    let mut rows = list(3);
    rows["parts"][1]["material"] = json!("Oak");
    let pdf = render(&rows, "Kitchen", false);
    let text = String::from_utf8_lossy(&pdf);
    // the N° column, bold: Birch plywood's rows 1 and 3, then Oak's row 2
    let numbers: Vec<&str> = (text.lines())
        .filter(|l| l.starts_with("BT /F2 9 Tf"))
        .filter_map(|l| l.strip_suffix(") Tj ET")?.rsplit_once('(').map(|(_, n)| n))
        .filter(|n| n.len() == 1)
        .collect();
    assert_eq!(numbers, ["1", "3", "2"]);
    assert!(text.contains("(N\u{fffd})"), "the column's title");
}

#[test]
fn each_material_its_colour_in_the_exploded_view_and_before_its_table() {
    let mut views = with_views(3);
    views["parts"][2]["material"] = json!("White melamine");
    let text = String::from_utf8_lossy(&render(&views, "Kitchen", false)).into_owned();
    let (exploded, tables) = text.split_once("Liste de d").unwrap_or_default();
    let fill = |k: usize, shade: f64| {
        let c = super::views::tint(k).map(|c| c * shade);
        format!("{} {} {} rg", c[0], c[1], c[2])
    };
    // the plywood's boards in the first colour, the melamine's in the second, a key to both
    for (k, legend) in [
        (0, "(Contreplaqu\u{fffd} bouleau 18 mm)"),
        (1, "(M\u{fffd}lamin\u{fffd} blanc 18 mm)"),
    ] {
        assert!(
            exploded.contains(&fill(k, 0.84)),
            "colour {k} on the boards"
        );
        assert!(exploded.contains(legend), "{legend} in the key");
        assert!(
            tables.contains(&format!("{} {GREY} G", fill(k, 1.0))),
            "colour {k} by its table"
        );
    }
    // without views, the list's tables carry no colour
    let plain = String::from_utf8_lossy(&render(&list(3), "Kitchen", false)).into_owned();
    assert!(!plain.contains(&fill(0, 1.0)));
}

#[test]
fn a_crowd_of_small_boards_is_drawn_again_in_a_detail() {
    let mut list = list(2);
    list["parts"][1]["parts"] = json!(["Batten"]);
    // a tall side, and a stack of battens whose numbers would tread on each other
    let mut boards = vec![
        json!({"name": "Cabinet Side (0)", "min": [0.0, 0.0, 0.0], "max": [18.0, 560.0, 2000.0]}),
    ];
    for k in 0..8 {
        let z = 900.0 + 22.0 * k as f64;
        boards
            .push(json!({"name": "Batten", "min": [20.0, 0.0, z], "max": [40.0, 500.0, z + 20.0]}));
    }
    list["_views"] = json!(boards);
    let pdf = render(&list, "Kitchen", false);
    well_formed(&pdf);
    let text = String::from_utf8_lossy(&pdf).into_owned();
    assert!(
        text.contains("(Kitchen \u{fffd} D\u{fffd}tail A)"),
        "a page for the detail"
    );
    assert!(
        text.contains("(D\u{fffd}tail A, page 3)"),
        "its frame on the exploded view"
    );
    // the battens' number is on the detail, not on the crowded view
    let (exploded, detail) = text.split_once("tail A)").unwrap_or_default();
    let discs = |page: &str| {
        page.lines()
            .filter(|l| l.starts_with("BT /F2 7.5 Tf") && l.ends_with("(2) Tj ET"))
            .count()
    };
    assert_eq!(discs(exploded), 0);
    // one bubble a number, on the detail too
    assert_eq!(
        discs(detail.split("Liste de d").next().unwrap_or_default()),
        1
    );
}

#[test]
fn the_carcass_the_fronts_and_each_component_get_a_page() {
    let mut list = list(1);
    let row = |name: &str, qty: usize, l: f64, w: f64, material: &str| {
        json!({"qty": qty, "length": l, "width": w, "thickness": 19.0, "material": material,
               "parts": [name]})
    };
    list["parts"] = json!([
        row("Side", 2, 720.0, 560.0, "Birch plywood"),
        row("Top", 2, 562.0, 560.0, "Birch plywood"),
        row("Back", 1, 700.0, 562.0, "Birch plywood"),
        row("Drawer side", 2, 500.0, 150.0, "White melamine"),
        row("Drawer end", 2, 480.0, 150.0, "White melamine"),
        row("Drawer front", 1, 596.0, 200.0, "White melamine"),
    ]);
    let body = |name: &str, lo: [f64; 3], hi: [f64; 3], component: Option<&str>| {
        let mut b = json!({"name": name, "min": lo, "max": hi});
        if let Some(c) = component {
            b["component"] = json!([c]);
        }
        b
    };
    let drawer = Some("Tiroir du bas");
    list["_views"] = json!([
        body("Side", [0.0, 0.0, 0.0], [19.0, 560.0, 720.0], None),
        body("Side", [581.0, 0.0, 0.0], [600.0, 560.0, 720.0], None),
        body("Top", [19.0, 0.0, 701.0], [581.0, 560.0, 720.0], None),
        body("Top", [19.0, 0.0, 0.0], [581.0, 560.0, 19.0], None),
        body("Back", [19.0, 541.0, 19.0], [581.0, 560.0, 701.0], None),
        body(
            "Drawer side",
            [40.0, 20.0, 40.0],
            [59.0, 520.0, 190.0],
            drawer
        ),
        body(
            "Drawer side",
            [541.0, 20.0, 40.0],
            [560.0, 520.0, 190.0],
            drawer
        ),
        body(
            "Drawer end",
            [59.0, 20.0, 40.0],
            [541.0, 39.0, 190.0],
            drawer
        ),
        body(
            "Drawer end",
            [59.0, 501.0, 40.0],
            [541.0, 520.0, 190.0],
            drawer
        ),
        body(
            "Drawer front",
            [2.0, -19.0, 20.0],
            [598.0, 0.0, 220.0],
            drawer
        ),
    ]);
    let pdf = render(&list, "Kitchen", false);
    well_formed(&pdf);
    let text = String::from_utf8_lossy(&pdf).into_owned();
    for title in [
        "(Kitchen \u{fffd} Fa\u{fffd}ades)",
        "(Kitchen \u{fffd} Ch\u{fffd}ssis)",
        "(Kitchen \u{fffd} Ensembles)",
    ] {
        assert!(text.contains(title), "{title}");
    }
    assert!(
        !text.contains('\u{2026}') && !text.contains("\\205"),
        "no cut names"
    );
    let page = |from: &str, to: &str| {
        let rest = text.split_once(from).map(|t| t.1).unwrap_or_default();
        rest.split_once(to).map(|t| t.0).unwrap_or(rest).to_string()
    };
    let discs = |page: &str, n: usize| {
        page.lines()
            .filter(|l| l.starts_with("BT /F2 7.5 Tf") && l.ends_with(&format!("({n}) Tj ET")))
            .count()
    };
    // the fronts: the drawer's front alone, numbered where it is
    let fronts = page("Fa\u{fffd}ades)", "Ch\u{fffd}ssis)");
    assert_eq!(discs(&fronts, 6), 1);
    assert_eq!((1..=5).map(|n| discs(&fronts, n)).sum::<usize>(), 0);
    // the carcass: its own boards, one bubble a number, its nomenclature and its scale
    let carcass = page("Ch\u{fffd}ssis)", "Ensembles)");
    assert_eq!(
        (1..=3).map(|n| discs(&carcass, n)).collect::<Vec<_>>(),
        [1, 1, 1]
    );
    assert_eq!((4..=6).map(|n| discs(&carcass, n)).sum::<usize>(), 0);
    assert!(carcass.contains("(D\u{fffd}SIGNATION)"));
    assert!(
        carcass.contains("(562 \u{fffd} 560 \u{fffd} 19)"),
        "the top's sizes"
    );
    assert!(carcass.contains("(\u{fffd}chelle 1:"), "its scale");
    assert!(
        carcass.contains("page 4 : Tiroir du bas"),
        "where the assembly is"
    );
    // the drawer: its boards only, each number once, the list's material
    let drawer = page("Ensembles)", "Liste de d");
    assert!(drawer.contains("(Tiroir du bas)"), "the cell's name");
    assert_eq!(
        (4..=6).map(|n| discs(&drawer, n)).collect::<Vec<_>>(),
        [1, 1, 1]
    );
    assert_eq!((1..=3).map(|n| discs(&drawer, n)).sum::<usize>(), 0);
    assert!(drawer.contains("(M\u{fffd}lamin\u{fffd} blanc)"));
}

#[test]
fn a_long_nomenclature_runs_on_and_no_carcass_means_no_carcass_page() {
    let mut list = list(1);
    // forty different battens in a rack, three in a shelf: every board in an assembly
    let rows: Vec<Value> = (0..43)
        .map(|i| {
            json!({"qty": 1, "length": 400.0 + i as f64, "width": 30.0, "thickness": 19.0,
                   "material": "Spruce", "parts": [format!("Batten {i}")]})
        })
        .collect();
    list["parts"] = json!(rows);
    let views: Vec<Value> = (0..43)
        .map(|i| {
            // stacked in contact, so that each set is joined and exploded
            let z = 19.0 * i as f64;
            let component = if i < 40 { "Rack" } else { "Shelf" };
            json!({"name": format!("Batten {i}"), "min": [0.0, 0.0, z],
                   "max": [400.0 + i as f64, 30.0, z + 19.0], "component": [component]})
        })
        .collect();
    list["_views"] = json!(views);
    let pdf = render(&list, "Rack", false);
    well_formed(&pdf);
    let text = String::from_utf8_lossy(&pdf).into_owned();
    assert!(!text.contains("Ch\u{fffd}ssis)"), "no carcass page");
    assert!(
        text.contains("(Rack \u{fffd} Rack \\(suite\\))"),
        "the rack's table runs on"
    );
    assert!(text.contains("(Rack \u{fffd} Ensembles)"));
    // every batten's row is somewhere in the rack's table, each once
    let rack = text
        .split_once("(Rack \u{fffd} Rack)")
        .map(|t| t.1)
        .unwrap_or_default();
    let rack = rack
        .split_once("(Rack \u{fffd} Ensembles)")
        .map(|t| t.0)
        .unwrap_or_default();
    for i in 0..40 {
        let row = format!("(Batten {i})");
        assert_eq!(rack.matches(&row).count(), 1, "{row}");
    }
    // the table stays above the drawing: its rows over the foot's legend
    for line in rack.lines().filter(|l| l.contains("(Batten ")) {
        let before = line.split_once(" Td").map(|t| t.0).unwrap_or_default();
        let y: f64 = (before.rsplit(' ').next())
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        assert!(y > 60.0, "{line}");
    }
}

#[test]
fn the_boards_outside_the_shops_thicknesses_are_listed_to_check() {
    let off = |reason: &str| {
        let mut listed = list(1);
        listed["off_rules"] = json!([{"material": "Spruce", "thickness": 6.0, "rows": [1],
            "pieces": 2, "parts": ["Divider"], "reason": reason, "allowed_mm": [19.0]}]);
        let pdf = render(&listed, "Kitchen", false);
        well_formed(&pdf);
        String::from_utf8_lossy(&pdf).into_owned()
    };
    let text = off("thickness");
    assert!(text.contains(" v\u{fffd}rifier)"), "the heading");
    // the warning at the head of the list, which points to the section
    assert!(
        text.contains("sous les pi\u{fffd}ces."),
        "the warning at the head"
    );
    // the thicknesses allowed, in the string's escaped brackets
    assert!(text.contains("\\(19 mm\\)"));
    assert!(!text.contains("plus de deux"));
    assert!(off("thicknesses").contains("plus de deux"));
    assert!(off("few").contains("une ou deux pi"));
    for listed in [list(1), {
        let mut l = list(1);
        l["off_rules"] = json!([]);
        l
    }] {
        let pdf = render(&listed, "Kitchen", false);
        let text = String::from_utf8_lossy(&pdf);
        assert!(!text.contains(" v\u{fffd}rifier)") && !text.contains("sous les pi\u{fffd}ces."));
    }
}
