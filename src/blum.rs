//! What to order from Blum, for the PDF's purchase page: the hinges and slides the plugin made
//! (`cutlist::hardware`), and the user's own bodies named as Blum hardware (`charniere-...`,
//! `coulisse-...`, `aventos-...`), each with its Blum reference.
//!
//! ponytail: the references are Blum's standard ones (CLIP top BLUMOTION 110°, MOVENTO 760H
//! 40 kg, AVENTOS HK top); the lift's strength depends on the flap's weight, so the page tells
//! to check it with Blum's configurator.

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The hinge on a full overlay door, and on a door covering half of a divider.
const HINGE: &str = "71B3550";
const HINGE_HALF: &str = "71B3650";
/// The cruciform mounting plate, 0 mm, screwed on.
const PLATE: &str = "173L6100";
/// A drawer's locking devices, left and right.
const LOCK: &str = "T51.7601";
/// The lift mechanism, a pair for one flap.
const LIFT: &str = "22K2300";
/// MOVENTO's nominal lengths in mm: a runner of `760H<NL>0S` is `NL` mm long.
const LENGTHS: [u32; 11] = [270, 300, 320, 350, 380, 400, 420, 450, 500, 550, 600];

/// The words a user's body is named by, accents and case aside.
const HINGE_WORDS: [&str; 2] = ["charniere", "hinge"];
const SLIDE_WORDS: [&str; 5] = ["coulisse", "glissiere", "movento", "tandem", "blum"];
const LIFT_WORDS: [&str; 4] = ["aventos", "compas", "relevage", "verin"];

/// A name in lower case without its accents, so that `Charnière` is `charniere`.
fn folded(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            _ => c,
        })
        .collect()
}

/// The name without one of `ends` at its end (after a `-`, `_` or space), so that the two
/// bodies of one hinge, or the two runners of one drawer, share it.
fn stem<'a>(name: &'a str, ends: &[&str]) -> &'a str {
    for end in ends {
        for sep in ['-', '_', ' '] {
            if let Some(head) = name.strip_suffix(&format!("{sep}{end}")) {
                return head;
            }
        }
    }
    name
}

/// The MOVENTO runner for a drawer side `length` mm long: the longest that fits it.
fn runner(length: f64) -> String {
    let fits = LENGTHS
        .iter()
        .rev()
        .find(|&&nl| f64::from(nl) <= length + 0.5);
    // Shorter than the shortest runner: no reference fits, the length is left to choose.
    fits.map_or_else(|| "760H".to_string(), |nl| format!("760H{nl}0S"))
}

/// The length a slide item of `cutlist::hardware` names (`Drawer slide, full extension, 450
/// mm, pair`), in mm; none in inches or without one.
fn item_length(item: &str) -> Option<f64> {
    item.split(", ")
        .find_map(|part| part.strip_suffix(" mm")?.parse::<f64>().ok())
}

/// A body's longest side, from `inspect.measure`'s box.
fn longest(body: &Value) -> f64 {
    (0..3)
        .filter_map(|i| {
            let max = body["bbox"]["max"][i].as_f64()?;
            let min = body["bbox"]["min"][i].as_f64()?;
            Some(max - min)
        })
        .fold(0.0, f64::max)
}

/// What to order: `{ref, kind, product, qty}` per reference, `kind` one of `hinge`, `plate`,
/// `slide`, `lock` and `lift`, in that order. `hardware` is `cutlist::hardware`'s reply,
/// `measure` every body of the design, `theirs` the names of the user's own bodies.
pub fn purchase(hardware: &Value, measure: &Value, theirs: &[&str]) -> Value {
    let mut lines: BTreeMap<(u8, String), (&str, String, u64)> = BTreeMap::new();
    let mut add = |order: u8, reference: String, kind: &'static str, product: &str, qty: u64| {
        if qty == 0 {
            return;
        }
        let line = lines
            .entry((order, reference))
            .or_insert((kind, product.into(), 0));
        line.2 += qty;
    };
    let hinge = "CLIP top BLUMOTION 110°";
    let plate = "CLIP cruciform mounting plate 0 mm";
    let slide = "MOVENTO BLUMOTION S 40 kg";
    // the plugin's own hinges and slides
    for item in hardware.as_array().into_iter().flatten() {
        let (name, qty) = (
            item["item"].as_str().unwrap_or(""),
            item["qty"].as_u64().unwrap_or(0),
        );
        if name == "Hinge, cup" {
            add(0, HINGE.into(), "hinge", hinge, qty);
            add(2, PLATE.into(), "plate", plate, qty);
        } else if name == "Hinge, cup, half overlay" {
            add(
                1,
                HINGE_HALF.into(),
                "hinge",
                &format!("{hinge}, half overlay"),
                qty,
            );
            add(2, PLATE.into(), "plate", plate, qty);
        } else if name.starts_with("Drawer slide") {
            let reference = item_length(name).map_or("760H".into(), runner);
            add(3, reference, "slide", slide, qty);
            add(4, LOCK.into(), "lock", "MOVENTO locking devices", qty);
        }
    }
    // the user's own bodies, by their names: one hinge per name without its `boitier` or
    // `embase`, one pair of runners per name without its side, one lift per flap
    let sides = ["g", "d", "gauche", "droite", "left", "right", "l", "r"];
    let (mut hinges, mut flaps) = (BTreeSet::new(), BTreeSet::new());
    let mut drawers: BTreeMap<String, f64> = BTreeMap::new();
    let bodies = measure["bodies"].as_array().into_iter().flatten();
    for body in bodies {
        let Some(name) = body["name"].as_str().filter(|n| theirs.contains(n)) else {
            continue;
        };
        let name = folded(name);
        let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
        if has(&HINGE_WORDS) {
            hinges.insert(stem(&name, &["boitier", "embase", "plate", "cup"]).to_string());
        } else if has(&LIFT_WORDS) {
            flaps.insert(stem(&name, &sides).to_string());
        } else if has(&SLIDE_WORDS) {
            let length = drawers
                .entry(stem(&name, &sides).to_string())
                .or_insert(0.0);
            *length = length.max(longest(body));
        }
    }
    let n = hinges.len() as u64;
    add(0, HINGE.into(), "hinge", hinge, n);
    add(2, PLATE.into(), "plate", plate, n);
    for length in drawers.values() {
        add(3, runner(*length), "slide", slide, 1);
        add(4, LOCK.into(), "lock", "MOVENTO locking devices", 1);
    }
    let lift = "AVENTOS HK top lift mechanism, PF 420-1610";
    add(5, LIFT.into(), "lift", lift, flaps.len() as u64);
    let list: Vec<Value> = (lines.into_iter())
        .map(|((_, reference), (kind, product, qty))| {
            json!({"ref": reference, "kind": kind, "product": product, "qty": qty})
        })
        .collect();
    json!(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(name: &str, length: f64) -> Value {
        json!({"name": name, "bbox": {"min": [0.0, 0.0, 0.0], "max": [12.0, length, 45.0]}})
    }

    /// The furniture of the laundry: ten hinges in two bodies each, a pair of runners, a lift.
    #[test]
    fn noms_de_l_utilisateur() {
        let mut bodies = vec![];
        for door in ["milieu", "sechoir", "dc", "haut", "abattant"] {
            for n in 1..=2 {
                for part in ["boitier", "embase"] {
                    bodies.push(body(&format!("charniere-{door}-{n}-{part}"), 40.0));
                }
            }
        }
        bodies.push(body("blum-3-g", 452.0));
        bodies.push(body("blum-3-d", 452.0));
        bodies.push(body("Compas haut G", 200.0));
        bodies.push(body("Compas haut D", 200.0));
        bodies.push(body("porte-milieu", 600.0));
        let names: Vec<String> = bodies
            .iter()
            .map(|b| b["name"].as_str().unwrap_or("").into())
            .collect();
        let theirs: Vec<&str> = names.iter().map(String::as_str).collect();
        let list = purchase(&json!([]), &json!({ "bodies": bodies }), &theirs);
        let qty = |r: &str| {
            list.as_array()
                .into_iter()
                .flatten()
                .find(|l| l["ref"] == r)
                .map(|l| l["qty"].clone())
        };
        assert_eq!(qty(HINGE), Some(json!(10)));
        assert_eq!(qty(PLATE), Some(json!(10)));
        assert_eq!(qty("760H4500S"), Some(json!(1)));
        assert_eq!(qty(LOCK), Some(json!(1)));
        assert_eq!(qty(LIFT), Some(json!(1)));
        assert_eq!(list.as_array().map(Vec::len), Some(5));
    }

    /// The plugin's own hinges and slides, and a body that is not the user's is not counted.
    #[test]
    fn quincaillerie_du_plugin() {
        let hardware = json!([
            {"item": "Hinge, cup", "qty": 4}, {"item": "Hinge, cup, half overlay", "qty": 2},
            {"item": "Drawer slide, full extension, 500 mm, pair", "qty": 3},
            {"item": "Drawer slide, pair", "qty": 1}, {"item": "Knob", "qty": 2}
        ]);
        let measure = json!({"bodies": [body("charniere-x", 40.0)]});
        let list = purchase(&hardware, &measure, &[]);
        let refs: Vec<(&str, u64)> = (list.as_array().into_iter().flatten())
            .map(|l| {
                (
                    l["ref"].as_str().unwrap_or(""),
                    l["qty"].as_u64().unwrap_or(0),
                )
            })
            .collect();
        assert_eq!(
            refs,
            [
                (HINGE, 4),
                (HINGE_HALF, 2),
                (PLATE, 6),
                ("760H", 1),
                ("760H5000S", 3),
                (LOCK, 4)
            ]
        );
    }

    #[test]
    fn longueur_de_coulisse() {
        assert_eq!(runner(452.0), "760H4500S");
        assert_eq!(runner(449.6), "760H4500S");
        assert_eq!(runner(449.0), "760H4200S");
        assert_eq!(runner(200.0), "760H");
        assert_eq!(runner(900.0), "760H6000S");
    }
}
