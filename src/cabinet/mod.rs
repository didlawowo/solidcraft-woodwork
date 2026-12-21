//! Box carcass. X is width, Y is depth (front at 0), Z is height.
//!
//! The sizes become design parameters (`Name_width`, ...) and every panel and hole is an
//! expression over them, so the cabinet follows when a parameter is changed later. The numbers
//! in `input.rs` only check the input; the model itself is all expressions.
//!
//! This file is the carcass and the order of things; `doors.rs` and `drawers.rs` are the fronts.

mod doors;
mod drawers;
mod input;

use crate::fittings::{
    self, PinRows, CLIP, HANDLE_D, LEG_INSET, PIN_SETBACK, PITCH, STRIP, STRIP_SETBACK,
};
use crate::joint::{Joinery, Joint, BOTTOM, CARCASS, INNER};
use crate::kit::{check, mm, Kit};
use crate::Commands;
use input::Input;
use serde_json::{json, Value};

const GROOVE_INSET: f64 = 12.0; // back groove, from the rear edge
const RAIL_D: f64 = 100.0; // the rails instead of a top (`top` rails), front to back
const BACK_RAIL_H: f64 = 100.0; // the back rails' height (`back` rails, #306)
const PLAY: f64 = 0.5; // an egg-crate notch's play round the rib it takes, mm

/// What the steps of a build share: the checked input, and the sizes as expressions.
struct Cabinet<'a> {
    kit: &'a Kit,
    input: Input<'a>,
    joinery: Joinery<'a>,
    ew: String,
    eh: String,
    ed: String,
    et: String,
    ebt: String,
    epl: String,
    eiw: String, // inner width
    ech: String, // clear height
    // Depth of the sides, top and bottom, and of the shelves (which stop at the back, and
    // behind inset fronts).
    eside_d: String,
    eshelf_d: String,
    // The board the cabinet hangs by (a cleat or a hanging rail): its thickness and height.
    emount: Option<[String; 2]>,
    // The reveal around the fronts; how far the fronts' opening is inside the carcass's
    // outside (a panel when inset, which is also where the shelves start); and the y of the
    // fronts' front and back faces.
    shared_reveal: bool,
    er: String,
    /// Grooved fronts' spacing and depth parameters, on a cabinet with fronts.
    egrooves: Option<[String; 2]>,
    /// Shaker fronts' frame width and panel thickness parameters.
    eframe: Option<[String; 2]>,
    /// A grip edge's gap, the parameter `<Prefix>_grip_gap` (#230).
    egap: Option<String>,
    ein: String,
    efront: String,
    eback: String,
    ecell: String, // one compartment's width
    // The doors' lower and upper edges and height; the lowest drawer front's lower edge; the
    // top drawer's front height when it is a parameter; and with doors and drawers, the
    // fixed rail's lower face, behind the reveal between them.
    edoor: [String; 3],
    edraw: String,
    edh: Option<String>,
    erail: Option<String>,
    /// What a worktop's torsion box (#380) adds, off on every other cabinet (`Inside`).
    inside: Inside,
}

/// Internal options a worktop's torsion box (#380) passes, not dialog fields; off by default,
/// so a cabinet without them is built as before.
#[derive(Default)]
struct Inside {
    /// A fixed front board, a panel thick between the sides, bottom and top, joined as the
    /// carcass (`_front`).
    front: bool,
    /// Rounded slots, a tunnel per compartment through the front board, every cross divider and
    /// the frame back, and one per row between cross dividers through the sides and every
    /// divider (`_openings`: none, front, back, sides, both (front and back), front_sides,
    /// back_sides, all): whether the front, the back and the sides are open. A closed outer
    /// board keeps none.
    openings: [bool; 3],
    /// `cross` in mm.
    cross_mm: Option<Vec<f64>>,
    /// The dividers' centres from the left, each a parameter `<Prefix>_divider_<k>`
    /// (`_divider_at`, mm), instead of evenly spaced.
    at: Option<Vec<String>>,
    /// Cross dividers, left to right in each compartment: their centres from the front, each a
    /// parameter `<Prefix>_cross_<j>` (`_cross_at`, mm).
    cross: Option<Vec<String>>,
    /// The top and bottom over the sides (a torsion box's skins), the sides between them
    /// (`_skins`).
    skins: bool,
    /// The ribs an egg-crate (`_crate`, #380): each cross divider one board from side to side,
    /// halved into the dividers where they cross (the dividers notched from the bottom, the
    /// cross dividers from the top), glued, no fasteners there; the cross dividers joined to the
    /// skins like the dividers.
    crate_: bool,
    /// The clear height leaves no room for a row of fasteners (`joint_edge` at each end): the
    /// frame boards and cross dividers take one in the middle (`Joint::single`).
    short: bool,
    /// `at` in mm, for which compartments are alike and wide enough for a slot.
    at_mm: Option<Vec<f64>>,
    /// The slots' gap from the dividers and from the inside top and bottom, the parameter
    /// `<Prefix>_opening_margin` (`_opening_margin`, mm, 20 by default), and in mm.
    margin: (String, f64),
}

impl Inside {
    /// The front board's thickness, `t`, or 0 without one.
    fn front_t(&self, t: f64) -> f64 {
        if self.front {
            t
        } else {
            0.0
        }
    }

    fn read(kit: &Kit, p: &Value, input: &Input) -> Result<Inside, String> {
        let front = p["_front"] == true;
        let openings = match p["_openings"].as_str().unwrap_or("none") {
            "none" => [false; 3],
            "front" => [true, false, false],
            "back" => [false, true, false],
            "sides" => [false, false, true],
            "both" => [true, true, false],
            "front_sides" => [true, false, true],
            "back_sides" => [false, true, true],
            "all" => [true; 3],
            _ => return Err("`_openings` must be none, front, back, sides, both, front_sides, back_sides or all".into()),
        };
        let at_mm: Option<Vec<f64>> =
            (p["_divider_at"].as_array()).map(|all| all.iter().filter_map(Value::as_f64).collect());
        let cross: Option<Vec<f64>> =
            (p["_cross_at"].as_array()).map(|all| all.iter().filter_map(Value::as_f64).collect());
        check(
            at_mm
                .as_ref()
                .is_none_or(|at| at.len() == input.dividers as usize),
            "`_divider_at` must give each divider's centre",
        )?;
        check(
            (at_mm.is_none() && cross.is_none())
                || (input.doors == 0.0 && input.drawers == 0.0 && input.shelves == 0.0),
            "dividers placed and cross dividers take no doors, drawers or shelves",
        )?;
        // A frame board's corner is where three boards meet (it, a side and the bottom or top):
        // finger joints, each pair's own, would interleave all three into one another.
        // ponytail: refused until a corner has a joint of its own.
        check(
            !(front || input.back == "frame") || p["joints"] != "finger",
            "finger joints can't join a front board or a frame back yet, where three boards meet in a corner: choose another carcass joint",
        )?;
        let edge = kit.size(p, "joint_edge", 50.0)?;
        let short = input.clear_h <= 2.0 * edge + 10.0;
        // cross dividers meet a divider from both sides at the same place: two dados there
        // must leave 3 mm, and two single biscuits there would meet
        // (an egg-crate's cross dividers halve into the dividers: no joint there)
        let opposed = cross.as_ref().is_some_and(|c| !c.is_empty())
            && input.dividers > 0.0
            && p["_crate"] != true;
        let inside = p["joints_inner"].as_str().unwrap_or("none");
        check(
            !opposed || inside != "dado" || 2.0 * kit.size(p, "dado_depth", 6.0)? <= input.t - 3.0,
            "`dado_depth`: cross dividers on both sides of a divider would groove it through; at most (thickness - 3 mm) / 2",
        )?;
        check(
            !opposed || inside != "biscuit",
            "biscuits can't join cross dividers on both sides of a divider, where the slots would meet: choose another inside joint",
        )?;
        Ok(Inside {
            front,
            openings,
            cross_mm: cross.clone(),
            at: at_mm.as_ref().map(|at| {
                (at.iter().enumerate())
                    .map(|(k, x)| {
                        let key = format!("divider_{}", k + 1);
                        kit.parameter(&key, *x, "a divider's centre from the left")
                    })
                    .collect()
            }),
            cross: cross.map(|at| {
                (at.iter().enumerate())
                    .map(|(j, y)| {
                        let key = format!("cross_{}", j + 1);
                        kit.parameter(&key, *y, "a cross divider's centre from the front")
                    })
                    .collect()
            }),
            skins: p["_skins"] == true,
            crate_: p["_crate"] == true,
            short,
            at_mm,
            margin: {
                let mm_value = kit.size(p, "_opening_margin", 20.0)?;
                let made = openings.contains(&true);
                let id = match made {
                    true => kit.parameter("opening_margin", mm_value, "slots' gap all round"),
                    false => mm(mm_value),
                };
                (id, mm_value)
            },
        })
    }
}

/// Sizing by the drawers' inside (`sizing: drawer`): the width and depth that give the boxes
/// `drawer_width` x `drawer_depth` inside, written into `p` as its outside size. `sizing`
/// stays, so the cabinet remembers it: Edit and Apply settings work its outside out again
/// (`rebuild`), and its drawers keep their inside whatever changed (slides, boards, reveal).
pub fn from_drawers(p: &mut Value) -> Result<(), String> {
    // Match selected gives the sizes (the dialog hides Sizing then): outside sizing.
    if p["sizing"] != "drawer" || !p["_match"].is_null() {
        p["sizing"] = json!("outside");
        return Ok(());
    }
    let kit = Kit::new(p)?;
    let inside = [
        kit.size(p, "drawer_width", 0.0)?,
        kit.size(p, "drawer_depth", 0.0)?,
    ];
    check(
        inside.iter().all(|v| *v >= 50.0),
        "the drawers' inside width and depth must be 50 mm or more",
    )?;
    // The depth outside the shelves' (back, mount board, inset front) from a deep trial.
    let scale = if kit.unit == "in" { 25.4 } else { 1.0 };
    let mut trial = p.clone();
    trial["depth"] = json!(1000.0 / scale);
    trial["width"] = json!(1000.0 / scale);
    // the false back's distance is no limit on the trial: read from `p` below
    trial["false_back"] = json!(0);
    let input = input::read(&kit, &trial)?;
    check(input.drawers > 0.0, "drawer inside size needs drawers")?;
    let [bt, _] = input.box_t;
    // On runners (dado or strip) the box stands the runner's play off each side (#267, #285):
    // on strips the box's sides are at the cabinet's sides, the strips under its bottom.
    let clear = input.runner.map_or(drawers::SLIDE, |[_, play]| play);
    let w = match input.under {
        true => inside[0] + 42.0 + 2.0 * input.t, // Blum's rule
        false => inside[0] + 2.0 * (bt + clear + input.t),
    };
    // An integrated front (#163) stands before the box: one box board in the depth, not two.
    // The inside is the space before the false back (#290) when there is one, which stands its
    // thickness and `false_back` before the box's back end; else before the back board.
    let front = if input.integrated { 0.0 } else { bt };
    let false_back = match input.runner {
        Some(_) => kit.size(p, "false_back", 120.0)?,
        None => 0.0,
    };
    let behind = if false_back > 0.0 {
        bt + false_back
    } else {
        bt
    };
    let mut box_d = inside[1] + front + behind;
    // on runners the box reaches the back (#257), from a reveal before an overlay carcass
    let mut shelf_d = match input.runner {
        Some(_) => box_d - if input.inset { 0.0 } else { input.reveal },
        None => box_d + drawers::BOX_BEHIND,
    };
    if input.under {
        // the box is as long as a standard undermount slide: the shortest that holds it
        let mut ours = (crate::hardware::UNDER.iter()).filter(|s| s.0.ends_with(kit.unit));
        let slide = ours.find(|s| s.1 >= box_d - 1e-9);
        box_d = slide.ok_or("no standard undermount slide is that long")?.1;
        shelf_d = box_d + 3.0;
    }
    let d = shelf_d + 1000.0 - input.shelf_d;
    let round = |mm: f64| (mm / scale * 1e6).round() / 1e6;
    p["width"] = json!(round(w));
    p["depth"] = json!(round(d));
    Ok(())
}

/// The build's checks of the fields, without making anything: the dialog hook's (a whole build
/// costs too much of its fuel).
pub fn checked(p: &Value) -> Result<(), String> {
    let mut p = p.clone();
    from_drawers(&mut p)?;
    input::read(&Kit::new(&p)?, &p).map(|_| ())
}

/// A cabinet's drawers as they are (#393): each front's height in mm, bottom up, and whether it
/// is a sled (`Input::fronts`); the space open above them, the least front a new box drawer and
/// a new sled take,
/// the reveal, and its runners' pitch (#259, 0 off), in mm.
pub struct Drawers {
    pub fronts: Vec<(f64, bool)>,
    pub open: f64,
    pub least: f64,
    pub least_sled: f64,
    pub reveal: f64,
    pub pitch: f64,
}

pub fn drawers_of(p: &Value) -> Result<Drawers, String> {
    let input = input::read(&Kit::new(p)?, p)?;
    Ok(Drawers {
        fronts: input.fronts(),
        open: input.open(),
        least: input.least,
        least_sled: input.least_sled,
        reveal: input.reveal,
        pitch: input.runner_pitch,
    })
}

/// What fitting a stack to its room changed (#393, `input::fit`), for the run's message: `None`
/// when nothing did.
fn fitted(stack: &[Value], fronts: &[(f64, bool)]) -> Option<String> {
    let was: Vec<f64> = stack
        .iter()
        .map(|d| d["front"].as_f64().unwrap_or(0.0))
        .collect();
    let mm = |v: f64| format!("{}", (v * 10.0).round() / 10.0);
    let n = fronts.len();
    let changed: Vec<usize> = (0..n)
        .filter(|&i| (fronts[i].0 - was[i]).abs() > 1e-6)
        .collect();
    let grew = |i: usize| fronts[i].0 > was[i];
    if n < was.len() {
        let removed = match was.len() - n {
            1 => "top drawer removed".to_string(),
            k => format!("top {k} drawers removed"),
        };
        // the drawer below grown into the room, or the ones left fitted as well
        let rest = match changed.as_slice() {
            [] => String::new(),
            [i] if *i + 1 == n && grew(*i) => {
                format!(", drawer {n} grown to {} mm", mm(fronts[*i].0))
            }
            _ => (changed.iter().rev())
                .map(|&i| format!(", drawer {} {} → {} mm", i + 1, mm(was[i]), mm(fronts[i].0)))
                .collect(),
        };
        return Some(format!("Drawers: {removed}{rest}"));
    }
    let what = |i: usize| match i + 1 == n {
        true => "top drawer".to_string(),
        false => format!("drawer {}", i + 1),
    };
    let how = if changed.iter().any(|&i| grew(i)) {
        "fill"
    } else {
        "fit"
    };
    let list: Vec<String> = (changed.iter().rev())
        .map(|&i| format!("{} {} → {} mm", what(i), mm(was[i]), mm(fronts[i].0)))
        .collect();
    (!list.is_empty()).then(|| format!("Drawers: {} to {how}", list.join(", ")))
}

/// The drawer builder's message (#393): the stack, bottom up, and the space left open above.
pub fn stack_message(p: &Value) -> Result<String, String> {
    let kit = Kit::new(p)?;
    let input = input::read(&kit, p)?;
    // in the design's unit, which the open space names once
    let number = |mm: f64| kit.length(mm).trim_end_matches(kit.unit).trim().to_string();
    let drawers: Vec<String> = (input.fronts().iter())
        .map(|&(front, sled)| format!("{} {}", number(front), if sled { "sled" } else { "box" }))
        .collect();
    let drawers = match drawers.is_empty() {
        true => "none".to_string(),
        false => drawers.join(", "),
    };
    Ok(format!(
        "Drawers from the bottom: {drawers}; {} open above.",
        kit.length(input.open().max(0.0))
    ))
}

pub fn build(p: &Value) -> Result<(Commands, Value), String> {
    let kit = Kit::new(p)?;
    let input = input::read(&kit, p)?;
    let Input {
        w,
        h,
        d,
        back,
        drawers,
        doors,
        ..
    } = input;

    let parameter = |key: &str, mm_value: f64, comment: &str| kit.parameter(key, mm_value, comment);
    let ew = parameter("width", w, "outside width");
    let eh = parameter("height", h, "outside height, plinth included");
    let ed = parameter("depth", d, "outside depth, back included");
    let et = parameter("thickness", input.t, "panel thickness");
    // Dividers, the rail between drawers and doors and fixed shelves take the second method.
    let inner = input.dividers > 0.0 || input.mixed || (input.fixed && input.shelves > 0.0);
    // cross dividers (#380) are joined by the inside's method too, with no divider
    let crossed = p["_cross_at"].as_array().is_some_and(|c| !c.is_empty());
    let inner = inner || crossed;
    // The sides reach the floor below a raised bottom (not on legs or casters).
    let closed = input.plinth > 0.0 && !matches!(input.plinth_type, "legs" | "casters");
    let joinery = Joinery::new(&kit, p, (input.t, &et), inner, closed)?;
    let side_mm = if back == "overlay" { d - input.bt } else { d };
    joinery.fits(CARCASS, side_mm, p, "the sides")?;
    joinery.fits(BOTTOM, side_mm, p, "the sides")?;
    // behind a front board (#380) the dividers are a panel shallower
    let front_t = if p["_front"] == true { input.t } else { 0.0 };
    joinery.fits(
        INNER,
        input.shelf_d - front_t,
        p,
        "the dividers and the rail",
    )?;
    // a top rail's single joints: the sides' over its depth, a divider's behind inset fronts
    if input.rails {
        joinery.slot_fits(CARCASS, RAIL_D, 0.0, "a top rail")?;
        let o = if input.inset { input.t } else { 0.0 };
        if input.dividers > 0.0 {
            joinery.slot_fits(INNER, RAIL_D - o, 0.0, "a top rail over a divider")?;
        }
    }
    // a bottom rail's single joints: the sides' over its depth
    if input.bottom_rails {
        joinery.slot_fits(BOTTOM, RAIL_D, 0.0, "a bottom rail")?;
    }
    // the plinth board's ends into the sides: a biscuit runs up its height, a millimetre clear
    // of each edge; fingers need room for one pair along it (#402)
    if input.plinth > 0.0 && input.plinth_type == "board" {
        joinery.slot_fits(CARCASS, input.plinth, 1.0, "the plinth board")?;
        joinery.finger_fits(CARCASS, input.plinth, "the plinth board")?;
    }
    // a divider between fixed shelves in dados is grooved from both sides at the same height
    let both = input.fixed && input.shelves > 0.0 && input.dividers > 0.0 && !input.double;
    check(
        !both || joinery.method(INNER) != "dado" || 2.0 * kit.size(p, "dado_depth", 6.0)? <= input.t - 3.0,
        "`dado_depth`: fixed shelves on both sides of a divider would groove it through; at most (thickness - 3 mm) / 2",
    )?;
    let ebt = match back {
        "none" | "rails" => mm(0.0),
        // a board of the carcass, a panel thick (#380)
        "frame" => et.clone(),
        _ => parameter("back_thickness", input.bt, "back panel thickness"),
    };
    let inside = Inside::read(&kit, p, &input)?;
    // A plinth taken away sets its parameter to 0: Edit and Apply settings read the sizes from
    // the parameters (`edit::merge`), so a stale height would bring the plinth back.
    let epl = match input.plinth > 0.0 {
        true => parameter("plinth", input.plinth, "plinth height"),
        false if kit.has("plinth") => {
            parameter("plinth", 0.0, "plinth height");
            mm(0.0)
        }
        false => mm(0.0),
    };
    let emount = fittings::mount_sizes(&kit, input.wall_mount, input.mount_t, input.mount_h, &et);
    fittings::steel_rail(&kit, "wall_rail", input.wall_mount == "steel", w, &ew);
    // The back stands in front of a mount board, in its groove or with no back.
    let inset = emount.as_ref().map_or(mm(GROOVE_INSET), |m| m[0].clone());
    let (eside_d, eshelf_d) = match (back, &emount) {
        ("overlay", _) => (format!("({ed} - {ebt})"), format!("({ed} - {ebt})")),
        // a back in a rabbet (#288) is flush with the sides' rear edges: they run the full depth
        ("rabbet" | "frame", _) => (ed.clone(), format!("({ed} - {ebt})")),
        ("groove", _) => (ed.clone(), format!("({ed} - {inset} - {ebt})")),
        // the back rails (#306) stand at the back, a panel thick: the shelves stop in front
        ("rails", _) => (ed.clone(), format!("({ed} - {et})")),
        (_, Some([tm, _])) => (ed.clone(), format!("({ed} - {tm})")),
        _ => (ed.clone(), ed.clone()),
    };
    // Only with fronts, or when an edit took them off: the next edit that puts them back
    // takes the value up again. In mm whatever the dialog's unit.
    let er = match doors > 0.0 || drawers > 0.0 || kit.has("reveal") {
        true => kit.parameter_as(
            "reveal",
            input.reveal,
            "gap around the doors and drawer fronts",
            mm(input.reveal),
        ),
        false => mm(input.reveal),
    };
    let egrooves = (input.grooves).map(|g| fittings::groove_sizes(&kit, &g));
    let eframe = (input.frame).map(|f| fittings::frame_sizes(&kit, f));
    let egap = (input.grip_gap).map(|g| kit.parameter("grip_gap", g, "grip edge gap"));
    let (ein, efront, eback) = match input.inset {
        true => (et.clone(), mm(0.0), et.clone()),
        false => (mm(0.0), format!("-{er} - {et}"), format!("-{er}")),
    };
    // behind inset fronts or a front board, a panel back
    let ein = if inside.front { et.clone() } else { ein };
    let eshelf_d = match input.inset || inside.front {
        true => format!("({eshelf_d} - {et})"),
        false => eshelf_d,
    };
    // A parameter only while it is used; one an edit stopped using goes to 0, so that the
    // next edit does not take it up again.
    let edh = (input.drawer_h > 0.0 || kit.has("drawer_height"))
        .then(|| parameter("drawer_height", input.drawer_h, "drawer front height"))
        .filter(|_| input.drawer_h > 0.0);
    // The fronts from the plinth (or the bottom panel) up to the top (or under the top
    // panel). With doors the drawers take `stack` of that at the top or the bottom.
    let (low, high) = (
        format!("{epl} + {ein} + {er}"),
        format!("{eh} - {ein} - {er}"),
    );
    let door_h = format!("{high} - {epl} - {ein} - {er}");
    let stack = (edh.as_ref())
        .filter(|_| input.mixed)
        .map(|edh| format!("{}*({edh} + {er})", drawers as u32));
    let (edoor, edraw, erail) = match stack {
        None => ([low.clone(), high, door_h], low, None),
        Some(stack) if input.drawers_top => {
            let z1 = format!("{high} - {stack}");
            let rail = format!("{z1} + {er}/2 - {et}/2");
            let door_h = format!("{z1} - {epl} - {ein} - {er}");
            (
                [low, z1.clone(), door_h],
                format!("{z1} + {er}"),
                Some(rail),
            )
        }
        Some(stack) => {
            let z0 = format!("{low} + {stack}");
            let rail = format!("{z0} - {er}/2 - {et}/2");
            ([z0, high, format!("{door_h} - {stack}")], low, Some(rail))
        }
    };
    // The cabinet stands on Z = 0, centred on the origin, so the view orbits around it.
    kit.centre(&ew, &ed);
    // Where a neighbour stands: the two back corners.
    kit.seat("L", false, &mm(0.0), &ed);
    kit.seat("R", false, &ew, &ed);
    let eiw = format!("({ew} - 2*{et})");
    let n = input.dividers as u32;
    let cabinet = Cabinet {
        kit: &kit,
        input,
        joinery,
        ecell: format!(
            "(({eiw} - {}*{et}) / {})",
            n * (1 + u32::from(input.double)),
            n + 1
        ),
        eiw,
        ech: format!("({eh} - {epl} - 2*{et})"),
        ew,
        eh,
        ed,
        et,
        ebt,
        epl,
        eside_d,
        eshelf_d,
        emount,
        shared_reveal: p["shared_reveal"] == true,
        er,
        egrooves,
        eframe,
        egap,
        ein,
        efront,
        eback,
        edoor,
        edraw,
        edh,
        erail,
        inside,
    };
    let pins = cabinet.carcass(); // holes, run after the panels exist
    doors::build(&cabinet);
    drawers::build(&cabinet);
    // the joints before the pin rows: a cut into a board full of pin holes is slow
    let mut drill = cabinet.joinery.finish();
    drill.extend(pins);
    let (commands, mut summary) = kit.finish(drill, [w, h, d]);
    // The app runs at most 256 commands in one run, and the run itself takes some: also the
    // shared hardware parameters and the models' definitions, the first time, and the moves
    // of the models' copies. Too many: the cabinet is made without the models.
    let cost = crate::hardware::cost(&commands);
    if cost > 230 && kit.models != "off" {
        let mut p = p.clone();
        p["hardware_models"] = json!("off");
        let (commands, mut summary) = build(&p)?;
        summary["hardware_models"] = json!("left out: too many parts for one run");
        return Ok((commands, summary));
    }
    check(
        cost <= 230,
        "too many parts for one run: fewer doors, drawers or shelves, or no labels",
    )?;
    // A remembered stack as fitted to the room (#393, `input::fit`), which `make` remembers, and
    // what the run says changed.
    if let Some(stack) = input.stack {
        // without the room's remainder a full stack's top drawer takes on the grid (#259)
        let fronts: Vec<(f64, bool)> = (input.fronts().iter().enumerate())
            .map(|(i, &(_, sled))| (input.fitted[i], sled))
            .collect();
        let kept: Vec<Value> = (fronts.iter().zip(stack))
            .map(
                |(&(front, _), d)| json!({"front": (front * 1e6).round() / 1e6, "kind": d["kind"]}),
            )
            .collect();
        summary["drawer_stack"] = json!(kept);
        summary["drawer_full"] = json!(input.full);
        if let Some(said) = fitted(stack, &fronts) {
            summary["drawers"] = json!(said);
        }
    }
    // one compartment
    summary["inner"] =
        json!({ "width": input.cell_w, "height": input.clear_h, "depth": input.shelf_d });
    Ok((commands, summary))
}

impl Cabinet<'_> {
    /// The panels, dividers, shelves, plinth and back. Returns the shelf pin holes.
    fn carcass(&self) -> Commands {
        let Cabinet {
            kit,
            input,
            ew,
            eh,
            ed,
            et,
            ebt,
            epl,
            ech,
            eside_d,
            eshelf_d,
            ein,
            ecell,
            erail,
            emount,
            ..
        } = self;
        let name = kit.name.as_str();
        // Derived sizes, as expressions.
        let n = input.dividers as u32;
        let s = input.shelves as u32;
        let bottom_top = format!("{epl} + {et}");
        let (ebase, ezone) = self.shelf_zone();
        let egap = format!("(({ezone} - {s}*{et}) / {})", s + 1); // between shelves
        let elast = fittings::top_pin_row(&ezone);

        // Rails at the top instead of a top (`top` rails, #282): a worktop goes over them.
        let rails = input.rails;
        // Rails at the bottom instead of a bottom board (`bottom` rails, #304).
        let bottom_rails = input.bottom_rails;
        // Two upright rails at the back instead of a back panel (`back` rails, #306).
        let back_rails = input.back == "rails";
        let carcass: Vec<String> = ["Side L", "Side R", "Bottom", "Top"]
            .iter()
            .filter(|part| !(rails && **part == "Top") && !(bottom_rails && **part == "Bottom"))
            .map(|part| format!("{name} {part}"))
            .collect();
        // A panel, or with `cut` its volume taken out of the carcass panels.
        let panel = |part: &str, corner: [&str; 3], size: [&str; 3], cut: bool| {
            kit.panel(part, corner, size, cut.then_some(&carcass[..]))
        };

        let zero = mm(0.0);
        let plinth = match input.plinth > 0.0 {
            true => input.plinth_type,
            false => "none",
        };
        // On legs or casters the whole carcass stands on them; else the sides reach the floor.
        let (side_z, side_h) = match plinth {
            "legs" | "casters" => (epl.clone(), format!("{eh} - {epl}")),
            _ => (zero.clone(), eh.clone()),
        };
        // Under skins (#380) the sides stand between the bottom and the top, in a dado into them.
        let (side_z, side_h) = match self.inside.skins {
            true => self.between(&bottom_top),
            false => (side_z, side_h),
        };
        let right_x = format!("{ew} - {et}");
        for (side, x) in [("Side L", &zero), ("Side R", &right_x)] {
            panel(side, [x, &zero, &side_z], [et, eside_d, &side_h], false);
        }
        // In a dado the bottom and top (or the rails) reach into the sides: the end boards are
        // longer by the dado's depth at each end. `end_x` and `end_w` are their place and their
        // width; the inside's own width is `self.eiw` (the two are not the same, and a name for
        // both is how the back rails came to be 12 mm too wide).
        let (end_x, end_w) = self.span();
        let (bottom_x, bottom_w) = match self.joinery.extension(BOTTOM) {
            Some(g) => (format!("{et} - {g}"), format!("{} + 2*{g}", self.eiw)),
            None => (et.clone(), self.eiw.clone()),
        };
        // skins: the whole width, over the sides
        let (end_x, end_w, bottom_x, bottom_w) = match self.inside.skins {
            true => (zero.clone(), ew.clone(), zero.clone(), ew.clone()),
            false => (end_x.clone(), end_w.clone(), bottom_x, bottom_w),
        };
        let (et_, eiw) = (&end_x, &end_w);
        let rail_d = mm(RAIL_D);
        let rail_y = format!("{ein} + {eshelf_d} - {rail_d}");
        if bottom_rails {
            // The bottom rails (#304): front and back, like the top rails, their lower faces
            // flush with the sides' lower edges. With the back rails (#306) the upright back
            // rail stands at the sides' lower edges in the back one's place.
            panel(
                "Rail bottom front",
                [&bottom_x, &zero, &zero],
                [&bottom_w, &rail_d, et],
                false,
            );
            if !back_rails {
                panel(
                    "Rail bottom back",
                    [&bottom_x, &rail_y, &zero],
                    [&bottom_w, &rail_d, et],
                    false,
                );
            }
        } else {
            panel(
                "Bottom",
                [&bottom_x, &zero, epl],
                [&bottom_w, eside_d, et],
                false,
            );
        }
        let top_z = format!("{eh} - {et}");
        match rails {
            // In front of the back: the shelves' depth ends there, also behind inset fronts.
            true => {
                panel(
                    "Rail front",
                    [et_, &zero, &top_z],
                    [eiw, &rail_d, et],
                    false,
                );
                // With the back rails (#306) the upright one is the top back rail: no flat one.
                if !back_rails {
                    panel(
                        "Rail back",
                        [et_, &rail_y, &top_z],
                        [eiw, &rail_d, et],
                        false,
                    );
                }
            }
            false => panel("Top", [et_, &zero, &top_z], [eiw, eside_d, et], false),
        }
        // The back rails (#306): two upright rails at the back, their rear faces flush with the
        // sides' back edges. They reach into the sides in a dado; with finger joints they are
        // butted, as a finger joint in the middle of a side would be a closed mortise.
        if back_rails {
            let rail_h = mm(BACK_RAIL_H);
            // The rail is as wide as the inside, plus the dado's depth at each end, as the top
            // rails have: the extension is counted once, and with finger joints (butted rails)
            // not at all.
            let (x, w) = match self.joinery.method(CARCASS) {
                "finger" => (self.et.clone(), self.eiw.clone()),
                _ => self.span(),
            };
            // the rear face flush with the sides' back edges
            let y = format!("{ed} - {et}");
            // the rails' lower faces: under the top, and on the bottom
            let (rail_top_z, rail_low_z) = self.back_rail_z();
            panel(
                "Rail back top",
                [&x, &y, &rail_top_z],
                [&w, et, &rail_h],
                false,
            );
            panel(
                "Rail back bottom",
                [&x, &y, &rail_low_z],
                [&w, et, &rail_h],
                false,
            );
        }
        self.carcass_joints();
        if self.inside.front {
            self.frame_board("Front", &zero, -1);
        }
        // The mount board across the back under the top, its rear face flush with the sides'.
        // Box edges: front bottom 9, back top 3.
        if let Some([tm, mh]) = emount {
            let y = format!("{ed} - {tm}");
            let z = format!("{top_z} - {mh}");
            let board = |part: &str, at: [&str; 3], size: [&str; 3]| panel(part, at, size, false);
            let at = [[et.as_str(), &y, &z], [self.eiw.as_str(), tm, mh]];
            fittings::mount_board(kit, input.wall_mount, tm, board, at, "", [9, 3]);
        }
        // The dividers' boards. They stand between bottom and top, as deep as the shelves.
        let dividers = self.dividers();
        // an egg-crate's dividers to the skins, each face's joints at once (`stacked`)
        let mut skin_joints: [Vec<Joint>; 2] = Default::default();
        for (part, x, _) in &dividers {
            let (z0, tall) = match self.joinery.extension(INNER) {
                Some(g) => (format!("{bottom_top} - {g}"), format!("{ech} + 2*{g}")),
                None => (bottom_top.clone(), ech.to_string()),
            };
            panel(part, [x, ein, &z0], [et, eshelf_d, &tall], false);
            // its ends into the bottom's top face and the top's underside, or one fastener into
            // each rail (the front one from behind inset fronts)
            let mid = format!("{x} + {et}/2");
            let mut ends = vec![(
                "Bottom",
                bottom_top.clone(),
                ein.clone(),
                eshelf_d.clone(),
                1,
            )];
            match rails {
                true => {
                    ends.push((
                        "Rail front",
                        top_z.clone(),
                        ein.clone(),
                        format!("({rail_d} - {ein})"),
                        -1,
                    ));
                    // With the back rails (#306) the upright one is the top back rail: there
                    // is no flat Rail back for the divider to be joined to, and it stands in
                    // front of the upright one anyway.
                    if !back_rails {
                        ends.push((
                            "Rail back",
                            top_z.clone(),
                            rail_y.clone(),
                            rail_d.clone(),
                            -1,
                        ));
                    }
                }
                false => ends.push(("Top", top_z.clone(), ein.clone(), eshelf_d.clone(), -1)),
            }
            for (face, z, y, run, up) in ends {
                let joint = Joint {
                    face: face.into(),
                    end: part.clone(),
                    at: [mid.clone(), y, z],
                    into: [0, 0, up],
                    out: [-1, 0, 0],
                    along: [0, 1, 0],
                    run,
                    single: face.starts_with("Rail"),
                    between: false,
                    fixed: None,
                };
                // along the divider, clear of the crossings and the side tunnels' slots
                let run_mm = self.depth_mm();
                if self.inside.crate_ && !face.starts_with("Rail") {
                    skin_joints[usize::from(face == "Top")].push(joint);
                    continue;
                }
                let blocked = self.along_y(self.inside.front_t(input.t), face == "Bottom");
                self.join(INNER, &joint, run_mm, blocked);
            }
        }
        for (k, joints) in skin_joints.iter().enumerate() {
            // (from the top the crossings are the divider's own: its notches are below)
            let blocked = self.along_y(self.inside.front_t(input.t), k == 0);
            self.stacked(
                INNER,
                joints,
                self.divider_rise(),
                self.depth_mm(),
                &blocked,
            );
        }
        self.cross();
        self.notches();
        // The same shelves in every compartment.
        for cell in 0..=n {
            // the fixed shelves' joints at their left end and their right, each joined as a stack
            let mut ends: [Vec<Joint>; 2] = Default::default();
            for i in 0..s {
                // Height over the bottom panel: evenly spaced, or on the nearest row of pins.
                let mut over = format!("{egap}*{} + {et}*{i}", i + 1);
                if input.pins {
                    over = fittings::on_pin_row(&over, &elast);
                }
                let part = match n {
                    0 => format!("Shelf {}", i + 1),
                    _ => format!("Shelf {}.{}", cell + 1, i + 1), // compartment.shelf
                };
                let x = self.cell_x(cell);
                let z = format!("{ebase} + {over}");
                if !input.fixed {
                    panel(&part, [&x, ein, &z], [ecell, eshelf_d, et], false);
                    if input.pilasters {
                        self.clips(&part, &x, &z);
                    }
                    continue;
                }
                // Fixed: joined at both ends, to a side or a divider, by the inside's method;
                // in a dado as long again as the grooves.
                let (x0, wide) = match self.joinery.extension(INNER) {
                    Some(g) => (format!("{x} - {g}"), format!("{ecell} + 2*{g}")),
                    None => (x.clone(), ecell.clone()),
                };
                panel(&part, [&x0, ein, &z], [&wide, eshelf_d, et], false);
                // the compartment's left end, then its right
                let face = |k: u32, right: bool| match (k, input.double) {
                    (0, _) => "Side L".to_string(),
                    (k, _) if k > n => "Side R".to_string(),
                    (k, false) => format!("Divider {k}"),
                    (k, true) => format!("Divider {k} {}", if right { "L" } else { "R" }),
                };
                let mid = format!("{z} + {et}/2");
                let right = format!("{x} + {ecell}");
                for (k, (face, plane, into)) in [
                    (face(cell, false), &x, 1),
                    (face(cell + 1, true), &right, -1),
                ]
                .into_iter()
                .enumerate()
                {
                    let joint = Joint {
                        face,
                        end: part.clone(),
                        at: [plane.clone(), ein.clone(), mid.clone()],
                        into: [into, 0, 0],
                        out: [0, 0, -1],
                        along: [0, 1, 0],
                        run: eshelf_d.clone(),
                        single: false,
                        // right of a divider: between the holes from the shelf on its left
                        // (a double divider's two boards each carry one shelf)
                        between: into == 1 && cell > 0 && !input.double,
                        fixed: None,
                    };
                    ends[k].push(joint);
                }
            }
            for stack in &ends {
                self.joinery.stack(INNER, stack, &format!("{egap} + {et}"));
            }
        }
        if let Some(rail) = erail {
            let (x0, wide) = match self.joinery.extension(INNER) {
                Some(g) => (format!("{et} - {g}"), format!("{} + 2*{g}", self.eiw)),
                None => (et.clone(), self.eiw.clone()),
            };
            panel("Rail", [&x0, ein, rail], [&wide, eshelf_d, et], false);
            for (side, x, into) in [("Side L", et, 1), ("Side R", &right_x, -1)] {
                let joint = Joint {
                    face: side.into(),
                    end: "Rail".into(),
                    at: [x.clone(), ein.clone(), format!("{rail} + {et}/2")],
                    into: [into, 0, 0],
                    out: [0, 0, 1],
                    along: [0, 1, 0],
                    run: eshelf_d.clone(),
                    single: false,
                    between: false,
                    fixed: None,
                };
                self.joinery.joint(INNER, &joint);
            }
        }
        // A parameter while it is used, or once made (as the reveal): an edit takes it up.
        let kick = match matches!(plinth, "board" | "notch") || kit.has("plinth_setback") {
            true => kit.parameter("plinth_setback", input.plinth_setback, "plinth set-back"),
            false => mm(input.plinth_setback),
        };
        match plinth {
            "board" => {
                // Its ends into the sides, in a dado into their grooves as the bottom's are.
                let (x0, wide) = match self.joinery.extension(CARCASS) {
                    Some(g) => (format!("{et} - {g}"), format!("{} + 2*{g}", self.eiw)),
                    None => (et.clone(), self.eiw.clone()),
                };
                panel("Plinth", [&x0, &kick, &zero], [&wide, et, epl], false);
                self.plinth_joints(&kick);
            }
            // The toe kick cut out of each side's front bottom corner: a board across a whole
            // run goes there later. Named `<Side> notch`, which the cut list notes.
            "notch" => {
                for (side, x) in [("Side L", &zero), ("Side R", &right_x)] {
                    let target = [format!("{name} {side}")];
                    let part = format!("{side} notch");
                    kit.panel(&part, [x, &zero, &zero], [et, &kick, epl], Some(&target));
                }
            }
            "legs" | "casters" => {
                // A caster's plate stays under the bottom panel, clear of the sides.
                let inset = match plinth {
                    "legs" => mm(LEG_INSET),
                    _ => format!("({et} + {})", mm(LEG_INSET)),
                };
                let mut xs = vec![inset.clone(), format!("{ew} - {inset}")];
                // ponytail: the count is fixed when it is built, as the shelves' is.
                if input.w > 900.0 {
                    xs.push(format!("{ew}/2"));
                }
                let inset = mm(LEG_INSET);
                let ys = [inset.clone(), format!("{eside_d} - {inset}")];
                let at = xs.iter().flat_map(|x| ys.iter().map(move |y| (x, y)));
                for (n, (x, y)) in at.enumerate() {
                    fittings::foot(kit, plinth, n + 1, [x, y], epl, [et, "Bottom"]);
                }
            }
            _ => {}
        }
        match input.back {
            "overlay" => {
                let y = format!("{ed} - {ebt}");
                panel(
                    "Back",
                    [&zero, &y, epl],
                    [ew, ebt, &format!("{eh} - {epl}")],
                    false,
                )
            }
            "groove" => {
                // Cut the back panel's own volume out of the carcass first: stopped grooves
                // that fit exactly. In front of a mount board, by its thickness.
                let inset = emount.as_ref().map_or(mm(GROOVE_INSET), |m| m[0].clone());
                let g = format!("min({et}/2, {})", mm(10.0)); // groove depth
                let corner = [
                    format!("{et} - {g}"),
                    format!("{ed} - {inset} - {ebt}"),
                    format!("{bottom_top} - {g}"),
                ];
                let corner = [corner[0].as_str(), &corner[1], &corner[2]];
                let size = [
                    format!("{} + 2*{g}", self.eiw),
                    ebt.clone(),
                    format!("{ech} + 2*{g}"),
                ];
                let size = [size[0].as_str(), &size[1], &size[2]];
                panel("Back groove", corner, size, true);
                // In the sides the groove runs through, top to bottom (#419): one setup on
                // the saw, no stopped cut. The bottom and top already have it end to end.
                let sides = [format!("{name} Side L"), format!("{name} Side R")];
                kit.panel(
                    "Back groove through",
                    [corner[0], corner[1], &side_z],
                    [size[0], size[1], &side_h],
                    Some(&sides),
                );
                panel("Back", corner, size, false);
            }
            "rabbet" => {
                // Rabbets along the rear edge of the sides and bottom (and the top): the
                // back's own volume, as a groove's, but open to the rear and flush with it
                // (the cut a millimetre past it). With top rails the back runs up to the
                // sides' tops and the rabbet is in the sides and bottom only (#288).
                let g = format!("min({et}/2, {})", mm(10.0));
                let up = match input.rails {
                    true => format!("{ech} + {g} + {et}"),
                    false => format!("{ech} + 2*{g}"),
                };
                let corner = [
                    format!("{et} - {g}"),
                    format!("{ed} - {ebt}"),
                    format!("{bottom_top} - {g}"),
                ];
                let corner = [corner[0].as_str(), &corner[1], &corner[2]];
                let wide = format!("{} + 2*{g}", self.eiw);
                panel(
                    "Back rabbet",
                    corner,
                    [&wide, &format!("{ebt} + {}", mm(1.0)), &up],
                    true,
                );
                panel("Back", corner, [&wide, ebt, &up], false);
            }
            "frame" => self.frame_board("Back", &format!("{ed} - {et}"), 1),
            _ => {}
        }
        self.tunnels();
        match (input.pins, input.pilasters) {
            (true, true) => self.strips(&dividers, &ebase, &ezone),
            (true, false) => self.pins(&dividers, &elast, &ebase),
            _ => Vec::new(),
        }
    }

    /// The back rails' lower faces: the top one's (under the top, or flush with the sides' tops
    /// with top rails) and the bottom one's (on the bottom board, or at the sides' lower edges
    /// without one). The panels and their joints are made at these places, so both come from
    /// here.
    fn back_rail_z(&self) -> (String, String) {
        let Cabinet {
            input, eh, et, epl, ..
        } = self;
        let rail_h = mm(BACK_RAIL_H);
        let top_z = match input.rails {
            true => format!("{eh} - {rail_h}"),
            false => format!("{eh} - {et} - {rail_h}"),
        };
        let low_z = match input.bottom_rails {
            true => mm(0.0),
            false => format!("{epl} + {et}"),
        };
        (top_z, low_z)
    }

    /// The sides to the bottom and the top, or its rails.
    fn carcass_joints(&self) {
        let Cabinet {
            input,
            ew,
            eh,
            ed,
            et,
            epl,
            ein,
            eshelf_d,
            eside_d,
            ..
        } = self;
        let zero = mm(0.0);
        let rail_y = format!("{ein} + {eshelf_d} - {}", mm(RAIL_D));
        let mut ends: Vec<(&str, String, String)> = Vec::new();
        // The bottom rails (#304) stand in the bottom's place: no bottom panel.
        if !input.bottom_rails {
            ends.push(("Bottom", format!("{epl} + {et}/2"), zero.clone()));
        }
        let top = format!("{eh} - {et}/2");
        match input.rails {
            true => {
                ends.push(("Rail front", top.clone(), zero.clone()));
                // With the back rails (#306) the upright one is the top back rail: no flat one.
                if input.back != "rails" {
                    ends.push(("Rail back", top, rail_y.clone()));
                }
            }
            false => ends.push(("Top", top, zero.clone())),
        }
        let right = format!("{ew} - {et}");
        if self.inside.skins {
            // the sides' ends into the bottom's top face and the top's underside
            let bottom_top = format!("{epl} + {et}");
            let top_z = format!("{eh} - {et}");
            let right_mid = format!("{ew} - {et}/2");
            let left_mid = format!("{et}/2");
            for (side, x, out) in [("Side L", &left_mid, -1), ("Side R", &right_mid, 1)] {
                for (face, z, up, scope) in [
                    ("Bottom", &bottom_top, 1, BOTTOM),
                    ("Top", &top_z, -1, CARCASS),
                ] {
                    let joint = Joint {
                        face: face.into(),
                        end: side.into(),
                        at: [x.clone(), mm(0.0), z.clone()],
                        into: [0, 0, up],
                        out: [out, 0, 0],
                        along: [0, 1, 0],
                        run: eside_d.clone(),
                        single: false,
                        between: false,
                        fixed: None,
                    };
                    // clear of the side tunnels' slots
                    let blocked = self.slot_rows(scope, 0.0);
                    self.join(scope, &joint, input.d, blocked);
                }
            }
            return;
        }
        for (side, x, into) in [("Side L", et, 1), ("Side R", &right, -1)] {
            for (end, z, y) in &ends {
                let single = end.starts_with("Rail");
                let joint = Joint {
                    face: side.into(),
                    end: end.to_string(),
                    at: [x.clone(), y.clone(), z.clone()],
                    into: [into, 0, 0],
                    // under the bottom, over the top and the rails
                    out: [0, 0, if *end == "Bottom" { -1 } else { 1 }],
                    along: [0, 1, 0],
                    run: match single {
                        true => mm(RAIL_D),
                        false => eside_d.clone(),
                    },
                    single,
                    between: false,
                    fixed: None,
                };
                let scope = if *end == "Bottom" { BOTTOM } else { CARCASS };
                self.joinery.joint(scope, &joint);
            }
        }
        // The bottom rails (#304): the sides into each, one fastener each, down through the
        // rail into the side (the bottom's own scope). With the back rails (#306) the flat
        // bottom back rail is not made, so it is not joined either.
        if input.bottom_rails {
            let mut rails = vec![("Rail bottom front", zero.clone())];
            if input.back != "rails" {
                rails.push(("Rail bottom back", rail_y.clone()));
            }
            for (end, y) in rails {
                for (side, x, into) in [("Side L", et, 1), ("Side R", &right, -1)] {
                    let joint = Joint {
                        face: side.into(),
                        end: end.into(),
                        at: [x.clone(), y.clone(), format!("{et}/2")],
                        into: [into, 0, 0],
                        out: [0, 0, -1],
                        along: [0, 1, 0],
                        run: mm(RAIL_D),
                        single: true,
                        between: false,
                        fixed: None,
                    };
                    self.joinery.joint(BOTTOM, &joint);
                }
            }
        }
        // The back rails (#306): the sides into each, one fastener each, over the rail's
        // height, out of its rear face.
        if input.back == "rails" {
            let rail_h = mm(BACK_RAIL_H);
            // the rail's middle, a panel deep, at the back
            let y = format!("{ed} - {et}/2");
            // the rails' lower faces, as the panels are made
            let (rail_top_z, rail_low_z) = self.back_rail_z();
            // With finger joints the rails are butted: a finger joint in the middle of a
            // side would be a closed mortise.
            let method = match self.joinery.method(CARCASS) {
                "finger" => "none",
                m => m,
            };
            for (end, z) in [
                ("Rail back top", rail_top_z),
                ("Rail back bottom", rail_low_z),
            ] {
                for (side, x, into) in [("Side L", et, 1), ("Side R", &right, -1)] {
                    let joint = Joint {
                        face: side.into(),
                        end: end.into(),
                        at: [x.clone(), y.clone(), z.clone()],
                        into: [into, 0, 0],
                        out: [0, 1, 0],
                        along: [0, 0, 1],
                        run: rail_h.clone(),
                        single: true,
                        between: false,
                        fixed: None,
                    };
                    self.joinery.joint_by(method, &joint);
                }
            }
        }
    }

    /// The plinth board's ends into the sides, by the carcass's method (#402): a vertical run
    /// of the plinth's height, one fastener in the middle (a toekick is about 100 mm high, no
    /// room for a row with `joint_edge`). Its outside face is the front, so a pocket goes
    /// there and a cam's housing on the inside.
    fn plinth_joints(&self, kick: &str) {
        let (et, epl) = (&self.et, &self.epl);
        let right = format!("{} - {et}", self.ew);
        let mid = format!("{kick} + {et}/2");
        for (side, x, into) in [("Side L", et.clone(), 1), ("Side R", right, -1)] {
            let joint = Joint {
                face: side.into(),
                end: "Plinth".into(),
                at: [x, mid.clone(), mm(0.0)],
                into: [into, 0, 0],
                out: [0, -1, 0],
                along: [0, 0, 1],
                run: epl.clone(),
                single: true,
                between: false,
                fixed: None,
            };
            self.joinery.joint(CARCASS, &joint);
        }
    }

    /// Each divider's boards: its name, its left face and the face its shelves rest on (0 both,
    /// -1 its left, 1 its right). A double divider is two boards side by side, `L` and `R`,
    /// each carrying the shelves on its outer face.
    fn dividers(&self) -> Vec<(String, String, i32)> {
        let Cabinet { input, et, .. } = self;
        let mut boards = Vec::new();
        for k in 1..=input.dividers as u32 {
            let right = self.cell_x(k); // the compartment right of it
            match input.double {
                false => boards.push((format!("Divider {k}"), format!("{right} - {et}"), 0)),
                true => {
                    boards.push((format!("Divider {k} L"), format!("{right} - 2*{et}"), -1));
                    boards.push((format!("Divider {k} R"), format!("{right} - {et}"), 1));
                }
            }
        }
        boards
    }

    /// Pilaster strips (#264) instead of pin rows: in each face that carries shelves, a dado
    /// `STRIP` wide and deep on the pin rows' back line and `STRIP_SETBACK` behind the front (clear
    /// of the hinge plates), over the shelves' height,
    /// and a strip in it, flush with the face: `<board> pilaster dado <row>` and the model
    /// `<board> pilaster <row> (<length> mm)` (a name with ` pilaster ` is a hardware model,
    /// which the cut list counts by that length). A divider carrying shelves on both faces has a
    /// pair on each (`left`, `right`).
    fn strips(&self, dividers: &[(String, String, i32)], base: &str, zone: &str) -> Commands {
        let Cabinet {
            kit,
            input,
            ew,
            et,
            ein,
            eshelf_d,
            ..
        } = self;
        // the face's x, the way into the board, and what tells two faces of one board apart
        let mut faces = vec![
            ("Side L".to_string(), et.clone(), -1, ""),
            ("Side R".to_string(), format!("{ew} - {et}"), 1, ""),
        ];
        for (part, x, face) in dividers {
            match face {
                0 => {
                    faces.push((part.clone(), x.clone(), 1, " left"));
                    faces.push((part.clone(), format!("{x} + {et}"), -1, " right"));
                }
                -1 => faces.push((part.clone(), x.clone(), 1, "")),
                _ => faces.push((part.clone(), format!("{x} + {et}"), -1, "")),
            }
        }
        let [w, deep] = [mm(STRIP[0]), mm(STRIP[1])];
        let length = (input.clear_h).round();
        let rows = [
            ("front", format!("{ein} + {}", mm(STRIP_SETBACK))),
            ("back", format!("{ein} + {eshelf_d} - {}", mm(PIN_SETBACK))),
        ];
        for (board, fx, into, which) in faces {
            let x0 = match into {
                1 => fx.clone(),
                _ => format!("{fx} - {deep}"),
            };
            let target = [format!("{} {board}", kit.name)];
            for (row, y) in &rows {
                let y0 = format!("{y} - {w}/2");
                let (corner, size) = ([x0.as_str(), &y0, base], [deep.as_str(), &w, zone]);
                kit.panel(
                    &format!("{board} pilaster dado {row}{which}"),
                    corner,
                    size,
                    Some(&target),
                );
                let strip = format!("{board} pilaster {row}{which} ({length} mm)");
                kit.model(&strip, corner, size);
            }
        }
        // ponytail: made with the carcass, not with the holes after the joinery
        Vec::new()
    }

    /// Four clips under a shelf on pilaster strips (#264): one model `<shelf> clip` at its
    /// front left, out of the strip's face, and a pattern of it to the other three.
    fn clips(&self, shelf: &str, x: &str, z: &str) {
        let Cabinet {
            kit,
            ein,
            ecell,
            eshelf_d,
            ..
        } = self;
        let [w, out, high] = [mm(STRIP[0]), mm(CLIP[0]), mm(CLIP[1])];
        let clip = format!("{shelf} clip");
        let y = format!("{ein} + {} - {w}/2", mm(STRIP_SETBACK));
        kit.model(&clip, [x, &y, &format!("{z} - {high}")], [&out, &w, &high]);
        kit.push((
            "solid.pattern.rectangular",
            json!({
                "bodies": [format!("{} {clip}", kit.name)], "name": format!("{} {clip}s", kit.name),
                "dir1": [1, 0, 0], "count1": 2, "spacing1": format!("{ecell} - {out}"),
                "dir2": [0, 1, 0], "count2": 2, "spacing2": format!("{eshelf_d} - {}", mm(PIN_SETBACK + STRIP_SETBACK)),
            }),
        ));
    }

    /// One hole per panel, repeated up the panel and across to the rear row. Blind in the
    /// sides and a double divider's boards; through a divider, which carries shelves on both
    /// faces.
    fn pins(&self, dividers: &[(String, String, i32)], top_row: &str, base: &str) -> Commands {
        let Cabinet {
            kit, ew, et, ein, ..
        } = self;
        let blind = fittings::blind_pin(et);
        let mut rows = vec![
            ("Side L".to_string(), et.clone(), blind.clone(), -1),
            (
                "Side R".to_string(),
                format!("{ew} - {et}"),
                blind.clone(),
                1,
            ),
        ];
        for (part, x, face) in dividers {
            rows.push(match face {
                0 => (part.clone(), x.clone(), et.clone(), 1),
                -1 => (part.clone(), x.clone(), blind.clone(), 1),
                _ => (part.clone(), format!("{x} + {et}"), blind.clone(), -1),
            });
        }
        let z = format!("{base} + {}", mm(2.0 * PITCH));
        let mut drill = Vec::new();
        for (part, x, depth, direction) in rows {
            let rows = PinRows {
                part: &part,
                position: kit.at(&x, &format!("{ein} + {}", mm(PIN_SETBACK)), &z),
                into: [direction, 0, 0],
                depth: &depth,
                across: [0, 1, 0],
                run: &self.eshelf_d,
            };
            drill.extend(fittings::pin_rows(kit, top_row, rows));
        }
        fittings::shared_pin_rows(kit, drill)
    }

    /// Where the shelves' part starts (the bottom panel's top face, the base of the pin rows'
    /// grid), and its clear height: with doors and drawers, the doors' part on the other side
    /// of the rail.
    fn shelf_zone(&self) -> (String, String) {
        let Cabinet {
            input,
            eh,
            et,
            epl,
            ech,
            erail,
            ..
        } = self;
        let bottom_top = format!("{epl} + {et}");
        match erail {
            Some(rail) if input.drawers_top => (bottom_top, format!("({rail} - {epl} - {et})")),
            Some(rail) => (
                format!("{rail} + {et}"),
                format!("({eh} - 2*{et} - ({rail}))"),
            ),
            None => (bottom_top, ech.clone()),
        }
    }

    /// The left face of compartment `cell`.
    fn cell_x(&self, cell: u32) -> String {
        let Cabinet {
            input, et, ecell, ..
        } = self;
        if let Some(at) = &self.inside.at {
            return match cell {
                0 => et.clone(),
                _ => format!("{} + {et}/2", at[cell as usize - 1]),
            };
        }
        match input.double {
            false => format!("{et} + ({ecell} + {et}) * {cell}"),
            true => format!("{et} + ({ecell} + 2*{et}) * {cell}"),
        }
    }

    /// The width of compartment `cell`: all alike, or with the dividers placed as they come.
    fn cell_w(&self, cell: u32) -> String {
        let Cabinet {
            input,
            ew,
            et,
            ecell,
            ..
        } = self;
        let Some(at) = &self.inside.at else {
            return ecell.clone();
        };
        let right = match cell == input.dividers as u32 {
            true => format!("{ew} - {et}"),
            false => format!("{} - {et}/2", at[cell as usize]),
        };
        format!("({right} - ({}))", self.cell_x(cell))
    }

    /// Each compartment's width inside, in mm.
    fn cell_mm(&self) -> Vec<f64> {
        let Input { w, t, cell_w, .. } = self.input;
        let n = self.input.dividers as usize;
        match &self.inside.at_mm {
            None => vec![cell_w; n + 1],
            Some(at) => (0..=n)
                .map(|k| {
                    let left = if k == 0 { t } else { at[k - 1] + t / 2.0 };
                    let right = if k == n { w - t } else { at[k] - t / 2.0 };
                    right - left
                })
                .collect(),
        }
    }

    /// Where a board between the bottom and the top starts, and how tall it is: into each in
    /// a dado (or through it, finger joints) by the bottom's and the carcass's method.
    fn between(&self, bottom_top: &str) -> (String, String) {
        let ech = &self.ech;
        match (
            self.joinery.extension(BOTTOM),
            self.joinery.extension(CARCASS),
        ) {
            (None, None) => (bottom_top.to_string(), ech.clone()),
            (low, high) => {
                let low = low.unwrap_or("0 mm");
                let high = high.unwrap_or("0 mm");
                (
                    format!("{bottom_top} - {low}"),
                    format!("{ech} + {low} + {high}"),
                )
            }
        }
    }

    /// A board's place across the carcass and its width: as wide as the inside, plus the
    /// joinery's extension at each end (counted once), as the end boards have.
    fn span(&self) -> (String, String) {
        match self.joinery.extension(CARCASS) {
            Some(g) => (
                format!("{} - {g}", self.et),
                format!("{} + 2*{g}", self.eiw),
            ),
            None => (self.et.clone(), self.eiw.clone()),
        }
    }

    /// A board of the frame (#380): the front board or a frame back, a panel thick at `y`
    /// between the sides, the bottom and the top, joined to each by the carcass's method;
    /// `out`: the way its outside faces along Y. With `slots`, its slots.
    fn frame_board(&self, part: &str, y: &str, out: i32) {
        let Cabinet {
            kit,
            ew,
            eh,
            et,
            epl,
            eiw,
            ech,
            ..
        } = self;
        let bottom_top = format!("{epl} + {et}");
        let (x0, wide) = match self.joinery.extension(CARCASS) {
            Some(g) => (format!("{et} - {g}"), format!("{eiw} + 2*{g}")),
            None => (et.clone(), eiw.clone()),
        };
        let (z0, tall) = self.between(&bottom_top);
        kit.panel(part, [&x0, y, &z0], [&wide, et, &tall], None);
        let mid = format!("{y} + {et}/2");
        let right = format!("{ew} - {et}");
        for (side, x, into) in [("Side L", et, 1), ("Side R", &right, -1)] {
            let joint = Joint {
                face: side.into(),
                end: part.into(),
                at: [x.clone(), mid.clone(), bottom_top.clone()],
                into: [into, 0, 0],
                out: [0, out, 0],
                along: [0, 0, 1],
                run: ech.clone(),
                single: self.inside.short,
                between: false,
                fixed: None,
            };
            let open = self.inside.openings[usize::from(out > 0)];
            let blocked = self.end_slots(CARCASS, open);
            self.join(CARCASS, &joint, self.input.clear_h, blocked);
        }
        let top_z = format!("{eh} - {et}");
        for (face, z, up, scope) in [
            ("Bottom", &bottom_top, 1, BOTTOM),
            ("Top", &top_z, -1, CARCASS),
        ] {
            let joint = Joint {
                face: face.into(),
                end: part.into(),
                at: [et.clone(), mid.clone(), z.clone()],
                into: [0, 0, up],
                out: [0, out, 0],
                along: [1, 0, 0],
                run: eiw.clone(),
                single: false,
                between: false,
                fixed: None,
            };
            let open = self.inside.openings[usize::from(out > 0)];
            let blocked = match open {
                true => self.slot_columns(scope, self.input.t),
                false => Vec::new(),
            };
            self.join(scope, &joint, self.input.w - 2.0 * self.input.t, blocked);
        }
    }

    /// Joins `joint` (`run_mm` long), its fasteners clear of `blocked` (ranges along it from its
    /// start, mm) and, in an egg-crate, placed by number on its solid stretches
    /// (`Joinery::joint_solid`); else as always.
    fn join(&self, scope: usize, joint: &Joint, run_mm: f64, blocked: Vec<[f64; 2]>) {
        match self.inside.crate_ || !blocked.is_empty() {
            true => self.joinery.joint_solid(scope, joint, run_mm, &blocked),
            false => self.joinery.joint(scope, joint),
        }
    }

    /// Joints alike but for their end boards at `rise` apart along X or Y (`Some`: evenly
    /// spaced), their fasteners on the same solid stretches: one cut a stretch and patterns
    /// (`Joinery::stack_solid`); else each its own.
    fn stacked(
        &self,
        scope: usize,
        joints: &[Joint],
        rise: Option<(String, [i32; 3])>,
        run_mm: f64,
        blocked: &[[f64; 2]],
    ) {
        match rise {
            Some((rise, dir)) => {
                (self.joinery).stack_solid(scope, joints, (&rise, dir), run_mm, blocked)
            }
            None => joints
                .iter()
                .for_each(|j| self.joinery.joint_solid(scope, j, run_mm, blocked)),
        }
    }

    /// The dividers' rise along X when evenly spaced: from the first to the second.
    fn divider_rise(&self) -> Option<(String, [i32; 3])> {
        let at = self.divider_mm();
        let even = at
            .windows(2)
            .all(|w| (w[1] - w[0] - (at[1] - at[0])).abs() < 1e-6);
        if at.len() < 2 || !even {
            return None;
        }
        let rise = match &self.inside.at {
            Some(at) => format!("({} - {})", at[1], at[0]),
            None => format!("({} + {})", self.ecell, self.et),
        };
        Some((rise, [1, 0, 0]))
    }

    /// The cross dividers' rise along Y when evenly spaced.
    fn cross_rise(&self) -> Option<(String, [i32; 3])> {
        let (Some(at), Some(names)) = (&self.inside.cross_mm, &self.inside.cross) else {
            return None;
        };
        let even = at
            .windows(2)
            .all(|w| (w[1] - w[0] - (at[1] - at[0])).abs() < 1e-6);
        (at.len() >= 2 && even).then(|| (format!("({} - {})", names[1], names[0]), [0, 1, 0]))
    }

    /// How deep the dividers run, front to back, in mm.
    fn depth_mm(&self) -> f64 {
        // (inset fronts took a panel off `shelf_d` already: the front board stands there)
        match self.input.inset {
            true => self.input.shelf_d,
            false => self.input.shelf_d - self.inside.front_t(self.input.t),
        }
    }

    /// The clearance a fastener of `scope`'s method keeps from a slot (twice its hole), when it
    /// reaches far enough into its board to meet one a margin from the joint; None otherwise.
    fn reaches(&self, scope: usize) -> Option<f64> {
        let (reach, hole) = self.joinery.reach(scope);
        let clear = 2.0 * hole;
        (reach > 0.0 && reach + clear > self.inside.margin.1).then_some(clear)
    }

    /// Whether a slot fits a cell `w` wide (or deep), as `tunnel` cuts one.
    fn slot_fits(&self, w: f64) -> bool {
        let m = self.inside.margin.1;
        let high = self.input.clear_h - 2.0 * m;
        high > 0.0 && w - 2.0 * m > high
    }

    /// The front and back tunnels' slots along X, from the cabinet's left, in mm.
    fn columns_mm(&self) -> Vec<[f64; 2]> {
        let (t, m, n) = (
            self.input.t,
            self.inside.margin.1,
            self.input.dividers as usize,
        );
        let widths = self.cell_mm();
        let left = |k: usize| match (&self.inside.at_mm, k) {
            (_, 0) => t,
            (Some(at), k) => at[k - 1] + t / 2.0,
            (None, k) => t + (self.input.cell_w + t) * k as f64,
        };
        (0..=n)
            .filter(|k| self.slot_fits(widths[*k]))
            .map(|k| [left(k) + m, left(k) + widths[k] - m])
            .collect()
    }

    /// The side tunnels' slots along Y, from the cabinet's front, in mm.
    fn rows_mm(&self) -> Vec<[f64; 2]> {
        let (t, m) = (self.input.t, self.inside.margin.1);
        let lo = if self.inside.front || self.input.inset {
            t
        } else {
            0.0
        };
        let hi = lo + self.depth_mm();
        let cross = self.inside.cross_mm.clone().unwrap_or_default();
        let edges = [
            vec![lo],
            cross
                .iter()
                .flat_map(|y| [y - t / 2.0, y + t / 2.0])
                .collect(),
            vec![hi],
        ]
        .concat();
        (edges.chunks(2))
            .filter(|c| self.slot_fits(c[1] - c[0]))
            .map(|c| [c[0] + m, c[1] - m])
            .collect()
    }

    /// The front and back tunnels' slots a fastener of `scope` must keep clear of along a joint
    /// that starts `from` the left (mm): none when they are closed or it can't reach them.
    fn slot_columns(&self, scope: usize, from: f64) -> Vec<[f64; 2]> {
        let open = self.inside.openings[0] || self.inside.openings[1];
        match (open, self.reaches(scope)) {
            (true, Some(c)) => (self.columns_mm().into_iter())
                .map(|[a, b]| [a - c - from, b + c - from])
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The side tunnels' slots, the same along a joint that starts `from` the front (mm).
    fn slot_rows(&self, scope: usize, from: f64) -> Vec<[f64; 2]> {
        match (self.inside.openings[2], self.reaches(scope)) {
            (true, Some(c)) => (self.rows_mm().into_iter())
                .map(|[a, b]| [a - c - from, b + c - from])
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Along a board between the bottom and the top, at its end into a side (`open`: a tunnel
    /// goes through it a margin from that end): the slot's height, a fastener of `scope` kept
    /// clear of it.
    fn end_slots(&self, scope: usize, open: bool) -> Vec<[f64; 2]> {
        let (m, clear) = (self.inside.margin.1, self.input.clear_h);
        match (open, self.reaches(scope)) {
            (true, Some(c)) => vec![[m - c, clear - m + c]],
            _ => Vec::new(),
        }
    }

    /// Along a divider from `from` (mm from the front): where the cross dividers halve into it
    /// in an egg-crate (from `below`: its notches are in its lower half), and the side tunnels'
    /// slots.
    fn along_y(&self, from: f64, below: bool) -> Vec<[f64; 2]> {
        let crossing = self
            .inside
            .cross_mm
            .as_deref()
            .filter(|_| below)
            .unwrap_or(&[]);
        let mut blocked = self.crossings(crossing, from);
        blocked.extend(self.slot_rows(INNER, from));
        blocked
    }

    /// The egg-crate's crossings at `centres` (mm), as ranges along a rib from `from`: the
    /// notch and an inside fastener's clearance each side. None outside an egg-crate.
    fn crossings(&self, centres: &[f64], from: f64) -> Vec<[f64; 2]> {
        if !self.inside.crate_ {
            return Vec::new();
        }
        let half = (self.input.t + PLAY) / 2.0 + 2.0 * self.joinery.reach(INNER).1;
        centres
            .iter()
            .map(|c| [c - half - from, c + half - from])
            .collect()
    }

    /// The dividers' centres from the left, in mm.
    fn divider_mm(&self) -> Vec<f64> {
        let t = self.input.t;
        match &self.inside.at_mm {
            Some(at) => at.clone(),
            None => (1..=self.input.dividers as usize)
                .map(|k| t + (self.input.cell_w + t) * k as f64 - t / 2.0)
                .collect(),
        }
    }

    /// The egg-crate's halving notches (#380): where a cross divider crosses the dividers, one
    /// cut from their bottom edge to half way up, a board and the play wide; where a divider
    /// crosses the cross dividers, one from their top edge down to half way.
    fn notches(&self) {
        let Cabinet {
            kit,
            ew,
            ed,
            et,
            epl,
            ech,
            ..
        } = self;
        let Some(cross) = self.inside.cross.as_ref().filter(|_| self.inside.crate_) else {
            return;
        };
        let dividers = self.dividers();
        if cross.is_empty() || dividers.is_empty() {
            return;
        }
        let g = self.joinery.extension(INNER).unwrap_or("0 mm").to_string();
        let wide = format!("{et} + {}", mm(PLAY));
        let half = format!("{ech}/2 + {g}");
        let board = |part: &str| format!("{} {part}", kit.name);
        let zero = mm(0.0);
        let low = format!("{epl} + {et} - {g}");
        let targets: Vec<String> = dividers.iter().map(|d| board(&d.0)).collect();
        for (j, y) in cross.iter().enumerate() {
            let y0 = format!("{y} - ({wide})/2");
            let part = format!("Notch cross {}", j + 1);
            kit.panel(
                &part,
                [&zero, &y0, &low],
                [ew, &wide, &half],
                Some(&targets),
            );
        }
        let mid = format!("{epl} + {et} + {ech}/2");
        let crossed: Vec<String> = (1..=cross.len())
            .map(|j| board(&format!("Cross divider {j}")))
            .collect();
        for (k, (_, x, _)) in dividers.iter().enumerate() {
            let x0 = format!("{x} + {et}/2 - ({wide})/2");
            let part = format!("Notch divider {}", k + 1);
            kit.panel(
                &part,
                [&x0, &zero, &mid],
                [&wide, ed, &half],
                Some(&crossed),
            );
        }
    }

    /// The openings' tunnels (#380): from the front or the back, a slot per compartment through
    /// the front board, every cross divider and the frame back, the open ones of the two; from
    /// the sides, a slot per row between cross dividers through both sides and every divider.
    fn tunnels(&self) {
        let Cabinet {
            kit,
            input,
            et,
            ein,
            eshelf_d,
            ..
        } = self;
        let [front, back, sides] = self.inside.openings;
        let board = |part: &str| format!("{} {part}", kit.name);
        let n = input.dividers as u32;
        if front || back {
            let mut targets = Vec::new();
            if front && self.inside.front {
                targets.push(board("Front"));
            }
            if back && input.back == "frame" {
                targets.push(board("Back"));
            }
            if !targets.is_empty() {
                if let Some(cross) = self.inside.cross.as_ref().filter(|_| self.inside.crate_) {
                    for j in 0..cross.len() {
                        targets.push(board(&format!("Cross divider {}", j + 1)));
                    }
                } else if let Some(cross) = &self.inside.cross {
                    for cell in 0..=n {
                        for j in 0..cross.len() {
                            targets.push(board(&format!("Cross divider {}.{}", cell + 1, j + 1)));
                        }
                    }
                }
                let cells = (0..=n)
                    .zip(self.cell_mm())
                    .map(|(k, mm)| (self.cell_x(k), self.cell_w(k), mm))
                    .collect();
                self.tunnel("Slot", cells, 0, &targets);
            }
        }
        if sides {
            let mut targets = vec![board("Side L"), board("Side R")];
            targets.extend(self.dividers().into_iter().map(|d| board(&d.0)));
            // the rows: from the front board (or the front) to the first cross divider, between
            // cross dividers, and from the last to the back's front face (`ein + eshelf_d`)
            let t = input.t;
            let behind = self.inside.front || input.inset;
            let lo = if behind { t } else { 0.0 };
            let depth = input.shelf_d - if self.inside.front { t } else { 0.0 };
            let (no, no_mm) = (Vec::new(), Vec::new());
            let cross = self.inside.cross.as_ref().unwrap_or(&no);
            let cross_mm = self.inside.cross_mm.as_ref().unwrap_or(&no_mm);
            let count = cross.len() as u32;
            let edge = |r: u32| -> (String, f64) {
                match r {
                    0 => (ein.clone(), lo),
                    r => (
                        format!("{} + {et}/2", cross[r as usize - 1]),
                        cross_mm[r as usize - 1] + t / 2.0,
                    ),
                }
            };
            let end = |r: u32| -> (String, f64) {
                match r < count {
                    true => (
                        format!("{} - {et}/2", cross[r as usize]),
                        cross_mm[r as usize] - t / 2.0,
                    ),
                    false => (format!("{ein} + {eshelf_d}"), lo + depth),
                }
            };
            let rows = (0..=count)
                .map(|r| {
                    let ((y, y_mm), (y1, y1_mm)) = (edge(r), end(r));
                    (y.clone(), format!("({y1} - ({y}))"), y1_mm - y_mm)
                })
                .collect();
            self.tunnel("Side slot", rows, 1, &targets);
        }
    }

    /// Slots, one per cell (its start, width and width in mm) along X (`along` 0) or Y (1),
    /// through the whole cabinet the other way, cutting only `targets`: the cell less the margin
    /// each side, the clear height less it at the bottom and the top, with fully round ends; none
    /// where it would be no longer than high. A box and a cylinder at each end, and a pattern of
    /// the three over the next cells as wide.
    fn tunnel(
        &self,
        part: &str,
        cells: Vec<(String, String, f64)>,
        along: usize,
        targets: &[String],
    ) {
        let Cabinet {
            kit,
            input,
            ew,
            ed,
            et,
            epl,
            ech,
            ..
        } = self;
        let (m, m_mm) = &self.inside.margin;
        let high = input.clear_h - 2.0 * m_mm;
        let fits = |w: f64| high > 0.0 && w - 2.0 * m_mm > high;
        let h = format!("({ech} - 2*{m})");
        let z = format!("{epl} + {et} + {m}");
        let centre = format!("{z} + {h}/2");
        let zero = mm(0.0);
        // through: the depth for a slot along X, the width for one along Y
        let (through, dir, axis) = match along {
            0 => (ed, [1, 0, 0], [0, 1, 0]),
            _ => (ew, [0, 1, 0], [1, 0, 0]),
        };
        let mut k = 0;
        while k < cells.len() {
            // the cells from `k` as wide as it
            let same = (cells[k..].iter())
                .take_while(|c| (c.2 - cells[k].2).abs() < 1e-6)
                .count();
            if !fits(cells[k].2) {
                k += same;
                continue;
            }
            let (lo, w, _) = &cells[k];
            let s0 = format!("{lo} + {m} + {h}/2");
            let long = format!("{w} - 2*{m} - {h}");
            let slot = format!("{part} {}", k + 1);
            let (corner, size) = match along {
                0 => ([s0.as_str(), &zero, &z], [long.as_str(), through, &h]),
                _ => ([zero.as_str(), &s0, &z], [through.as_str(), &long, &h]),
            };
            kit.panel(&slot, corner, size, Some(targets));
            let mut features = vec![format!("{} {slot}", kit.name)];
            for (side, at) in [("L", s0.clone()), ("R", format!("{s0} + {long}"))] {
                let name = format!("{} {slot} end {side}", kit.name);
                let base = match along {
                    0 => kit.at(&at, &zero, &centre),
                    _ => kit.at(&zero, &at, &centre),
                };
                kit.push((
                    "solid.cylinder",
                    json!({
                        "base": base, "axis": axis, "diameter": h, "height": through,
                        "operation": "cut", "targets": targets, "name": name,
                    }),
                ));
                features.push(name);
            }
            if same > 1 {
                let spacing = format!("{} - ({lo})", cells[k + 1].0);
                kit.push((
                    "solid.pattern.rectangular",
                    json!({
                        "features": features, "name": format!("{} {part}s {}", kit.name, k + 1),
                        "dir1": dir, "count1": same, "spacing1": spacing,
                    }),
                ));
            }
            k += same;
        }
    }

    /// Cross dividers (#380): in each compartment boards from side to side, a panel thick,
    /// between the bottom and the top, at their centres (from the front); each end joined to the
    /// side or divider by the inside's method, as fixed shelves: evenly spaced, one cut and a
    /// pattern for a compartment's every board at that end.
    fn cross(&self) {
        let (Some(cross), Some(cross_mm)) = (&self.inside.cross, &self.inside.cross_mm) else {
            return;
        };
        if self.inside.crate_ {
            self.crate_cross(cross);
            return;
        }
        // evenly spaced: the rise, from the first to the second
        let even = cross_mm
            .windows(2)
            .all(|w| (w[1] - w[0] - (cross_mm[1] - cross_mm[0])).abs() < 1e-6);
        let rise = (even && cross.len() > 1).then(|| format!("({} - {})", cross[1], cross[0]));
        let Cabinet {
            kit,
            input,
            et,
            epl,
            ech,
            ..
        } = self;
        let n = input.dividers as u32;
        let bottom_top = format!("{epl} + {et}");
        let face = |k: u32| match k {
            0 => "Side L".to_string(),
            k if k > n => "Side R".to_string(),
            k => format!("Divider {k}"),
        };
        for cell in 0..=n {
            let (x, w) = (self.cell_x(cell), self.cell_w(cell));
            let (x0, wide) = match self.joinery.extension(INNER) {
                Some(g) => (format!("{x} - {g}"), format!("{w} + 2*{g}")),
                None => (x.clone(), w.clone()),
            };
            let right = format!("{x} + {w}");
            let mut ends: [Vec<Joint>; 2] = Default::default();
            for (j, mid) in cross.iter().enumerate() {
                let part = format!("Cross divider {}.{}", cell + 1, j + 1);
                let mid = mid.clone();
                let y = format!("{mid} - {et}/2");
                kit.panel(&part, [&x0, &y, &bottom_top], [&wide, et, ech], None);
                for (k, (face, plane, into)) in [(face(cell), &x, 1), (face(cell + 1), &right, -1)]
                    .into_iter()
                    .enumerate()
                {
                    ends[k].push(Joint {
                        face,
                        end: part.clone(),
                        at: [plane.clone(), mid.clone(), bottom_top.clone()],
                        into: [into, 0, 0],
                        out: [0, -1, 0],
                        along: [0, 0, 1],
                        run: ech.clone(),
                        single: self.inside.short,
                        // right of a divider: clear of the holes from the board on its left
                        between: into == 1 && cell > 0,
                        fixed: None,
                    });
                }
            }
            for stack in &ends {
                match &rise {
                    Some(rise) => self.joinery.stack_along(INNER, stack, rise, [0, 1, 0]),
                    None => stack.iter().for_each(|j| self.joinery.joint(INNER, j)),
                }
            }
        }
    }

    /// An egg-crate's cross dividers (#380): each one board from side to side at its centre,
    /// between the bottom and the top (into them in a dado as the dividers), its ends into the
    /// sides and its edges into the skins by the inside's method, clear of the crossings and the
    /// slots; `notches` halves it into the dividers.
    fn crate_cross(&self, cross: &[String]) {
        let Cabinet {
            kit,
            input,
            ew,
            et,
            eh,
            epl,
            eiw,
            ech,
            ..
        } = self;
        let bottom_top = format!("{epl} + {et}");
        let top_z = format!("{eh} - {et}");
        let (x0, wide, z0, tall) = match self.joinery.extension(INNER) {
            Some(g) => (
                format!("{et} - {g}"),
                format!("{eiw} + 2*{g}"),
                format!("{bottom_top} - {g}"),
                format!("{ech} + 2*{g}"),
            ),
            None => (et.clone(), eiw.clone(), bottom_top.clone(), ech.clone()),
        };
        let right = format!("{ew} - {et}");
        let open = self.inside.openings[0] || self.inside.openings[1];
        let t = input.t;
        // each end's and each skin's joints of every cross divider, joined at once
        let mut ends: [Vec<Joint>; 4] = Default::default();
        for (j, mid) in cross.iter().enumerate() {
            let part = format!("Cross divider {}", j + 1);
            let y = format!("{mid} - {et}/2");
            kit.panel(&part, [&x0, &y, &z0], [&wide, et, &tall], None);
            for (k, (side, x, into)) in [("Side L", et, 1), ("Side R", &right, -1)]
                .into_iter()
                .enumerate()
            {
                ends[k].push(Joint {
                    face: side.into(),
                    end: part.clone(),
                    at: [x.clone(), mid.clone(), bottom_top.clone()],
                    into: [into, 0, 0],
                    out: [0, -1, 0],
                    along: [0, 0, 1],
                    run: ech.clone(),
                    single: self.inside.short,
                    ..Default::default()
                });
            }
            for (k, (face, z, up)) in [("Bottom", &bottom_top, 1), ("Top", &top_z, -1)]
                .into_iter()
                .enumerate()
            {
                let joint = Joint {
                    face: face.into(),
                    end: part.clone(),
                    at: [et.clone(), mid.clone(), z.clone()],
                    into: [0, 0, up],
                    out: [0, -1, 0],
                    along: [1, 0, 0],
                    run: eiw.clone(),
                    ..Default::default()
                };
                ends[2 + k].push(joint);
            }
        }
        let rise = self.cross_rise();
        for side in &ends[..2] {
            let blocked = self.end_slots(INNER, open);
            self.stacked(INNER, side, rise.clone(), input.clear_h, &blocked);
        }
        for (k, skin) in ends[2..].iter().enumerate() {
            // along it from the left side: clear of the front tunnels, and from the top of the
            // crossings (its notches are in its upper half)
            let centres = if k == 1 {
                self.divider_mm()
            } else {
                Vec::new()
            };
            let mut blocked = self.crossings(&centres, t);
            blocked.extend(self.slot_columns(INNER, t));
            self.stacked(INNER, skin, rise.clone(), input.w - 2.0 * t, &blocked);
        }
    }

    /// A grip edge or finger groove along a front's top or bottom edge (`fittings::grip`): the
    /// front is the box from `lo` to `lo + size`, its back face towards +y.
    fn grip(&self, body: &str, lo: [&str; 3], size: [&str; 3], top: bool) {
        let at = |x: &str, y: &str, z: &str| self.kit.at(x, y, z);
        fittings::grip(self.kit, body, self.handles(body), at, lo, size, 0, 1, top);
    }

    /// A door or drawer front (`fittings::front`): one board, or a shaker front when the
    /// cabinet has them and `framed`; with glass fronts a pane instead of the panel. Its back face
    /// towards +y; `main_low`: `<body>` is the left stile.
    fn front(&self, body: &str, lo: [&str; 3], size: [&str; 3], main_low: bool, framed: bool) {
        let at = |x: &str, y: &str, z: &str| self.kit.at(x, y, z);
        let frame = self.eframe.as_ref().filter(|_| framed);
        let glass = self.input.glass;
        fittings::front(self.kit, body, frame, at, lo, size, 0, main_low, glass);
    }

    /// A front from `z`, `h` high, cut back by the grip gap at its grip edge (`top`, else the
    /// bottom) when it has a grip edge (`fittings::gripped`).
    fn gripped(&self, z: &str, h: &str, top: bool) -> (String, String) {
        let gap = self
            .egap
            .as_deref()
            .filter(|_| self.input.handles == "grip");
        fittings::gripped(gap, z, h, top)
    }

    /// `gripped` for a door, by the doors' handles.
    fn gripped_door(&self, z: &str, h: &str, top: bool) -> (String, String) {
        let gap = self
            .egap
            .as_deref()
            .filter(|_| self.input.door_handles == "grip");
        fittings::gripped(gap, z, h, top)
    }

    /// The handles of a front by its part: a door's are the doors' (`Input::door_handles`).
    fn handles(&self, body: &str) -> &str {
        match body.starts_with("Door") {
            true => self.input.door_handles,
            false => self.input.handles,
        }
    }

    /// Grooves in a front's face (`fittings::front_grooves`), the front as for `grip`.
    fn grooves(&self, body: &str, lo: [&str; 3], size: [&str; 3]) {
        if let (Some(g), Some(sizes)) = (&self.input.grooves, &self.egrooves) {
            let at = |x: &str, y: &str, z: &str| self.kit.at(x, y, z);
            fittings::front_grooves(self.kit, body, g, sizes, at, lo, size, 0, 1);
        }
    }

    /// Screw holes for a knob (one) or a pull (two), through a front from its back face.
    /// `along` is the axis the pull lies on: 0 across, 2 upright.
    fn handle(&self, body: &str, x: &str, z: &str, along: usize) {
        let offsets = fittings::screw_offsets(self.handles(body));
        for (j, offset) in offsets.iter().enumerate() {
            let mut at = [x.to_string(), self.eback.clone(), z.to_string()];
            at[along] = format!("{} + {}", at[along], mm(*offset));
            let position = self.kit.at(&at[0], &at[1], &at[2]);
            let what = format!("handle {}", j + 1);
            fittings::hole(
                self.kit,
                body,
                position,
                [0, -1, 0],
                &mm(HANDLE_D),
                &self.et,
                &what,
            );
        }
    }
}

#[cfg(test)]
mod tests;
