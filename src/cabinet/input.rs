//! Reads and checks the dialog's fields. The numbers here only check the input.

use super::drawers::{BOX_BEHIND, BOX_CLEAR, SLIDE};
use super::{BACK_RAIL_H, GROOVE_INSET, RAIL_D};
use crate::fittings::{DOOR_GAP, PITCH};
use crate::kit::{check, num, Kit};
use serde_json::Value;

// ponytail: the shortest slide for the default `HW_` sizes; a slide's holes changed in
// Parameters are not checked.
const MIN_SLIDE: f64 = 250.0;
/// The lowest drawer box side or back, in mm: a slide's members are 45 mm high (#221).
const MIN_BOX_SIDE: f64 = 50.0;

/// The checked input. Lengths are in mm.
#[derive(Clone, Copy)]
pub struct Input<'a> {
    /// Two rails instead of a top (`top` rails, #282): a worktop goes over them.
    pub rails: bool,
    /// Two rails instead of a bottom board (`bottom` rails, #304): on a cabinet with only
    /// drawers, which carry what is in them.
    pub bottom_rails: bool,
    pub w: f64,
    pub h: f64,
    pub d: f64,
    pub t: f64,
    pub bt: f64,
    pub plinth: f64,
    /// board, notch, legs or casters (`fittings::plinth_type`).
    pub plinth_type: &'a str,
    /// How far the plinth board or the sides' notch is back from the front.
    pub plinth_setback: f64,
    pub shelves: f64,
    pub dividers: f64,
    /// Each divider two boards side by side, where overlay doors meet on it (#176).
    pub double: bool,
    pub doors: f64,
    pub drawers: f64,
    pub pins: bool,
    /// With `pins`, pilaster strips in dados and clips instead of the rows of holes (#264).
    pub pilasters: bool,
    /// The shelves fixed and joined (no shelf pins: the inside's joinery).
    pub fixed: bool,
    pub back: &'a str,
    /// none, cleat (French cleat), rail (a hanging rail) or steel (bought rail and hangers).
    pub wall_mount: &'a str,
    /// The mount board's thickness and height (a cleat's on its rear face): 0 without one.
    pub mount_t: f64,
    pub mount_h: f64,
    pub handles: &'a str,
    /// The doors' handles (`door_handles`); `handles` is the drawer fronts'.
    pub door_handles: &'a str,
    pub handle_at: &'a str,
    /// Grooves cut into the fronts' faces (`front_style`, #182): `None` for flat fronts.
    pub grooves: Option<crate::fittings::Grooves<'a>>,
    /// Shaker fronts (`front_style` shaker, #183): the frame's width and the panel's thickness.
    pub frame: Option<[f64; 2]>,
    /// Glass doors (`front_style` glass): the frame round a pane; drawer fronts get a panel.
    pub glass: bool,
    /// The drawer fronts take the frame (Shaker or glass): every one tall and wide enough for
    /// it (`fittings::framed`), and not integrated.
    pub framed_drawers: bool,
    /// A grip edge's gap (`grip_gap`, #230), in mm; `None` without grip edges.
    pub grip_gap: Option<f64>,
    pub hinge_right: bool, // the first door is hinged on its right
    /// Inset fronts sit inside the carcass opening; overlay ones cover its edges.
    pub inset: bool,
    /// The gap around and between the fronts.
    pub reveal: f64,
    /// One compartment's width, and the height between the bottom and top panels.
    pub cell_w: f64,
    pub clear_h: f64,
    /// Depth of the shelves, which stop at the back, and behind inset fronts.
    pub shelf_d: f64,
    /// Height of a drawer front: of each below the top one, and of the top one, which is
    /// `drawer_height` (0 when the drawers are all alike: no parameter then).
    pub front_h: f64,
    pub drawer_h: f64,
    /// With doors too (`mixed`), the drawers at the top or at the bottom, over a fixed rail.
    pub mixed: bool,
    /// The drawer boxes' boards (sides, front and back) and their bottoms.
    pub box_t: [f64; 2],
    /// The box's side and back heights in mm, 0 for the full height and the sides' (#221).
    pub box_h: [f64; 2],
    /// The drawer bottom's tab with Drawer handles Bottom tab (#181), in mm.
    pub tab_w: f64,
    /// Wooden runners (`slide_type` wood): the bottom runs in a groove in each side, this deep,
    /// with this much play round it. `None` on metal slides.
    pub runner: Option<[f64; 2]>,
    /// Strip runners (`slide_type` strips, #146): a strip this thick and this high on each side
    /// under the bottom, which is wider than the box and slides on them. With `runner` for the
    /// play. `None` otherwise.
    pub strip: Option<[f64; 2]>,
    /// The Runner pitch (#259) this cabinet's drawers are on, in mm: a cabinet without doors on
    /// dado runners takes it, its drawers or none; 0 when it does not (no pitch, another slide
    /// type, doors).
    pub runner_pitch: f64,
    /// On the runners' grid (`runner_pitch` and drawers): the pitches of the fronts' room, the
    /// grooves' count, and each drawer's pitches from the bottom when Drawers and Drawer front
    /// height give them (0 past the last drawer, and with a remembered stack).
    pub slots: u32,
    pub pitches: [u32; 8],
    /// Dado and strip runners (#290): how far the false back stands in front of the box's back,
    /// in mm (its back face from the box's back end); 0 for none and on metal slides.
    pub false_back: f64,
    /// Undermount slides (`slide_type` under_partial or under_full).
    pub under: bool,
    /// Finger joints at the drawer boxes' corners (`drawer_joints`, #131).
    pub box_fingers: bool,
    /// The box's own front board is the drawer front (`drawer_front` integrated, #163).
    pub integrated: bool,
    /// The drawers built one at a time (`drawer_stack`, #393), bottom up: each `{front, kind}`,
    /// the front's height in mm and `box` or `sled`. `None` on a cabinet without one.
    pub stack: Option<&'a [Value]>,
    /// A sled's bottom (`sled_bottom`, #393), in mm.
    pub sled_bottom: f64,
    /// The least front height a new drawer takes, in mm (Drawer front height's, #393), and a
    /// new sled not at the bottom.
    pub least: f64,
    pub least_sled: f64,
    /// A stack's fronts fitted to the room (`fit`), in mm, bottom up, `drawers` of them.
    pub fitted: [f64; 8],
    /// The drawers fill the room (less than a pitch left on the runners' grid), and what the
    /// top drawer takes past its pitches then (#259, the room's remainder), in mm.
    pub full: bool,
    pub topup: f64,
    pub drawers_top: bool,
    /// The doors' height, and the lowest drawer front's lower edge.
    pub door_h: f64,
    pub drawer_z: f64,
    /// The drawer slides' length: mm, and with its unit (`450 mm`), from `slide_length`
    pub slide: (f64, &'a str),
    /// The slides' type (`hardware::SLIDE_TYPES`): its name in the cut list, and how far it
    /// pulls out, in mm
    pub slide_type: (&'a str, f64),
    /// Where the slide sits on the drawer box's side (#279): `bottom`, `middle` or `top`.
    pub slide_position: &'a str,
}

/// The lowest drawer front height but 0 (Auto), in mm: the smallest a drawer box fits behind.
pub const MIN_DRAWER_FRONT: f64 = 100.0;

/// The lowest Runner pitch (#259): below it the grooves and the boxes would not fit a 32 mm
/// system's boards.
pub const MIN_PITCH: f64 = 32.0;

pub fn read<'a>(kit: &Kit, p: &'a Value) -> Result<Input<'a>, String> {
    let size = |key: &str, default_mm: f64| kit.size(p, key, default_mm);
    let (w, h, d) = (
        size("width", 600.0)?,
        size("height", 720.0)?,
        size("depth", 560.0)?,
    );
    let t = size("thickness", 18.0)?;
    let bt = size("back_thickness", 6.0)?;
    let plinth = size("plinth", 0.0)?;
    let plinth_type = crate::fittings::plinth_type(p, plinth)?;
    let plinth_setback = size("plinth_setback", crate::fittings::KICK_RECESS)?;
    let shelves = num(p, "shelves", 1.0)?;
    let doors = num(p, "doors", 0.0)?;
    let pins = p
        .get("shelf_pins")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    // Without pins the shelves are fixed, joined by the inside's joinery (none on a cabinet
    // that remembers no method: as before).
    let fixed = !pins;
    // Movable shelves rest on pins in rows of holes, or on clips in pilaster strips (#264).
    let pilasters = match p
        .get("shelf_support")
        .and_then(Value::as_str)
        .unwrap_or("pins")
    {
        "pins" => false,
        "strips" => true,
        _ => return Err("shelf_support must be pins or strips".into()),
    } && pins;
    // A drawer stack (#393) replaces Drawers and Drawer front height.
    let stack = match p.get("drawer_stack") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_array()
                .ok_or("drawer_stack must be a list")?
                .as_slice(),
        ),
    };
    for d in stack.into_iter().flatten() {
        check(
            d["front"].as_f64().is_some() && matches!(d["kind"].as_str(), Some("box" | "sled")),
            "drawer_stack: each drawer needs a front height and a kind, box or sled",
        )?;
    }
    let mut fronts: Vec<f64> = (stack.into_iter().flatten())
        .filter_map(|d| d["front"].as_f64())
        .collect();
    let sleds = stack.is_some_and(|s| s.iter().any(|d| d["kind"] == "sled"));
    let mut sled: Vec<bool> = (stack.into_iter().flatten())
        .map(|d| d["kind"] == "sled")
        .collect();
    // the box drawers' lowest front, which every check of a front's height takes (a sled's
    // own least is below, `least_of`)
    let box_low = |fronts: &[f64], sled: &[bool]| {
        (fronts.iter().zip(sled))
            .filter(|(_, s)| !**s)
            .map(|(f, _)| *f)
            .fold(f64::MAX, f64::min)
    };
    let drawers = match stack {
        Some(s) => s.len() as f64,
        None => num(p, "drawers", 0.0)?,
    };
    check(
        (0.0..=8.0).contains(&drawers) && drawers.fract() == 0.0,
        "drawers must be 0 to 8",
    )?;
    // What the drawers run on (`slide_type`): the runners' grid (#259) puts the fronts on it,
    // so it is read here, before them.
    let kind_of = p
        .get("slide_type")
        .and_then(Value::as_str)
        .unwrap_or("full");
    // The bottom rails (#304): only on a cabinet with drawers and no doors. A stale `rails`
    // on a cabinet with doors or no drawers is taken as `full`, as for the other hidden
    // fields.
    let bottom_rails = match p.get("bottom").and_then(Value::as_str).unwrap_or("full") {
        "full" => false,
        "rails" => true,
        _ => return Err("bottom must be full or rails".into()),
    } && drawers > 0.0
        && doors == 0.0;
    // No dividers beside drawers: the dialogs hide Dividers then, and a value still sent is
    // not used.
    let dividers = match drawers > 0.0 {
        true => 0.0,
        false => num(p, "dividers", 0.0)?,
    };
    let box_t = [size("drawer_thickness", 12.0)?, size("drawer_bottom", 6.0)?];
    // The box's sides and back, lower than the box when asked (#221): 0 is the full height,
    // and the back's 0 the sides'.
    let box_h = [
        size("drawer_side_height", 0.0)?,
        size("drawer_back_height", 0.0)?,
    ];
    let tab_w = size("tab_width", 120.0)?;
    check(
        p.get("handles").and_then(Value::as_str) != Some("tab") || (40.0..=600.0).contains(&tab_w),
        "the tab width must be 40 to 600 mm",
    )?;
    let box_fingers = match p.get("drawer_joints").and_then(Value::as_str) {
        None | Some("none") => false,
        Some("finger") => true,
        _ => return Err("drawer_joints must be none or finger".into()),
    };
    let integrated = match p.get("drawer_front").and_then(Value::as_str) {
        None | Some("separate") => false,
        Some("integrated") => true,
        _ => return Err("drawer_front must be separate or integrated".into()),
    };
    // the slides' screws go 8 mm into the box's sides (`HW_box_screw_depth`)
    check(
        (10.0..=25.0).contains(&box_t[0]) && (3.0..=19.0).contains(&box_t[1]),
        "drawer box boards must be 10 to 25 mm, and their bottoms 3 to 19 mm",
    )?;
    let dh = match stack {
        Some(_) => 0.0,
        None => size("drawer_height", 0.0)?,
    };
    check(dh >= 0.0, "drawer front height cannot be negative")?;
    // Drawers and doors: the drawers at the top or the bottom, 150 mm high unless asked.
    let mixed = drawers > 0.0 && doors > 0.0;
    let drawers_top = match p.get("drawers_at").and_then(Value::as_str).unwrap_or("top") {
        "top" => true,
        "bottom" => false,
        _ => return Err("drawers_at must be top or bottom".into()),
    };
    // A drawer cabinet is all drawers: no shelves behind them.
    let (shelves, pins) = if drawers > 0.0 && !mixed {
        (0.0, false)
    } else {
        (shelves, pins)
    };
    let back = p.get("back").and_then(Value::as_str).unwrap_or("groove");
    // A bottom tab (#247) is the drawer's lowest part, the front standing on it: only inset
    // fronts leave room for it at their lower edge, so it makes the cabinet's fronts inset.
    let tabbed = p.get("handles").and_then(Value::as_str) == Some("tab");
    let inset = match p.get("fronts").and_then(Value::as_str).unwrap_or("overlay") {
        "overlay" => tabbed,
        "inset" => true,
        _ => return Err("fronts must be overlay or inset".into()),
    };
    let g = num(p, "reveal", DOOR_GAP)?; // mm, whatever the units
    check((0.5..=6.0).contains(&g), "the reveal must be 0.5 to 6 mm")?;

    check((3.0..=50.0).contains(&t), "thickness must be 3 to 50 mm")?;
    // Without a back its thickness is hidden in the dialog and not used: nor with the back
    // rails, which have no board (#306).
    check(
        matches!(back, "none" | "rails") || (2.0..=t).contains(&bt),
        "back thickness must be 2 mm up to the panel thickness",
    )?;
    check(
        (0.0..=20.0).contains(&shelves) && shelves.fract() == 0.0,
        "shelves must be 0 to 20",
    )?;
    check(plinth >= 0.0, "plinth cannot be negative")?;
    check(
        plinth == 0.0
            || matches!(plinth_type, "legs" | "casters")
            || (0.0..d - t).contains(&plinth_setback),
        "the plinth set-back must be 0 up to the depth less a panel thickness",
    )?;
    check(
        // frame: a board of the carcass, a worktop's torsion box's (#380), not in the dialog
        matches!(
            back,
            "none" | "overlay" | "groove" | "rabbet" | "rails" | "frame"
        ),
        "back must be none, overlay, groove, rabbet or rails",
    )?;
    check(
        w <= 5000.0 && h <= 5000.0 && d <= 5000.0,
        "sizes are limited to 5000 mm",
    )?;

    let between = h - plinth - 2.0 * t; // between the bottom and the top
    let (wall_mount, mount_t, mount_h) = crate::fittings::wall_mount(kit, p, t, between)?;
    // An overlaid back would hold the cabinet off the wall by its thickness.
    check(
        mount_t == 0.0 || !matches!(back, "overlay" | "rabbet" | "rails"),
        "a wall mount board needs a back in a groove or none",
    )?;
    // The back rails (#306): two 100 mm rails between the bottom and the top, so the carcass
    // must be tall enough for both.
    check(
        back != "rails" || between >= 2.0 * BACK_RAIL_H,
        "too low for back rails: the two 100 mm rails would overlap",
    )?;
    // The bottom rails (#304): the cabinet stands on its sides and rails, so no plinth.
    check(
        !bottom_rails || plinth == 0.0,
        "bottom rails need Plinth No: the cabinet stands on its sides and rails, on the floor or on a base",
    )?;

    let inner_w = w - 2.0 * t;
    // How far inside the carcass's outside the fronts' opening is: inset fronts sit between
    // the panels.
    let o = if inset { t } else { 0.0 };
    // Room for a box behind each front (an inset one beside doors stays clear of the rail
    // as an overlay one does), and the width of the box between the slides.
    let box_front = match inset && !mixed {
        true => 2.0 * BOX_CLEAR + 50.0,
        false => 2.0 * (t + BOX_CLEAR) + 50.0,
    };
    // The fronts fill the opening: reveals round and between the doors and the drawer fronts.
    let (room, n) = (h - plinth - 2.0 * o, drawers);
    let drawer_h = match (mixed, drawers > 1.0) {
        (true, _) if dh == 0.0 => 150.0,
        (true, _) | (_, true) => dh, // the top drawer; the rest share what is left
        _ => 0.0,
    };
    let (mut front_h, door_h) = if stack.is_some() {
        (box_low(&fronts, &sled).min(room), room - 2.0 * g)
    } else if mixed {
        (drawer_h, room - n * drawer_h - (n + 2.0) * g)
    } else if drawer_h > 0.0 {
        (
            (room - (n + 1.0) * g - drawer_h) / (n - 1.0),
            room - 2.0 * g,
        )
    } else {
        ((room - (n + 1.0) * g) / n.max(1.0), room - 2.0 * g)
    };
    let drawer_z = match mixed && drawers_top {
        true => h - o - n * (drawer_h + g),
        false => plinth + o + g,
    };
    // The runners' grid (#259): a cabinet without doors on dado runners with a Runner pitch has
    // its grooves at every pitch and, with drawers, its height a whole number of pitches, so any
    // drawer fits any slot. The fronts' room is `P * pitch + reveal` for a whole `P`; each front
    // is a whole number of pitches less the reveal, at least the pitches its box needs (`k_min`).
    // Drawers and Drawer front height split `P` (Auto evenly, the extra pitches at the bottom; a
    // Drawer front height the top one's, the rest splitting what is left); a remembered stack's
    // fronts are on it already (`edit::stack` rounds a new one). The 100 mm minimum is the
    // grid's own then (`MIN_DRAWER_FRONT`).
    let pitch = size("runner_pitch", 0.0)?;
    check(
        pitch == 0.0 || pitch >= MIN_PITCH,
        "the runner pitch must be 0 (off) or 32 mm or more",
    )?;
    let runner_pitch = match doors == 0.0 && kind_of == "wood" && pitch > 0.0 {
        true => pitch,
        false => 0.0,
    };
    let grid = runner_pitch > 0.0 && drawers > 0.0;
    // the grooves: with drawers, or in an empty carcass waiting for them (no shelves)
    let grooved = runner_pitch > 0.0 && (drawers > 0.0 || shelves == 0.0);
    let k_min = ((box_front + g) / pitch.max(1.0) - 1e-9).ceil().max(1.0) as u32;
    let mut pitches = [0u32; 8];
    let mut slots = 0;
    // ponytail: the grid is a build-time check. A `Cabinet_height` or `<Prefix>_runner_pitch`
    // changed in Parameters afterwards leaves the fronts and the grooves where they were built,
    // off the grid, and nothing reports it (`docs/dev/known-limits.md`).
    if grooved {
        // Whole pitches from the bottom up the fronts' room, the rest open at the top (or the
        // top drawer's, when the drawers fill the room): any height works with any pitch.
        slots = ((room - g) / pitch + 1e-6).floor().max(0.0) as u32;
    }
    if grid {
        let whole = |count: f64| (count - count.round()).abs() < 1e-4;
        // A number in the cabinet's unit, without the unit: the message names it once.
        let amount = |mm_value: f64| {
            let length = kit.length(mm_value);
            length.split(' ').next().unwrap_or_default().to_string()
        };
        let many = drawers as u32;
        let too_low = format!(
            "too low for that many drawers: each needs {k_min} pitches of {} here",
            kit.length(pitch)
        );
        match (stack, drawer_h > 0.0 && many > 1) {
            // a remembered stack: each front a whole number of pitches less the reveal
            // A remembered stack: each front snapped to whole pitches less the reveal, as
            // `edit::stack` rounds a new one (up, at least `k_min`), and fitted below (`fit`).
            (Some(_), _) => {
                for (front, sled) in fronts.iter_mut().zip(&sled) {
                    let least = if *sled { 1.0 } else { k_min as f64 };
                    // a whole pitch count read back from a front saved to 1e-6 (an inch
                    // design's pitch is not exact in mm) stays that count
                    let k = ((*front + g) / pitch - 1e-4).ceil().max(least);
                    *front = k * pitch - g;
                }
                front_h = box_low(&fronts, &sled).min(room);
            }
            (None, true) => {
                // The top drawer's own front height: a whole number of pitches less the reveal.
                let exact = (drawer_h + g) / pitch;
                let below = (exact.floor() as u32).max(k_min);
                check(
                    whole(exact) && exact.round() >= k_min as f64,
                    &format!(
                        "with a runner pitch of {} the drawer front height must be 0 (Auto) or a whole number of pitches less the reveal, such as {} or {}",
                        kit.length(pitch),
                        amount(below as f64 * pitch - g),
                        kit.length((below + 1).max(exact.ceil() as u32) as f64 * pitch - g)
                    ),
                )?;
                let top = exact.round() as u32;
                let rest = slots.saturating_sub(top);
                let others = many - 1;
                check(rest >= others * k_min, &too_low)?;
                let (each, extra) = (rest / others, rest % others);
                for (i, slot) in pitches.iter_mut().enumerate().take(others as usize) {
                    *slot = each + u32::from((i as u32) < extra);
                }
                pitches[others as usize] = top;
            }
            (None, false) => {
                check(slots >= many * k_min, &too_low)?;
                let (each, extra) = (slots / many, slots % many);
                for (i, slot) in pitches.iter_mut().enumerate().take(many as usize) {
                    *slot = each + u32::from((i as u32) < extra);
                }
            }
        }
        // What the checks below and the drawer box take from the fronts.
        if stack.is_none() {
            let low = (0..many as usize).map(|i| pitches[i]).min().unwrap_or(0);
            front_h = low as f64 * pitch - g;
        }
    }
    // Between the bottom and top panels, or between the rail (centred behind the reveal
    // between the doors and the drawers) and the panel at the doors' other end.
    let clear_h = match mixed {
        true => door_h + o + 1.5 * g - 1.5 * t,
        false => h - plinth - 2.0 * t,
    };
    let gap = (clear_h - shelves * t) / (shelves + 1.0);
    check(
        // a torsion box's ribs (#380, `_divider_at`) may be more
        (0.0..=if p.get("_divider_at").is_some() {
            40.0
        } else {
            10.0
        })
            .contains(&dividers)
            && dividers.fract() == 0.0,
        "dividers must be 0 to 10",
    )?;
    // Overlay doors that meet on every divider (one door a compartment) can stand on double
    // dividers, two boards side by side, so each door covers a whole board and takes full
    // overlay hinges (#176). Anywhere else the setting is not used.
    let double = matches!(p.get("double_dividers"), Some(v) if v == "yes" || v == true)
        && !inset
        && dividers > 0.0
        && doors == dividers + 1.0;
    // Dividers split the inside into equal compartments.
    let boards = if double { 2.0 * dividers } else { dividers };
    let cell_w = (inner_w - boards * t) / (dividers + 1.0);
    check(
        cell_w >= 50.0,
        "width is too small for the panels and dividers",
    )?;
    // The app runs at most 256 commands per plugin call.
    check(
        (dividers + 1.0) * shelves <= 200.0,
        "too many shelves: 200 at most in one cabinet",
    )?;
    check(
        gap >= 20.0,
        "height is too small for the plinth and shelves",
    )?;
    check(d >= 150.0 + t, "depth is too small")?;
    // More than two doors need a divider behind every hinge.
    check(
        [0.0, 1.0, 2.0, dividers + 1.0].contains(&doors),
        &format!(
            "doors must be 0, 1, 2 or one per compartment (dividers + 1 = {} here)",
            dividers + 1.0
        ),
    )?;
    // A drawer front height is 0 (Auto) or at least 100 mm, more where thick boards leave
    // no room for a box, rounded up to a whole mm or 1/8 in. The dialog's minimum stays 0.
    let step = if kit.unit == "in" { 25.4 / 8.0 } else { 1.0 };
    let floor = match grid {
        // on the runners' grid (#259): the pitches a box needs
        true => k_min as f64 * runner_pitch - g,
        false => (box_front.max(MIN_DRAWER_FRONT) / step - 1e-6).ceil() * step,
    };
    // A sled's least front (#393): its bottom with 5 mm of front under and over it, the lowest
    // over an overlay cabinet's bottom panel; on strips on the lift and the strip; on the
    // runners' grid its tongue in its slot's groove (the lift and a box drawer's bottom) and the
    // lip over it, in whole pitches, one at least.
    let sled_bottom = size("sled_bottom", 18.0)?;
    let lift_mm = if inset && !mixed {
        BOX_CLEAR
    } else {
        t + BOX_CLEAR
    };
    let strip_h = size("strip_height", 18.0)?;
    // How far a box's (or a sled's) bottom on strips stands over its front's lower edge (#444):
    // the lowest over the board under it, the others level with the front below (`drawers`).
    let strip_lift = |lowest: bool| {
        let lift = if lowest { lift_mm } else { BOX_CLEAR - g };
        lift + (strip_h - BOX_CLEAR).max(0.0)
    };
    let sled_least = |lowest: bool| {
        let lip = 5.0;
        let least = match (grid, kind_of == "strips") {
            (true, _) => (lift_mm + box_t[1] + lip).max(sled_bottom + 2.0 * lip),
            (_, true) => strip_lift(lowest) + sled_bottom,
            _ => match lowest && !inset {
                true => (t + 1.0 - g).max(lip) + sled_bottom + lip,
                false => sled_bottom + 2.0 * lip,
            },
        };
        match grid {
            true => ((least + g) / runner_pitch - 1e-9).ceil().max(1.0) * runner_pitch - g,
            false => least,
        }
    };
    let least_of = |sled: &[bool]| -> Vec<f64> {
        (sled.iter().enumerate())
            .map(|(i, s)| if *s { sled_least(i == 0) } else { floor })
            .collect()
    };
    check(
        grid || dh == 0.0 || drawer_h == 0.0 || drawer_h >= floor - 1e-6,
        &format!(
            "the drawer front height must be 0 (Auto) or at least {}",
            kit.length(floor)
        ),
    )?;
    // A stack (#393): the drawer just added at least `floor` (the others, kept as they were, at
    // least a box's room, below); and the fronts with a reveal under each and one over the top
    // fit, the space above them open.
    let added = p["_add"].as_u64().map(|i| i as usize);
    if let Some((i, front)) = added.and_then(|i| Some((i, fronts.get(i)?))) {
        let least = least_of(&sled)[i];
        check(
            *front >= least - 1e-6,
            &format!("Front height: at least {}", kit.length(least)),
        )?;
    }
    let open = open_above(room, g, &fronts);
    if let (true, Some(i)) = (open < -1e-6, added) {
        let front = fronts.get(i).copied().unwrap_or(0.0);
        // on the runners' grid (#259) what is left in whole pitches less the reveal
        let left = match grid {
            true => ((open + front + g) / runner_pitch + 1e-9).floor() * runner_pitch - g,
            false => open + front,
        };
        return Err(format!(
            "Front height: {} doesn't fit; {} is left",
            kit.length(front),
            kit.length(left.max(0.0))
        ));
    }
    // A remembered stack that no longer fits, or that filled the room before it grew, is fitted
    // to it (`fit`): the build uses the fitted stack, and `make` remembers it.
    if stack.is_some() && added.is_none() {
        let full = p["drawer_full"] == true;
        let step = if grid { runner_pitch } else { 0.0 };
        let leasts = least_of(&sled);
        fronts = fit(&fronts, room, g, &leasts, full, step).ok_or(format!(
            "a drawer at its least, {}, doesn't fit: make the cabinet taller",
            kit.length(leasts[0])
        ))?;
        sled.truncate(fronts.len());
        front_h = box_low(&fronts, &sled).min(room);
    }
    let drawers = match stack {
        Some(_) => fronts.len() as f64,
        None => drawers,
    };
    let mut fitted = [0.0; 8];
    fitted[..fronts.len()].copy_from_slice(&fronts);
    // On the runners' grid (#259) the room is whole pitches and a remainder at the top: the
    // drawers fill it when less than a pitch is left, the top drawer then taking the rest.
    let open = match (stack, grid) {
        (Some(_), _) => open_above(room, g, &fronts),
        (None, true) => room - g - slots as f64 * runner_pitch,
        (None, false) => 0.0,
    };
    let full = drawers > 0.0
        && match grid {
            true => open < runner_pitch - 1e-6,
            false => open < 1e-6,
        };
    let topup = match grid && full {
        true => open.max(0.0),
        false => 0.0,
    };
    check(
        stack.is_none() || doors == 0.0,
        "a drawer stack takes no doors: set Doors to 0",
    )?;
    check(
        drawers == 0.0 || front_h >= box_front,
        "too low for that many drawers",
    )?;
    check(
        drawer_h == 0.0 || drawer_h >= box_front,
        "the drawer front height is too low for a drawer box",
    )?;
    // The sides and back: 0, or at least a slide's members (45 mm) and the bottom with an
    // undermount slide's recess. Taller is not refused: each drawer's boards are capped by its
    // box and its sides (`drawers`), as a taller value in Parameters is, so Edit of such a
    // cabinet still builds.
    for (value, what) in box_h.iter().zip(["side", "back"]) {
        check(
            drawers == 0.0 || *value == 0.0 || *value >= MIN_BOX_SIDE,
            &format!(
                "the drawer {what} height must be 0 or at least {}",
                kit.length(MIN_BOX_SIDE)
            ),
        )?;
    }
    check(
        drawers == 0.0 || inner_w - 2.0 * SLIDE >= 100.0,
        "too narrow for drawers",
    )?;
    // the slides' screw holes stop 3 mm short of the outside (`hardware::screw_depth`)
    check(
        drawers == 0.0 || t >= 6.0,
        "drawer slides need panels of 6 mm or more",
    )?;
    check(
        doors == 0.0 || t >= 16.0,
        "doors with hinge cups need panels of 16 mm or more",
    )?;
    let handles = p.get("handles").and_then(Value::as_str).unwrap_or("none");
    check(
        matches!(
            handles,
            "none" | "knob" | "pull" | "grip" | "groove" | "tab"
        ),
        "handles must be none, knob, pull, grip, groove or tab",
    )?;
    crate::fittings::profile_fits(handles, t)?;
    let door_handles = crate::fittings::door_handles(p)?;
    crate::fittings::profile_fits(door_handles, t)?;
    // only checked on a cabinet with fronts to cut them into
    let grooves = match doors > 0.0 || drawers > 0.0 {
        true => crate::fittings::grooves(p, size, t, doors > 0.0)?,
        false => None,
    };
    let door_w = (w - 2.0 * o - (doors + 1.0) * g) / doors.max(1.0);
    let smallest = (doors > 0.0).then_some(door_w.min(door_h));
    let frame = match doors > 0.0 || drawers > 0.0 {
        true => crate::fittings::frame(p, size, t, smallest, drawers > 0.0)?,
        false => None,
    };
    let handle_at = crate::fittings::handle_position(p)?;
    let low = if drawer_h > 0.0 {
        front_h.min(drawer_h)
    } else {
        front_h
    };
    let wide = w - 2.0 * o - 2.0 * g;
    let framed_drawers = drawers > 0.0
        && !integrated
        && frame.is_some_and(|[fw, _]| low.min(wide) >= crate::fittings::framed(fw));
    let glass = p.get("front_style").and_then(Value::as_str) == Some("glass");
    // a glass drawer front's handle goes in the middle of its top rail (auto too) or bottom rail
    check(
        !(glass && framed_drawers && matches!(handles, "knob" | "pull") && handle_at == "middle"),
        "a glass drawer front's handle must be at the top or the bottom (Handle position): in the middle it would go through the glass",
    )?;
    // the fronts with a grip edge: the doors, the drawers, or both
    let mut gripped = Vec::new();
    if doors > 0.0 && door_handles == "grip" {
        gripped.push(door_h);
    }
    if drawers > 0.0 && handles == "grip" {
        gripped.extend([front_h, drawer_h]);
    }
    let lowest = gripped
        .into_iter()
        .filter(|&h| h > 0.0)
        .fold(f64::MAX, f64::min);
    let grip_gap = match lowest < f64::MAX {
        true => crate::fittings::grip_gap("grip", handle_at, size, lowest)?,
        false => None,
    };
    // a grip edge's drawer box is the gap lower too: it must still fit (`box_front`)
    let lowest_drawer = match drawer_h > 0.0 {
        true => front_h.min(drawer_h),
        false => front_h,
    };
    check(
        grip_gap.is_none_or(|gap| {
            drawers == 0.0 || handles != "grip" || lowest_drawer - gap >= box_front
        }),
        "the drawer fronts are too low for that grip gap: a drawer box would be under 50 mm",
    )?;
    let hinge_right = match p
        .get("door_hinge")
        .and_then(Value::as_str)
        .unwrap_or("left")
    {
        "left" => false,
        "right" => true,
        _ => return Err("door_hinge must be left or right".into()),
    };
    check(
        door_handles == "none"
            || doors == 0.0
            || (w - 2.0 * o - (doors + 1.0) * g) / doors >= 150.0,
        "doors are too narrow for handles",
    )?;
    check(
        doors == 0.0 || door_h + 2.0 * g >= 300.0,
        "too low for a door with two hinges",
    )?;
    check(
        !pins || t >= 12.0,
        "shelf pin holes need panels of 12 mm or more",
    )?;
    // Pin holes sit on a 32 mm grid above the bottom panel, two pitches clear of both ends.
    check(
        !pins || clear_h >= 4.0 * PITCH,
        "too low for shelf pin holes",
    )?;
    let shelf_d = match back {
        "overlay" | "rabbet" => d - bt,
        // a frame back (#380) is a board of the carcass, a panel thick
        "frame" => d - t,
        // in front of a mount board, the back moves forward by its thickness
        "groove" if mount_t > 0.0 => d - mount_t - bt,
        "groove" => d - GROOVE_INSET - bt,
        // the back rails (#306) stand at the back, a panel thick: the shelves stop in front
        "rails" => d - t,
        _ => d - mount_t,
    } - o;
    // Rails instead of a top (#282): Auto (the dialog's default) on a floor cabinet, a worktop
    // goes over them; with a wall mount a top. Absent is a top, as a cabinet made before has.
    // They run from the front and from where the shelves' depth ends.
    let rails = match p.get("top").and_then(Value::as_str).unwrap_or("full") {
        "auto" => wall_mount == "none",
        "full" => false,
        "rails" => true,
        _ => return Err("top must be auto, full or rails".into()),
    };
    check(
        (!rails && !bottom_rails) || shelf_d + o >= 2.0 * RAIL_D,
        "too shallow for rails: the two 100 mm rails would overlap",
    )?;
    // The front strip stands `STRIP_SETBACK` in and the back one `PIN_SETBACK` from the back:
    // a strip's width apart at the least.
    use crate::fittings::{PIN_SETBACK, STRIP, STRIP_SETBACK};
    let strips_d = PIN_SETBACK + STRIP_SETBACK + STRIP[0];
    check(
        !pilasters || shelf_d >= strips_d,
        &format!(
            "too shallow for pilaster strips: the shelves need {strips_d} mm of depth or more"
        ),
    )?;
    // The slides' length, and so their screw holes, from the box's depth (`crate::hardware`).
    // On runners the box runs to the back (#257), from a reveal before the carcass when overlay.
    let box_d = match matches!(kind_of, "wood" | "strips") {
        true => shelf_d + if inset { 0.0 } else { g },
        false => shelf_d - BOX_BEHIND,
    };
    let strips = kind_of == "strips";
    let strip = [size("strip_thickness", 12.0)?, size("strip_height", 18.0)?];
    check(
        !strips
            || drawers == 0.0
            || ((6.0..=30.0).contains(&strip[0]) && (10.0..=60.0).contains(&strip[1])),
        "the runner strips must be 6 to 30 mm thick and 10 to 60 mm high",
    )?;
    // the bottom must bear on the strips: less play than a strip is thick
    let play = size("runner_play", 1.0)?;
    check(
        !strips || drawers == 0.0 || (0.0..strip[0]).contains(&play),
        "the runner play must be less than the strips are thick",
    )?;
    // On strip runners each drawer but the top has the next drawer's strip above it as a
    // kicker, and its box's sides reach up to it (#285): room for them under the front.
    // a stack's box drawers only: a sled has no sides (its own check is below)
    let side_room = |i: usize, front: f64| front - strip_lift(i == 0) - play - box_t[1];
    let lower = match stack {
        Some(_) => (fronts.iter().zip(&sled).enumerate())
            .filter(|(_, (_, sled))| !**sled)
            .map(|(i, (front, _))| side_room(i, *front))
            .fold(f64::MAX, f64::min),
        None => side_room(0, front_h),
    };
    // What the user can change: the strip height always, and the drawer front height when the
    // drawers are with the doors (every front alike) or a stack's (each its own), or the
    // cabinet's height when they are alone (their fronts share what is left of the top one's).
    let lower_lever = match mixed || stack.is_some() {
        true => "raise the drawer front height",
        false => "make the cabinet taller",
    };
    check(
        !strips
            || (drawers < 2.0 && stack.is_none())
            || lower >= MIN_BOX_SIDE,
        &format!(
            "the runner strips are too tall for the drawer boxes: less room under the next drawer's strip, {} short of the {} the box side needs, so lower the strip height or {lower_lever}",
            kit.length((MIN_BOX_SIDE - lower).max(0.0)),
            kit.length(MIN_BOX_SIDE)
        ),
    )?;
    // The top drawer's box reaches up to just under the top, or under the rail between the
    // drawers and the doors (#285): room for its sides there too.
    let lift = if inset && !mixed {
        BOX_CLEAR
    } else {
        t + BOX_CLEAR
    };
    // A grip edge at the bottom of the drawer fronts raises them, and their boxes with them
    // (#343): the room under the top is that much less.
    let grip = match (handles == "grip", handle_at == "bottom") {
        (true, true) => grip_gap.unwrap_or(0.0),
        _ => 0.0,
    };
    // The top drawer's box stands on the top drawer's front: from the drawers' lower edge
    // (`drawer_z`, at the top of the cabinet when they are over the doors), not from the
    // cabinet's bottom, or a cabinet with the drawers at the top would have too much room.
    let base =
        drawer_z + (drawers - 1.0) * (front_h + g) + strip_lift(drawers < 2.0) + box_t[1] + grip;
    let over = match (mixed, drawers_top) {
        (true, false) => plinth + o + g + drawers * (drawer_h + g) - g / 2.0 - t / 2.0,
        _ => h - t,
    };
    // The room for the top drawer's box sides, under the top or under the rail.
    let room = over - play - base;
    // Where the room is: under the top, or under the rail between the doors and the drawers.
    let place = match (mixed, drawers_top) {
        (true, false) => "under the rail",
        _ => "under the top",
    };
    // What the user can change: the strip height always, and the drawer front height when the
    // room grows with it (the top drawer's own height), or the cabinet's height when the
    // drawers share it (Auto).
    let lever = match drawer_h > 0.0 {
        true => "raise the drawer front height",
        false => "make the cabinet taller",
    };
    check(
        !strips || drawers == 0.0 || stack.is_some() || room >= MIN_BOX_SIDE,
        &format!(
            "the runner strips are too tall for the drawer boxes: less room {place}, {} short of the {} the box side needs, so lower the strip height or {lever}",
            kit.length((MIN_BOX_SIDE - room).max(0.0)),
            kit.length(MIN_BOX_SIDE)
        ),
    )?;
    // Dado runners (`wood`), and strip runners in the same way but on strips, not in grooves:
    // no slides, no stop.
    let grooved = kind_of == "wood";
    let wood = grooved || strips;
    let runner = [size("runner_depth", 6.0)?, size("runner_play", 1.0)?];
    check(
        !grooved || (drawers == 0.0 && slots == 0) || ((3.0..=t - 6.0).contains(&runner[0]) && (0.0..runner[0]).contains(&runner[1])),
        "the runner groove must be 3 mm deep up to the panel thickness less 6 mm, with less play than its depth",
    )?;
    // A sled (#393): a bottom and a front, on runners; on dado runners its bottom's edges are
    // rabbeted to a tongue as thick as a box drawer's bottom, so it is thicker than that.
    check(
        !sleds || wood,
        "a sled has no sides for slides: use Dado runners or Strip runners (Woodwork settings, Drawers)",
    )?;
    check(
        !sleds || (6.0..=40.0).contains(&sled_bottom),
        "the sled bottom must be 6 to 40 mm",
    )?;
    check(
        !sleds || !grooved || sled_bottom > box_t[1],
        "on dado runners the sled bottom must be thicker than the drawer bottom, its tongue",
    )?;
    // its bottom within its front (`sled_least`)
    let leasts = least_of(&sled);
    for ((front, sled), least) in fronts.iter().zip(&sled).zip(&leasts) {
        check(
            !sled || *front >= least - 1e-6,
            &format!(
                "a sled's front must be at least {} for its bottom: make it taller, or lower the sled bottom or the strip height",
                kit.length(*least)
            ),
        )?;
    }
    check(
        !sleds || !tabbed,
        "a sled takes no bottom tab: choose other drawer handles",
    )?;
    // On the runners' grid (#259) a sled's tongue runs in the box drawers' grooves: its bottom
    // reaches `sled_bottom - drawer_bottom` below a box drawer's, within the lift under it.
    check(
        !(grid && sleds) || lift >= sled_bottom - box_t[1] - 1e-6,
        &format!(
            "on the runner grid a sled's bottom stands {} lower than a box drawer's, more than the {} under it: use a thinner sled bottom or overlay fronts",
            kit.length(sled_bottom - box_t[1]),
            kit.length(lift)
        ),
    )?;
    // Undermount (Blum's rule): the box 42 mm narrower inside than the opening, which leaves
    // room for sides of 16 mm at most; the box as long as the slide, which fits the inside.
    let under = kind_of.starts_with("under_");
    check(
        !under || drawers == 0.0 || box_t[0] <= 16.0,
        "undermount slides need drawer box sides of 16 mm or less",
    )?;
    // The false back (#258, #290): 0 for none, else clear of the box's back, and leaving the
    // space before it 50 mm deep inside at least.
    let false_back = if wood {
        size("false_back", 120.0)?
    } else {
        0.0
    };
    check(
        false_back == 0.0 || drawers == 0.0 || false_back >= box_t[0],
        "the false back must be 0 (none) or at least a drawer board's thickness from the box's back",
    )?;
    check(
        false_back == 0.0
            || drawers == 0.0
            || box_d - false_back - box_t[0] - if integrated { 0.0 } else { box_t[0] } >= 50.0,
        "too shallow for runner drawers: the false back leaves the drawer less than 50 mm inside",
    )?;
    check(
        wood || under || drawers == 0.0 || box_d >= MIN_SLIDE,
        "too shallow for drawers: the boxes need 250 mm slides at least",
    )?;
    let field = p.get("slide_length").and_then(Value::as_str);
    let field = field.unwrap_or("auto");
    let slide = match (drawers > 0.0 && !wood, under) {
        (true, false) => crate::hardware::slide_length(field, kit.unit, box_d)?,
        (true, true) => crate::hardware::under_length(field, kit.unit, shelf_d)?,
        (false, _) => (0.0, ""),
    };
    let named = crate::hardware::SLIDE_TYPES.iter().find(|t| t.0 == kind_of);
    let named = named
        .ok_or("slide_type must be partial, full, over, wood, strips, under_partial or under_full")?
        .1;
    // A wooden runner has no stop: the drawer comes out two thirds of its box's depth.
    let travel = match wood {
        true => (box_d * 2.0 / 3.0).round(),
        false => crate::hardware::travel(kind_of, slide.0),
    };
    let slide_type = (named, travel);
    // Where the slide sits on the box side (#279): the middle of the side's height (as
    // before), its lower edge above the box's lower edge (bottom) or its upper edge below
    // the side's top edge (top). Side-mount slides only: undermount slides and runners have
    // no place to choose.
    let slide_position = match p.get("slide_position").and_then(Value::as_str) {
        None | Some("middle") => "middle",
        Some("bottom") => "bottom",
        Some("top") => "top",
        Some(_) => return Err("slide_position must be bottom, middle or top".into()),
    };
    // An integrated front is only as wide as the box (#223), so a pull's two holes must fit it:
    // the box as `drawers` makes it for each slide type.
    let box_w = match (strips, grooved, under) {
        // On runners (dado or strip) the box stands the play off each side (#285): on strips
        // the box's sides are at the cabinet's sides, the strips under its bottom.
        // ponytail: the dado runners' grooves still run out at the front (#261, open): the
        // design that closes them gives the dado its own box width, and this arm with it.
        (_, true, _) | (true, _, _) => inner_w - 2.0 * play,
        (_, _, true) => inner_w - 42.0 + 2.0 * box_t[0],
        _ => inner_w - 2.0 * SLIDE,
    };
    check(
        !(integrated && drawers > 0.0 && handles == "pull") || box_w >= 150.0,
        "integrated drawer fronts are too narrow for pulls",
    )?;
    // the tab's bottom lies under the box at the front's lower edge: undermount runners and
    // strips go under the bottom, and drawers over doors have the rail under them
    check(
        !(drawers > 0.0 && tabbed) || !(under || strips),
        "a bottom tab needs side-mount slides or dado runners",
    )?;
    check(
        !(drawers > 0.0 && tabbed && mixed && drawers_top),
        "a bottom tab needs the drawers under the doors, not over them",
    )?;
    // the bottom's groove (#247) goes into an integrated front too: leave 3 mm outside it
    check(
        !(integrated && drawers > 0.0 && !tabbed && !strips && !grooved)
            || t >= super::drawers::BOTTOM_GROOVE + 3.0,
        "integrated drawer fronts must be at least 9 mm thick for the bottom's groove",
    )?;
    Ok(Input {
        rails,
        bottom_rails,
        w,
        h,
        d,
        t,
        bt,
        plinth,
        plinth_type,
        plinth_setback,
        shelves,
        dividers,
        double,
        doors,
        drawers,
        pins,
        pilasters,
        fixed,
        back,
        wall_mount,
        mount_t,
        mount_h,
        handles,
        door_handles,
        handle_at,
        grooves,
        frame,
        glass,
        framed_drawers,
        grip_gap,
        hinge_right,
        inset,
        reveal: g,
        cell_w,
        clear_h,
        shelf_d,
        front_h,
        drawer_h,
        mixed,
        box_t,
        box_h,
        tab_w,
        runner: wood.then_some(runner),
        strip: strips.then_some(strip),
        runner_pitch,
        slots,
        pitches,
        false_back,
        under,
        box_fingers,
        integrated,
        stack,
        sled_bottom,
        least: floor,
        least_sled: sled_least(false),
        fitted,
        full,
        topup,
        drawers_top,
        door_h,
        drawer_z,
        slide,
        slide_type,
        slide_position,
    })
}

/// A stack's fronts fitted to the fronts' `room` (#393), bottom up, in mm. Too tall: the open
/// space goes first, then the fronts from the top down shrink, each to `least` at most, and if
/// that is not enough the top drawer goes and the one below grows to fill the room again, as
/// often as needed. The room grown, and the stack filled it before (`full`): the top drawer
/// grows so it still does. `None` when a single drawer at its least does not fit. On the
/// runners' grid (#259) in whole pitches (`step`; 0 off): a front shrinks by whole pitches.
pub fn fit(
    fronts: &[f64],
    room: f64,
    reveal: f64,
    least: &[f64],
    full: bool,
    step: f64,
) -> Option<Vec<f64>> {
    // a length in whole steps, down
    let whole = |v: f64| match step > 0.0 {
        true => (v / step + 1e-9).floor() * step,
        false => v,
    };
    // what a front can give (down to its own least), in whole steps
    let give = |front: f64, least: f64| {
        let spare = (front - least).max(0.0);
        match step > 0.0 {
            true => (spare / step + 1e-9).floor() * step,
            false => spare,
        }
    };
    let mut fronts = fronts.to_vec();
    loop {
        let open = open_above(room, reveal, &fronts);
        if open >= -1e-6 {
            // a full stack in more room: the top one fills it (by whole steps)
            if let (true, Some(top)) = (full && open > 1e-6, fronts.last_mut()) {
                *top += whole(open);
            }
            return Some(fronts);
        }
        let spare: f64 = fronts.iter().zip(least).map(|(&f, &l)| give(f, l)).sum();
        if spare >= -open - 1e-6 {
            let mut need = match step > 0.0 {
                true => (-open / step - 1e-9).ceil() * step,
                false => -open,
            };
            for (front, &l) in fronts.iter_mut().zip(least).rev() {
                let take = need.min(give(*front, l));
                *front -= take;
                need -= take;
            }
            return Some(fronts);
        }
        if fronts.len() < 2 {
            return None;
        }
        fronts.pop();
        // the drawer below grows into the room the removed one leaves
        let open = open_above(room, reveal, &fronts);
        if open >= -1e-6 {
            if let Some(top) = fronts.last_mut() {
                *top += whole(open);
            }
            return Some(fronts);
        }
    }
}

/// The space left open over a drawer stack (#393): the fronts' room less each front with the
/// reveal under it and one reveal over the top; below 0 the stack does not fit.
pub fn open_above(room: f64, reveal: f64, fronts: &[f64]) -> f64 {
    room - fronts.iter().map(|f| f + reveal).sum::<f64>() - reveal
}

impl Input<'_> {
    /// Each drawer's front height in mm, bottom up, and whether it is a sled: the stack's
    /// (#393), else on the runners' grid its pitches (#259), else the drawers alike, the top one
    /// `drawer_h` when that is set.
    pub fn fronts(&self) -> Vec<(f64, bool)> {
        let n = self.drawers as usize;
        // the top drawer of a full stack on the runners' grid takes the room's remainder (#259)
        let top = |i: usize| if i + 1 == n { self.topup } else { 0.0 };
        if let Some(stack) = self.stack {
            return (stack.iter().take(n).enumerate())
                .map(|(i, d)| (self.fitted[i] + top(i), d["kind"] == "sled"))
                .collect();
        }
        // on the runners' grid (#259): each its pitches less the reveal
        if self.slots > 0 && self.pitches[0] > 0 {
            let front =
                |i: usize| self.pitches[i] as f64 * self.runner_pitch - self.reveal + top(i);
            return (0..n).map(|i| (front(i), false)).collect();
        }
        let top = |i: usize| i + 1 == n && self.drawer_h > 0.0;
        (0..n)
            .map(|i| (if top(i) { self.drawer_h } else { self.front_h }, false))
            .collect()
    }

    /// The space left open over a stack (#393), in mm.
    pub fn open(&self) -> f64 {
        let o = if self.inset { self.t } else { 0.0 };
        let fronts: Vec<f64> = self.fronts().iter().map(|f| f.0).collect();
        open_above(self.h - self.plinth - 2.0 * o, self.reveal, &fronts)
    }
}
