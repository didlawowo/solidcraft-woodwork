//! Woodwork settings: defaults kept in the design (`storage@0.1`) that the Cabinet and Corner
//! dialogs start from, through the dialog hook (`dialog@0.1`), and what is the same for the whole
//! design, which a new cabinet, the cut list and a worktop take (`design`).

use crate::{joint, kit};
use serde_json::{json, Map, Value};

/// The fields Settings keeps that the Cabinet and Corner dialogs show: the hook's defaults.
const FIELDS: [&str; 3] = ["material", "thickness", "reveal"];

/// The last decimal the hook shows a length with, in the dialog's unit: a value that comes back
/// is that much under the bound it was shown at, so it is taken as the bound (#323).
const SHOWN_DECIMAL: f64 = 1e-6;

/// What a setting is: a choice and its default, a length (kept in mm, shown and given in the
/// dialog's unit) or a number in mm in every unit, with its default and bounds in mm. A
/// length's bounds are what both units of its field allow (0.125 in to 50 mm for a board): a
/// default outside them makes the app drop the hook's whole reply. The dialog's field shows
/// its bounds in the design's unit, so its minimum is the least the setting allows in inches
/// (6 mm as 0.23 for the strip runners' thickness), or an inch design cannot set it (#323).
#[derive(Clone, Copy)]
enum Def {
    Choice(&'static str),
    Length(f64, f64, f64),
    Mm(f64, f64, f64),
}

/// Who takes a setting: only the Cabinet and Corner dialogs' hook, new box cabinets, new box and
/// corner cabinets, the cut list, a worktop, or nothing built (See-through boards).
#[derive(Clone, Copy, PartialEq)]
enum To {
    Hook,
    Box,
    Cabinets,
    Cutlist,
    Worktop,
    Nothing,
}

/// The settings with a default: key, the entry's field it fills (`""`: the same), what it is
/// and who takes it. The defaults are the dialogs' from before the fields moved here.
fn table() -> Vec<(&'static str, &'static str, Def, To)> {
    use Def::*;
    use To::*;
    let mut all = vec![
        ("thickness", "", Length(18.0, 3.175, 50.0), Hook),
        ("reveal", "", Mm(2.0, 0.5, 6.0), Hook),
        // the Cabinet dialog's defaults, so Settings starts at them (not Keep) when none is stored
        ("material", "", Choice("Birch plywood"), Hook),
        ("handles", "", Choice("none"), Cabinets),
        // `handles` is the drawer fronts' (Drawers settings), these the doors' (Doors)
        ("door_handles", "", Choice("none"), Cabinets),
        ("joints", "", Choice("dowels"), Cabinets),
        ("finger_bottom", "", Choice("no"), Cabinets),
        ("joints_inner", "", Choice("dowels"), Box),
        ("biscuit", "", Choice("20"), Cabinets),
        ("pocket_face", "", Choice("outside"), Cabinets),
        ("hardware_models", "", Choice("on"), Cabinets),
        ("hinge_angle", "", Choice("110"), Cabinets),
        ("slide_type", "", Choice("full"), Box),
        ("slide_position", "", Choice("middle"), Box),
        ("drawer_joints", "", Choice("none"), Box),
        ("drawer_front", "", Choice("separate"), Box),
        ("fastener_models", "", Choice("off"), Cabinets),
        ("back", "", Choice("groove"), Box),
        ("back_thickness", "", Length(6.0, 3.175, 50.0), Box),
        ("drawer_thickness", "", Length(12.0, 10.0, 25.0), Box),
        ("drawer_bottom", "", Length(6.0, 3.175, 19.0), Box),
        ("drawer_side_height", "", Length(0.0, 0.0, 1000.0), Box),
        ("drawer_back_height", "", Length(0.0, 0.0, 1000.0), Box),
        ("tab_width", "", Length(120.0, 40.0, 600.0), Box),
        ("strip_thickness", "", Length(12.0, 6.0, 30.0), Box),
        ("strip_height", "", Length(18.0, 10.0, 60.0), Box),
        ("runner_pitch", "", Length(0.0, 0.0, 300.0), Box),
        ("false_back", "", Length(120.0, 0.0, 1000.0), Box),
        ("sled_bottom", "", Length(18.0, 6.0, 40.0), Box),
        ("fronts", "", Choice("overlay"), Cabinets),
        ("double_dividers", "", Choice("no"), Box),
        ("handle_position", "", Choice("auto"), Cabinets),
        ("grip_gap", "", Length(20.0, 5.0, 50.0), Cabinets),
        ("front_style", "", Choice("flat"), Cabinets),
        ("groove_shape", "", Choice("square"), Cabinets),
        ("groove_spacing", "", Length(50.0, 10.0, 300.0), Cabinets),
        ("groove_depth", "", Length(3.0, 0.5, 10.0), Cabinets),
        ("frame_width", "", Length(60.0, 55.0, 150.0), Cabinets),
        ("panel_thickness", "", Length(6.0, 3.0, 25.0), Cabinets),
        // `plinth` is Cabinet's Yes or No (`design`)
        ("plinth", "", Length(100.0, 0.0, 500.0), Nothing),
        ("plinth_type", "", Choice("board"), Cabinets),
        ("plinth_setback", "", Length(50.0, 0.0, 200.0), Cabinets),
        ("labels", "", Choice("no"), Cabinets),
        ("cleat_height", "", Length(90.0, 3.175, 500.0), Cabinets),
        ("cleat_thickness", "", Length(18.0, 3.175, 50.0), Cabinets),
        ("banding", "", Choice("1"), Cutlist),
        ("cut_sizes", "size", Choice("finished"), Cutlist),
        ("sheet", "", Choice("2440x1220"), Cutlist),
        ("kerf", "", Mm(4.0, 0.0, 10.0), Cutlist),
        ("trim", "", Mm(3.0, 0.0, 50.0), Cutlist),
        // free text, `material = length x width; ...` (`cutlist::sheet_sizes`): a sheet per
        // material, the others on `sheet`
        (
            "sheets",
            "",
            Choice(crate::cutlist::DEFAULT_SHEETS),
            Cutlist,
        ),
        // free text, `material = 19; material = 10, 19; ...` (`cutlist::thicknesses`): the
        // thicknesses the shop works each material in; left empty, the generic rule
        (
            "thicknesses",
            "",
            Choice(crate::cutlist::DEFAULT_THICKNESSES),
            Cutlist,
        ),
        // free text, `name = price; ...` (`cost::prices`): a choice of no fixed values
        ("prices", "", Choice(""), Cutlist),
        // free text, `material; material thickness; part; ...` (`cutlist::supplied_keys`): the
        // boards the user makes or has, listed but not bought
        ("supplied", "", Choice(""), Cutlist),
        // free text, the same: the boards the user cuts by hand from solid timber, listed apart
        // with their rough size (`cutlist::MANUAL`), over the finished one by these
        ("manual", "", Choice(""), Cutlist),
        ("manual_length", "", Mm(20.0, 0.0, 200.0), Cutlist),
        ("manual_margin", "", Mm(3.0, 0.0, 20.0), Cutlist),
        // No section's since #397 (General's material, the cut list's worktop fields): what an
        // older design stored still starts the Cabinet and Worktop dialogs (`worktop_fields`)
        // and fills a script's worktop.
        ("worktop_material", "material", Choice("Oak"), Worktop),
        (
            "worktop_thickness",
            "thickness",
            Length(38.0, 3.175, 200.0),
            Worktop,
        ),
        // the worktop stock an island top is split to fit (#295); sheet materials go by `sheet`
        (
            "worktop_stock_depth",
            "stock_depth",
            Length(610.0, 100.0, 3000.0),
            Worktop,
        ),
        (
            "worktop_stock_length",
            "stock_length",
            Length(3000.0, 300.0, 10000.0),
            Worktop,
        ),
        // no cabinet's: our board materials' opacity (`material::see_through`)
        ("see_through", "", Choice("off"), Nothing),
        ("camera", "", Choice("fit"), Nothing),
        // the unit Settings' sizes are given in, set in General and used by the other sections
        ("units", "", Choice("mm"), Nothing),
    ];
    for (key, mm) in joint::SIZES {
        let (low, high) = joint::range(key);
        all.push((key, "", Length(mm, low, high), Cabinets));
    }
    all
}

fn def(key: &str) -> Option<Def> {
    table().into_iter().find(|s| s.0 == key).map(|s| s.2)
}

/// A number's bounds in mm, and whether it is shown in the dialog's unit.
fn bounds(key: &str) -> Option<(f64, f64, bool)> {
    match def(key)? {
        Def::Length(_, low, high) => Some((low, high, true)),
        Def::Mm(_, low, high) => Some((low, high, false)),
        Def::Choice(_) => None,
    }
}

/// The default of a setting that has one.
fn default(key: &str) -> Option<Value> {
    Some(match def(key)? {
        Def::Choice(c) => json!(c),
        Def::Length(mm, ..) | Def::Mm(mm, ..) => json!(mm),
    })
}

/// Every field Settings keeps.
fn kept() -> Vec<&'static str> {
    table().into_iter().map(|s| s.0).collect()
}

/// The `storage.patch` merge patch for the Settings dialog's values: only the fields that were
/// set (empty or `keep` leaves the stored value), lengths in mm. A value the same as the
/// stored one, or the default when none is, is left out: the hook fills omitted keys.
pub fn patch(params: &Value, stored: &Value) -> Result<Value, String> {
    // a dialog without Units (a section other than General) gives its sizes in the stored one
    let units = params["units"].as_str();
    let units = units.or(stored["document"]["settings"]["units"].as_str());
    let unit = if units == Some("in") { 25.4 } else { 1.0 };
    let mut set = Map::new();
    for key in kept() {
        let value = &params[key];
        if value.is_null() || value == "keep" {
            continue;
        }
        let value = match bounds(key) {
            Some((min, max, scaled)) => {
                let v = value.as_f64().ok_or(format!("`{key}` must be a number"))?;
                let scale = if scaled { unit } else { 1.0 };
                let mm = (v * scale * 1e6).round() / 1e6;
                // The hook shows the length with six decimals in the dialog's unit, so the value
                // that comes back is a hair under the bound it was shown at: it is taken as the
                // bound, and the user can save the dialog as it is (#323). A value further under
                // it is still refused: the bound is what the setting allows.
                let tolerance = SHOWN_DECIMAL * scale;
                let mm = if mm < min && min - mm <= tolerance {
                    min
                } else if mm > max && mm - max <= tolerance {
                    max
                } else {
                    mm
                };
                if !(min..=max).contains(&mm) {
                    return Err(format!("`{key}` must be {min} to {max} mm"));
                }
                // A pitch just over 0 has no room for a groove and a box at once (#259); the
                // field's own bounds start at 0 (off), so the gap is refused here, the field's
                // name first, as the bounds' messages have it, so the hint lands on it.
                if key == "runner_pitch" && mm > 0.0 && mm < 32.0 {
                    return Err("`runner_pitch` must be 0 (off) or 32 mm or more".into());
                }
                json!(mm)
            }
            None => value.clone(),
        };
        let was = &stored["document"]["settings"][key];
        let was = if was.is_null() {
            default(key)
        } else {
            Some(was.clone())
        };
        let same = match (&was, value.as_f64()) {
            // 1e-3 mm: an inch value shown with 6 decimals comes back off by a little
            (Some(was), Some(mm)) => was.as_f64().is_some_and(|was| (was - mm).abs() < 1e-3),
            (Some(was), None) => *was == value,
            _ => false,
        };
        if !same {
            set.insert(key.into(), value);
        }
    }
    Ok(json!({ "settings": set }))
}

/// Whether a run ends by framing the result (`view.fit`): unless Camera is stored as `leave`.
pub fn fits(stored: &Value) -> bool {
    stored["document"]["settings"]["camera"] != "leave"
}

/// A stored setting within its bounds, else its default, in mm.
fn mm(settings: &Value, key: &str) -> f64 {
    let Some((low, high, _)) = bounds(key) else {
        return 0.0;
    };
    let stored = settings[key].as_f64().filter(|v| (low..=high).contains(v));
    stored
        .or(default(key).and_then(|d| d.as_f64()))
        .unwrap_or(0.0)
}

fn rounded(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// Fills the `params` of a new box or corner cabinet (`entry` cabinet or corner), the cut list
/// or a worktop with what Woodwork settings keep for the whole design, from `storage.get`'s
/// reply, or the defaults, lengths in its `units`: they are no field of its dialog, and so a
/// cabinet remembers them for Edit. A corner cabinet has nothing inside to join, no drawers, no
/// back choice and no dado (it takes the default instead). Cabinet's Plinth Yes takes the
/// height from here, No none. A key already given is kept: the dialogs have none, but the
/// unit tests and a worktop's remembered values give them.
pub fn design(entry: &str, params: &mut Value, stored: &Value) {
    let settings = &stored["document"]["settings"];
    let unit = if params["units"] == "in" { 25.4 } else { 1.0 };
    let takes = |to: To| match entry {
        "cabinet" => matches!(to, To::Box | To::Cabinets),
        "corner" => to == To::Cabinets,
        "cutlist" => to == To::Cutlist,
        "worktop" => to == To::Worktop,
        _ => false,
    };
    if matches!(entry, "cabinet" | "corner") {
        let plinth = match &params["plinth"] {
            Value::String(no) if no == "no" => Some(0.0),
            Value::Number(_) => None,
            _ => Some(rounded(mm(settings, "plinth") / unit)),
        };
        if let Some(plinth) = plinth {
            params["plinth"] = json!(plinth);
        }
    }
    for (key, field, def, to) in table() {
        let field = if field.is_empty() { key } else { field };
        // a free text left empty in the run (the cut list's Sheet size by material and Prices)
        // keeps what the settings say, as the field says it does
        let blank = |v: &Value| v == "" && (matches!(def, Def::Choice("")) || key == "sheets");
        if !takes(to) || params.get(field).is_some_and(|v| !blank(v)) {
            continue;
        }
        params[field] = match def {
            Def::Choice(default) => {
                let v = match settings[key].as_str() {
                    Some("dado") if entry == "corner" => default,
                    Some(v) => v,
                    None => default,
                };
                match key {
                    "labels" | "finger_bottom" | "double_dividers" => json!(v == "yes"),
                    _ => json!(v),
                }
            }
            Def::Length(..) => json!(rounded(mm(settings, key) / unit)),
            Def::Mm(..) => json!(mm(settings, key)),
        };
    }
}

/// Edit's Plinth (`keep`, `yes`, `no`) as the plinth height `edit::merge` takes: No is 0; Yes
/// keeps a plinth the cabinet has (its parameter, from `document.inspect`'s `design`) and gives
/// one without the height and type of Woodwork settings; Keep leaves it.
pub fn edit_plinth(changes: &Value, remembered: &Value, design: &Value, stored: &Value) -> Value {
    let mut changes = changes.clone();
    let ask = changes["plinth"].as_str().map(String::from);
    if let Some(all) = changes.as_object_mut() {
        all.remove("plinth");
    }
    match ask.as_deref() {
        Some("no") => changes["plinth"] = json!(0),
        Some("yes") => {
            let p = &remembered["params"];
            let id = format!(
                "{}_plinth",
                kit::prefix(p["name"].as_str().unwrap_or_default())
            );
            let all = design["params"].as_array().into_iter().flatten();
            let found = all.into_iter().find(|q| q["name"] == id.as_str());
            if found.and_then(|q| q["value"].as_f64()).unwrap_or(0.0) <= 0.0 {
                let settings = &stored["document"]["settings"];
                let unit = if p["units"] == "in" { 25.4 } else { 1.0 };
                changes["plinth"] = json!(rounded(mm(settings, "plinth") / unit));
                if changes["plinth_type"].as_str().is_none_or(|t| t == "keep") {
                    let kind = settings["plinth_type"].as_str().unwrap_or("board");
                    changes["plinth_type"] = json!(kind);
                }
            }
        }
        _ => {}
    }
    changes
}

/// The per-cabinet fields that Settings also gives a default (Plinth's Yes or No through its
/// height). A cabinet whose value is not the default it was built with chose its own, which
/// Apply settings keeps; one that has that default follows the settings.
pub const PER_CABINET: [&str; 9] = [
    "handles",
    "door_handles",
    "front_style",
    "fronts",
    "back",
    "plinth",
    "plinth_type",
    "handle_position",
    "labels",
];

/// What the `PER_CABINET` fields of a cabinet made now with `stored` would be, as its params
/// hold them (labels a flag, the plinth a height).
/// A cabinet remembers it as `_defaults` (`lib.rs`), so Apply settings knows later which of its
/// values were the defaults then.
pub fn defaults(entry: &str, units: &Value, stored: &Value) -> Value {
    let mut fresh = json!({"units": units});
    design(entry, &mut fresh, stored);
    let mut out = Map::new();
    for key in PER_CABINET {
        if let Some(v) = fresh.get(key) {
            out.insert(key.into(), v.clone());
        }
    }
    Value::Object(out)
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            (a.as_f64().unwrap_or(0.0) - b.as_f64().unwrap_or(0.0)).abs() < 1e-6
        }
        (a, b) => a == b,
    }
}

/// Woodwork settings hold now, for Apply settings; `None` when it already has them.
/// The design-wide settings, stored or default, and the dialogs' defaults (material, thickness,
/// reveal) only when stored. A `PER_CABINET` field follows the settings only when the cabinet
/// still has the default it was made with (`_defaults`, else the built-in ones for a cabinet
/// made before 0.5.0): a value of its own is kept. Plinth by Yes or No: a cabinet without one
/// where the default had one keeps none; one with a plinth takes the settings' height and
/// set-back. A value the same as the old default counts as following it, even when it was set by
/// hand. Only what the cabinet's `entry` takes (a corner has no drawers, no inside joinery, no
/// back choice). With the params (their `_defaults` now the settings'), the fields that change.
/// A cabinet `on_base` (a base, #281) without a plinth never gets one.
pub fn apply(
    entry: &str,
    params: &Value,
    stored: &Value,
    on_base: bool,
) -> Option<(Value, Vec<String>)> {
    let settings = &stored["document"]["settings"];
    let before = match params.get("_defaults") {
        Some(d) if d.is_object() => d.clone(),
        _ => defaults(entry, &params["units"], &json!({})),
    };
    let now = defaults(entry, &params["units"], stored);
    let mut wanted = json!({"units": params["units"]});
    if settings["material"].is_string() {
        wanted["material"] = settings["material"].clone();
    }
    for (key, field, def, to) in table() {
        let field = if field.is_empty() { key } else { field };
        if to == To::Hook && settings[key].is_number() {
            wanted[field] = match def {
                Def::Length(..) => json!(rounded(mm(settings, key) / unit(params))),
                _ => json!(mm(settings, key)),
            };
        }
    }
    let on = |v: &Value| v.as_f64().unwrap_or(0.0) > 0.0;
    let has_plinth = on(&params["plinth"]);
    for key in PER_CABINET {
        let follows = match key {
            "plinth" => has_plinth == on(&before["plinth"]) && (has_plinth || !on_base),
            _ => params
                .get(key)
                .is_none_or(|v| before.get(key).is_some_and(|b| same(v, b))),
        };
        let value = match (key, follows) {
            ("plinth", false) if has_plinth && on(&now["plinth"]) => Some(&now["plinth"]),
            // (a default that did not change leaves the value as it is, even when absent)
            (_, true)
                if !before
                    .get(key)
                    .zip(now.get(key))
                    .is_some_and(|(b, n)| same(b, n)) =>
            {
                now.get(key)
            }
            _ => None,
        };
        if let Some(v) = value.or(params.get(key)) {
            wanted[key] = v.clone();
        }
    }
    // On a base none at all (#281), also one made before the base dropped plinths: built with
    // one, its sides change (a line along them reads another edge) and the base builds it again.
    if on_base {
        wanted["plinth"] = json!(0);
    }
    // a cabinet left without a plinth keeps its type and set-back as they are
    if !on(&wanted["plinth"]) {
        for key in ["plinth_type", "plinth_setback"] {
            if let Some(v) = params.get(key) {
                wanted[key] = v.clone();
            }
        }
    }
    design(entry, &mut wanted, stored);
    // The runners' grid (#259) is for a cabinet without doors on dado runners (`input`'s rule):
    // another one cannot take the pitch, and writing it would list it as changed and build it
    // again on every Apply settings. Doors are the cabinet's own; the slide type the settings'.
    if on(&params["doors"]) || wanted["slide_type"] != "wood" {
        if let Some(all) = wanted.as_object_mut() {
            all.remove("runner_pitch");
        }
    }
    let mut out = params.clone();
    let mut changed = Vec::new();
    for (key, value) in wanted.as_object().into_iter().flatten() {
        // The finger width is a mode: 0 is as wide as the boards are thick, a number a
        // width of its own (#333). The two are different choices, though the same width
        // today, so they are compared as the modes they are and not as widths (`edit::merge`
        // reads the mode from the design parameter's expression).
        let differs = match key.as_str() {
            "finger_width" => !crate::edit::same(&out[key.as_str()], value),
            // A cabinet made before the runners' grid (#259) has no `runner_pitch`, read as 0
            // (`cabinet::input`): the setting 0 leaves it unchanged, not built again.
            "runner_pitch" => !same(&out.get(key.as_str()).cloned().unwrap_or(json!(0)), value),
            _ => !same(&out[key.as_str()], value),
        };
        if differs {
            out[key.as_str()] = value.clone();
            changed.push(key.clone());
        }
    }
    out["_defaults"] = now;
    (!changed.is_empty()).then_some((out, changed))
}

fn unit(params: &Value) -> f64 {
    if params["units"] == "in" {
        25.4
    } else {
        1.0
    }
}

/// The Cabinet hook's reply for Match selected, from the dialog's `values` and
/// `document.inspect`'s reply with body names: Yes and shown when the picked board (the field,
/// else the design's selection) is a box or corner cabinet's, hidden otherwise.
pub fn matching(values: &Value, design: &Value) -> Value {
    let picked = crate::select::picked(values, design);
    let bodies = design["bodies"].as_array().into_iter().flatten();
    let names: Vec<&str> = bodies
        .filter_map(|b| b.as_str().or(b["name"].as_str()))
        .collect();
    let cabinet = (picked.first())
        .and_then(|b| crate::select::owner(design, b))
        .filter(|c| names.contains(&format!("{c} Side L").as_str()));
    match cabinet {
        Some(_) => json!({"default": "selected", "visible": true}),
        None => json!({"visible": false}),
    }
}

/// The sizes Match selected takes from the picked cabinet, as the Cabinet hook's patch for those
/// fields (greyed while it is on, `x-solidcraft-enabled-when`): its height, depth, thickness
/// (its parameters, in the dialog's unit) and plinth (Yes when it has one), with a hint naming
/// it. Nothing when no cabinet is picked. `design` as for `matching`.
pub fn matched_sizes(values: &Value, design: &Value) -> Map<String, Value> {
    let mut reply = Map::new();
    let picked = crate::select::picked(values, design);
    let Some(cabinet) = picked.first().and_then(|b| crate::select::owner(design, b)) else {
        return reply;
    };
    let prefix = kit::prefix(cabinet);
    let param = |key: &str| {
        let all = design["params"].as_array().into_iter().flatten();
        let id = format!("{prefix}_{key}");
        all.into_iter()
            .find(|p| p["name"] == id.as_str())
            .and_then(|p| p["value"].as_f64())
    };
    let unit = if values["units"] == "in" { 25.4 } else { 1.0 };
    let hint = format!("Match selected takes it from {cabinet}");
    for key in ["height", "depth", "thickness"] {
        if let Some(mm) = param(key) {
            reply.insert(
                key.into(),
                json!({"default": rounded(mm / unit), "hint": hint}),
            );
        }
    }
    if let Some(mm) = param("plinth") {
        let plinth = if mm > 0.0 { "yes" } else { "no" };
        reply.insert("plinth".into(), json!({"default": plinth, "hint": hint}));
    }
    reply
}

/// Where the dialog shows a build's refusal `why` (`cabinet::checked`, `corner::checked`): the field
/// it is about, by its words, else Shape (the first field); `corner` for a corner cabinet, whose
/// doors are `corner_doors`. With the reason, capitalised, for the hint.
pub fn problem(why: &str, corner: bool) -> (&'static str, String) {
    let words = why.to_lowercase();
    let doors = if corner { "corner_doors" } else { "doors" };
    let field = [
        ("drawer front height", "drawer_height"),
        // the sled's (#393), before the generic words
        ("sled bottom", "sled_bottom"),
        // Woodwork settings' own fields
        ("back thickness", "back_thickness"),
        ("drawer box", "drawer_thickness"),
        ("front grooves", "groove_depth"),
        ("grip gap", "grip_gap"),
        ("glass drawer", "handles"),
        ("shaker", "frame_width"),
        ("cleat thickness", "cleat_thickness"),
        ("cleat", "cleat_height"),
        ("panels of", "thickness"),
        ("height is too small", "height"),
        ("width is too small", "width"),
        ("too low", "height"),
        ("too shallow", "depth"),
        ("too narrow", "width"),
        ("door_hinge", "door_hinge"),
        ("door", doors),
        ("drawer", "drawers"),
        ("divider", "dividers"),
        ("shelf pin", "shelf_pins"),
        ("shel", "shelves"),
        ("handle", "handles"),
        ("reveal", "reveal"),
        ("return", "return"),
        ("height", "height"),
        ("depth", "depth"),
        ("width", "width"),
        ("sizes", "width"),
        ("thickness", "thickness"),
        ("plinth", "plinth"),
        ("caster", "plinth"),
        ("cleat", "wall_mount"),
        ("rail", "wall_mount"),
        ("wall mount", "wall_mount"),
        ("name", "name"),
    ];
    let field = (field.iter())
        .find(|(w, _)| words.contains(w))
        .map_or("shape", |f| f.1);
    let mut why = why.to_string();
    if let Some(first) = why.get(..1) {
        why.replace_range(..1, &first.to_uppercase());
    }
    (field, why)
}

/// `problem`'s field as a Cabinet dialog field: a setting's (the cleat, the back's or the drawer
/// boxes' thickness) is no field there, and a reply naming one would be ignored whole.
pub fn on_cabinet(field: &'static str) -> &'static str {
    match field {
        "cleat_height" | "cleat_thickness" => "wall_mount",
        "back_thickness" | "drawer_thickness" | "sled_bottom" | "groove_depth" | "frame_width"
        | "grip_gap" => "shape",
        f => f,
    }
}

/// What a new cabinet would make of Woodwork settings changed by the dialog's `values`: the
/// first refusal of `patch` (a size out of bounds, on its field) or of the build's checks of a
/// standard cabinet with them (`cabinet::checked`), as the field it is about and the reason.
pub fn trouble(values: &Value, stored: &Value) -> Option<(String, String)> {
    let patched = match patch(values, stored) {
        Ok(p) => p,
        Err(why) => {
            let field = why.split('`').nth(1).unwrap_or("units").to_string();
            return Some((field, why));
        }
    };
    let mut after = stored["document"]["settings"].clone();
    if !after.is_object() {
        after = json!({});
    }
    for (k, v) in patched["settings"].as_object().into_iter().flatten() {
        after[k] = v.clone();
    }
    let mut p = json!({"plinth": "yes"});
    design("cabinet", &mut p, &json!({"document": {"settings": after}}));
    let why = crate::cabinet::checked(&p).err()?;
    let (field, why) = problem(&why, false);
    Some((field.to_string(), why))
}

/// The dialog hook's reply for `entry` with the dialog's `values`, from `storage.get`'s
/// reply: each stored setting as the field's default, lengths in the dialog's unit. The
/// Settings dialog gets every setting with a default, stored or the default, and no hint.
pub fn fields(entry: &str, values: &Value, stored: &Value) -> Value {
    let mut reply = Map::new();
    // Settings is a dialog per section (`settings-<section>`): the hook answers that section's
    // fields only, as a reply naming another field is ignored whole.
    let section = entry.strip_prefix("settings-");
    let own = entry == "settings" || section.is_some();
    if !own && !matches!(entry, "cabinet" | "corner") {
        return Value::Object(reply);
    }
    let mut settings = stored["document"]["settings"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    if own {
        settings.retain(|key, _| default(key).is_some());
        for (key, ..) in table() {
            if let Some(d) = default(key) {
                settings.entry(key).or_insert(d);
            }
        }
    } else {
        settings.retain(|key, _| FIELDS.contains(&key.as_str()));
    }
    // Settings' sizes are in Units, which only General (and the scripts' entry) has; the other
    // sections use the stored one, said in each size's hint
    let with_units = matches!(section, None | Some("general"));
    let stored_units = stored["document"]["settings"]["units"]
        .as_str()
        .unwrap_or("mm");
    let units = match with_units {
        true => values["units"].as_str().unwrap_or(stored_units),
        false => stored_units,
    };
    let unit = if units == "in" { 25.4 } else { 1.0 };
    for (key, value) in &settings {
        let value = match (bounds(key), value.as_f64()) {
            (Some((min, max, scaled)), Some(mm)) if (min..=max).contains(&mm) => {
                json!(rounded(mm / if scaled { unit } else { 1.0 }))
            }
            // stored before the bounds were checked
            (Some(_), _) => continue,
            _ => value.clone(),
        };
        let field = if own && !with_units && bounds(key).is_some_and(|b| b.2) {
            let name = if units == "in" { "inches" } else { "mm" };
            json!({ "default": value, "hint": format!("In {name}, as set in General") })
        } else if own {
            json!({ "default": value })
        } else {
            json!({"default": value, "hint": "From Woodwork settings"})
        };
        reply.insert(key.clone(), field);
    }
    if let Some(section) = section {
        let keys = SECTIONS
            .iter()
            .find(|s| s.0 == section)
            .map_or(&[][..], |s| s.1);
        reply.retain(|key, _| keys.contains(&key.as_str()));
        // Finger-joint the bottom too only matters over a board or notch plinth; Plinth type is
        // in another dialog, so the stored one decides (a schema condition can't name it).
        let plinth = stored["document"]["settings"]["plinth_type"].as_str();
        if section == "joinery" && matches!(plinth, Some("legs" | "casters")) {
            let field = reply.entry("finger_bottom").or_insert(json!({}));
            field["visible"] = json!(false);
        }
    }
    Value::Object(reply)
}

/// Panel thickness as Woodwork settings keep it, in mm (its default without one): a torsion
/// box's boards (#380), which no Cabinet dialog gives.
pub fn panel_thickness(stored: &Value) -> f64 {
    mm(&stored["document"]["settings"], "thickness")
}

/// The Worktop dialog's material, thickness and stock sizes (#397): what Woodwork settings stored
/// before they moved into it, else their defaults, in the dialog's `units`, as the hook's
/// defaults.
pub fn worktop_fields(values: &Value, stored: &Value) -> Value {
    let mut filled = json!({"units": values["units"].as_str().unwrap_or("mm")});
    design("worktop", &mut filled, stored);
    // a torsion box is sheet: its own default, as the dialog's (#380)
    let sheet = |m: &Value| crate::material::SHEETS.iter().any(|s| m == s);
    if values["construction"] == "torsion" && !sheet(&filled["material"]) {
        filled["material"] = json!("Birch plywood");
    }
    let mut reply = Map::new();
    for key in ["material", "thickness", "stock_depth", "stock_length"] {
        reply.insert(key.into(), json!({"default": filled[key]}));
    }
    Value::Object(reply)
}

/// Settings' sections, an entry each (`settings-<section>`, the same fields in the manifest).
/// The entry `settings` (no dialog, for scripts) takes them all, and Apply to.
pub const SECTIONS: [(&str, &[&str]); 8] = [
    (
        "general",
        &["units", "thickness", "back", "back_thickness", "labels"],
    ),
    (
        "fronts",
        &[
            "fronts",
            "reveal",
            "handle_position",
            "grip_gap",
            "front_style",
            "groove_shape",
            "groove_spacing",
            "groove_depth",
            "frame_width",
            "panel_thickness",
        ],
    ),
    ("doors", &["door_handles", "hinge_angle", "double_dividers"]),
    (
        "drawers",
        &[
            "handles",
            "drawer_thickness",
            "drawer_bottom",
            "drawer_side_height",
            "drawer_back_height",
            "tab_width",
            "drawer_joints",
            "drawer_front",
            "slide_type",
            "slide_position",
            "strip_thickness",
            "strip_height",
            "runner_pitch",
            "false_back",
            "sled_bottom",
        ],
    ),
    (
        "plinth",
        &[
            "plinth",
            "plinth_type",
            "plinth_setback",
            "cleat_height",
            "cleat_thickness",
        ],
    ),
    (
        "joinery",
        &[
            "joints",
            "joints_inner",
            "joint_spacing",
            "joint_edge",
            "dowel_d",
            "dowel_length",
            "dado_depth",
            "biscuit",
            "cam_d",
            "cam_bolt",
            "finger_width",
            "finger_bottom",
            "pocket_face",
        ],
    ),
    (
        "cutlist",
        &[
            "banding",
            "cut_sizes",
            "sheet",
            "sheets",
            "thicknesses",
            "kerf",
            "trim",
            "prices",
            "supplied",
            "manual",
            "manual_length",
            "manual_margin",
        ],
    ),
    (
        "display",
        &[
            "hardware_models",
            "fastener_models",
            "see_through",
            "camera",
        ],
    ),
];

#[cfg(test)]
mod tests;
