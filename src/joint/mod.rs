//! Joinery chosen when a cabinet is built: one module the builders share. A [`Joint`] is
//! where the end of one board meets the face of another (a side and the bottom); the
//! cabinet's [`Joinery`] knows the method for it and its sizes, and returns the cuts.
//!
//! Every size is a design parameter of the cabinet (`<Prefix>_joint_spacing`, `_dowel_d`,
//! ...) and every cut an expression over its parameters, so the joints follow a resize: a row
//! of holes is one cut and a `solid.pattern.rectangular` whose count follows the joint's
//! length. The builders cut them while the cabinet is still on its component's origin, where a
//! pattern keeps its copies (see AGENTS.md).
//!
//! The cut list counts the fasteners from a parameter per item (`<Prefix>_dowels`, ...): the
//! sum of the rows' counts, so it follows a resize too.

use crate::kit::{check, mm, Kit};
use crate::Commands;
use serde_json::{json, Value};
use std::cell::RefCell;

/// The methods, as the dialog's `joints` field gives them. `none` leaves the boards butted.
pub const METHODS: [&str; 9] = [
    "none",
    "finger",
    "dowels",
    "confirmat",
    "screws",
    "dado",
    "biscuit",
    "cam",
    "pocket",
];
/// The methods with fasteners in a row along the joint, spaced by `joint_spacing`.
const SPACED: [&str; 6] = ["dowels", "confirmat", "screws", "biscuit", "cam", "pocket"];

/// The sizes a method can take: Woodwork settings' field, which is also the parameter
/// `<Prefix>_<key>`, and its default in mm.
pub const SIZES: [(&str, f64); 8] = [
    ("joint_spacing", 250.0),
    ("joint_edge", 50.0),
    ("dowel_d", 8.0),
    ("dowel_length", 35.0),
    ("dado_depth", 6.0),
    ("cam_d", 15.0),
    ("cam_bolt", 35.0),
    // 0: as wide as the boards are thick (`<Prefix>_finger_width` is then `<Prefix>_thickness`)
    ("finger_width", 0.0),
];

/// The parameters that count the fasteners for the cut list, `<Prefix>_<key>`: 0 once an edit
/// took them away. `edit::merge` passes the ones a cabinet has to `Kit`.
pub const COUNTS: [&str; 9] = [
    "dowels",
    "confirmats",
    "screws",
    "biscuits_0",
    "biscuits_10",
    "biscuits_20",
    "dominos",
    "cams",
    "pocket_screws",
];

// A screw from the face board's outside into the other's end: clearance, pilot, length.
const CONFIRMAT: [f64; 3] = [7.0, 5.0, 50.0];
const SCREW: [f64; 3] = [4.5, 3.0, 50.0]; // a 4 x 50 mm chipboard screw

/// The `biscuit` field's slots: the slot's length along the joint, depth into each board and
/// thickness (a rectangle for the biscuit's half moon), the count's parameter and the item.
const SLOTS: [(&str, [f64; 3], &str, &str); 4] = [
    ("0", [53.0, 9.0, 4.0], "biscuits_0", "Biscuit, #0"),
    ("10", [59.0, 11.0, 4.0], "biscuits_10", "Biscuit, #10"),
    ("20", [62.0, 13.0, 4.0], "biscuits_20", "Biscuit, #20"),
    ("domino", [21.0, 15.0, 5.0], "dominos", "Domino, 5 x 30 mm"),
];

/// The sizes' bounds in mm.
pub fn range(key: &str) -> (f64, f64) {
    match key {
        "joint_spacing" => (20.0, 2000.0),
        "joint_edge" => (5.0, 500.0),
        "dowel_d" => (3.0, 20.0),
        "dado_depth" => (0.5, 25.0),
        "cam_d" => (10.0, 35.0),
        "cam_bolt" => (20.0, 80.0),
        "finger_width" => (0.0, 200.0),
        _ => (10.0, 150.0),
    }
}

/// A pocket screw's length, in mm.
const POCKET_SCREW: f64 = 32.0;

/// Where the end of one board meets the face of another. Positions are counted from the
/// cabinet's front left bottom corner, as a panel's (`Kit::at` shifts them).
#[derive(Clone, Default)]
pub struct Joint {
    /// The board whose face the other's end meets (a side), and that other board (the bottom).
    pub face: String,
    pub end: String,
    /// On the joint's plane, in the middle of the end board's thickness, where the row starts.
    pub at: [String; 3],
    /// From the joint's plane into the end board.
    pub into: [i32; 3],
    /// Across the end board, toward its outside face (under a bottom, over a top): where a
    /// pocket screw's pocket goes, and a cam lock's on the other face.
    pub out: [i32; 3],
    /// The way the row runs, and its length.
    pub along: [i32; 3],
    pub run: String,
    /// One fastener in the middle, not a row: a top's rails (`top` rails), 100 mm deep.
    pub single: bool,
    /// The row half a pitch along, one fewer: a fixed shelf right of a divider, whose holes in
    /// the divider fall between those of the shelf on its left.
    pub between: bool,
    /// Fasteners placed by the caller (`Joinery::joint_solid`, #380): the first one's distance
    /// along from `at` in mm, how many, their pitch in mm, and the stretch's number (named
    /// apart after the first). None: the row the run gives, as always.
    pub fixed: Option<(f64, u32, f64, usize)>,
}

/// A cabinet's joinery: a method for the carcass (sides to bottom and top) and one for the
/// boards inside (dividers and the rail), with their sizes as parameters.
pub struct Joinery<'a> {
    kit: &'a Kit,
    t: String,
    /// the boards' thickness in mm
    t_mm: f64,
    methods: [String; 3], // CARCASS, INNER, BOTTOM
    sizes: Vec<(&'static str, String)>,
    /// The sizes in mm, for fasteners placed by number (`joint_solid`).
    mm_sizes: Vec<(&'static str, f64)>,
    counts: RefCell<Vec<(&'static str, String)>>,
    cuts: RefCell<Commands>,
    rows: RefCell<Vec<Row>>,
    /// The fastener models of the joint being cut (`fastener`), for its row's body pattern.
    models: RefCell<Vec<String>>,
    /// The joint being cut is the first of a stack (`stack`): every end board, the rise and the
    /// way it rises.
    stacked: RefCell<Option<Stack>>,
    /// Fastener models: with Hardware models on and Fastener models `on` (off by default).
    fasteners: bool,
    slot: usize,         // in SLOTS
    pocket_inside: bool, // the pockets in the end board's inside face
}

/// A stack being cut (`Joinery::stack`): every end board, the rise and the way it rises.
type Stack = (Vec<String>, String, [i32; 3]);

/// One pattern for every joint's first cuts that run the same way with the same count: each
/// feature costs time, the more the bigger the design.
struct Row {
    name: String,
    along: [i32; 3],
    count: String,
    pitch: String,
    features: Vec<String>,
    /// The fastener models, copied along by a pattern of bodies (copies `<name> (2)`, ...).
    models: Vec<String>,
    /// A stack's (`Joinery::stack`): how many, the rise and the way it rises.
    up: Option<(usize, String, [i32; 3])>,
}

/// Which of a cabinet's methods a joint takes: the carcass's, the inside's, or the bottom's
/// (the carcass's, but not finger joints where they would be closed mortises: `Joinery::new`).
pub const CARCASS: usize = 0;
pub const INNER: usize = 1;
pub const BOTTOM: usize = 2;

impl<'a> Joinery<'a> {
    /// Reads `joints` (the carcass) and `joints_inner` (dividers and the rail, when `inner`
    /// has any) and makes the parameters their sizes need. A cabinet that remembers no method
    /// (made before joinery was chosen at build) has none. `t` is the boards' thickness.
    /// `closed_bottom`: the sides reach below the bottom (a plinth board or notched sides), where
    /// finger joints would be closed mortises through the sides: the bottom is then butted
    /// (`none`) unless `finger_bottom` is yes (`BOTTOM`).
    pub fn new(
        kit: &'a Kit,
        p: &Value,
        t: (f64, &str),
        inner: bool,
        closed_bottom: bool,
    ) -> Result<Self, String> {
        let method = |key: &str| -> Result<String, String> {
            let v = p.get(key).and_then(Value::as_str).unwrap_or("none");
            check(
                METHODS.contains(&v),
                &format!("`{key}` must be {}", METHODS.join(", ")),
            )?;
            Ok(v.to_string())
        };
        let carcass = method("joints")?;
        let inside = match inner {
            true => method("joints_inner")?,
            false => "none".into(),
        };
        let fingered = matches!(p.get("finger_bottom"), Some(v) if v == "yes" || v == true);
        let bottom = match carcass == "finger" && closed_bottom && !fingered {
            true => "none".to_string(), // butted, the plugin's default joint
            false => carcass.clone(),
        };
        let uses = |m: &str| carcass == m || inside == m || bottom == m;
        let mut sizes = Vec::new();
        for (key, default) in SIZES {
            let needed = match key {
                "joint_spacing" | "joint_edge" => SPACED.iter().any(|m| uses(m)),
                "dado_depth" => uses("dado"),
                "cam_d" | "cam_bolt" => uses("cam"),
                "finger_width" => uses("finger"),
                _ => uses("dowels"),
            };
            if !needed {
                continue;
            }
            let v = kit.size(p, key, default)?;
            let (low, high) = range(key);
            check(
                (low..=high).contains(&v),
                &format!("`{key}` must be {low} to {high} mm"),
            )?;
            sizes.push((key, v));
        }
        let size = |key: &str| sizes.iter().find(|s| s.0 == key).map(|s| s.1);
        if let (Some(d), Some(l)) = (size("dowel_d"), size("dowel_length")) {
            check(
                d <= t.0 - 4.0 && l > 2.0 * d,
                "a dowel must be at least 4 mm thinner than the boards and more than twice as long as it is thick",
            )?;
        }
        // Finger joints are for the outer shell (and drawer boxes), not dividers or shelves.
        check(
            inside != "finger",
            "`joints_inner`: finger joints are for the shell, not dividers, the rail or shelves",
        )?;
        check(
            size("finger_width").is_none_or(|w| w == 0.0 || w >= 3.0),
            "`finger_width` must be 0 (as thick as the boards) or 3 mm or more",
        )?;
        check(
            size("dado_depth").is_none_or(|g| g <= t.0 - 3.0),
            "`dado_depth` must leave 3 mm of the board behind the groove",
        )?;
        if let (Some(d), Some(bolt)) = (size("cam_d"), size("cam_bolt")) {
            check(
                bolt - 11.0 > d / 2.0 + 3.0 && t.0 >= 12.0,
                "a cam lock needs boards of 12 mm or more and a bolt that reaches past the cam's edge",
            )?;
        }
        check(
            !uses("pocket") || t.0 >= 15.0,
            "pocket screws need boards of 15 mm or more, for the screw's head to sit below the face",
        )?;
        check(
            !(uses("confirmat") || uses("screws")) || t.0 < 40.0,
            "boards of 40 mm or more are too thick for 50 mm screws",
        )?;
        let comment = |key: &str| match key {
            "joint_spacing" => "most between two joint fasteners",
            "joint_edge" => "first joint fastener from the board's edge",
            "dowel_d" => "dowel diameter",
            "dado_depth" => "depth of the grooves the boards sit in",
            "cam_d" => "cam lock diameter",
            "cam_bolt" => "cam lock bolt length",
            "finger_width" => "finger joints' finger width",
            _ => "dowel length",
        };
        let biscuit = p.get("biscuit").and_then(Value::as_str).unwrap_or("20");
        let slot = (SLOTS.iter().position(|s| s.0 == biscuit))
            .ok_or("`biscuit` must be 0, 10, 20 or domino")?;
        let [_, deep, thick] = SLOTS[slot].1;
        check(
            !uses("biscuit") || (deep <= t.0 - 3.0 && thick <= t.0 - 6.0),
            "the boards are too thin for that biscuit or domino",
        )?;
        let pocket_inside = match p.get("pocket_face").and_then(Value::as_str) {
            None | Some("outside") => false,
            Some("inside") => true,
            _ => return Err("`pocket_face` must be outside or inside".into()),
        };
        let mm_sizes = sizes.clone();
        let sizes = (sizes.into_iter())
            .map(|(key, v)| {
                let id = match (key, v) {
                    // auto: the boards' thickness, which it follows. What is compared is the
                    // mode (0), not the thickness: the auto and a width of the same size are
                    // different choices (#333).
                    ("finger_width", 0.0) => {
                        let thick = format!("{}_thickness", kit.prefix);
                        kit.parameter_as(key, v, comment(key), thick)
                    }
                    _ => kit.parameter(key, v, comment(key)),
                };
                (key, id)
            })
            .collect();
        Ok(Joinery {
            kit,
            t: t.1.to_string(),
            t_mm: t.0,
            methods: [carcass, inside, bottom],
            sizes,
            mm_sizes,
            counts: RefCell::default(),
            cuts: RefCell::default(),
            rows: RefCell::default(),
            models: RefCell::default(),
            stacked: RefCell::default(),
            fasteners: kit.models != "off" && p["fastener_models"] == "on",
            slot,
            pocket_inside,
        })
    }

    /// The method for the carcass (`CARCASS`) or the boards inside (`INNER`).
    pub fn method(&self, scope: usize) -> &str {
        &self.methods[scope]
    }

    /// How much longer a board is at each end that sits in a groove (a dado), for `scope`.
    pub fn extension(&self, scope: usize) -> Option<&str> {
        match self.method(scope) {
            "dado" => Some(self.size("dado_depth")),
            // through the face board to its outside, where the fingers interleave
            "finger" => Some(&self.t),
            _ => None,
        }
    }

    fn size(&self, key: &str) -> &str {
        let found = self.sizes.iter().find(|s| s.0 == key);
        found.map(|s| s.1.as_str()).unwrap_or_default()
    }

    /// Checks that a row of `run_mm` has room for its fasteners: `what` names it.
    pub fn fits(&self, scope: usize, run_mm: f64, p: &Value, what: &str) -> Result<(), String> {
        if !SPACED.contains(&self.method(scope)) {
            return Ok(());
        }
        let edge = self.kit.size(p, "joint_edge", 50.0)?;
        check(
            run_mm > 2.0 * edge + 10.0,
            &format!("`joint_edge` leaves no room for the joints along {what}"),
        )
    }

    /// Checks that a biscuit or domino slot of `scope` fits along a single joint `run_mm` long
    /// with `edge` mm clear at each end (a top rail's: longer, it would open through the boards'
    /// edges). `what` names it.
    pub fn slot_fits(
        &self,
        scope: usize,
        run_mm: f64,
        edge: f64,
        what: &str,
    ) -> Result<(), String> {
        check(
            self.method(scope) != "biscuit" || SLOTS[self.slot].1[0] + 2.0 * edge <= run_mm,
            &format!("that biscuit is too long for {what}: choose a smaller one or another joint"),
        )
    }

    /// Checks that a finger joint of `scope` has room for at least one pair of fingers along a
    /// single `run_mm` long (one finger on each board): shorter, `floor(run / (2*fw))` is 0 and
    /// the cuts leave no interlocking fingers. `what` names it. The auto width (`0`) is the
    /// boards' thickness.
    pub fn finger_fits(&self, scope: usize, run_mm: f64, what: &str) -> Result<(), String> {
        let width = match self.mm_size("finger_width") {
            0.0 => self.t_mm,
            width => width,
        };
        check(
            self.method(scope) != "finger" || run_mm >= 2.0 * width,
            &format!(
                "`finger_width` {} leaves no finger pair on {what}: use {} or less, or another joint",
                mm(width),
                mm(run_mm / 2.0)
            ),
        )
    }

    /// The cuts of one joint, by the method of `scope`; run once the boards are there.
    pub fn joint(&self, scope: usize, j: &Joint) {
        self.joint_by(self.method(scope), j)
    }

    /// Joints alike but for their end boards, each `rise` above the one before (fixed shelves):
    /// one cut and one pattern for all of them, its copies up the stack too. A side's every cut
    /// costs more the more holes it has, so a cut per shelf grew with the square of the shelves.
    /// Finger joints and dados are cut one joint at a time.
    pub fn stack(&self, scope: usize, joints: &[Joint], rise: &str) {
        self.stack_by(scope, joints, rise, [0, 0, 1], &["finger", "dado", "none"]);
    }

    /// `stack` for joints each `rise` further along `dir` (cross dividers, #380), dados and
    /// single fasteners too: one cut and one pattern for a row of ribs.
    pub fn stack_along(&self, scope: usize, joints: &[Joint], rise: &str, dir: [i32; 3]) {
        self.stack_by(scope, joints, rise, dir, &["finger", "none"]);
    }

    fn stack_by(&self, scope: usize, joints: &[Joint], rise: &str, dir: [i32; 3], apart: &[&str]) {
        let method = self.method(scope);
        let Some(first) = joints.first() else { return };
        if joints.len() == 1 || apart.contains(&method) {
            joints.iter().for_each(|j| self.joint(scope, j));
            return;
        }
        let ends = joints.iter().map(|j| self.board(&j.end)).collect();
        *self.stacked.borrow_mut() = Some((ends, rise.to_string(), dir));
        self.joint(scope, first);
        *self.stacked.borrow_mut() = None;
    }

    /// A size in mm (0 when the methods need none).
    fn mm_size(&self, key: &str) -> f64 {
        (self.mm_sizes.iter())
            .find(|s| s.0 == key)
            .map_or(0.0, |s| s.1)
    }

    /// How far a fastener of `scope`'s method reaches into the end board from the joint's plane,
    /// and the hole it makes, in mm (#380): what an opening near a joint must stay clear of.
    /// Methods without holes: none.
    pub fn reach(&self, scope: usize) -> (f64, f64) {
        let t = self.t_mm;
        match self.method(scope) {
            "dowels" => {
                let (d, l) = (self.mm_size("dowel_d"), self.mm_size("dowel_length"));
                (l + 2.0 - (t - 5.0).min((l + 2.0) / 2.0), d)
            }
            "confirmat" => (CONFIRMAT[2] - t + 2.0, CONFIRMAT[0]),
            "screws" => (SCREW[2] - t + 2.0, SCREW[0]),
            "cam" => (
                self.mm_size("cam_bolt") + self.mm_size("cam_d") / 2.0,
                self.mm_size("cam_d"),
            ),
            "biscuit" => (SLOTS[self.slot].1[1], SLOTS[self.slot].1[0]),
            "pocket" => (POCKET_SCREW, 9.5),
            _ => (0.0, 0.0),
        }
    }

    /// One joint with its fasteners only on the solid stretches of its run (`run_mm` long):
    /// not in `blocked` (ranges along the run from `at`, in mm, an opening's and its clearance,
    /// #380). Each stretch gets them evenly spaced, at most `joint_spacing` apart, `joint_edge`
    /// in from the run's ends when it is long enough for a row; a stretch shorter than a
    /// millimetre gets none. Methods without fasteners in a row: the joint as always.
    pub fn joint_solid(&self, scope: usize, j: &Joint, run_mm: f64, blocked: &[[f64; 2]]) {
        if !SPACED.contains(&self.method(scope)) {
            self.joint(scope, j);
            return;
        }
        let (spacing, edge) = (self.mm_size("joint_spacing"), self.mm_size("joint_edge"));
        let (lo, hi) = match run_mm > 2.0 * edge + 10.0 {
            true => (edge, run_mm - edge),
            false => (0.0, run_mm),
        };
        for (k, [a, b]) in solid(lo, hi, blocked).into_iter().enumerate() {
            let long = b - a;
            let n = (long / spacing + 1e-9).floor() as u32 + 1;
            let (first, step) = match n {
                1 => (a + long / 2.0, 0.0),
                n => (a, long / (n - 1) as f64),
            };
            let placed = Joint {
                fixed: Some((first, n, step, k)),
                ..j.clone()
            };
            self.joint(scope, &placed);
        }
    }

    /// `joint_solid` for alike joints each `rise` further along `dir` (an egg-crate's evenly
    /// spaced ribs, #380), the same stretches blocked on each: one cut a stretch and a pattern
    /// up the stack too, as `stack_along` does for a row.
    pub fn stack_solid(
        &self,
        scope: usize,
        joints: &[Joint],
        (rise, dir): (&str, [i32; 3]),
        run_mm: f64,
        blocked: &[[f64; 2]],
    ) {
        let Some(first) = joints.first() else { return };
        if joints.len() == 1 || !SPACED.contains(&self.method(scope)) {
            joints
                .iter()
                .for_each(|j| self.joint_solid(scope, j, run_mm, blocked));
            return;
        }
        let ends = joints.iter().map(|j| self.board(&j.end)).collect();
        *self.stacked.borrow_mut() = Some((ends, rise.to_string(), dir));
        self.joint_solid(scope, first, run_mm, blocked);
        *self.stacked.borrow_mut() = None;
    }

    /// The cuts of one joint by `method`.
    pub fn joint_by(&self, method: &str, j: &Joint) {
        let method = method.to_string();
        let (spacing, edge) = (self.size("joint_spacing"), self.size("joint_edge"));
        let count = format!("max(2, ceil(({} - 2*{edge}) / {spacing}) + 1)", j.run);
        let pitch = format!("({} - 2*{edge}) / ({count} - 1)", j.run);
        let fixed = j
            .fixed
            .map(|(s0, n, step, k)| (mm(s0), n.to_string(), mm(step), k));
        let single = j.single || j.fixed.is_some_and(|f| f.1 == 1);
        let start = match (single, j.between) {
            (_, _) if fixed.is_some() => shift(
                &j.at,
                j.along,
                &fixed.as_ref().map(|f| f.0.clone()).unwrap_or_default(),
            ),
            // right of a board with a single fastener on its left (a cross divider's): a quarter
            // along, so the two holes in it do not meet
            (true, true) => shift(&j.at, j.along, &format!("{} / 4", j.run)),
            (true, _) => shift(&j.at, j.along, &format!("{} / 2", j.run)),
            (_, true) => shift(&j.at, j.along, &format!("{edge} + {pitch} / 2")),
            _ => shift(&j.at, j.along, edge),
        };
        let count = match j.between && !single {
            true => format!("({count} - 1)"),
            false => count,
        };
        let (count, pitch) = match &fixed {
            Some((_, n, step, _)) => (n.clone(), step.clone()),
            None => (count, pitch),
        };
        let name = match fixed.as_ref().map(|f| f.3) {
            Some(k) if k > 0 => format!("{} joint {} {} {}", self.kit.name, j.face, j.end, k + 1),
            _ => format!("{} joint {} {}", self.kit.name, j.face, j.end),
        };
        let (face, end) = (self.board(&j.face), self.board(&j.end));
        let stacked = self.stacked.borrow().clone();
        // every end board of a stack, which the copies up it reach
        let ends = match &stacked {
            Some((ends, ..)) => ends.clone(),
            None => vec![end.clone()],
        };
        let t = &self.t;
        let mut features = Vec::new();
        let mut cut = |what: &str, base: [String; 3], axis: [i32; 3], d: String, h: String| {
            let feature = match what {
                "" => format!("{name} {method}"),
                _ => format!("{name} {method} {what}"),
            };
            let targets = match what {
                "" if method == "dowels" => [vec![face.clone()], ends.clone()].concat(),
                "" => vec![face.clone()],
                _ => ends.clone(),
            };
            self.cylinder(&feature, base, json!(axis), &d, &h, targets);
            features.push(feature);
        };
        let item = match method.as_str() {
            "dowels" => {
                // Blind in the face, 5 mm short of coming through; the rest in the end, with
                // 1 mm to spare at each end.
                let (d, l) = (self.size("dowel_d"), self.size("dowel_length"));
                let into_face = format!("min({t} - 5 mm, ({l} + 2 mm) / 2)");
                let base = shift(&start, neg(j.into), &into_face);
                cut("", base, j.into, d.into(), format!("{l} + 2 mm"));
                self.fastener(|_| {});
                "dowels"
            }
            "confirmat" | "screws" => {
                // Through the face board from its outside, then the pilot in the end.
                let [clear, pilot, length] = match method.as_str() {
                    "confirmat" => CONFIRMAT,
                    _ => SCREW,
                };
                let base = shift(&start, neg(j.into), t);
                cut("", base, j.into, mm(clear), t.clone());
                // the screw: the clearance hole's, as long as the screw
                self.fastener(|screw| screw["height"] = json!(mm(length)));
                let depth = format!("{} - {t} + 2 mm", mm(length));
                cut("pilot", start.clone(), j.into, mm(pilot), depth);
                if method == "screws" {
                    "screws"
                } else {
                    "confirmats"
                }
            }
            "pocket" => {
                // A screw at 15 degrees to the end board's face, from a pocket in its outside
                // (or inside) face out through the middle of its end into the face board.
                let (cos, sin) = (0.965926, 0.258819);
                let side = if self.pocket_inside { 1.0 } else { -1.0 };
                let axis: Vec<f64> = (0..3)
                    .map(|i| -cos * j.into[i] as f64 + side * sin * j.out[i] as f64 + 0.0)
                    .collect();
                // `s` back along the screw from where it leaves the end
                let at = |s: &str| -> [String; 3] {
                    let mut p = start.clone();
                    for i in 0..3 {
                        if axis[i] > 0.0 {
                            p[i] = format!("{} - ({s}) * {}", p[i], axis[i]);
                        } else if axis[i] < 0.0 {
                            p[i] = format!("{} + ({s}) * {}", p[i], -axis[i]);
                        }
                    }
                    p
                };
                // The pocket's seat as far back as lets the 32 mm screw end where its pilot
                // does, up to 15 mm into the face board and 3 mm short of its far face (#367).
                let entry = format!("{t} / 2 / {sin} + 5 mm"); // 5 mm outside the face
                let seat = format!("{POCKET_SCREW} mm - min({t} - 3 mm, 15 mm) / {cos}");
                let feature = format!("{name} {method}");
                let base = at(&entry);
                let height = format!("{entry} - ({seat})");
                self.cylinder(&feature, base, json!(axis), "9.5 mm", &height, ends.clone());
                let pilot = format!("{feature} pilot");
                let height = format!("{POCKET_SCREW} mm");
                let targets = [ends.clone(), vec![face.clone()]].concat();
                self.cylinder(&pilot, at(&seat), json!(axis), "3.5 mm", &height, targets);
                self.fastener(|_| {});
                features.extend([feature, pilot]);
                "pocket_screws"
            }
            "cam" => {
                // The bolt's thread in the face board, its shank along the end board's middle
                // to the cam, and the cam's housing from the end board's inside face.
                let (d, bolt) = (self.size("cam_d"), self.size("cam_bolt"));
                let thread = format!("min({t} - 5 mm, 11 mm)");
                cut(
                    "",
                    start.clone(),
                    neg(j.into),
                    "5 mm".into(),
                    thread.clone(),
                );
                // the bolt: one 6 mm rod from its tip in the face board to the cam
                let tip = shift(&start, neg(j.into), &thread);
                let tip = self.kit.at(&tip[0], &tip[1], &tip[2]);
                self.fastener(|rod| {
                    rod["base"] = tip;
                    rod["axis"] = json!(j.into);
                    rod["diameter"] = json!("6 mm");
                    rod["height"] = json!(bolt);
                });
                // The housing before the shank: the shank's cut into a board that already has
                // the housing is about a third cheaper than the other way round (#173).
                let reach = format!("{bolt} - {thread}");
                let centre = shift(&start, j.into, &reach);
                let face = shift(&centre, neg(j.out), &format!("{t}/2"));
                let depth = format!("min({t} - 3 mm, {d} * 0.85)");
                cut("housing", face, j.out, d.into(), depth);
                self.fastener(|_| {});
                cut("bolt", start.clone(), j.into, "8 mm".into(), reach);
                "cams"
            }
            "biscuit" => {
                // A slot across the joint, half in each board, centred on the end's thickness.
                let (_, [long, deep, thick], item, _) = SLOTS[self.slot];
                let mut corner = start.clone();
                let mut size = [mm(thick), mm(thick), mm(thick)];
                for i in 0..3 {
                    if j.into[i] != 0 {
                        size[i] = mm(2.0 * deep);
                        corner[i] = format!("{} - {}", start[i], mm(deep));
                    } else if j.along[i] != 0 {
                        size[i] = mm(long);
                        corner[i] = format!("{} - {}", start[i], mm(long / 2.0));
                    } else {
                        corner[i] = format!("{} - {}", start[i], mm(thick / 2.0));
                    }
                }
                let corner = self.kit.at(&corner[0], &corner[1], &corner[2]);
                let feature = format!("{name} {method}");
                self.cuts.borrow_mut().push((
                    "solid.box",
                    json!({
                        "length": size[0], "width": size[1], "height": size[2],
                        "corner": corner, "operation": "cut", "targets": ([vec![face], ends].concat()),
                        "name": feature,
                    }),
                ));
                self.fastener(|_| {});
                features.push(feature);
                item
            }
            "finger" => {
                // The end board reaches through the face board to its outside (`extension`):
                // an odd count of equal fingers along the corner, the face board's at both
                // edges (#131). Each board loses the other's fingers: one box cut and a pattern
                // per board, shared with every joint of the same run (`Row`).
                let fw = self.size("finger_width");
                let half = format!("floor(({}) / (2*{fw}))", j.run);
                let w = format!("(({}) / (2*{half} + 1))", j.run);
                let pitch = format!("2*{w}");
                for (target, other, first, count) in [
                    (&face, &end, w.clone(), half.clone()),
                    (&end, &face, mm(0.0), format!("({half} + 1)")),
                ] {
                    let (corner, size) = finger(j, t, &w, &first);
                    let corner = self.kit.at(&corner[0], &corner[1], &corner[2]);
                    let short = |board: &str| {
                        board
                            .strip_prefix(&format!("{} ", self.kit.name))
                            .unwrap_or(board)
                            .to_string()
                    };
                    let feature = format!("{target} finger {}", short(other));
                    self.cuts.borrow_mut().push((
                        "solid.box",
                        json!({
                            "length": size[0], "width": size[1], "height": size[2],
                            "corner": corner, "operation": "cut", "targets": [target],
                            "name": feature,
                        }),
                    ));
                    let mut rows = self.rows.borrow_mut();
                    let n = rows.len() + 1;
                    match rows
                        .iter_mut()
                        .find(|r| r.along == j.along && r.count == count)
                    {
                        Some(row) => row.features.push(feature),
                        None => rows.push(Row {
                            name: format!("{} fingers {n}", self.kit.name),
                            along: j.along,
                            count,
                            pitch: pitch.clone(),
                            features: vec![feature],
                            models: vec![],
                            up: None,
                        }),
                    }
                }
                return;
            }
            "dado" => {
                let cut = self.dado_cut(j, self.size("dado_depth"), t);
                let feature = cut["name"].as_str().unwrap_or_default().to_string();
                self.cuts.borrow_mut().push(("solid.box", cut));
                // a stack's grooves: one pattern of the first (`stack_along`)
                if let Some((ends, rise, dir)) = stacked {
                    self.rows.borrow_mut().push(Row {
                        name: format!("{feature} row"),
                        along: dir,
                        count: ends.len().to_string(),
                        pitch: rise,
                        features: vec![feature],
                        models: vec![],
                        up: None,
                    });
                }
                return;
            }
            _ => return,
        };
        let models = self.models.take();
        let up = stacked.map(|(ends, rise, dir)| (ends.len(), rise, dir));
        // A single fastener: one, or a stack's one each, a row along the stack (`stack_along`).
        let (count, pitch, along, up) = match (single, up) {
            (true, None) => {
                self.counts.borrow_mut().push((item, "1".into()));
                return;
            }
            (true, Some((n, rise, dir))) => (n.to_string(), rise, dir, None),
            (false, up) => (count, pitch, j.along, up),
        };
        let total = match &up {
            Some((n, ..)) => format!("{count} * {n}"),
            None => count.clone(),
        };
        self.counts.borrow_mut().push((item, total));
        let mut rows = self.rows.borrow_mut();
        match rows
            .iter_mut()
            .find(|r| r.along == along && r.count == count && r.pitch == pitch && r.up == up)
        {
            Some(row) => {
                row.features.extend(features);
                row.models.extend(models);
            }
            None => rows.push(Row {
                name: format!("{name} {method} row"),
                along,
                count,
                pitch,
                features,
                models,
                up,
            }),
        }
    }

    /// A dado cut now, in the active component: a sled's bottom in its front (#393), cut while
    /// the drawer's component is open. `depth` into the face board, the end board `thick`.
    pub fn dado(&self, j: &Joint, depth: &str, thick: &str) {
        self.kit.push(("solid.box", self.dado_cut(j, depth, thick)));
    }

    /// The end board's own volume where it reaches into the face board: a groove as long as
    /// the joint, as wide as the end board is `thick` and `g` deep.
    fn dado_cut(&self, j: &Joint, g: &str, thick: &str) -> Value {
        let mut corner = j.at.clone();
        let mut size = [thick.to_string(), thick.to_string(), thick.to_string()];
        for i in 0..3 {
            if j.into[i] != 0 {
                size[i] = g.to_string();
                if j.into[i] > 0 {
                    corner[i] = format!("{} - {g}", j.at[i]);
                }
            } else if j.along[i] != 0 {
                size[i] = j.run.clone();
                if j.along[i] < 0 {
                    corner[i] = format!("{} - {}", j.at[i], j.run);
                }
            } else {
                corner[i] = format!("{} - {thick}/2", j.at[i]);
            }
        }
        let corner = self.kit.at(&corner[0], &corner[1], &corner[2]);
        json!({
            "length": size[0], "width": size[1], "height": size[2],
            "corner": corner, "operation": "cut", "targets": self.kit.targets(&j.face),
            "name": format!("{} joint {} {} dado", self.kit.name, j.face, j.end),
        })
    }

    /// A model of the fastener in the hole just cut (the last of `cuts`): a body of the same
    /// shape, which `shape` may change, `<cut> fastener`, in the cabinet's component, which the
    /// row's pattern of bodies copies along. Not with `fasteners` off. Not a board:
    /// `hardware::is_model` hides it.
    fn fastener(&self, shape: impl FnOnce(&mut Value)) {
        if !self.fasteners {
            return;
        }
        let mut cuts = self.cuts.borrow_mut();
        let Some((command, cut)) = cuts.last() else {
            return;
        };
        let mut args = cut.clone();
        let name = format!("{} fastener", cut["name"].as_str().unwrap_or_default());
        if let Some(args) = args.as_object_mut() {
            args.remove("operation");
            args.remove("targets");
        }
        shape(&mut args);
        args["name"] = json!(name);
        args["body_name"] = json!(name);
        let command = *command;
        cuts.push((command, args));
        self.models.borrow_mut().push(name);
    }

    fn board(&self, part: &str) -> String {
        format!("{} {part}", self.kit.name)
    }

    fn cylinder(
        &self,
        name: &str,
        base: [String; 3],
        axis: Value,
        d: &str,
        h: &str,
        targets: Vec<String>,
    ) {
        let base = self.kit.at(&base[0], &base[1], &base[2]);
        self.cuts.borrow_mut().push((
            "solid.cylinder",
            json!({
                "base": base, "axis": axis, "diameter": d, "height": h,
                "operation": "cut", "targets": targets, "name": name,
            }),
        ));
    }

    /// The parameters that count the fasteners (made, changed, or 0 when no longer used),
    /// pushed to `Kit`, and the cuts, to run after every board is there.
    pub fn finish(&self) -> Commands {
        let counts = self.counts.borrow();
        let kit = self.kit;
        for item in COUNTS {
            let rows: Vec<&str> = (counts.iter())
                .filter(|c| c.0 == item)
                .map(|c| c.1.as_str())
                .collect();
            let id = format!("{}_{item}", kit.prefix);
            let expression = match rows.is_empty() {
                true if kit.has(item) => "0".to_string(),
                true => continue,
                false => summed(&rows),
            };
            match kit.has(item) {
                true => kit.push((
                    "parameters.change",
                    json!({"name": id, "expression": expression}),
                )),
                false => kit.push((
                    "parameters.add",
                    json!({
                        "name": id, "expression": expression,
                        "comment": format!("{}: {item} to buy", kit.name),
                    }),
                )),
            }
        }
        let mut cuts = self.cuts.take();
        for row in self.rows.take() {
            let mut pattern =
                json!({"dir1": row.along, "count1": row.count, "spacing1": row.pitch});
            if let Some((n, rise, dir)) = &row.up {
                pattern["dir2"] = json!(dir);
                pattern["count2"] = json!(n);
                pattern["spacing2"] = json!(rise);
            }
            let mut features = pattern.clone();
            features["features"] = json!(row.features);
            features["name"] = json!(row.name);
            cuts.push(("solid.pattern.rectangular", features));
            if !row.models.is_empty() {
                pattern["bodies"] = json!(row.models);
                pattern["name"] = json!(format!("{} fasteners", row.name));
                cuts.push(("solid.pattern.rectangular", pattern));
            }
        }
        cuts
    }
}

/// The rows' counts added up, for a count's parameter. Past the 4096 characters the app takes
/// in an expression (a torsion box's many ribs, #380), alike rows are counted once each:
/// `24*(...) + 26*5`.
fn summed(rows: &[&str]) -> String {
    let all = rows.join(" + ");
    if all.len() <= 4096 {
        return all;
    }
    let mut alike: Vec<(&str, usize)> = Vec::new();
    for row in rows {
        match alike.iter_mut().find(|(r, _)| r == row) {
            Some((_, n)) => *n += 1,
            None => alike.push((row, 1)),
        }
    }
    let terms: Vec<String> = (alike.iter())
        .map(|(row, n)| match n {
            1 => row.to_string(),
            _ => format!("{n}*({row})"),
        })
        .collect();
    terms.join(" + ")
}

/// One finger's box at a joint (`finger` in `Joinery::joint_by`): where the two boards overlap
/// (the face board's thickness `t` from the joint's plane outward, the end board's thickness
/// across), `w` long along the row from `first` on. Its corner and size.
fn finger(j: &Joint, t: &str, w: &str, first: &str) -> ([String; 3], [String; 3]) {
    let mut corner = j.at.clone();
    let mut size = [t.to_string(), t.to_string(), t.to_string()];
    for i in 0..3 {
        if j.into[i] != 0 {
            // outward of the plane, into the face board
            if j.into[i] > 0 {
                corner[i] = format!("{} - {t}", j.at[i]);
            }
        } else if j.along[i] != 0 {
            size[i] = w.to_string();
            corner[i] = match j.along[i] > 0 {
                true => format!("{} + {first}", j.at[i]),
                false => format!("{} - {first} - {w}", j.at[i]),
            };
        } else {
            corner[i] = format!("{} - {t}/2", j.at[i]);
        }
    }
    (corner, size)
}

/// The stretches of `lo` to `hi` outside every `blocked` range, each at least a millimetre long.
pub fn solid(lo: f64, hi: f64, blocked: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut cuts: Vec<[f64; 2]> = blocked.to_vec();
    cuts.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out = Vec::new();
    let mut from = lo;
    for [a, b] in cuts {
        if a > from {
            out.push([from, a.min(hi)]);
        }
        from = from.max(b);
    }
    if from < hi {
        out.push([from, hi]);
    }
    out.retain(|s| s[1] - s[0] >= 1.0);
    out
}

/// `at` moved `by` the way `dir` points.
fn shift(at: &[String; 3], dir: [i32; 3], by: &str) -> [String; 3] {
    let mut p = at.clone();
    for i in 0..3 {
        match dir[i] {
            1 => p[i] = format!("{} + ({by})", p[i]),
            -1 => p[i] = format!("{} - ({by})", p[i]),
            _ => {}
        }
    }
    p
}

fn neg(dir: [i32; 3]) -> [i32; 3] {
    dir.map(|v| -v)
}

/// The fasteners to buy for the cabinet with the parameter prefix `prefix`, from the design's
/// parameters (`document.inspect`'s `params`): `(item, quantity)`.
pub fn hardware(prefix: &str, params: &Value) -> Vec<(String, u64)> {
    let value = |key: &str| {
        let id = format!("{prefix}_{key}");
        let all = params.as_array().into_iter().flatten();
        all.into_iter()
            .find(|p| p["name"] == id.as_str())
            .and_then(|p| p["value"].as_f64())
    };
    let size = |key: &str| value(key).map(|v| (v * 10.0).round() / 10.0).unwrap_or(0.0);
    let mut items = Vec::new();
    for key in COUNTS {
        let qty = value(key).unwrap_or(0.0).round() as u64;
        if qty == 0 {
            continue;
        }
        let item = match key {
            "dowels" => format!("Dowel, {} x {} mm", size("dowel_d"), size("dowel_length")),
            "screws" => "Screw, 4 x 50 mm".to_string(),
            "cams" => format!("Cam lock and bolt, {} mm", size("cam_d")),
            "pocket_screws" => format!("Pocket screw, {POCKET_SCREW} mm"),
            slot if slot.starts_with("biscuits") || slot == "dominos" => {
                let found = SLOTS.iter().find(|s| s.2 == slot);
                found.map(|s| s.3).unwrap_or_default().to_string()
            }
            _ => "Confirmat screw, 7 x 50 mm".to_string(),
        };
        items.push((item, qty));
    }
    items
}

#[cfg(test)]
mod tests;
