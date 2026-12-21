//! Test front envelopes in world mm without driving or changing the design.
pub(crate) mod edges;
mod envelopes;
mod linkage;
use crate::Run;
use serde_json::{json, Value};
use std::collections::BTreeMap;
type P = [f64; 2];
const PLAY: f64 = 3.;
const EPS: f64 = 0.01;
fn xy(v: &Value) -> Option<P> {
    Some([v[0].as_f64()?, v[1].as_f64()?])
}
fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
fn scale(a: P, x: f64) -> P {
    [a[0] * x, a[1] * x]
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: P) -> P {
    [-a[1], a[0]]
}
fn rotate(a: P, r: f64) -> P {
    add(scale(a, r.cos()), scale(cross(a), r.sin()))
}
#[derive(Clone, Copy)]
struct Rect {
    center: P,
    u: P,
    half: P,
}
impl Rect {
    fn radius(self, n: P) -> f64 {
        dot(self.u, n).abs() * self.half[0] + dot(cross(self.u), n).abs() * self.half[1]
    }
    // Separating axes. Positive separation is a conservative lower bound on clearance.
    fn gap(self, b: Self) -> f64 {
        let d = add(self.center, scale(b.center, -1.));
        [self.u, cross(self.u), b.u, cross(b.u)]
            .into_iter()
            .map(|n| dot(d, n).abs() - self.radius(n) - b.radius(n))
            .fold(f64::NEG_INFINITY, f64::max)
    }
    fn turn(self, p: P, angle: f64) -> Self {
        Self {
            center: add(p, rotate(add(self.center, scale(p, -1.)), angle)),
            u: rotate(self.u, angle),
            ..self
        }
    }
}
// model.faces gives world coordinates even on a moved, open or turned occurrence.
/// The rectangle grown to take in a world box's plan corners: a frame door's far stile, whose
/// body is not the one named like the door. ponytail: a door drawn open widens by its stile's
/// axis-aligned box, so a little more than the stile (a possible false positive).
fn widen(rect: Rect, b: &Value) -> Option<Rect> {
    let v = cross(rect.u);
    let (mut lo, mut hi) = ([-rect.half[0], -rect.half[1]], [rect.half[0], rect.half[1]]);
    for x in [b["min"][0].as_f64()?, b["max"][0].as_f64()?] {
        for y in [b["min"][1].as_f64()?, b["max"][1].as_f64()?] {
            let d = [x - rect.center[0], y - rect.center[1]];
            for (k, axis) in [rect.u, v].into_iter().enumerate() {
                lo[k] = lo[k].min(dot(d, axis));
                hi[k] = hi[k].max(dot(d, axis));
            }
        }
    }
    let mid = [(lo[0] + hi[0]) / 2., (lo[1] + hi[1]) / 2.];
    Some(Rect {
        center: add(rect.center, add(scale(rect.u, mid[0]), scale(v, mid[1]))),
        u: rect.u,
        half: [(hi[0] - lo[0]) / 2., (hi[1] - lo[1]) / 2.],
    })
}

fn footprint(faces: &Value) -> Option<Rect> {
    let planes: Vec<_> = faces["faces"]
        .as_array()?
        .iter()
        .filter_map(|f| {
            let n = xy(&f["plane_normal"])?;
            (dot(n, n) > 0.999).then_some((n, xy(&f["centroid"])?, f["area"].as_f64()?))
        })
        .collect();
    let u = planes.iter().max_by(|a, b| a.2.total_cmp(&b.2))?.0;
    let extent = |n| {
        let it = planes
            .iter()
            .filter(|(normal, _, _)| dot(*normal, n).abs() > 0.9999)
            .map(|(_, p, _)| dot(*p, n));
        let lo = it.clone().fold(f64::INFINITY, f64::min);
        let hi = it.fold(f64::NEG_INFINITY, f64::max);
        ((lo + hi) / 2., (hi - lo) / 2.)
    };
    let (a, w) = extent(u);
    let (b, h) = extent(cross(u));
    (w > EPS && h > EPS).then_some(Rect {
        center: add(scale(u, a), scale(cross(u), b)),
        u,
        half: [w, h],
    })
}

#[derive(Clone, Copy)]
struct Travel {
    pivot: P,
    axis: P,
    sign: f64,
    current: f64,
    limits: P,
}
impl Travel {
    fn read(j: &Value, door: bool) -> Option<Self> {
        let v = &j["values"][0];
        let axis = &j["frame_a"]["z"];
        let sign = if door { axis[2].as_f64()? } else { 0. };
        let limits = xy(&v["limits"])?;
        if limits[1] <= limits[0]
            || (door && sign.abs() < 0.999)
            || (!door && axis[2].as_f64()?.abs() > 0.001)
        {
            return None;
        }
        Some(Self {
            pivot: xy(&j["frame_a"]["origin"])?,
            axis: xy(axis)?,
            sign,
            current: v["value"].as_f64()?,
            limits,
        })
    }
    fn value(self, f: f64) -> f64 {
        self.limits[0] + f * (self.limits[1] - self.limits[0])
    }
    fn pose(self, r: Rect, f: f64) -> Rect {
        let delta = self.value(f) - self.current;
        if self.sign == 0. {
            Rect {
                center: add(r.center, scale(self.axis, delta)),
                ..r
            }
        } else {
            r.turn(self.pivot, (self.sign * delta).to_radians())
        }
    }
}
struct Front {
    name: String,
    z: P,
    travel: Travel,
    poses: Vec<Rect>,
    parent: Option<String>,
}
fn compare(a: &Front, b: &Front) -> Option<Value> {
    let z = (a.z[0] - b.z[1]).max(b.z[0] - a.z[1]);
    if z >= PLAY - EPS || a.parent.as_ref() == Some(&b.name) || b.parent.as_ref() == Some(&a.name) {
        return None;
    }
    let mut best = PLAY;
    let mut at = [0., 0.];
    for (i, p) in a.poses.iter().enumerate() {
        for (j, q) in b.poses.iter().enumerate() {
            let gap = p.gap(*q).max(z);
            if gap < best {
                best = gap;
                at = [
                    a.travel.value(i as f64 / (a.poses.len() - 1) as f64),
                    b.travel.value(j as f64 / (b.poses.len() - 1) as f64),
                ];
            }
        }
    }
    (best < PLAY - EPS).then(|| {
        json!({
            "kind": if best < -EPS {"collision"} else {"clearance"},
            "parts": [a.name,b.name], "at": at,
            "units": [unit(a.travel),unit(b.travel)], "axis_gap_mm": best
        })
    })
}
fn unit(t: Travel) -> &'static str {
    if t.sign == 0. {
        "mm"
    } else {
        "deg"
    }
}

#[derive(Default)]
struct Audit {
    profiles: linkage::Profiles,
    problems: Vec<Value>,
    unchecked: Vec<String>,
    motions: Vec<Value>,
    slides: Vec<Value>,
    drills: usize,
    edge: usize,
    panels: usize,
    handles: Vec<Value>,
    obstacles: usize,
    edge_checks: Vec<Value>,
    fixings: BTreeMap<String, usize>,
    projection: f64,
    width: f64,
}
impl Audit {
    fn movements(
        &mut self,
        measure: &Value,
        joints: &Value,
        run: Run,
        left: &mut usize,
        cache: &mut BTreeMap<String, Value>,
    ) -> Result<(), String> {
        let bodies: BTreeMap<_, _> = measure["bodies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| Some((b["name"].as_str()?, &b["bbox"])))
            .collect();
        let mut all: Vec<_> = joints["joints"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|j| j["suppressed"] != true)
            .collect();
        // Folded returns inherit their parent's world displacement.
        all.sort_by_key(|j| j["name"].as_str().is_some_and(|s| s.ends_with(" fold")));
        let mut offsets = BTreeMap::<String, Vec<P>>::new();
        let mut fronts = Vec::new();
        let mut handles = Vec::new();
        for j in &all {
            let Some(label) = j["name"].as_str() else {
                continue;
            };
            let slide = label.ends_with(" slide") && label.contains(" Drawer ");
            let fold = label.ends_with(" fold");
            if !slide && !(label.contains(" Door") && (label.ends_with(" hinge") || fold)) {
                continue;
            }
            let Some((base, _)) = label.rsplit_once(' ') else {
                continue;
            };
            let name = if slide {
                let front = format!("{base} Front");
                if bodies.contains_key(front.as_str()) {
                    front
                } else {
                    format!("{base} Box front")
                }
            } else {
                base.to_string()
            };
            let Some(t) = Travel::read(j, !slide) else {
                self.unchecked.push(label.into());
                continue;
            };
            let Some(b) = bodies.get(name.as_str()) else {
                self.unchecked.push(name);
                continue;
            };
            let (Some(z0), Some(z1)) = (b["min"][2].as_f64(), b["max"][2].as_f64()) else {
                self.unchecked.push(name);
                continue;
            };
            if *left == 0 {
                self.unchecked.push(name);
                continue;
            }
            *left -= 1;
            let Ok(faces) = run("model.faces", json!({"body":name})) else {
                self.unchecked.push(name);
                continue;
            };
            let Some(mut rect) = footprint(&faces) else {
                self.unchecked.push(name);
                continue;
            };
            // a frame door: the body named like it is its hinge stile, the far stile closes it
            if let Some(stile) = bodies.get(format!("{name} stile").as_str()) {
                let Some(whole) = widen(rect, stile) else {
                    self.unchecked.push(name);
                    continue;
                };
                rect = whole;
            }

            let mut parent = None;
            if fold {
                let owner = all
                    .iter()
                    .find(|p| p["b"] == j["a"] && p["type"] == "revolute");
                let Some(owner) = owner.and_then(|p| {
                    Some((
                        p["name"].as_str()?.strip_suffix(" hinge")?,
                        Travel::read(p, true)?,
                    ))
                }) else {
                    self.unchecked.push(name);
                    continue;
                };
                parent = Some(owner);
            }
            if slide {
                self.slide_clearance(base, t, &bodies);
            }
            let four_bar = !self.profiles.0.is_empty() && !slide;
            let step = if slide {
                20.
            } else if four_bar {
                1.
            } else {
                5.
            };
            let n = ((t.limits[1] - t.limits[0]) / step).ceil().clamp(1., 128.) as usize;
            // A door the profile cannot move through its travel is left unchecked, not the list.
            let shifts = if let Some((owner, _)) = parent {
                offsets.get(owner).cloned().ok_or(name.clone())
            } else if slide {
                Ok(vec![[0.; 2]; n + 1])
            } else {
                self.profiles.shifts(&name, t, rect, n)
            };
            let shifts = match shifts {
                Ok(s) if !s.is_empty() => s,
                Ok(_) => {
                    self.unchecked.push(name);
                    continue;
                }
                Err(why) => {
                    self.unchecked.push(format!("{name} ({why})"));
                    continue;
                }
            };
            let n = shifts.len() - 1;
            let sample = |rect| {
                (0..=n)
                    .map(|k| {
                        let f = k as f64 / n as f64;
                        let r = t.pose(rect, f);
                        let mut moved = parent.map_or(r, |(_, p)| p.pose(r, f));
                        moved.center = add(moved.center, shifts[k]);
                        moved
                    })
                    .collect()
            };
            let poses = sample(rect);
            if let Some(&count) = self.fixings.get(&name) {
                if let Some((grip, z)) =
                    envelopes::handle(&faces, rect, count, self.projection, self.width)
                {
                    self.handles.push(json!({"front":name,"screws":count,"projection_mm":self.projection,"width_mm":self.width}));
                    handles.push(Front {
                        name: format!("{name} / poignée"),
                        z,
                        travel: t,
                        poses: sample(grip),
                        parent: Some(name.clone()),
                    });
                } else {
                    self.unchecked.push(format!("{name} / poignée"));
                }
            }
            cache.insert(name.clone(), faces);
            self.motions
                .push(json!({"part":name,"unit":unit(t),"limits":t.limits,"samples":n+1}));
            if let Some(info) = self.motions.last_mut().filter(|_| four_bar) {
                info["offsets_mm"] = json!(shifts);
                info["mechanism"] = json!(if fold { "linked_fold" } else { "four_bar" });
            }
            offsets.insert(name.clone(), shifts);
            fronts.push(Front {
                name,
                z: [z0, z1],
                travel: t,
                poses,
                parent: parent.map(|p| p.0.into()),
            });
        }
        self.surroundings(&fronts, &handles, &bodies, run, left)?;
        for (i, a) in fronts.iter().enumerate() {
            for b in &fronts[..i] {
                if let Some(issue) = compare(a, b) {
                    self.problems.push(issue);
                }
            }
        }
        Ok(())
    }

    fn slide_clearance(&mut self, base: &str, t: Travel, bodies: &BTreeMap<&str, &Value>) {
        let Some((cabinet, _)) = base.rsplit_once(" Drawer ") else {
            return;
        };
        let k = usize::from(t.axis[0].abs() > 0.999);
        if t.axis[k].abs() > 0.001 {
            self.unchecked.push(format!("{base} / jeu"));
            return;
        }
        let spans = |prefix: &str, sides: [&str; 2]| -> Option<P> {
            let get = |s| bodies.get(format!("{prefix} {s}").as_str()).copied();
            let a = get(sides[0])?;
            let b = get(sides[1])?;
            let inner = prefix == cabinet;
            let (l, r) = if a["min"][k].as_f64()? < b["min"][k].as_f64()? {
                (a, b)
            } else {
                (b, a)
            };
            Some([
                l[if inner { "max" } else { "min" }][k].as_f64()?,
                r[if inner { "min" } else { "max" }][k].as_f64()?,
            ])
        };
        let (Some(c), Some(d)) = (
            spans(cabinet, ["Side L", "Side R"]),
            spans(base, ["Left", "Right"]),
        ) else {
            self.unchecked.push(format!("{base} / jeu"));
            return;
        };
        let gaps = [d[0] - c[0], c[1] - d[1]];
        self.slides.push(json!({"part":base,"side_gaps_mm":gaps}));
        if gaps.iter().any(|g| *g < -EPS) {
            self.problems
                .push(json!({"kind":"slide","parts":[base,cabinet],"gaps_mm":gaps}));
        }
    }
    // The box and cabinet members may start at different setbacks. Match their
    // drilling heights and pitch, with the drawer at any position on its axis.
    fn rail_patterns(&mut self, design: &Value, bores: &BTreeMap<String, Vec<[f64; 4]>>) {
        let parameter = |key: &str| {
            design["params"]
                .as_array()?
                .iter()
                .find(|p| p["name"] == key)?["value"]
                .as_f64()
        };
        for slide in &mut self.slides {
            let Some(base) = slide["part"].as_str().map(str::to_owned) else {
                continue;
            };
            let Some((cabinet, _)) = base.rsplit_once(" Drawer ") else {
                continue;
            };
            let marker = format!("{base} Left slide 1 (");
            if !design["timeline"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|f| f["name"].as_str().is_some_and(|s| s.starts_with(&marker)))
            {
                continue;
            }
            let (Some(required), Some(small), Some(large)) = (
                parameter("HW_slide_t"),
                parameter("HW_box_screw_d"),
                parameter("HW_screw_d"),
            ) else {
                self.unchecked.push(base);
                continue;
            };
            slide["required_mm"] = json!(required);
            if slide["side_gaps_mm"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_f64)
                .any(|g| (g - required).abs() > 0.1 + EPS)
            {
                self.problems.push(json!({"kind":"slide","parts":[base,cabinet],"gaps_mm":slide["side_gaps_mm"],"required_mm":required}));
            }
            let mut matched = 0;
            for (side, wall) in [("Left", "Side L"), ("Right", "Side R")] {
                let moving = format!("{base} {side}");
                let fixed = format!("{cabinet} {wall}");
                // a side not read (budget, failed read) is unchecked, not a mismatch
                if let Some(missing) = [&moving, &fixed]
                    .into_iter()
                    .find(|n| !bores.contains_key(*n))
                {
                    self.unchecked.push(missing.clone());
                    continue;
                }
                let candidates = |name: &str, d: f64| {
                    bores
                        .get(name)
                        .into_iter()
                        .flatten()
                        .filter(|h| (h[3] - d).abs() < EPS)
                        .copied()
                        .collect::<Vec<_>>()
                };
                let holes = candidates(&moving, small);
                let seats = candidates(&fixed, large);
                if compatible(&holes, &seats) {
                    matched += 1;
                } else {
                    self.problems
                        .push(json!({"kind":"rail_pattern","parts":[moving,fixed]}));
                }
            }
            slide["matched_sides"] = json!(matched);
        }
    }
    fn drill(&mut self, part: &Value, t: f64, holes: &[Value]) {
        let name = &part["part"];
        let [x, y, w, h] = ["x", "y", "w", "h"].map(|k| part[k].as_f64().unwrap_or_default());
        self.panels += 1;
        self.drills += holes.len();
        for (i, p) in holes.iter().enumerate() {
            let [a, b, r, d] = bore(p, t);
            let edge = (a - x).min(x + w - a).min(b - y).min(y + h - b) - r;
            if edge < -EPS || d <= 0. || d > t + EPS || r <= 0. {
                self.problems.push(
                    json!({"kind":"bore","parts":[name],"index":i,"edge_mm":edge,"depth_mm":d}),
                );
            }
            for (j, q) in holes[..i].iter().enumerate() {
                let [u, v, s, e] = bore(q, t);
                let distance = (a - u).hypot(b - v);
                let same = p[4] == q[4];
                // A coaxial recess and shaft may form a counterbore.
                if distance + EPS < r + s
                    && (same || d + e >= t - EPS)
                    && !(distance < EPS
                        && (r - s).abs() > EPS
                        && (same || p[3].is_null() || q[3].is_null()))
                {
                    self.problems.push(json!({"kind":"bores","parts":[name],"indices":[j,i],"distance_mm":distance}));
                }
            }
        }
    }
    fn report(self) -> Value {
        json!({"motions":self.motions,"slides":self.slides,"min_front_gap_mm":PLAY,"holes":self.drills,
        "drilled_panels":self.panels,"edge_holes":self.edge,"edge_checks":self.edge_checks,
        "handles":self.handles,"fixed_bodies":self.obstacles,"unchecked":self.unchecked,"issues":self.problems})
    }
}
fn bore(h: &Value, t: f64) -> [f64; 4] {
    let [a, b] = xy(h).unwrap_or_default();
    [
        a,
        b,
        h[2].as_f64().unwrap_or_default() / 2.,
        h[3].as_f64().unwrap_or(t),
    ]
}

#[allow(clippy::too_many_arguments)]
pub fn inspect(
    list: &mut Value,
    ours: &Value,
    woodwork: &Value,
    design: &Value,
    run: Run,
    mut left: usize,
    dxf: bool,
    params: &Value,
) -> Result<(), String> {
    let setting = |key: &str, default: f64| -> Result<f64, String> {
        let x = params.get(key).map_or(Some(default), Value::as_f64);
        x.filter(|x| (1.0..=250.0).contains(x))
            .ok_or_else(|| format!("{key} : choisir une dimension de 1 à 250 mm"))
    };
    let mut audit = Audit {
        profiles: linkage::Profiles::read(params)?,
        projection: setting("handle_projection", 35.)?,
        width: setting("handle_width", 30.)?,
        ..Audit::default()
    };
    for feature in design["timeline"].as_array().into_iter().flatten() {
        if let Some((name, index)) = feature["name"]
            .as_str()
            .and_then(|n| n.rsplit_once(" handle "))
        {
            if index == "1" || index == "2" {
                *audit.fixings.entry(name.into()).or_default() += 1;
            }
        }
    }
    let mut cuts = edges::Cuts::default();
    let boxes: BTreeMap<_, _> = ours["bodies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|b| Some((b["name"].as_str()?, &b["bbox"])))
        .collect();
    let mut cache = BTreeMap::new();
    // ponytail: the user's own boards are not drilled from here, as before, so a notch cut
    // with a cylinder in one is not a bore; their DXF has an outline with no holes.
    let drilled: std::collections::BTreeSet<_> = woodwork["bodies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["face_types"]["cylinder"].as_u64() > Some(0))
        .filter_map(|b| b["name"].as_str())
        .collect();
    // a DXF's holes come before the warnings: one read a drilled board kept for them
    let reserve = match dxf {
        true => (list["layouts"].as_array().into_iter().flatten())
            .flat_map(|l| l["parts"].as_array().into_iter().flatten())
            .filter(|p| p["part"].as_str().is_some_and(|n| drilled.contains(n)))
            .count(),
        false => 0,
    };
    let mut motion = left.saturating_sub(reserve);
    left -= motion;
    match run("joint.list", json!({})) {
        Ok(joints) => audit.movements(ours, &joints, run, &mut motion, &mut cache)?,
        Err(_) => audit.unchecked.push("articulations".into()),
    }
    left += motion;
    let mut skipped = Vec::new();
    let mut bores = BTreeMap::new();
    for layout in list["layouts"].as_array_mut().into_iter().flatten() {
        let t = layout["thickness"].as_f64().unwrap_or_default();
        for part in layout["parts"].as_array_mut().into_iter().flatten() {
            let name = part["part"].as_str().unwrap_or_default().to_owned();
            if !drilled.contains(name.as_str()) {
                continue;
            }
            let faces = if let Some(f) = cache.remove(&name) {
                f
            } else {
                if left == 0 {
                    skipped.push(name);
                    continue;
                }
                left -= 1;
                match run("model.faces", json!({"body":name})) {
                    Ok(faces) => faces,
                    // the DXF needs the holes: as before, its write stops on the error
                    Err(why) if dxf => return Err(why),
                    Err(_) => {
                        audit.unchecked.push(name);
                        continue;
                    }
                }
            };
            if name.ends_with(" Left")
                || name.ends_with(" Right")
                || name.ends_with(" Side L")
                || name.ends_with(" Side R")
            {
                let centers = faces["faces"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|f| {
                        let c = &f["cylinder"];
                        let o = &c["origin"];
                        Some([
                            o[0].as_f64()?,
                            o[1].as_f64()?,
                            o[2].as_f64()?,
                            2. * c["radius"].as_f64()?,
                        ])
                    })
                    .collect();
                bores.insert(name.clone(), centers);
            }
            let mut axes = Vec::new();
            let (holes, edge) = crate::dxf::drillings(&faces, part, &mut axes);
            if let Some(b) = boxes.get(name.as_str()) {
                cuts.add(&name, b, axes);
            }
            if holes.is_empty() && edge == 0 {
                audit.unchecked.push(name);
            }
            audit.drill(part, t, &holes);
            audit.edge += edge;
            if dxf {
                part["holes"] = Value::Array(holes);
            }
        }
    }
    if dxf {
        list["dxf_edge_holes"] = json!(audit.edge);
        if !skipped.is_empty() {
            list["dxf_holes_skipped"] = json!(skipped);
        }
    }
    audit.edge_checks = cuts.check(&mut audit.problems);
    if audit.edge_checks.len() != audit.edge {
        audit.unchecked.push("perçages de chant".into());
    }
    audit.rail_patterns(design, &bores);
    audit.unchecked.extend(skipped);
    list["fabrication"] = audit.report();
    Ok(())
}

/// Refuses a file only for what is certain on the model: a hole leaving its board or two holes
/// meeting, a part bigger than the usable sheet, a thickness outside the workshop's list for
/// its material. Moving fronts, handles, obstacles, slides and incomplete checks are warnings
/// in the reply's `fabrication`: the sweep is sampled and its envelopes are estimates.
pub fn enforce(list: &Value) -> Result<(), String> {
    let items = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let names = |parts: &Value| {
        let all = parts.as_array().into_iter().flatten();
        all.filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
    };
    let mut problems = Vec::new();
    for issue in items(&list["fabrication"]["issues"]) {
        if issue["kind"] == "bore" || issue["kind"] == "bores" {
            let fix = "perçage hors de la pièce ou perçages qui se rejoignent";
            problems.push(format!("{fix} sur {}", names(&issue["parts"])));
        }
    }
    for part in items(&list["oversize"]) {
        let name = part["part"].as_str().unwrap_or("?");
        problems.push(format!(
            "« {name} » ne tient pas sur le panneau (vérifier le format, la marge et le fil)"
        ));
    }
    for rule in items(&list["off_rules"]) {
        if rule["reason"] == "thickness" {
            problems.push(format!(
                "épaisseur hors des règles de l’atelier pour {} (vérifier le matériau)",
                names(&rule["parts"])
            ));
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!(
        "Export bloqué : {}. Aucun fichier écrit.",
        problems.join(" ; ")
    ))
}

fn compatible(box_holes: &[[f64; 4]], side_holes: &[[f64; 4]]) -> bool {
    let pitch = |p: [f64; 4], q: [f64; 4]| (p[0] - q[0]).hypot(p[1] - q[1]);
    let level = |p: [f64; 4], q: [f64; 4]| (p[2] - q[2]).abs() <= 0.1;
    box_holes.iter().enumerate().any(|(i, &a)| {
        box_holes[..i].iter().any(|&b| {
            let span = pitch(a, b);
            span > EPS
                && level(a, b)
                && side_holes.iter().enumerate().any(|(j, &c)| {
                    level(a, c)
                        && side_holes[..j]
                            .iter()
                            .any(|&d| level(b, d) && (span - pitch(c, d)).abs() <= 0.1)
                })
        })
    })
}

#[cfg(test)]
mod tests;
