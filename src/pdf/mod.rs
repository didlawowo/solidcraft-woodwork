//! The cut list as a printable PDF, written by hand with the PDF viewer's own Helvetica: no
//! dependency and no embedded font. A4, one table per material and thickness, tick boxes to
//! mark what is cut and bought.

use serde_json::Value;

mod fr;
pub mod labels;
pub mod views;

const W: f64 = 595.0; // A4 in points
const H: f64 = 842.0;
const M: f64 = 48.0; // margin

/// Helvetica's widths in 1/1000 em, for the characters space to `~`. Helvetica-Bold's digits
/// have the same widths, so a bold number lines up right as well.
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278,
    278, // space to /
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // 0 to 9
    278, 278, 584, 584, 584, 556, 1015, // : to @
    667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, // A to M
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, // N to Z
    278, 278, 278, 469, 556, 333, // [ to `
    556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, // a to m
    556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, // n to z
    334, 260, 334, 584, // { to ~
];

/// A character in WinAnsi, the PDF's standard 8-bit encoding: Latin-1 as it is (so é, à, æ,
/// ×, ²), plus dashes, quotes, œ and the ellipsis; anything else becomes `?`.
fn byte(c: char) -> u8 {
    match c {
        '—' => 0x97,
        '–' => 0x96,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '€' => 0x80,
        '…' => 0x85,
        'Œ' => 0x8c,
        'œ' => 0x9c,
        ' '..='~' | '\u{a0}'..='\u{ff}' => c as u8,
        _ => b'?',
    }
}

pub(crate) fn width(text: &str, size: f64) -> f64 {
    let em = |c: char| match c {
        ' '..='~' => WIDTHS[c as usize - 32] as f64,
        '—' => 1000.0,
        '×' => 584.0,
        _ => 556.0, // ponytail: an average for letters outside ASCII
    };
    text.chars().map(em).sum::<f64>() * size / 1000.0
}

/// `text` in lines no wider than `room`, broken at spaces.
pub(crate) fn wrap(text: &str, size: f64, room: f64) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let line = lines.last_mut().unwrap();
        let longer = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && width(&longer, size) > room {
            lines.push(word.into());
        } else {
            *line = longer;
        }
    }
    lines
}

const INK: f64 = 0.12;
const GREY: f64 = 0.42;
const RULE: f64 = 0.82;
const SHADE: f64 = 0.955;

/// The operators that write `text` at `x`, `y`.
fn text_ops(x: f64, y: f64, size: f64, bold: bool, grey: f64, text: &str) -> Vec<u8> {
    let font = if bold { 2 } else { 1 };
    let mut ops = format!("BT /F{font} {size} Tf {grey} g {x:.1} {y:.1} Td (").into_bytes();
    ops.extend(escaped(text));
    ops.extend(b") Tj ET\n");
    ops
}

/// `text` in WinAnsi, its brackets and backslashes escaped, to go between a string's brackets.
fn escaped(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for b in text.chars().map(byte) {
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

/// The pages' drawing operators, and how far down the current page is filled.
struct Doc {
    pages: Vec<Vec<u8>>,
    y: f64,
}

impl Doc {
    fn raw(&mut self, ops: &str) {
        self.pages.last_mut().unwrap().extend(ops.bytes());
    }

    /// Room for `h` more points on this page, else a new page: true when it started one.
    fn room(&mut self, h: f64) -> bool {
        let full = self.y - h < M;
        if full {
            self.pages.push(Vec::new());
            self.y = H - M;
        }
        full
    }

    fn text(&mut self, x: f64, y: f64, size: f64, bold: bool, grey: f64, text: &str) {
        let ops = text_ops(x, y, size, bold, grey, text);
        if let Some(page) = self.pages.last_mut() {
            page.extend(ops);
        }
    }

    /// A rule across the page at `y`.
    fn rule(&mut self, y: f64, weight: f64, grey: f64) {
        self.raw(&format!(
            "{grey} G {weight} w {M} {y:.1} m {} {y:.1} l S\n",
            W - M
        ));
    }

    /// A rectangle, filled with `fill` or else outlined.
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, fill: Option<f64>) {
        self.raw(&match fill {
            Some(g) => format!("{g} g {x:.1} {y:.1} {w:.1} {h:.1} re f\n"),
            None => format!("{GREY} G 0.7 w {x:.1} {y:.1} {w:.1} {h:.1} re S\n"),
        });
    }

    fn heading(&mut self, text: &str, note: &str) {
        self.tinted_heading(text, note, None);
    }

    /// A heading, after a square of `tint` when given: the colour of its boards in the exploded
    /// view.
    fn tinted_heading(&mut self, text: &str, note: &str, tint: Option<[f64; 3]>) {
        self.room(90.0); // the heading, its table's titles and a first row
        self.y -= 26.0;
        let mut left = M;
        if let Some([r, g, b]) = tint {
            self.raw(&format!(
                "{r} {g} {b} rg {GREY} G 0.5 w {:.1} {:.1} 10 10 re B\n",
                M,
                self.y - 1.0
            ));
            left += 15.0;
        }
        self.text(left, self.y, 12.0, true, INK, text);
        // ponytail: bold is taken as 6 % wider than regular, close enough for a gap
        let x = left + width(text, 12.0) * 1.06 + 5.0;
        self.text(x, self.y, 8.5, false, GREY, note);
        self.y -= 12.0;
    }

    /// A table: columns of (title, x, right-aligned at x, bold). A left-aligned last column
    /// wraps; with
    /// `boxes` the first one is a tick box.
    fn table(&mut self, cols: &[(&str, f64, bool, bool)], rows: &[Vec<String>], boxes: bool) {
        self.room(40.0);
        self.titles(cols);
        let last = cols.len() - 1;
        for (i, row) in rows.iter().enumerate() {
            let lines = cell_lines(cols, row);
            let h = 18.0 + 11.0 * (lines.len() - 1) as f64;
            // a table that goes on to a new page says again what its columns are
            if self.room(h) {
                self.titles(cols);
            }
            if i % 2 == 1 {
                self.rect(M, self.y - h, W - 2.0 * M, h, Some(SHADE));
            }
            let base = self.y - 12.5;
            for (j, &(_, x, right, bold)) in cols.iter().enumerate() {
                if boxes && j == 0 {
                    self.rect(x, base - 1.0, 8.0, 8.0, None);
                } else if j == last && !right {
                    for (k, line) in lines.iter().enumerate() {
                        self.text(x, base - 11.0 * k as f64, 9.0, bold, INK, line);
                    }
                } else {
                    let x = if right { x - width(&row[j], 9.0) } else { x };
                    self.text(x, base, 9.0, bold, INK, &row[j]);
                }
            }
            self.y -= h;
            self.rule(self.y, 0.3, RULE);
        }
    }
}

/// A table row's last cell as it is printed: on one line when right aligned, else wrapped to
/// the room left of the page.
fn cell_lines(cols: &[(&str, f64, bool, bool)], row: &[String]) -> Vec<String> {
    let last = cols.len() - 1;
    match (cols[last].2, row.get(last)) {
        (_, None) => vec![String::new()],
        (true, Some(cell)) => vec![cell.clone()],
        (false, Some(cell)) => wrap(cell, 9.0, W - M - cols[last].1),
    }
}

/// How tall `table` draws its column titles and `rows`.
fn table_height(cols: &[(&str, f64, bool, bool)], rows: &[Vec<String>]) -> f64 {
    let lines = rows.iter().map(|row| cell_lines(cols, row).len());
    17.0 + lines
        .map(|n| 18.0 + 11.0 * n.saturating_sub(1) as f64)
        .sum::<f64>()
}

impl Doc {
    /// A table's column titles and the rule under them.
    fn titles(&mut self, cols: &[(&str, f64, bool, bool)]) {
        self.y -= 12.0;
        for &(title, x, right, _) in cols {
            let x = if right { x - width(title, 7.0) } else { x };
            self.text(x, self.y, 7.0, true, GREY, title);
        }
        self.y -= 5.0;
        self.rule(self.y, 0.8, INK);
    }

    /// Each page's number at its foot, after `title`: `Meuble — page 2 sur 5`.
    fn number(&mut self, title: &str) {
        let n = self.pages.len();
        for (i, page) in self.pages.iter_mut().enumerate() {
            let text = format!("{title} — page {} sur {n}", i + 1);
            let x = W - M - width(&text, 7.5);
            page.extend(text_ops(x, M / 2.0, 7.5, false, GREY, &text));
        }
    }
}

/// A number as the cut list shows it: `702`, `18.5`, or inches as text such as `23 1/4`.
/// The list's tables, one per material and thickness: each the first row of its own, by
/// material, then thickness (the rows come thinnest first), as the sheets to buy. The views
/// colour a board by its table's place here.
pub(crate) fn groups(parts: &[Value]) -> Vec<&Value> {
    let mut groups: Vec<&Value> = Vec::new();
    for p in parts {
        let seen = |g: &&Value| g["material"] == p["material"] && g["thickness"] == p["thickness"];
        if !groups.iter().any(seen) {
            groups.push(p);
        }
    }
    groups.sort_by_key(|g| g["material"].as_str().unwrap_or(""));
    groups
}

pub(crate) fn shown(v: &Value) -> String {
    v.as_f64()
        .map_or_else(|| v.as_str().unwrap_or("").into(), |n| n.to_string())
}

/// The PDF of a cut list, `cutlist::cutlist`'s reply with its `hardware`. `title` heads it;
/// with `diagrams` a cutting diagram of each sheet follows the tables.
pub fn render(list: &Value, title: &str, diagrams: bool) -> Vec<u8> {
    let units = list["units"].as_str().unwrap_or("mm");
    let imperial = units == "in";
    let none = vec![];
    let parts = list["parts"].as_array().unwrap_or(&none);
    let sheets = list["sheets"].as_array().unwrap_or(&none);
    let hardware = list["hardware"].as_array().unwrap_or(&none);
    let mut doc = Doc {
        pages: vec![Vec::new()],
        y: H - M,
    };

    doc.raw(&format!(
        "0.55 0.38 0.22 RG 2.5 w {M} {} m {} {} l S\n",
        H - M,
        M + 72.0,
        H - M
    ));
    doc.y -= 34.0;
    doc.text(
        M,
        doc.y,
        22.0,
        true,
        INK,
        &format!("{title} — Liste de débit"),
    );
    doc.y -= 16.0;
    let sized = match list["size"].as_str() {
        Some("cut") => format!(
            "cotes de coupe, soit les cotes finies moins {} mm par chant plaqué",
            fr::num(&list["banding_mm"])
        ),
        _ => "cotes finies".into(),
    };
    let about = format!("Cotes en {units}, longueur × largeur × épaisseur, {sized}.");
    doc.text(M, doc.y, 9.0, false, GREY, &about);
    doc.y -= 11.0;
    let legend = "Fil du bois dans le sens de la longueur. Chants plaqués : Lo sur les longueurs, \
                  La sur les largeurs.";
    doc.text(M, doc.y, 9.0, false, GREY, legend);
    // What the list does not lay out or cannot split heads it, so that it is not missed: a
    // dozen names each, the rest counted, so that the tiles below stay on the first page.
    let named = |names: Vec<&str>| match names.len() {
        n if n > 12 => format!("{} et {} autres", names[..12].join(", "), n - 12),
        _ => names.join(", "),
    };
    let mut warnings = Vec::new();
    let oversize = list["oversize"].as_array().unwrap_or(&none);
    if !oversize.is_empty() {
        let big: Vec<&str> = oversize.iter().filter_map(|p| p["part"].as_str()).collect();
        warnings.push(format!(
            "Non calepinées, trop grandes pour le panneau moins son délignage : {}. Voir la note sous \
             les panneaux à acheter.",
            named(big)
        ));
    }
    let hollow = list["hollow"].as_array().unwrap_or(&none);
    if !hollow.is_empty() {
        let names: Vec<&str> = hollow.iter().filter_map(|n| n.as_str()).collect();
        warnings.push(format!(
            "Corps évidés, absents de cette liste : {}. Dessiner chacun en pièces séparées \
             (montants et traverses).",
            named(names)
        ));
    }
    let unnamed = list["unnamed"].as_array().unwrap_or(&none);
    if !unnamed.is_empty() {
        let names: Vec<&str> = unnamed.iter().filter_map(|n| n.as_str()).collect();
        warnings.push(format!(
            "Pièces au nom par défaut, difficiles à repérer sur les étiquettes : {}. Les renommer \
             dans SolidCraft.",
            named(names)
        ));
    }
    // Sheet boards outside the shop's thicknesses (`cutlist::off_rules`), listed in « À vérifier »
    let off_rules = list["off_rules"].as_array().unwrap_or(&none);
    let off_named = |o: &Value| {
        let material = fr::material(o["material"].as_str().unwrap_or(""));
        format!("{material} {} {units}", fr::num(&o["thickness"]))
    };
    if !off_rules.is_empty() {
        let names: Vec<String> = off_rules.iter().map(off_named).collect();
        warnings.push(format!(
            "Épaisseurs hors des règles de l'atelier : {}. Voir « À vérifier », sous les pièces.",
            named(names.iter().map(String::as_str).collect())
        ));
    }
    for warning in warnings {
        for line in wrap(&warning, 9.0, W - 2.0 * M) {
            doc.y -= 12.0;
            doc.room(12.0);
            doc.text(M, doc.y, 9.0, true, INK, &line);
        }
    }

    // Four tiles: pieces, part sizes, board area, sheets.
    let (area, unit) = if imperial {
        (
            format!("{:.2}", list["area_ft2"].as_f64().unwrap_or(0.0)).replace('.', ","),
            "surface des pièces (ft²)",
        )
    } else {
        (
            format!("{:.2}", list["area_m2"].as_f64().unwrap_or(0.0)).replace('.', ","),
            "surface des pièces (m²)",
        )
    };
    let count: u64 = sheets.iter().filter_map(|s| s["sheets"].as_u64()).sum();
    let size = format!(
        "{} × {}",
        fr::num(&list["sheet_mm"][0]),
        fr::num(&list["sheet_mm"][1])
    );
    // a material with a sheet size of its own (Woodwork settings' `sheets`)
    let mixed =
        (sheets.iter()).any(|s| !s["size_mm"].is_null() && s["size_mm"] != list["sheet_mm"]);
    let sheets_label = match mixed {
        true => "panneaux, format par matériau".to_string(),
        false => format!("panneaux de {size}"),
    };
    let tiles = [
        (shown(&list["boards"]), "pièces à débiter"),
        (parts.len().to_string(), "cotes différentes"),
        (area, unit),
        (count.to_string(), sheets_label.as_str()),
    ];
    let (gap, th) = (8.0, 44.0);
    let tw = (W - 2.0 * M - 3.0 * gap) / 4.0;
    doc.y -= 16.0 + th;
    for (i, (value, label)) in tiles.iter().enumerate() {
        let x = M + i as f64 * (tw + gap);
        doc.rect(x, doc.y, tw, th, Some(SHADE));
        doc.text(x + 9.0, doc.y + 22.0, 16.0, true, INK, value);
        doc.text(x + 9.0, doc.y + 9.0, 7.5, false, GREY, label);
    }

    // One table per material and thickness, in the order of the sheets to buy.
    let cols = [
        ("COUPÉ", M + 4.0, false, false),
        ("N°", M + 44.0, true, true),
        ("QTÉ", M + 70.0, true, false),
        ("LONGUEUR", M + 118.0, true, true),
        ("LARGEUR", M + 164.0, true, true),
        ("ÉP.", M + 202.0, true, false),
        ("FIL", M + 212.0, false, false),
        ("CHANTS", M + 244.0, false, true),
        ("PIÈCES", M + 284.0, false, false),
    ];
    let tinted = !list["_views"].as_array().is_none_or(Vec::is_empty);
    for (k, sheet) in groups(parts).into_iter().enumerate() {
        let same =
            |p: &&Value| p["material"] == sheet["material"] && p["thickness"] == sheet["thickness"];
        // a row's number is its place in the whole list, as on the views and the diagrams
        let rows: Vec<Vec<String>> = (parts.iter().enumerate())
            .filter(|(_, p)| same(p))
            .map(|(i, p)| {
                let names = p["parts"].as_array().unwrap_or(&none);
                let names: Vec<&str> = names.iter().filter_map(Value::as_str).collect();
                vec![
                    String::new(),
                    (i + 1).to_string(),
                    shown(&p["qty"]),
                    fr::num(&p["length"]),
                    fr::num(&p["width"]),
                    fr::num(&p["thickness"]),
                    if p["grain"] == true { "oui" } else { "" }.into(),
                    fr::edges(
                        p["banding"]["length"].as_u64().unwrap_or(0),
                        p["banding"]["width"].as_u64().unwrap_or(0),
                    ),
                    match p["note"].as_str() {
                        Some(note) => format!("{} ({})", names.join(", "), fr::note(note)),
                        None => names.join(", "),
                    },
                ]
            })
            .collect();
        let pieces: f64 = parts
            .iter()
            .filter(same)
            .filter_map(|p| p["qty"].as_f64())
            .sum();
        let material = match sheet["material"].as_str().unwrap_or("") {
            "" => "Sans matériau".to_string(),
            m => fr::material(m),
        };
        let heading = format!("{material} — {} {units}", fr::num(&sheet["thickness"]));
        let pieces_word = fr::plural(pieces, "pièce", "pièces");
        let note = format!("({pieces} {pieces_word})");
        doc.tinted_heading(&heading, &note, tinted.then(|| views::tint(k)));
        doc.table(&cols, &rows, true);
    }

    if !off_rules.is_empty() {
        doc.heading("À vérifier", "épaisseurs hors des règles de l'atelier");
        let rows: Vec<Vec<String>> = (off_rules.iter())
            .map(|o| {
                let rows = o["rows"].as_array().unwrap_or(&none);
                let rows: Vec<String> = rows.iter().map(shown).collect();
                let why = match o["reason"].as_str().unwrap_or("") {
                    "thickness" => {
                        let list = o["allowed_mm"].as_array().unwrap_or(&none);
                        let list: Vec<String> = list.iter().map(fr::num).collect();
                        format!("hors des épaisseurs prévues ({} mm)", list.join(", "))
                    }
                    "thicknesses" => "matériau en plus de deux épaisseurs".to_string(),
                    _ => "épaisseur d'une ou deux pièces seulement".to_string(),
                };
                vec![off_named(o), shown(&o["pieces"]), rows.join(", "), why]
            })
            .collect();
        let cols = [
            ("MATÉRIAU", M + 4.0, false, true),
            ("QTÉ", M + 200.0, true, false),
            ("N°", M + 216.0, false, false),
            ("POURQUOI", M + 300.0, false, false),
        ];
        doc.table(&cols, &rows, false);
    }

    doc.heading("Panneaux à acheter", "");
    let (area_title, per_m2) = if imperial {
        ("SURFACE (FT²)", 10.7639)
    } else {
        ("SURFACE (M²)", 1.0)
    };
    let stock: Vec<Vec<String>> = (sheets.iter())
        .map(|s| {
            let area = s["area_m2"].as_f64().unwrap_or(0.0) * per_m2;
            vec![
                fr::material(s["material"].as_str().unwrap_or("")),
                format!("{} {units}", fr::num(&s["thickness"])),
                format!("{area:.2}").replace('.', ","),
                format!("{} %", fr::num(&s["yield_pct"])),
                match mixed {
                    true => format!(
                        "{} ({} × {})",
                        shown(&s["sheets"]),
                        fr::num(&s["size_mm"][0]),
                        fr::num(&s["size_mm"][1])
                    ),
                    false => shown(&s["sheets"]),
                },
            ]
        })
        .collect();
    let sheets_title = match mixed {
        true => "PANNEAUX".to_string(),
        false => format!("PANNEAUX {size}"),
    };
    let stock_cols = [
        ("MATÉRIAU", M + 4.0, false, false),
        ("ÉP.", M + 250.0, true, false),
        (area_title, M + 330.0, true, false),
        ("RENDEMENT", M + 400.0, true, false),
        (&sheets_title, W - M - 4.0, true, false),
    ];
    doc.table(&stock_cols, &stock, false);
    let sized = match mixed {
        true => {
            format!("panneaux de {size} mm, sauf pour les matériaux qui ont leur propre format")
        }
        false => format!("panneaux de {size} mm"),
    };
    let mut note = format!(
        "Panneaux comptés d'après les plans de découpe : {sized}, trait de scie de {} mm entre \
         les pièces, délignage de {} mm sur chaque bord. Le rendement est la part des panneaux \
         qui devient des pièces.",
        fr::num(&list["kerf_mm"]),
        fr::num(&list["trim_mm"])
    );
    if !oversize.is_empty() {
        let big: Vec<String> = (oversize.iter())
            .map(|p| {
                let (l, w) = (fr::num(&p["length"]), fr::num(&p["width"]));
                let (part, why) = (p["part"].as_str(), p["reason"].as_str());
                format!(
                    "{} ({l} × {w} mm) : {}",
                    part.unwrap_or(""),
                    fr::reason(why.unwrap_or(""))
                )
            })
            .collect();
        note += &format!(" Non calepinées et non comptées : {}.", big.join(" ; "));
    }
    let lines = wrap(&note, 7.5, W - 2.0 * M);
    doc.room(6.0 + 10.0 * lines.len() as f64);
    doc.y -= 6.0;
    for line in lines {
        doc.y -= 10.0;
        doc.text(M, doc.y, 7.5, false, GREY, &line);
    }

    // Worktops and timber: bought to length, not on a sheet. Equal pieces share a line.
    let bought = [
        ("worktops", "Plans de travail, achetés à la longueur"),
        ("timber", "Bois massif, acheté à la longueur"),
    ];
    for (key, heading) in bought {
        let pieces = list[key].as_array().unwrap_or(&none);
        if pieces.is_empty() {
            continue;
        }
        let size = |w: &Value| {
            [&w["length"], &w["width"], &w["thickness"], &w["material"]].map(|v| v.to_string())
        };
        let mut lines: Vec<(&Value, Vec<&str>)> = Vec::new();
        for w in pieces {
            let name = w["part"].as_str().unwrap_or("");
            match lines.iter_mut().find(|(first, _)| size(first) == size(w)) {
                Some((_, names)) => names.push(name),
                None => lines.push((w, vec![name])),
            }
        }
        doc.heading(heading, "");
        let rows: Vec<Vec<String>> = (lines.iter())
            .map(|(w, names)| {
                vec![
                    String::new(),
                    names.len().to_string(),
                    fr::num(&w["length"]),
                    fr::num(&w["width"]),
                    format!("{} {units}", fr::num(&w["thickness"])),
                    fr::material(w["material"].as_str().unwrap_or("")),
                    names.join(", "),
                ]
            })
            .collect();
        let cols = [
            ("ACHETÉ", M + 4.0, false, false),
            ("QTÉ", M + 62.0, true, false),
            ("LONGUEUR", M + 120.0, true, true),
            ("LARGEUR", M + 170.0, true, true),
            ("ÉP.", M + 220.0, true, false),
            ("MATÉRIAU", M + 232.0, false, false),
            ("PIÈCES", M + 330.0, false, false),
        ];
        doc.table(&cols, &rows, true);
    }

    // Cut by hand from solid timber: each row with its number, finished and rough sizes, then
    // the rough metres per section to buy.
    let manual = list["manual"].as_array().unwrap_or(&none);
    if !manual.is_empty() {
        let over = &list["manual_mm"];
        let note = format!(
            "(cote brute : +{} mm en longueur, +{} mm en largeur et en épaisseur)",
            fr::num(&over[0]),
            fr::num(&over[1])
        );
        doc.heading("Débit manuel, en bois massif", &note);
        let size = |m: &Value, pre: &str| {
            let v = |k: &str| fr::num(&m[format!("{pre}{k}").as_str()]);
            format!("{} × {} × {}", v("length"), v("width"), v("thickness"))
        };
        let rows: Vec<Vec<String>> = (manual.iter())
            .map(|m| {
                let names = m["parts"].as_array().unwrap_or(&none);
                let names: Vec<&str> = names.iter().filter_map(Value::as_str).collect();
                vec![
                    String::new(),
                    fr::num(&m["row"]),
                    fr::num(&m["qty"]),
                    size(m, ""),
                    size(m, "rough_"),
                    fr::material(m["material"].as_str().unwrap_or("")),
                    names.join(", "),
                ]
            })
            .collect();
        let cols = [
            ("DÉBITÉ", M + 4.0, false, false),
            ("N°", M + 54.0, true, true),
            ("QTÉ", M + 80.0, true, false),
            ("FINI", M + 90.0, false, false),
            ("BRUT", M + 180.0, false, false),
            ("MATÉRIAU", M + 270.0, false, false),
            ("PIÈCES", M + 350.0, false, false),
        ];
        doc.table(&cols, &rows, true);
        let metres = list["manual_metres"].as_array().unwrap_or(&none);
        let rows: Vec<Vec<String>> = (metres.iter())
            .map(|m| {
                let with_waste = m["metres_with_waste"].as_f64().unwrap_or(0.0);
                vec![
                    fr::material(m["material"].as_str().unwrap_or("")),
                    format!(
                        "{} × {} {units}",
                        fr::num(&m["thickness"]),
                        fr::num(&m["width"])
                    ),
                    format!("{with_waste:.2}").replace('.', ","),
                ]
            })
            .collect();
        doc.heading(
            "Bois massif à prévoir",
            "(sections brutes, chute de 10 % comprise)",
        );
        let cols = [
            ("MATÉRIAU", M + 4.0, false, false),
            ("SECTION (ÉP. × LARG.)", M + 120.0, false, false),
            ("MÈTRES", M + 290.0, true, false),
        ];
        doc.table(&cols, &rows, false);
    }

    let banding = list["banding"].as_array().unwrap_or(&none);
    if !banding.is_empty() {
        let note = format!(
            "({} mm, chute de 10 % comprise)",
            fr::num(&list["banding_mm"])
        );
        doc.heading("Chant à acheter", &note);
        let (key, title) = if imperial {
            ("feet", "PIEDS")
        } else {
            ("metres", "MÈTRES")
        };
        let rows: Vec<Vec<String>> = (banding.iter())
            .map(|b| {
                let length = (b[key].as_f64().unwrap_or(0.0) * 10.0).ceil() / 10.0; // up: to buy
                vec![
                    fr::material(b["material"].as_str().unwrap_or("")),
                    format!("{} {units}", fr::num(&b["thickness"])),
                    format!("{length:.1}").replace('.', ","),
                ]
            })
            .collect();
        let cols = [
            ("MATÉRIAU", M + 4.0, false, false),
            ("ÉP. DU PANNEAU", M + 300.0, true, false),
            (title, W - M - 4.0, true, false),
        ];
        doc.table(&cols, &rows, false);
    }

    if !hardware.is_empty() {
        doc.heading("Quincaillerie", "");
        let rows: Vec<Vec<String>> = (hardware.iter())
            .map(|h| {
                let item = fr::item(h["item"].as_str().unwrap_or(""));
                vec![String::new(), shown(&h["qty"]), item]
            })
            .collect();
        let hw_cols = [
            ("ACHETÉ", M + 4.0, false, false),
            ("QTÉ", M + 62.0, true, false),
            ("ARTICLE", M + 76.0, false, false),
        ];
        doc.table(&hw_cols, &rows, true);
    }

    blum_page(&mut doc, list);

    // Cost (#56): with prices given, even if none matches: the lines priced and those without.
    let lines = list["cost"]["lines"].as_array().unwrap_or(&none);
    if list["cost"]["given"] == true {
        let total = fr::num(&list["cost"]["total"]);
        doc.heading(
            "Coût",
            &format!("estimation {total}, d'après les prix des réglages Woodwork"),
        );
        let rows: Vec<Vec<String>> = (lines.iter())
            .map(|l| {
                let price = |k: &str| l.get(k).map_or("sans prix".to_string(), fr::num);
                let unit = fr::unit(l["unit"].as_str().unwrap_or(""));
                let qty = format!("{} {unit}", fr::num(&l["qty"]));
                let item = l["item"].as_str().unwrap_or("");
                // hardware by its words, sheets, banding and timber by their material only
                let item = match l["unit"].as_str() {
                    Some("pcs") => fr::item(item),
                    _ => fr::sized(item),
                };
                vec![qty, price("price"), price("total"), item]
            })
            .collect();
        // the item last: the one column that wraps
        let cost_cols = [
            ("QTÉ", M + 4.0, false, false),
            ("PRIX", M + 110.0, true, false),
            ("TOTAL", M + 160.0, true, false),
            ("ARTICLE", M + 175.0, false, false),
        ];
        doc.table(&cost_cols, &rows, false);
    }

    if diagrams {
        cutting_diagrams(&mut doc, list);
    }
    // the furniture drawn whole and exploded, numbered as the list, before it
    doc.pages.splice(0..0, views::pages(list, title));
    doc.number(title);
    assemble(&doc.pages)
}

/// What to order from Blum (`blum::purchase`), reference, product, quantity.
fn blum_page(doc: &mut Doc, list: &Value) {
    let none = vec![];
    let lines = list["blum"].as_array().unwrap_or(&none);
    if lines.is_empty() {
        return;
    }
    // after the hardware, on the same page when it has room: a heading, not a page of its own
    doc.heading("Achats Blum", "");
    let rows: Vec<Vec<String>> = (lines.iter())
        .map(|l| {
            let product = l["product"].as_str().unwrap_or("");
            let reference = l["ref"].as_str().unwrap_or("");
            let length = (reference.strip_prefix("760H"))
                .and_then(|r| r.strip_suffix("0S"))
                .map_or(String::new(), |nl| format!(", {nl} mm"));
            let text = match l["kind"].as_str().unwrap_or("") {
                "hinge" if product.ends_with("half overlay") => {
                    "Charnière CLIP top BLUMOTION 110°, demi-applique".to_string()
                }
                "hinge" => "Charnière CLIP top BLUMOTION 110°, applique".to_string(),
                "plate" => "Embase CLIP en croix 0 mm, à visser".to_string(),
                "slide" => format!("Coulisses MOVENTO BLUMOTION S 40 kg{length}, la paire"),
                "lock" => "Blocages MOVENTO gauche et droite, la paire".to_string(),
                "lift" => "Relevage AVENTOS HK top, PF 420 à 1610, la paire".to_string(),
                _ => product.to_string(),
            };
            let reference = match reference {
                "760H" => "760H (longueur à choisir)".to_string(),
                r => r.to_string(),
            };
            vec![String::new(), shown(&l["qty"]), reference, text]
        })
        .collect();
    let cols = [
        ("ACHETÉ", M + 4.0, false, false),
        ("QTÉ", M + 62.0, true, false),
        ("RÉFÉRENCE", M + 76.0, false, false),
        ("DÉSIGNATION", M + 190.0, false, false),
    ];
    doc.table(&cols, &rows, true);
    doc.y -= 10.0;
    let notes = [
        "Comptées d'après les pièces de la fiche et les noms des corps : charnière (boîtier et",
        "embase comptent pour une), coulisse ou blum (gauche et droite pour une paire), aventos,",
        "compas ou relevage. La force du relevage dépend du poids de la porte : la vérifier avec",
        "le configurateur Blum. Références à confirmer chez le revendeur.",
    ];
    for note in notes {
        doc.room(13.0);
        doc.text(M, doc.y - 10.0, 9.0, false, GREY, note);
        doc.y -= 13.0;
    }
}

const OFFCUT: f64 = 0.78;

/// From a new page: per material and thickness, a legend of its parts numbered as in the
/// whole list, then each sheet drawn to the page's width, parts white with their number and
/// size, offcuts grey, the trim dashed.
fn cutting_diagrams(doc: &mut Doc, list: &Value) {
    let none = vec![];
    let units = list["units"].as_str().unwrap_or("mm");
    let parts = list["parts"].as_array().unwrap_or(&none);
    let layouts = list["layouts"].as_array().unwrap_or(&none);
    if layouts.is_empty() {
        return;
    }
    // A part's number is its row in the list, so equal parts share it.
    let row = |p: &Value| {
        p["row"]
            .as_u64()
            .map(|i| i as usize)
            .filter(|&i| i < parts.len())
    };
    let size = |row: &Value| format!("{} × {}", fr::num(&row["length"]), fr::num(&row["width"]));
    doc.pages.push(Vec::new());
    doc.y = H - M - 4.0;
    doc.text(M, doc.y - 18.0, 18.0, true, INK, "Plans de découpe");
    doc.y -= 30.0;
    let legend = [
        ("N°", M + 22.0, true, true),
        ("QTÉ", M + 52.0, true, false),
        ("LONGUEUR", M + 110.0, true, true),
        ("LARGEUR", M + 160.0, true, true),
        ("PIÈCES", M + 180.0, false, false),
    ];
    let mut next = 0;
    for group in list["sheets"].as_array().unwrap_or(&none) {
        let n = group["sheets"].as_u64().unwrap_or(0) as usize;
        let sheets = &layouts[next.min(layouts.len())..(next + n).min(layouts.len())];
        next += n;
        if sheets.is_empty() {
            continue;
        }
        let material = match group["material"].as_str().unwrap_or("") {
            "" => "Sans matériau".to_string(),
            m => fr::material(m),
        };
        let title = format!("{material} — {} {units}", fr::num(&group["thickness"]));
        let word = fr::plural(n as f64, "panneau", "panneaux");
        let mut rows: Vec<usize> = (sheets.iter())
            .flat_map(|l| l["parts"].as_array().unwrap_or(&none))
            .filter_map(row)
            .collect();
        rows.sort();
        rows.dedup();
        let rows: Vec<Vec<String>> = (rows.iter())
            .map(|&i| {
                let row = &parts[i];
                let names = row["parts"].as_array().unwrap_or(&none);
                let names: Vec<&str> = names.iter().filter_map(Value::as_str).collect();
                vec![
                    (i + 1).to_string(),
                    shown(&row["qty"]),
                    fr::num(&row["length"]),
                    fr::num(&row["width"]),
                    names.join(", "),
                ]
            })
            .collect();
        // The heading, its legend and the first sheet on one page: a legend is not left at the
        // foot of a page with its sheets on the next. At most a page under the title, so that
        // the title's own page is not left empty when they need a whole page.
        let ratio = |s: &Value| {
            let (l, w) = (s["size"][0].as_f64(), s["size"][1].as_f64());
            match (l, w) {
                (Some(l), Some(w)) if l > 0.0 => w / l,
                _ => 0.5,
            }
        };
        let first = ratio(&sheets[0]) * (W - 2.0 * M);
        let together = 38.0 + table_height(&legend, &rows) + first + 34.0;
        doc.room(together.min(H - 2.0 * M - 34.0));
        doc.heading(&title, &format!("({n} {word}, cotes en {units})"));
        doc.table(&legend, &rows, false);

        for (k, sheet) in sheets.iter().enumerate() {
            let (sl, sw) = (
                sheet["size"][0].as_f64().unwrap_or(2440.0),
                sheet["size"][1].as_f64().unwrap_or(1220.0),
            );
            let scale = (W - 2.0 * M) / sl;
            let dh = sw * scale;
            doc.room(dh + 34.0);
            doc.y -= 18.0;
            let head = format!("{title}   ·   panneau {} sur {n}", k + 1);
            doc.text(M, doc.y, 9.5, true, INK, &head);
            let note = format!(
                "{} × {} mm, rendement {} %",
                fr::num(&sheet["size"][0]),
                fr::num(&sheet["size"][1]),
                fr::num(&sheet["yield_pct"])
            );
            doc.text(W - M - width(&note, 8.5), doc.y, 8.5, false, GREY, &note);
            doc.y -= 6.0 + dh;
            let (x0, y0) = (M, doc.y);
            doc.raw(&format!(
                "{OFFCUT} g {INK} G 1 w {x0:.2} {y0:.2} {:.2} {dh:.2} re B\n",
                W - 2.0 * M
            ));
            let trim = list["trim_mm"].as_f64().unwrap_or(0.0) * scale;
            if trim > 0.0 {
                doc.raw(&format!(
                    "{GREY} G 0.4 w [2 2] 0 d {:.2} {:.2} {:.2} {:.2} re S [] 0 d\n",
                    x0 + trim,
                    y0 + trim,
                    W - 2.0 * M - 2.0 * trim,
                    dh - 2.0 * trim
                ));
            }
            for p in sheet["parts"].as_array().unwrap_or(&none) {
                let at = |key: &str| p[key].as_f64().unwrap_or(0.0) * scale;
                let (x, y, w, h) = (x0 + at("x"), y0 + at("y"), at("w"), at("h"));
                // An L board's real outline (its open corner is not laid out on), the label
                // on its bigger leg.
                let corner = crate::dxf::corner(p).map(|c| c.map(|v| v * scale));
                let points = crate::dxf::part_outline(x, y, w, h, corner);
                let path: Vec<String> = (points.iter().enumerate())
                    .map(|(k, (px, py))| {
                        format!("{px:.2} {py:.2} {}", if k == 0 { "m" } else { "l" })
                    })
                    .collect();
                doc.raw(&format!("1 g {INK} G 0.6 w {} h B\n", path.join(" ")));
                let (w, h) = match corner {
                    Some([cx, cy]) if w * (h - cy) >= (w - cx) * h => (w, h - cy),
                    Some([cx, _]) => (w - cx, h),
                    None => (w, h),
                };
                let Some(i) = row(p) else {
                    continue;
                };
                let (label, dims) = ((i + 1).to_string(), size(&parts[i]));
                let (cx, cy) = (x + w / 2.0, y + h / 2.0);
                let lw = width(&label, 11.0) * 1.06;
                let one = format!("{label}  {dims}");
                if h >= 26.0 && w >= lw.max(width(&dims, 8.0)) + 4.0 {
                    doc.text(cx - lw / 2.0, cy + 1.0, 11.0, true, INK, &label);
                    let dx = cx - width(&dims, 8.0) / 2.0;
                    doc.text(dx, cy - 9.0, 8.0, false, INK, &dims);
                } else if h >= 10.0 && w >= width(&one, 7.5) * 1.03 + 4.0 {
                    let x = cx - width(&one, 7.5) * 1.03 / 2.0;
                    doc.text(x, cy - 2.7, 7.5, true, INK, &label);
                    let dx = x + width(&format!("{label}  "), 7.5) * 1.06;
                    doc.text(dx, cy - 2.7, 7.5, false, INK, &dims);
                } else if w >= 22.0 && h >= lw.max(width(&dims, 8.0)) + 6.0 {
                    // a tall narrow strip: its number and sizes read upwards, side by side
                    let up = |x: f64, y: f64, size: f64, bold: bool, t: &str| {
                        let font = if bold { 2 } else { 1 };
                        let mut ops =
                            format!("BT /F{font} {size} Tf {INK} g 0 1 -1 0 {x:.1} {y:.1} Tm (")
                                .into_bytes();
                        ops.extend(escaped(t));
                        ops.extend(b") Tj ET\n");
                        ops
                    };
                    let ops = [
                        up(cx - 1.0, cy - lw / 2.0, 11.0, true, &label),
                        up(cx + 9.0, cy - width(&dims, 8.0) / 2.0, 8.0, false, &dims),
                    ]
                    .concat();
                    if let Some(page) = doc.pages.last_mut() {
                        page.extend(ops);
                    }
                } else if h >= 7.0 && w >= width(&label, 6.5) * 1.06 + 2.0 {
                    let x = cx - width(&label, 6.5) * 1.06 / 2.0;
                    doc.text(x, cy - 2.2, 6.5, true, INK, &label);
                }
            }
            doc.y -= 10.0;
        }
    }
}

/// The PDF file around the pages' operators: catalog, page tree, the two fonts, then a page
/// and its content stream for each page, and the table of where each object starts.
fn assemble(pages: &[Vec<u8>]) -> Vec<u8> {
    let font = |name: &str| {
        format!("<< /Type /Font /Subtype /Type1 /BaseFont /{name} /Encoding /WinAnsiEncoding >>")
            .into_bytes()
    };
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", 5 + 2 * i))
        .collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!(
            "<< /Type /Pages /Count {} /Kids [{}] >>",
            pages.len(),
            kids.join(" ")
        )
        .into_bytes(),
        font("Helvetica"),
        font("Helvetica-Bold"),
    ];
    for (i, ops) in pages.iter().enumerate() {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] \
                 /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                6 + 2 * i
            )
            .into_bytes(),
        );
        let mut stream = format!("<< /Length {} >>\nstream\n", ops.len()).into_bytes();
        stream.extend(ops);
        stream.extend(b"\nendstream");
        objects.push(stream);
    }
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(object);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    let size = objects.len() + 1;
    out.extend(format!("xref\n0 {size}\n0000000000 65535 f \n").bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    out.extend(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").bytes(),
    );
    out
}

#[cfg(test)]
mod tests;
