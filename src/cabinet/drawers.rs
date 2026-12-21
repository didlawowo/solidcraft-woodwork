//! Drawers: an overlay front with a box behind it, a component of its own on a slider joint.

use super::input::Input;
use super::Cabinet;
use crate::fittings;
use crate::hardware;
use crate::kit::mm;
use serde_json::json;

pub const SLIDE: f64 = 12.7; // ball-bearing drawer slide, each side
                             // The box stays a panel thickness and this much inside its front's lower and upper edge: the
                             // lowest box then clears the cabinet's bottom, and the highest its top, by this and the gap.
pub const BOX_CLEAR: f64 = 8.0;
pub const BOX_BEHIND: f64 = 10.0; // room behind a box on slides, which stop it themselves
                                  // The bottom in a groove (#247) round all four of the box's boards: this deep into each, its
                                  // underside this far up from their lower edge.
pub const BOTTOM_GROOVE: f64 = 6.0;
pub const BOTTOM_UP: f64 = 10.0;
/// How far the runner strips stop short of the front (#261): the face of the carcass stays
/// clean with an empty slot, and the drawer's bottom still reaches past them.
pub const STOP: f64 = 20.0;
/// How far the slide's edge stands from the box side's edge when the slide is at the bottom or
/// the top of it (#279): the drawer member (35 mm) then stands level with the bottom board's
/// underside, the groove's floor (`BOTTOM_UP`), as long as the bottom's groove does not lift
/// the slide (see `slide_z`).
pub const SLIDE_EDGE: f64 = 5.0;
const HANDLE_EDGE: f64 = 40.0; // a handle at the top or bottom: from the front's edge

/// A cabinet's drawers bottom up (#393): each front's height as an expression and in mm, and
/// whether it is a sled. The remembered stack, each its own height; else the one Drawers and
/// Drawer front height give, all box drawers: alike, or the top one `drawer_height` and the rest
/// sharing what is left, or beside doors all `drawer_height` (`Input::fronts`, in mm).
fn stack(cabinet: &Cabinet) -> Vec<(String, f64, bool)> {
    let Cabinet {
        eh,
        epl,
        ein,
        er,
        edh,
        ..
    } = cabinet;
    let fronts = cabinet.input.fronts();
    if cabinet.input.stack.is_some() {
        return (fronts.into_iter())
            .map(|(front, sled)| (mm(front), front, sled))
            .collect();
    }
    let count = fronts.len();
    // On the runners' grid (#259): each front its pitches less the reveal.
    if cabinet.input.slots > 0 {
        let pitch = format!("{}_runner_pitch", cabinet.kit.prefix);
        let slots = cabinet.input.slots;
        // the top one also takes the room's remainder over the whole pitches
        let rest = match cabinet.input.topup > 1e-6 {
            true => format!(" + ({eh} - {epl} - 2*{ein} - {er} - {slots}*{pitch})"),
            false => String::new(),
        };
        return (fronts.into_iter().enumerate())
            .map(|(i, (front, sled))| {
                let k = cabinet.input.pitches[i];
                let rest = if i + 1 == count { rest.as_str() } else { "" };
                (format!("({k}*{pitch} - {er}{rest})"), front, sled)
            })
            .collect();
    }
    // The fronts' room: the height above the plinth, less the panels round inset fronts.
    let room = format!("{eh} - {epl} - 2*{ein}");
    // The fronts below the top one, and the top one.
    // ponytail: `_drawer_height` set to 0 in Parameters gives fronts of 0 and the rebuild
    // fails; all alike, or 150 beside doors, is chosen through Edit cabinet.
    let (front_h, top_h) = match edh {
        Some(edh) if cabinet.input.mixed => (edh.clone(), edh.clone()),
        Some(edh) => (
            format!(
                "(({room} - {}*{er} - {edh}) / {})",
                count + 1,
                count.max(2) - 1
            ),
            edh.clone(),
        ),
        None => {
            let equal = format!("(({room} - {}*{er}) / {})", count + 1, count.max(1));
            (equal.clone(), equal)
        }
    };
    (fronts.into_iter().enumerate())
        .map(|(i, (front, sled))| {
            let expression = if i + 1 == count { &top_h } else { &front_h };
            (expression.clone(), front, sled)
        })
        .collect()
}

/// A stack of drawers: a front, overlay or inset, and behind it a box that runs on slides. They
/// are alike, or the top one is `drawer_height` and the rest share what is left, or beside
/// doors all are `drawer_height`; or each its own height and kind, from a drawer stack (#393),
/// a sled being a bottom and a front, no box.
pub fn build(cabinet: &Cabinet) {
    let Cabinet {
        kit,
        ew,
        eh,
        et,
        eiw,
        eshelf_d,
        er,
        ein,
        efront,
        eback,
        edraw,
        ..
    } = cabinet;
    let Input {
        d,
        t,
        drawers,
        front_h: front_mm,
        drawer_h,
        inset,
        reveal,
        mixed,
        drawer_z,
        box_t,
        box_h: heights,
        runner,
        strip,
        under,
        box_fingers: fingers,
        integrated,
        stack: remembered,
        ..
    } = cabinet.input;
    let panel =
        |part: &str, corner: [&str; 3], size: [&str; 3]| kit.panel(part, corner, size, None);
    let count = drawers as usize;
    // Shaker fronts only where every front is tall and wide enough for its frame, and not
    // integrated: the width less the panels round inset fronts and the reveals.
    let framed = cabinet.input.framed_drawers;
    let gap_mm = er;
    // Each drawer's front height and lower edge, as expressions and the edge in mm, and whether
    // it is a sled, from the cabinet's stack (`stack`): bottom up, a reveal under each. The
    // fronts below are counted in runs of the same height, `(height + reveal) * n`.
    let all = stack(cabinet);
    let places: Vec<(String, String, f64, bool)> = (all.iter().enumerate())
        .map(|(i, (front, _, sled))| {
            let mut runs: Vec<(&String, f64, usize)> = Vec::new();
            for (below, below_mm, _) in &all[..i] {
                match runs.last_mut() {
                    Some(run) if run.0 == below => run.2 += 1,
                    _ => runs.push((below, *below_mm, 1)),
                }
            }
            let (z, z_mm) = match runs.is_empty() {
                true => (format!("{edraw} + ({front} + {gap_mm}) * 0"), drawer_z),
                false => (
                    (runs.iter())
                        .map(|(h, _, n)| format!(" + ({h} + {gap_mm}) * {n}"))
                        .fold(edraw.clone(), |z, run| z + &run),
                    (runs.iter()).fold(drawer_z, |z, (_, h, n)| z + (h + reveal) * *n as f64),
                ),
            };
            (front.clone(), z, z_mm, *sled)
        })
        .collect();
    // Wooden runners: the box stands `play` clear of each side, on a bottom wider than it that
    // runs in a groove `depth` deep in each side, `play` short of its end and round it.
    // On strip runners (#146) there is no groove: the bottom runs on a strip on each side.
    let strip = strip.map(|[st, sh]| {
        [
            kit.parameter("strip_thickness", st, "drawer runner strip thickness"),
            kit.parameter("strip_height", sh, "drawer runner strip height"),
        ]
    });
    let wood = runner.map(|[depth, play]| {
        [
            match strip {
                Some(_) => String::new(),
                None => kit.parameter("runner_depth", depth, "wooden runner groove depth"),
            },
            kit.parameter("runner_play", play, "wooden runner play round the bottom"),
        ]
    });
    // The runner's play round the bottom, on dado and strip runners.
    let play = wood.as_ref().map(|w| w[1].clone()).unwrap_or_default();
    // A runner drawer's bottom (a box's or a sled's): across the opening into the grooves, or
    // over the strips, from `out` in from the cabinet's side.
    let out = wood.as_ref().map(|[depth, play]| match strip {
        Some(_) => format!("{et} + {play}"),
        None => format!("{et} - {depth} + {play}"),
    });
    // A sled's bottom (#393): a parameter while there is a sled.
    let sb = (places.iter().any(|p| p.3)).then(|| {
        kit.parameter(
            "sled_bottom",
            cabinet.input.sled_bottom,
            "sled bottom thickness",
        )
    });
    // The false back's distance from the box's back (#290): a parameter while there is one.
    // A cabinet that has it keeps it at 0 when the false back is taken away, so a later Edit
    // reads 0 and not the old value.
    let used = cabinet.input.false_back > 0.0;
    let false_back = (wood.is_some() && (used || kit.has("false_back"))).then(|| {
        kit.parameter(
            "false_back",
            cabinet.input.false_back,
            "drawer false back from the box's back",
        )
    });
    // The runners' grid (#259): the pitch as a parameter while the cabinet takes it (no doors,
    // dado runners), its drawers or none, which the grooves' pattern spaces by; one turned off
    // goes to 0, as a stale value would bring the grid back on the next Edit (`edit::SIZES`).
    // Before the boxes' parameters, which a cabinet with no drawers returns without.
    let pitch = cabinet.input.runner_pitch;
    let epitch = (pitch > 0.0 || kit.has("runner_pitch"))
        .then(|| kit.parameter("runner_pitch", pitch, "runner pitch"))
        .filter(|_| pitch > 0.0);
    let grid = cabinet.input.slots > 0;
    // The box's boards (sides, front and back) and its bottom: parameters while there are boxes.
    // (the runners' grid's grooves need the bottom's, with no drawers yet too, #259)
    let [bt, bb] = match count > 0 || grid {
        true => [
            kit.parameter("drawer_thickness", box_t[0], "drawer box board thickness"),
            kit.parameter("drawer_bottom", box_t[1], "drawer box bottom thickness"),
        ],
        false => return,
    };
    // The bottom's tab (#181): a parameter while drawers have one.
    let tab_p = (cabinet.input.handles == "tab")
        .then(|| kit.parameter("tab_width", cabinet.input.tab_w, "drawer bottom tab width"));
    // Lower sides and back (#221): parameters only when asked, each capped by what it stands
    // beside, so a taller value in Parameters gives the full height instead of a box that
    // pokes out.
    let [side_p, back_p] = [
        ("drawer_side_height", heights[0], "drawer box side height"),
        ("drawer_back_height", heights[1], "drawer box back height"),
    ]
    .map(|(key, mm_value, comment)| {
        let used = mm_value > 0.0;
        used.then(|| kit.parameter(key, mm_value, comment))
    });
    // Undermount slides (Blum's rule): the box 42 mm narrower inside than the opening, and as
    // long as the slide.
    // On runners (dado or strip) the box stands the play off each side (#285): on strips the
    // box's sides are at the cabinet's sides, the strips under its bottom.
    let (box_w, gap_x) = match (&wood, under) {
        (Some([_, play]), _) => (format!("({eiw} - 2*{play})"), play.clone()),
        (_, true) => (
            format!("({eiw} - 42 mm + 2*{bt})"),
            format!("(21 mm - {bt})"),
        ),
        _ => (format!("({eiw} - 2*HW_slide_t)"), "HW_slide_t".into()),
    };
    let label = cabinet.input.slide.1;
    // On runners (dado or strip, no stop) the box runs to the back and stops against it (#257),
    // so a push lands on the back and not on the front: from where it starts (`eback`, a reveal
    // before the carcass under an overlay front) to the back's front face.
    let box_d = match (under, &wood) {
        (true, _) => label.to_string(),
        (_, Some(_)) => format!("({eshelf_d} + {ein} - ({eback}))"),
        (_, None) => format!("({eshelf_d} - {})", mm(BOX_BEHIND)),
    };
    // An overlay front laps the carcass by a panel; an inset one is already inside it, but
    // beside doors it clears the rail as an overlay one does.
    let lift = match inset && !mixed {
        true => mm(BOX_CLEAR),
        false => format!("({et} + {})", mm(BOX_CLEAR)),
    };
    // The runners' grid (#259): one groove per pitch up each side, whether or not a drawer
    // uses it, as one cut and one pattern: 4 commands for the cabinet instead of 2 a drawer.
    // The grooves start at the bottom the drawers stand on in the first slot, less the play,
    // so a bottom tab (no `lift` under it) and a grip edge at the bottom (whose gap raises the
    // front and its box) put them where the bottom's own groove would be; then one pitch apart.
    // A sled's tongue runs in them too (its bottom lower by what it is thicker, below).
    if let (Some([depth, play]), Some(epitch), true, None) = (&wood, &epitch, grid, &strip) {
        let low = match &cabinet.egap {
            Some(gap) if cabinet.input.handles == "grip" && cabinet.input.handle_at == "bottom" => {
                format!("{edraw} + {gap}")
            }
            _ => edraw.clone(),
        };
        let base = match tab_p.is_some() {
            true => low,
            false => format!("{low} + {lift}"),
        };
        let (gz, gh) = (format!("{base} - {play}"), format!("{bb} + 2*{play}"));
        let gd = format!("{ein} + {eshelf_d} + 1 mm");
        let sides = [
            ("Side L", format!("{et} - {depth}")),
            ("Side R", format!("{ew} - {et}")),
        ];
        for (side, gx) in sides {
            let target = [format!("{} {side}", kit.name)];
            let part = format!("{side} runner 1");
            kit.panel(&part, [&gx, "-1 mm", &gz], [depth, &gd, &gh], Some(&target));
            kit.push((
                "solid.pattern.rectangular",
                json!({
                    "features": [format!("{} {part}", kit.name)],
                    "name": format!("{} {side} runners", kit.name),
                    "dir1": [0, 0, 1], "count1": cabinet.input.slots, "spacing1": epitch,
                }),
            ));
        }
    }
    if count == 0 {
        return;
    }
    let back_y = format!("{eback} + {box_d} - {bt}");
    // The top drawer's box reaches up to just under the top, or under the rail between the
    // drawers and the doors when there is one above them.
    let limit = match &cabinet.erail {
        Some(rail) if !cabinet.input.drawers_top => rail.clone(),
        _ => format!("({eh} - {et})"),
    };
    // A bottom tab's bottom reaches out under the slides to the front's edges (#284) while the
    // lowest box side keeps their members (45 mm, at its mid-height) above it: a low front
    // with a thick bottom keeps it as wide as the box.
    // ponytail: the guard is a build-time number: it does not follow `Cabinet_height`,
    // `Cabinet_thickness`, `Cabinet_plinth` nor `Cabinet_drawer_bottom`, so a cabinet made
    // shorter, its panels or its drawer bottom made thicker, or its plinth raised after the
    // build can leave the slide's members over the widened bottom. It is one guard for the
    // whole stack, the lowest drawer's, so a low drawer keeps every bottom as wide as the box.
    let lowest = match drawer_h > 0.0 {
        true => front_mm.min(drawer_h),
        false => front_mm,
    };
    let lift_mm = if inset && !mixed {
        BOX_CLEAR
    } else {
        t + BOX_CLEAR
    };
    let wide = lowest - lift_mm - box_t[1] >= hardware::MEMBERS[0].2;
    for (i, (front_h, z, z_mm, sled)) in places.iter().enumerate() {
        let (z, sled) = (z.clone(), *sled);
        let drawer = format!("Drawer {}", i + 1);
        // A sled has a front of its own, never the box's (it has none).
        let integrated = integrated && !sled;
        // On strip runners only the lowest box has a board under it (#444): the others go down
        // until their strip's lower edge is level with the top of the front below, so the box
        // under it, which reaches up to that strip, clears the front above it on its way out.
        let lift = match strip.is_some() && i > 0 {
            true => format!("({} - {gap_mm})", mm(BOX_CLEAR)),
            false => lift.clone(),
        };
        // this front's height before a grip edge shortens it
        let full_h = front_h;
        // A groove or grip edge on the top edge, or the bottom one when asked (#230); a grip
        // edge's front stops the grip gap short of it, and its box with it.
        let top = cabinet.input.handle_at != "bottom";
        let (z, front_h) = cabinet.gripped(&z, front_h, top);
        let front_h = &front_h;
        // Bottom tab (#247, inset fronts): the bottom is the drawer's lowest part, at the front's
        // lower edge, and the front and the box stand on it; the box clears only above.
        let tabbed = tab_p.is_some();
        let box_h = match tabbed {
            true => format!("({front_h} - {lift})"),
            false => format!("({front_h} - 2*{lift})"),
        };
        let low = z.clone();
        // the front's lower edge, where a sled's bottom stands over (#393)
        let edge = low.clone();
        // The front's top edge: the side's forward section stops there (#343).
        let front_top = format!("{low} + {front_h}");
        let (z, front_h) = match tabbed {
            true => (format!("{z} + {bb}"), format!("({front_h} - {bb})")),
            false => (z, front_h.clone()),
        };
        let front_h = &front_h;
        let side = if cabinet.shared_reveal && !cabinet.input.inset {
            format!("({gap_mm}/2)")
        } else {
            gap_mm.to_string()
        };
        let front_w = format!("{ew} - 2*{ein} - 2*{side}");
        let x0 = format!("{ein} + {side}");
        // Lying across, in the middle of the front unless the top or the bottom is asked for.
        // A glass front's handle goes in the middle of a rail, clear of the pane: the bottom one
        // when asked, else the top one (auto too; the middle is refused, `input`).
        let rail = (cabinet.eframe.as_ref())
            .filter(|_| framed && cabinet.input.glass)
            .map(|[fw, _]| format!("{fw}/2"));
        let handle_z = match (cabinet.input.handle_at, rail) {
            ("bottom", Some(half)) => format!("{z} + {half}"),
            (_, Some(half)) => format!("{z} + {front_h} - {half}"),
            ("top", None) => format!("{z} + {front_h} - {}", mm(HANDLE_EDGE)),
            ("bottom", None) => format!("{z} + {}", mm(HANDLE_EDGE)),
            _ => format!("{z} + {front_h}/2"),
        };
        kit.open(&drawer);
        // Integrated (#163): no front of its own, the box's front board takes its size and place.
        let front = match integrated {
            true => format!("{drawer} Box front"),
            false => format!("{drawer} Front"),
        };
        // An integrated front is exactly as wide as the box (#223): reaching past its sides,
        // their fingers would end in closed mortises in its back. The slide gap shows.
        let (x0, front_w) = match integrated {
            true => (format!("{et} + {gap_x}"), box_w.clone()),
            false => (x0, front_w),
        };
        cabinet.front(
            &front,
            [&x0, efront, &z],
            [&front_w, et, front_h],
            true,
            framed,
        );
        cabinet.handle(&front, &format!("{ew}/2"), &handle_z, 0);
        cabinet.grooves(&front, [&x0, efront, &z], [&front_w, et, front_h]);
        cabinet.grip(&front, [&x0, efront, &z], [&front_w, et, front_h], top);
        // The box touches the back of the front. Its sides run the full depth; front, back
        // and bottom sit between them.
        let (x, y, z) = (
            format!("{et} + {gap_x}"),
            eback.clone(),
            match tabbed {
                true => low,
                false => format!("{low} + {lift}"),
            },
        );
        // On strips the bottom goes up by as much of the strip as `BOX_CLEAR` leaves under it,
        // so the strip stays clear of the carcass bottom, rail or drawer below.
        let rise = (strip.as_ref()).map(|[_, sh]| format!("max(0 mm, {sh} - {})", mm(BOX_CLEAR)));
        let z = match &rise {
            Some(rise) => format!("{z} + {rise}"),
            None => z,
        };
        // On runners, and with a bottom tab, the bottom is under the box, and the box's boards
        // stand on it.
        let (bz, box_h) = match wood.is_some() || tabbed {
            true => (format!("{z} + {bb}"), format!("({box_h} - {bb})")),
            false => (z.clone(), box_h),
        };
        // On strip runners (#285) the box's sides stand close to the cabinet's sides and reach
        // up to just under the strip above (the next drawer's strip is a kicker, so a drawer
        // pulled out does not tip); the top drawer's reach up to just under the top, or under
        // the rail. The front's height stays as it is.
        let box_h = match &rise {
            Some(rise) => {
                let under_strip = format!("({full_h} - {lift} - {rise} - {play} - {bb})");
                match (i + 1 == count, remembered.is_some()) {
                    (true, false) => format!("({limit} - {play}) - ({bz})"),
                    // a stack's top drawer: as the others', but never into the top (#393)
                    (true, true) => format!("min({under_strip}, ({limit} - {play}) - ({bz}))"),
                    _ => under_strip,
                }
            }
            None => box_h,
        };
        // the sides, the back as high as them unless asked; the front stays full height
        let side_h = match &side_p {
            Some(p) => format!("min({box_h}, {p})"),
            None => box_h.clone(),
        };
        // The back up to the box's height (#242), lower or taller than the sides; its corners
        // join them over the height they share (finger-jointed: their fingers, below), and above
        // the sides it stands whole.
        let (back_h, back_run) = match &back_p {
            Some(p) => (format!("min({box_h}, {p})"), format!("min({side_h}, {p})")),
            None => (side_h.clone(), side_h.clone()),
        };
        let right = format!("{x} + {box_w} - {bt}");
        let inner_x = format!("{x} + {bt}");
        let inner_w = format!("{box_w} - 2*{bt}");
        // An integrated front stands before the box, so the bottom starts right behind it.
        let (inner_y, inner_d) = match integrated {
            true => (y.clone(), format!("{box_d} - {bt}")),
            false => (format!("{y} + {bt}"), format!("{box_d} - 2*{bt}")),
        };
        // Bottom tab (#181, #247): the bottom, under the box and the front with its underside at
        // `tz`, runs on from the front's face (`ty`) to `TAB_OUT` past it, `tab_width` wide
        // (never wider than the box), its two front corners rounded.
        let tab = |tz: &str, ty: &str| {
            let Some(tab_p) = &tab_p else { return };
            let w = format!("min({tab_p}, {box_w})");
            let r = mm(fittings::TAB_R);
            let tx = format!("{ew}/2 - {w}/2");
            let ty0 = format!("{efront} - {}", mm(fittings::TAB_OUT));
            let bottom = [format!("{} {drawer} Bottom", kit.name)];
            let name = format!("{} {drawer} Bottom tab", kit.name);
            let boxes = [
                (
                    tx.clone(),
                    format!("{ty0} + {r}"),
                    w.clone(),
                    format!("({ty}) - ({ty0}) - {r} + 1 mm"),
                    "1",
                ),
                (
                    format!("{tx} + {r}"),
                    ty0.clone(),
                    format!("{w} - 2*{r}"),
                    format!("2*{r}"),
                    "2",
                ),
            ];
            for (bx, by, length, width, k) in boxes {
                kit.push((
                    "solid.box",
                    json!({
                        "corner": kit.at(&bx, &by, tz), "length": length, "width": width,
                        "height": bb, "operation": "join", "targets": bottom, "name": format!("{name} {k}"),
                    }),
                ));
            }
            for (k, cx) in [format!("{tx} + {r}"), format!("{tx} + {w} - {r}")]
                .into_iter()
                .enumerate()
            {
                kit.push((
                    "solid.cylinder",
                    json!({
                        "base": kit.at(&cx, &format!("{ty0} + {r}"), tz), "axis": [0, 0, 1],
                        "diameter": format!("2*{r}"), "height": bb, "operation": "join",
                        "targets": bottom, "name": format!("{name} corner {}", k + 1),
                    }),
                ));
            }
            // A cove under the part past the front, for a finger to hook from below (#256): a
            // cylinder along the tab's width, its axis under the tab's underside, shallow.
            let (cr, depth) = (mm(fittings::COVE_R), mm(fittings::COVE_DEPTH));
            let cy = format!("{efront} - {}", mm(fittings::TAB_OUT / 2.0));
            let cz = format!("{tz} - {cr} + min({depth}, {bb}/2)");
            kit.push((
                "solid.cylinder",
                json!({
                    "base": kit.at(&format!("{tx} - 1 mm"), &cy, &cz), "axis": [1, 0, 0],
                    "diameter": format!("2*{cr}"), "height": format!("{w} + 2 mm"),
                    "operation": "cut", "targets": bottom, "name": format!("{name} cove"),
                }),
            ));
        };
        // The bottom in a groove (#247): `BOTTOM_GROOVE` larger on each edge, its underside at
        // `gz`, and that box cut from the four boards round it (stopped grooves in a
        // finger-jointed box's front and back, which run on through the sides).
        let grooved = |gz: &str| {
            let g = mm(BOTTOM_GROOVE);
            let (gx, gy) = (format!("{inner_x} - {g}"), format!("{inner_y} - {g}"));
            let (gw, gd) = (format!("{inner_w} + 2*{g}"), format!("{inner_d} + 2*{g}"));
            let boards = ["Left", "Right", "Box front", "Box back"];
            let targets: Vec<String> = (boards.iter())
                .map(|b| format!("{} {drawer} {b}", kit.name))
                .collect();
            let groove = format!("{drawer} Bottom groove");
            kit.panel(&groove, [&gx, &gy, gz], [&gw, &gd, &bb], Some(&targets));
            panel(&format!("{drawer} Bottom"), [&gx, &gy, gz], [&gw, &gd, &bb]);
        };
        // A sled has no box (#393): only its bottom and its front, below.
        if !sled {
            // Finger-jointed into an integrated front, the sides run forward through it.
            // ponytail: an inset front on runners with less play than reveal leaves the fingers
            // proud of the front's edge by the difference.
            let (side_y, side_d) = match integrated && fingers {
                true => (efront.clone(), format!("({box_d} + {et})")),
                false => (y.clone(), box_d.clone()),
            };
            panel(
                &format!("{drawer} Left"),
                [&x, &side_y, &bz],
                [&bt, &side_d, &side_h],
            );
            panel(
                &format!("{drawer} Right"),
                [&right, &side_y, &bz],
                [&bt, &side_d, &side_h],
            );
            // With finger joints (#131) the box's front and back run through the sides to the
            // outside, as wide as the box.
            let (end_x, end_w) = match fingers {
                true => (x.clone(), box_w.clone()),
                false => (inner_x.clone(), inner_w.clone()),
            };
            if !integrated {
                panel(
                    &format!("{drawer} Box front"),
                    [&end_x, &y, &bz],
                    [&end_w, &bt, &box_h],
                );
            }
            panel(
                &format!("{drawer} Box back"),
                [&end_x, &back_y, &bz],
                [&end_w, &bt, &back_h],
            );
            // Runner and strip drawers (#258): a false back between the sides, as high as them, its
            // back face `false_back` (#290) in front of the box's back end: a stop line that keeps
            // the contents in the front part, as a runner drawer pulled too far tips out.
            if let (Some(fb), true, true) = (&false_back, used, wood.is_some()) {
                panel(
                    &format!("{drawer} False back"),
                    [&inner_x, &format!("{y} + {box_d} - {fb} - {bt}"), &bz],
                    [&inner_w, &bt, &side_h],
                );
            }
            if fingers {
                // The four upright corners: an odd count of fingers as wide as the boards are
                // thick, the sides keeping the outer ones; one box cut per board at each corner and
                // two patterns up the box, shared by the four (as `joint::finger` does the shell).
                // The front corners over the sides' height, the front above them left whole; the
                // back's over its own (#221), lower when Drawer back height asks, the sides whole
                // above it. Each height its own pair of rows.
                let front_t = if integrated { et.clone() } else { bt.clone() };
                let mut runs: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
                for (side, sx) in [("Left", x.clone()), ("Right", right.clone())] {
                    let boards = [
                        ("Box front", side_y.clone(), front_t.clone(), side_h.clone()),
                        ("Box back", back_y.clone(), bt.clone(), back_run.clone()),
                    ];
                    for (end, ey, deep, run) in boards {
                        let w = format!("(({run}) / (2*floor(({run}) / (2*{bt})) + 1))");
                        let at = match runs.iter().position(|r| r.0 == run) {
                            Some(at) => at,
                            None => {
                                runs.push((run.clone(), Vec::new(), Vec::new()));
                                runs.len() - 1
                            }
                        };
                        for (board, other, first, is_side) in
                            [(side, end, w.clone(), true), (end, side, mm(0.0), false)]
                        {
                            let target = [format!("{} {drawer} {board}", kit.name)];
                            let part = format!("{drawer} {board} finger {other}");
                            let z0 = format!("{bz} + {first}");
                            kit.panel(&part, [&sx, &ey, &z0], [&bt, &deep, &w], Some(&target));
                            let list = if is_side {
                                &mut runs[at].1
                            } else {
                                &mut runs[at].2
                            };
                            list.push(format!("{} {part}", kit.name));
                        }
                    }
                }
                let mut k = 0;
                for (run, sides, ends) in runs {
                    let half = format!("floor(({run}) / (2*{bt}))");
                    let w = format!("(({run}) / (2*{half} + 1))");
                    for (features, count) in
                        [(sides, half.clone()), (ends, format!("({half} + 1)"))]
                    {
                        k += 1;
                        kit.push((
                        "solid.pattern.rectangular",
                        json!({
                            "features": features, "name": format!("{} {drawer} fingers {k}", kit.name),
                            "dir1": [0, 0, 1], "count1": count, "spacing1": format!("2*{w}"),
                        }),
                    ));
                    }
                }
            }
            // The side's forward section (the fingers) is as tall as its own front (#343): the
            // front's top edge cuts off what stands above it, as under a grip edge's gap.
            if integrated && fingers {
                // ponytail: the app refuses a box of no size, so the notch is never less than a
                // thousandth of a millimetre: it takes nothing off then.
                let over = format!("max({}, ({bz} + {side_h}) - {front_top})", mm(0.001));
                for (side, sx) in [("Left", x.clone()), ("Right", right.clone())] {
                    kit.panel(
                        &format!("{drawer} {side} notch"),
                        [&sx, &side_y, &front_top],
                        [&bt, et, &over],
                        Some(&[format!("{} {drawer} {side}", kit.name)]),
                    );
                }
            }
        }
        // The slide (or runner): straight out of the front, as far as its type travels.
        let travel = cabinet.input.slide_type.1;
        let back_mm = if inset { t } else { -reveal };
        let at = [0.0, -d / 2.0 + back_mm, *z_mm];
        if under {
            // The bottom raised for the runners, the back notched over them at each lower
            // corner (35 mm from the box's outside), the runners' rear hooks' holes in the
            // back (the left one named as a slide's first hole, which the cut list counts),
            // and a runner model under each side.
            let lift_b = format!("{z} + {}", mm(hardware::UNDER_RECESS));
            grooved(&lift_b);
            let back = format!("{drawer} Box back");
            let target = [format!("{} {back}", kit.name)];
            let (y0, hook_z) = (format!("{back_y} - 1 mm"), format!("{lift_b} + 7 mm"));
            let kind = cabinet.input.slide_type.0;
            let ends = [
                (x.clone(), format!("{x} + 17.5 mm"), "Left"),
                (
                    format!("{x} + {box_w} - 35 mm"),
                    format!("{x} + {box_w} - 17.5 mm"),
                    "Right",
                ),
            ];
            for (k, (notch_x, hook_x, side)) in ends.iter().enumerate() {
                kit.panel(
                    &format!("{back} notch {}", k + 1),
                    [notch_x, &y0, &format!("{z} - 1 mm")],
                    [
                        "35 mm",
                        &format!("{bt} + 2 mm"),
                        &format!("{} + 1 mm", mm(hardware::UNDER_RECESS)),
                    ],
                    Some(&target),
                );
                let at = kit.at(hook_x, &format!("{back_y} + {bt}"), &hook_z);
                let what = format!("{side} slide 1 ({label}, {kind})");
                fittings::hole(kit, &back, at, [0, -1, 0], "6 mm", "10 mm", &what);
                let runner_x = match k {
                    0 => format!("{inner_x} + {}", mm(hardware::UNDER_SIZE[0] / 2.0)),
                    _ => format!("{right} - {}", mm(hardware::UNDER_SIZE[0] / 2.0)),
                };
                let model = format!("{} {label}", hardware::SLIDE_UNDER);
                let component = format!("{} {drawer}", kit.name);
                let upright = hardware::upright([0, -1, 0]);
                hardware::copy(
                    kit,
                    &model,
                    &component,
                    kit.at(&runner_x, &y, &z),
                    upright,
                    None,
                );
            }
            kit.close(&drawer, None, "slider", "slide", at, [0, -1, 0], travel);
            continue;
        }
        if let (Some([depth, play]), Some(out)) = (&wood, &out) {
            let length = format!("{ew} - 2*({out})");
            // The bottom's upper face less a box drawer's bottom: where the bottom (or a
            // sled's tongue) runs in the groove.
            let mut tongue = z.clone();
            // A sled's bottom: on the runners' grid (#259) lower by what it is thicker than a
            // box drawer's, so its tongue runs in the grid's grooves; else from `z`, its own
            // groove round its tongue.
            // Off the grid on dado runners a sled's bottom stands 5 mm over its front's lower
            // edge, its own groove round its tongue, so a low front holds it (`input`'s
            // `sled_least`); the lowest one over an overlay cabinet's bottom panel.
            let sz = match (grid, &sb, &strip) {
                (true, Some(sb), _) => format!("{z} - ({sb} - {bb})"),
                (false, Some(_), None) if i == 0 && !inset => {
                    format!("max({edge} + 5 mm, {} + {et} + 1 mm)", cabinet.epl)
                }
                (false, Some(_), None) => format!("{edge} + 5 mm"),
                _ => z.clone(),
            };
            match (sled, &sb) {
                // A sled (#393): its bottom `sled_bottom` thick, from a dado across the back of
                // the front (half the front deep, joined through `joint`) to the back; on dado
                // runners its two side edges rabbeted from below to a tongue as thick as a box
                // drawer's bottom, `depth` in, which runs in the same grooves.
                (true, Some(sb)) => {
                    let (by, bd) = (format!("{y} - {et}/2"), format!("{box_d} + {et}/2"));
                    let bottom = format!("{drawer} Bottom");
                    panel(&bottom, [out, &by, &sz], [&length, &bd, sb]);
                    if strip.is_none() {
                        tongue = format!("{sz} + {sb} - {bb}");
                        let target = [format!("{} {bottom}", kit.name)];
                        let (ry, rd) = (format!("{by} - 1 mm"), format!("{bd} + 2 mm"));
                        let (rz, rh) = (format!("{sz} - 1 mm"), format!("{sb} - {bb} + 1 mm"));
                        let sides = [
                            ("L", format!("{out} - 1 mm")),
                            ("R", format!("{out} + {length} - {depth}")),
                        ];
                        for (side, rx) in sides {
                            let rw = format!("{depth} + 1 mm");
                            let part = format!("{bottom} rabbet {side}");
                            kit.panel(&part, [&rx, &ry, &rz], [&rw, &rd, &rh], Some(&target));
                        }
                    }
                    let joint = crate::joint::Joint {
                        face: front.clone(),
                        end: bottom,
                        at: [out.clone(), y.clone(), format!("{sz} + {sb}/2")],
                        into: [0, 1, 0],
                        out: [0, 0, -1],
                        along: [1, 0, 0],
                        run: length.clone(),
                        single: false,
                        between: false,
                        fixed: None,
                    };
                    cabinet.joinery.dado(&joint, &format!("{et}/2"), sb);
                }
                _ => {
                    // with a tab it runs on under the front, which stands on it
                    let (by, bd) = match tabbed {
                        true => (efront.to_string(), format!("{box_d} + {et}")),
                        false => (y.clone(), box_d.clone()),
                    };
                    panel(
                        &format!("{drawer} Bottom"),
                        [out, &by, &z],
                        [&length, &bd, &bb],
                    );
                    tab(&z, efront);
                }
            }
            kit.close(&drawer, None, "slider", "slide", at, [0, -1, 0], travel);
            // Its strip on each side, under the bottom from a set-back behind the front to the
            // back (#261), in the cabinet's component: `<Side> strip <n>`, a board of the cut
            // list. The box's bottom still reaches in front of them.
            // ponytail: the strips' screw holes are not drilled.
            if let Some([st, sh]) = &strip {
                // #261: the strips stop short of the front, so the face of the carcass stays
                // clean with an empty slot; the box's bottom rides over their front ends.
                let (stop, deep) = (
                    format!("({ein} + {})", mm(STOP)),
                    format!("({eshelf_d} - {})", mm(STOP)),
                );
                let sides = [
                    ("Side L", et.clone()),
                    ("Side R", format!("{ew} - {et} - {st}")),
                ];
                for (side, sx) in sides {
                    let part = format!("{side} strip {}", i + 1);
                    let sz = format!("{z} - {sh}");
                    panel(&part, [&sx, &stop, &sz], [st, &deep, sh]);
                }
                continue;
            }
            // Its groove in each side, from the front to the back, in the cabinet's component:
            // named `<Side> runner <n>`, which the cut list notes.
            // ponytail: the groove runs out at the front, unlike the strips (#261): the bottom
            // slides out of it, so a set-back there would lock the drawer in. The dado half of
            // #261 is open: it needs another design (the drawer in from the back, or a bottom
            // that does not run in the groove).
            // The grid's grooves are cut once for the cabinet, above (#259).
            if grid {
                continue;
            }
            let (gz, gh) = (format!("{tongue} - {play}"), format!("{bb} + 2*{play}"));
            let gd = format!("{ein} + {eshelf_d} + 1 mm");
            let sides = [
                ("Side L", format!("{et} - {depth}")),
                ("Side R", format!("{ew} - {et}")),
            ];
            for (side, gx) in sides {
                let target = [format!("{} {side}", kit.name)];
                let part = format!("{side} runner {}", i + 1);
                kit.panel(&part, [&gx, "-1 mm", &gz], [depth, &gd, &gh], Some(&target));
            }
            continue;
        }
        match tabbed {
            // under the box and the front, which stand on it, as wide as the front (#284): out
            // into the slide gap under the slides (`wide`), else as wide as the box
            true => {
                let bd = format!("{box_d} + {et}");
                let (bx, bw) = match wide {
                    true => (&x0, &front_w),
                    false => (&x, &box_w),
                };
                panel(
                    &format!("{drawer} Bottom"),
                    [bx, efront, &z],
                    [bw, &bd, &bb],
                );
                tab(&z, efront);
            }
            false => grooved(&format!("{z} + {}", mm(BOTTOM_UP))),
        }
        // The slides' screw holes: in the middle of the box side's height, or at its bottom or
        // top (#279): the slide's lower edge `SLIDE_EDGE` above the box's lower edge (bottom),
        // its upper edge that far below the side's top edge (top). Into each box side
        // from outside, `HW_setback` behind the box's front and the last whole `HW_pitch`
        // before `HW_setback` from the slide's back end; and into the carcass side beside it,
        // as far behind the front of the opening. The box's are named with the slide's
        // length, which the cut list's hardware reads.
        let edge = mm(SLIDE_EDGE);
        let half = mm(hardware::MEMBERS[0].2 / 2.0); // the slide's height: its tallest member
        let slide_z = match cabinet.input.slide_position {
            // At the bottom, the hole is clear of the bottom groove: the groove's band in the
            // side is from `BOTTOM_UP` to the bottom's thickness above the box's lower edge, so
            // the hole stands a hole's diameter above the groove's top. A thick bottom's groove
            // then lifts the slide, the edge from the box's lower edge grows with it.
            "bottom" => format!(
                "{bz} + max({edge} + {half}, {} + {bb} + HW_box_screw_d)",
                mm(BOTTOM_UP)
            ),
            // At the top, the hole is clear of the bottom groove too: a side can be too short
            // for the rule and the groove at once (at its minimum height, 50 mm, with a bottom
            // of 10 mm or more), and then the slide is lifted until the hole stands a hole's
            // diameter above the groove's top, as at the bottom.
            "top" => format!(
                "{bz} + max({side_h} - {edge} - {half}, {} + {bb} + HW_box_screw_d)",
                mm(BOTTOM_UP)
            ),
            _ => format!("{bz} + {side_h}/2"),
        };
        let right_x = format!("{right} + {bt}");
        let halves = [
            ("Left", &x, 1, "Side L", et.clone(), -1),
            ("Right", &right_x, -1, "Side R", format!("{ew} - {et}"), 1),
        ];
        let (label, kind) = (cabinet.input.slide.1, cabinet.input.slide_type.0);
        let back = format!(" + floor(({label} - 2*HW_setback) / HW_pitch) * HW_pitch");
        let along = ["", back.as_str()];
        for (part, outer, into, ..) in &halves {
            for (k, along) in along.iter().enumerate() {
                let position = kit.at(outer, &format!("{y} + HW_setback{along}"), &slide_z);
                let (d, depth) = ("HW_box_screw_d", "HW_box_screw_depth");
                let what = format!("slide {} ({label}, {kind})", k + 1);
                fittings::hole(
                    kit,
                    &format!("{drawer} {part}"),
                    position,
                    [*into, 0, 0],
                    d,
                    depth,
                    &what,
                );
            }
        }
        // The slides' models (`hardware::MEMBERS`): the cabinet member against each carcass
        // side, in the cabinet's component; the drawer member against each box side, in the
        // drawer's, so it moves with the drawer; and on a 3-section slide the middle member
        // half way between, also in the drawer's.
        // ponytail: the middle member moves as far as the drawer, not half as far: that would
        // take a joint driven by the slide's, which the app does not have.
        let [(_, cabinet_t, _), _, (_, drawer_t, _)] = hardware::MEMBERS;
        let (half_c, half_d) = (mm(cabinet_t / 2.0), mm(drawer_t / 2.0));
        let middle = format!("HW_slide_t/2 + {}", mm((cabinet_t - drawer_t) / 2.0));
        let sides = [
            (et.to_string(), x.to_string(), 1),
            (format!("{ew} - {et}"), right_x.clone(), -1),
        ];
        let component = format!("{} {drawer}", kit.name);
        let upright = hardware::upright([0, -1, 0]);
        for (carcass, box_face, out) in &sides {
            let sign = if *out > 0 { "+" } else { "-" };
            let (back, to) = (if *out > 0 { "-" } else { "+" }, kit.name.as_str());
            let models = [
                (
                    hardware::SLIDE_CABINET,
                    format!("{carcass} {sign} {half_c}"),
                    to,
                ),
                (
                    hardware::SLIDE_DRAWER,
                    format!("{box_face} {back} {half_d}"),
                    &component,
                ),
                (
                    hardware::SLIDE_MIDDLE,
                    format!("{carcass} {sign} ({middle})"),
                    &component,
                ),
            ];
            let two = kind == "partial extension";
            for (model, along_x, parent) in models.iter().take(if two { 2 } else { 3 }) {
                let at = kit.at(along_x, &y, &slide_z);
                let model = format!("{model} {label}");
                hardware::copy(kit, &model, parent, at, upright, None);
            }
        }
        kit.close(&drawer, None, "slider", "slide", at, [0, -1, 0], travel);
        for (_, _, _, side, inner, out) in &halves {
            for (k, along) in along.iter().enumerate() {
                let position = kit.at(inner, &format!("{ein} + HW_setback{along}"), &slide_z);
                let what = format!("{drawer} slide {}", k + 1);
                fittings::hole(
                    kit,
                    side,
                    position,
                    [*out, 0, 0],
                    "HW_screw_d",
                    &hardware::screw_depth(et),
                    &what,
                );
            }
        }
    }
}
