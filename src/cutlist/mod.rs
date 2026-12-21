//! Cut list from `inspect.measure`, in mm or in inches as fractions.

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Millimetres as inches to the nearest 1/32: `23 1/4`, `3/4`, `24`.
pub(crate) fn inches(mm: f64) -> String {
    let n = (mm / 25.4 * 32.0).round() as i64;
    let (whole, mut num, mut den) = (n / 32, n % 32, 32);
    while num != 0 && num % 2 == 0 {
        num /= 2;
        den /= 2;
    }
    match (whole, num) {
        (w, 0) => format!("{w}"),
        (0, n) => format!("{n}/{den}"),
        (w, n) => format!("{w} {n}/{den}"),
    }
}

/// The bodies that do not fill their world bounding box: a board that stands turned off the
/// axes, such as an open door, or a part that is not a plain board. A board square to the axes
/// fills its box but for holes and grooves, which take well under 3 %.
/// `measure` is `inspect.measure`'s reply. (The commands that list placements are not open to
/// a read-only entry, hence this test on the sizes.)
pub fn turned(measure: &Value) -> Vec<String> {
    let bodies = measure["bodies"].as_array().into_iter().flatten();
    let loose = |body: &&Value| {
        let side = |i: usize| {
            body["bbox"]["max"][i]
                .as_f64()
                .zip(body["bbox"]["min"][i].as_f64())
        };
        let sides = (0..3).filter_map(side).map(|(max, min)| max - min);
        (body["volume_mm3"].as_f64()).is_some_and(|volume| volume < 0.97 * sides.product::<f64>())
    };
    // A leg or a caster is not a board, so never measured. A worktop is bought at its box, also
    // when it is mitred or has a cut-out, and it stands square in a component on the origin;
    // but a fold-down wing turns on its hinge, so it is always measured in its own component:
    // a few degrees off level still fills 97 % of its box. So does a torsion box's board, full of
    // dog holes or slots (#380).
    bodies
        .filter_map(|body| Some((body, body["name"].as_str()?)))
        .filter(|(body, name)| {
            (worktop(name) && name.ends_with(" Wing"))
                || (loose(body)
                    && !crate::fittings::is_foot(name)
                    && !worktop(name)
                    && !crate::worktop::box_board(name))
        })
        .map(|(_, name)| name.to_string())
        .collect()
}

/// The side of a worktop piece (`long` by `short`, mm) that lies along the stock: the short one
/// when both fit the stock's `depth` (it takes less of the length), else the long one.
pub fn along_stock(long: f64, short: f64, depth: f64) -> f64 {
    match long <= depth {
        true => short,
        false => long,
    }
}

/// How many stock lengths of `stock` mm the worktop pieces of `lengths` mm take, longest first
/// into the first length with room (a saw cut between pieces); a piece longer than the stock
/// takes lengths of its own, as many as cover it.
pub fn stock_count(lengths: &[f64], stock: f64, kerf: f64) -> usize {
    let mut sorted = lengths.to_vec();
    sorted.sort_by(|a, b| b.total_cmp(a));
    let mut left: Vec<f64> = vec![]; // what is left of each length bought
    let mut whole = 0;
    for l in sorted {
        if l > stock {
            whole += (l / stock).ceil() as usize;
            continue;
        }
        match left.iter_mut().find(|r| **r >= l) {
            Some(r) => *r -= l + kerf,
            None => left.push(stock - l - kerf),
        }
    }
    left.len() + whole
}

/// Whether a board is a worktop, bought to length: its name has `Worktop` in it, unless it is
/// one of a worktop's tool parts (`Worktop Tool shelf`), an ordinary board.
pub fn worktop(name: &str) -> bool {
    name.contains("Worktop") && !name.contains(" Tool ")
}

/// The size of a body from `model.mesh`'s reply: along its own component's axes, in X, Y, Z
/// order, unless its smallest enclosing box is clearly smaller (a board turned inside its own
/// component); then that box as length, width, thickness. The box's thickness is across the
/// flat faces with the most area, and its other two sides are the smallest rectangle around
/// the body seen along that, which always has a side on the outline's convex hull.
pub fn extents(mesh: &Value) -> [f64; 3] {
    let points: Vec<[f64; 3]> = (mesh["positions"].as_array().into_iter().flatten())
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?, p[2].as_f64()?]))
        .collect();
    let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|d| span(&points, d));
    let volume = |s: [f64; 3]| s[0] * s[1] * s[2];
    match oriented(mesh, &points) {
        Some(own) if volume(own) < 0.99 * volume(axes) => own,
        _ => axes,
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = dot(a, a).sqrt();
    a.map(|c| c / n)
}

/// How far the points reach along direction `d`.
fn span(points: &[[f64; 3]], d: [f64; 3]) -> f64 {
    let along = points.iter().map(|&p| dot(p, d));
    along.clone().fold(f64::MIN, f64::max) - along.fold(f64::MAX, f64::min)
}

/// The smallest box around the mesh with its thickness across the faces with the most area:
/// length, width, thickness. None without triangles.
fn oriented(mesh: &Value, points: &[[f64; 3]]) -> Option<[f64; 3]> {
    // Area per face direction, n and -n as one (keyed in thousandths), summed as vectors.
    let mut area: BTreeMap<[i64; 3], [f64; 3]> = BTreeMap::new();
    for t in mesh["triangles"].as_array()? {
        let corner = |k: usize| points.get(t[k].as_u64()? as usize).copied();
        let (a, b, c) = (corner(0)?, corner(1)?, corner(2)?);
        let mut n = cross(
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let len = dot(n, n).sqrt();
        if len == 0.0 {
            continue;
        }
        let mut key = n.map(|c| (c / len * 1000.0).round() as i64);
        if key.iter().find(|&&k| k != 0).is_some_and(|&k| k < 0) {
            key = key.map(|k| -k);
            n = n.map(|c| -c);
        }
        let sum = area.entry(key).or_default();
        *sum = [sum[0] + n[0], sum[1] + n[1], sum[2] + n[2]];
    }
    let most = area
        .into_values()
        .max_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b)));
    let n = unit(most?);
    // Two directions in the plane across n, and the points seen along n.
    let other = if n[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = unit(cross(n, other));
    let v = cross(n, u);
    let flat: Vec<[f64; 2]> = points.iter().map(|&p| [dot(p, u), dot(p, v)]).collect();
    let hull = hull(flat);
    let mut best: Option<[f64; 3]> = None;
    for (i, a) in hull.iter().enumerate() {
        let b = hull[(i + 1) % hull.len()];
        let e = [b[0] - a[0], b[1] - a[1]];
        let len = e[0].hypot(e[1]);
        let e = [e[0] / len, e[1] / len];
        let reach = |d: [f64; 2]| {
            let along = hull.iter().map(|p| p[0] * d[0] + p[1] * d[1]);
            along.clone().fold(f64::MIN, f64::max) - along.fold(f64::MAX, f64::min)
        };
        let (l, w) = (reach(e), reach([-e[1], e[0]]));
        if best.is_none_or(|s| l * w < s[0] * s[1]) {
            best = Some([l.max(w), l.min(w), 0.0]);
        }
    }
    best.map(|[l, w, _]| [l, w, span(points, n)])
}

/// The convex hull of points in a plane, by Andrew's monotone chain, without repeats.
fn hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let turn = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut hull: Vec<[f64; 2]> = Vec::new();
    for pass in [points.clone(), points.into_iter().rev().collect()] {
        let start = hull.len();
        for p in pass {
            while hull.len() >= start + 2
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop(); // the last point starts the other chain
    }
    hull
}

/// The bodies Woodwork made: a cabinet's parts (by the `<Cabinet> Side L` body that makes it a
/// cabinet), a worktop's pieces and a base's boards (by the files the plugin wrote for them),
/// and a body whose name starts with `Worktop` (a worktop made under v0.6.0 or earlier, and
/// one the user drew). A body that is none of these (a plain box the user added, a stand-in
/// for a table saw) is not a board and stays out of the cut list (#334). The list is
/// the board list's: the door-clash check (`clashes`) takes the whole design's bodies, so a front
/// of the user's own beside a cabinet is checked for a clash too.
// ponytail: the plugin's files are the mark for made by Woodwork (#301 asks the app for a
// better one), and a name that starts with `Worktop` is a mark of its own: a design whose
// files are gone loses its base's boards, the base's frame-joint hardware (counted from the
// base's `Frame front` body) and the pieces of a worktop not named `Worktop ...` (the reply
// names them in `left_out`).
pub fn our_bodies<'a>(measure: &'a Value, files: &[&str]) -> Vec<&'a Value> {
    let cabinets = crate::select::cabinet_names(measure);
    let bodies = measure["bodies"].as_array().into_iter().flatten();
    bodies
        .filter(|body| {
            let name = body["name"].as_str().unwrap_or_default();
            ours(&cabinets, name, files)
        })
        .collect()
}

/// Whether a body is one of Woodwork's: a cabinet's part (by its name), a worktop's piece or a
/// base's board (by the files the plugin wrote for them), or a body whose name starts with
/// `Worktop`. The plugin writes a file for a worktop (a worktop made under v0.6.0 or earlier
/// has none), so the old ones under the default name are ours by their name, and so is a
/// worktop the user drew (name it `Worktop ...`).
fn ours(cabinets: &[&str], name: &str, files: &[&str]) -> bool {
    crate::select::owner_of(cabinets, name).is_some()
        || crate::worktop::file_owner(name, files).is_some()
        || crate::base::owner(name, files).is_some()
        || name.starts_with("Worktop")
}

/// The bodies the cut list leaves out: the ones that are not Woodwork's own (a body the user
/// added), by name, so that nothing disappears without notice (#340).
pub fn left_out<'a>(measure: &'a Value, files: &[&str]) -> Vec<&'a str> {
    let cabinets = crate::select::cabinet_names(measure);
    let bodies = measure["bodies"].as_array().into_iter().flatten();
    bodies
        .filter_map(|body| body["name"].as_str())
        .filter(|name| !ours(&cabinets, name, files))
        .collect()
}

/// The bodies of the user's own (`left_out`'s) that are boards all the same, for the cut list to
/// list with ours: a material of their own, not the app's `Default` (a box the user added, a
/// stand-in for a table saw, keeps it and stays out, #334); at most 50 mm thick and at least twice
/// as wide (a leg or a square batten is not a board); and solid, filling at least 80 % of their box
/// (a drilled or rebated board does, a frame or a hollow drawer box made as one body does not).
/// Their material's name goes into the list as it is, and their thickness is their box's.
// ponytail: measured at their box, so a board of the user's standing at an angle stays out (it
// is named in `left_out`), and its edges are not banded. A board of the user's with `Worktop`
// in its name (`Kitchen Worktop`) is bought to length like ours, and the DXF files give
// it an outline with no holes.
pub fn their_boards<'a>(measure: &'a Value, left_out: &[&str]) -> Vec<&'a Value> {
    theirs(measure, left_out, Theirs::Board)
}

/// What a body of the user's own is, read from its box and volume (`theirs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theirs {
    /// a board (`their_boards`), listed and laid out with ours
    Board,
    /// a length of timber: solid, too narrow for a board, and at least three times as long as
    /// it is wide (a batten, a post), bought by the metre of its section
    Bar,
    /// a round part: a cylinder (a turned foot, a dowel), two sides alike and filling about
    /// π/4 of its box, counted with the hardware
    Round,
    /// a hollow body: a box or a frame made as one body (less than 70 % of its box), which the
    /// list cannot split into its boards and names instead
    Hollow,
}

/// The bodies of the user's own (`left_out`'s) that are of `kind` (`kind_of`), a glass pane or a
/// foot of ours by its name aside (dropped further on, they stay named in `left_out`).
pub fn theirs<'a>(measure: &'a Value, left_out: &[&str], kind: Theirs) -> Vec<&'a Value> {
    let bodies = measure["bodies"].as_array().into_iter().flatten();
    bodies
        .filter(|b| b["name"].as_str().is_some_and(|n| left_out.contains(&n)))
        .filter(|b| {
            let name = b["name"].as_str().unwrap_or_default();
            !crate::fittings::is_foot(name) && !crate::fittings::is_glass(name)
        })
        .filter(|b| kind_of(b) == Some(kind))
        .collect()
}

/// The bodies of the user's own (`left_out`'s) that would be a board, a bar, a round part or a
/// hollow body (`shape_of`) but have no material, or the app's `Default`: most often a part cut
/// off a board by Split Body, which does not keep its material. They stay out of the list (a
/// stand-in keeps `Default`, #334) and are named in `no_material`, so that the user gives them one.
pub fn without_material<'a>(measure: &'a Value, left_out: &[&str]) -> Vec<&'a Value> {
    let bodies = measure["bodies"].as_array().into_iter().flatten();
    bodies
        .filter(|b| b["name"].as_str().is_some_and(|n| left_out.contains(&n)))
        .filter(|b| {
            let name = b["name"].as_str().unwrap_or_default();
            !crate::fittings::is_foot(name) && !crate::fittings::is_glass(name)
        })
        .filter(|b| !has_material(b) && shape_of(b).is_some())
        .collect()
}

/// Whether a body has a material of its own: not none, nor the app's `Default`.
fn has_material(body: &Value) -> bool {
    let material = body["material"].as_str().unwrap_or_default();
    !material.is_empty() && material != "Default"
}

/// A body's kind (`Theirs`), or none: a body in the app's `Default` material (a stand-in, #334),
/// or one that is none of those (a solid block). A hollow body is a box with a cavity: flat faces
/// only, ten or more (a frame's, a drawer box's), so that a board standing at an angle (six), an
/// L-shaped part (eight), a gusset or a tapered leg, which fill as little of their box, are none.
// ponytail: read from the box, so a part standing at an angle is none of them
fn kind_of(body: &Value) -> Option<Theirs> {
    if !has_material(body) {
        return None;
    }
    shape_of(body)
}

/// The bodies of the user's own (`left_out`'s) with a material of their own that their box does
/// not tell (`shape_of`): a board standing at an angle (a door drawn open, a frame turned with
/// it) fills too little of its box. Their faces and edges may tell them (`straighten`).
pub fn tilted(measure: &Value, left_out: &[&str]) -> Vec<String> {
    let bodies = measure["bodies"].as_array().into_iter().flatten();
    bodies
        .filter(|b| b["name"].as_str().is_some_and(|n| left_out.contains(&n)))
        .filter(|b| {
            let name = b["name"].as_str().unwrap_or_default();
            !crate::fittings::is_foot(name) && !crate::fittings::is_glass(name)
        })
        .filter(|b| has_material(b) && shape_of(b).is_none())
        .filter_map(|b| b["name"].as_str().map(String::from))
        .collect()
}

/// `name`'s box in `measure` set from its faces and edges (`model.faces`', `model.edges`'
/// replies): the two square directions its flat faces take, the most face first, and the one
/// square to both, the body's extent along each from its edges' ends, laid along the axes
/// nearest them around its centre. A mitred end has no face square to its length: the third
/// direction is found all the same. A body that is no board at an angle (no two such
/// directions, or filling less than 80 % of the box they make) keeps its box. Returns whether
/// it was set.
pub fn straighten(measure: &mut Value, name: &str, faces: &Value, edges: &Value) -> bool {
    let faces = faces.get("faces").unwrap_or(faces);
    let edges = edges.get("edges").unwrap_or(edges);
    let vec3 = |v: &Value| Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]);
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    // each direction (either way) and its faces' area
    let mut dirs: Vec<([f64; 3], f64)> = Vec::new();
    for f in faces.as_array().into_iter().flatten() {
        let Some(n) = vec3(&f["plane_normal"]) else {
            continue;
        };
        let area = f["area"].as_f64().unwrap_or(0.0);
        match dirs.iter_mut().find(|d| dot(d.0, n).abs() > 0.999) {
            Some(d) => d.1 += area,
            None => dirs.push((n, area)),
        }
    }
    dirs.sort_by(|a, b| b.1.total_cmp(&a.1));
    let Some(&(a, _)) = dirs.first() else {
        return false;
    };
    let Some(&(b, _)) = dirs.iter().find(|d| dot(a, d.0).abs() < 0.01) else {
        return false;
    };
    let c = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let ends: Vec<[f64; 3]> = (edges.as_array().into_iter().flatten())
        .flat_map(|e| [vec3(&e["start"]), vec3(&e["end"])])
        .flatten()
        .collect();
    if ends.len() < 2 {
        return false;
    }
    let extent = |d: [f64; 3]| {
        let along = ends.iter().map(|p| dot(d, *p));
        let lo = along.clone().fold(f64::INFINITY, f64::min);
        along.fold(f64::NEG_INFINITY, f64::max) - lo
    };
    let square = [a, b, c].map(|d| (d, extent(d)));
    let Some(body) =
        (measure["bodies"].as_array_mut().into_iter().flatten()).find(|body| body["name"] == name)
    else {
        return false;
    };
    // a board at an angle is symmetric enough: its centre is its bounding box's
    let (Some(volume), Some(min), Some(max)) = (
        body["volume_mm3"].as_f64(),
        vec3(&body["bbox"]["min"]),
        vec3(&body["bbox"]["max"]),
    ) else {
        return false;
    };
    let product: f64 = square.iter().map(|s| s.1).product();
    if !product.is_finite() || product <= 0.0 || volume / product < 0.8 {
        return false;
    }
    let centre = [0, 1, 2].map(|i| (min[i] + max[i]) / 2.0);
    // each direction on the axis nearest it, the most face first
    let mut sizes = [0.0; 3];
    let mut axes = [[0.0; 3]; 3];
    let mut used = [false; 3];
    for (d, size) in &square {
        let axis = (0..3)
            .filter(|&i| !used[i])
            .max_by(|&i, &j| d[i].abs().total_cmp(&d[j].abs()))
            .unwrap_or(0);
        used[axis] = true;
        sizes[axis] = *size;
        // pointing the axis' way
        let sign = if d[axis] < 0.0 { -1.0 } else { 1.0 };
        axes[axis] = d.map(|x| x * sign);
    }
    // the box's axes as the body stands, for the views to draw it at its angle
    body["axes"] = json!(axes);
    let min = [0, 1, 2].map(|i| centre[i] - sizes[i] / 2.0);
    let max = [0, 1, 2].map(|i| centre[i] + sizes[i] / 2.0);
    body["bbox"] = json!({"min": min, "max": max});
    true
}

/// What a body's box and volume say it is (`kind_of`), whatever its material.
fn shape_of(body: &Value) -> Option<Theirs> {
    let mut sides = [0.0; 3];
    for (i, side) in sides.iter_mut().enumerate() {
        let max = body["bbox"]["max"][i].as_f64()?;
        let min = body["bbox"]["min"][i].as_f64()?;
        *side = max - min;
    }
    sides.sort_by(f64::total_cmp);
    let [thick, wide, long] = sides;
    if thick <= 0.0 {
        return None;
    }
    let fill = body["volume_mm3"].as_f64()? / (thick * wide * long);
    let solid = fill >= 0.8;
    let curved = (body["face_types"]["cylinder"].as_u64()).is_some_and(|n| n > 0);
    let types = body["face_types"].as_object();
    let flat = types.is_some_and(|t| t.iter().all(|(k, n)| k == "plane" || n.as_u64() == Some(0)));
    let boxed = flat && body["faces"].as_u64().is_some_and(|n| n >= 10);
    Some(match () {
        _ if solid && thick <= 50.0 && wide >= 2.0 * thick => Theirs::Board,
        _ if curved && wide - thick <= 0.5 && (0.7..0.8).contains(&fill) => Theirs::Round,
        _ if solid && wide <= 150.0 && long >= 3.0 * wide => Theirs::Bar,
        _ if fill < 0.7 && boxed => Theirs::Hollow,
        _ => return None,
    })
}

/// The hardware lines of the user's round parts (`Theirs::Round`): one per size and material,
/// `Round part, Ø40 x 100 mm, Oak`.
pub fn round_parts(rounds: &[&Value]) -> Vec<Value> {
    let mut sizes: BTreeMap<String, u64> = BTreeMap::new();
    for body in rounds {
        let side = |i: usize| {
            let max = body["bbox"]["max"][i].as_f64().unwrap_or(0.0);
            max - body["bbox"]["min"][i].as_f64().unwrap_or(0.0)
        };
        let mut sides = [side(0), side(1), side(2)];
        sides.sort_by(f64::total_cmp);
        let item = format!(
            "Round part, Ø{} x {} mm, {}",
            sides[1].round(),
            sides[2].round(),
            body["material"].as_str().unwrap_or_default()
        );
        *sizes.entry(item).or_default() += 1;
    }
    (sizes.into_iter())
        .map(|(item, qty)| json!({"item": item, "qty": qty}))
        .collect()
}

/// The hardware to buy, counted from what the plugin made: feature names in `timeline`
/// (`document.inspect`'s reply) and bodies in `measure`, which is the cut list's own bodies
/// (`our_bodies`' reply): a body the user added is not among them, so a feature named under it
/// is not counted either, with or without a cabinet in the design.
pub fn hardware(measure: &Value, local: &BTreeMap<String, [f64; 3]>, design: &Value) -> Value {
    let named = |list: &Value| -> Vec<String> {
        let items = list.as_array().into_iter().flatten();
        items
            .filter_map(|item| item["name"].as_str().map(String::from))
            .collect()
    };
    let (features, bodies) = (named(&design["timeline"]), named(&measure["bodies"]));
    // #334: the hardware is Woodwork's, so a feature or a body the user made is not counted.
    // The ownership is the cut list's rule: a `<Cabinet> Side L` body names the cabinet, and a
    // feature or a board under a name (`<Cabinet> Door handle 2`) is its own; a worktop's piece
    // and a base's board are ours by name too. A feature under no such name belongs to a body
    // the user added, so it is dropped, with or without a cabinet in the design: a design of a
    // worktop alone with the user's own body beside it still counts no handle of that body.
    // The names a feature can be under: the design's cabinets and Woodwork's own bodies.
    // `select::owner_of` is the cut list's own rule for who owns a name, so the ownership
    // lives in one place. A name that is one of them is ours as well.
    let cabinets = crate::select::cabinet_names(measure);
    let prefixes: Vec<&str> = cabinets
        .iter()
        .copied()
        .chain(bodies.iter().map(String::as_str))
        .collect();
    let owned = |name: &str| -> bool {
        crate::select::owner_of(&prefixes, name).is_some() || prefixes.contains(&name)
    };
    let features: Vec<String> = features.into_iter().filter(|f| owned(f)).collect();
    let ending = |end: &str| features.iter().filter(|f| f.ends_with(end)).count();
    // Cabinets with a feature of this name, such as `<Cabinet> Side L pins`.
    let cabinets = |end: &'static str| features.iter().filter_map(move |f| f.strip_suffix(end));
    // ponytail: a design drilled by the Joinery function of 0.2.0 and before: a screw or dowel
    // is a round hole in a board it drilled into (the bottom,
    // top or its rails), so a hole the user drills
    // there by hand is counted too.
    let holes = |cabinet: &str| -> u64 {
        let drilled = ["Bottom", "Top", "Rail front", "Rail back"];
        let ends = drilled.map(|board| format!("{cabinet} {board}"));
        let all = measure["bodies"].as_array().into_iter().flatten();
        all.filter(|b| ends.iter().any(|end| b["name"] == end.as_str()))
            .filter_map(|b| b["face_types"]["cylinder"].as_u64())
            .sum()
    };
    let shelves = |cabinet: &str| {
        let start = format!("{cabinet} Shelf ");
        let shelf = |b: &&String| b.starts_with(&start) && !b.ends_with(" return");
        bodies.iter().filter(shelf).count() as u64 // a split shelf is one shelf
    };
    let pulls = ending(" handle 2");
    // A drawer's slides by their length and type, in its left box side's first screw hole's
    // name (`<Drawer n Left> slide 1 (450 mm, full extension)`); drawers made before that are
    // only pairs.
    let mut slides: BTreeMap<&str, u64> = BTreeMap::new();
    for f in &features {
        let length = f
            .split_once(" Left slide 1 (")
            .map(|(_, l)| l.trim_end_matches(')'));
        if let Some(length) = length {
            *slides.entry(length).or_default() += 1;
        }
    }
    // a drawer on wooden runners (`<Name> Side L runner <n>`) or strips (`<Name> Side L strip
    // <n>`, a body) has no slides; with a Runner pitch (#259) one pattern up each side cuts
    // every groove (`<Name> Side L runners`)
    // (split at the last ` Drawer `, as a cabinet's own name may hold one)
    let runners = |b: &String| {
        let Some((cabinet, n)) = b.trim_end_matches(" Front").rsplit_once(" Drawer ") else {
            return false;
        };
        features.contains(&format!("{cabinet} Side L runner {n}"))
            || bodies.contains(&format!("{cabinet} Side L strip {n}"))
            || features.contains(&format!("{cabinet} Side L runners"))
    };
    let drawers = |b: &&String| b.contains(" Drawer ") && b.ends_with(" Front") && !runners(b);
    let counts = [
        (
            "Hinge, cup",
            features
                .iter()
                .filter(|f| f.contains(" hinge cup ") && !f.ends_with(" (half overlay)"))
                .count() as u64,
        ),
        (
            // a door hinged on a divider covers only half of it (`cabinet::doors`)
            "Hinge, cup, half overlay",
            features
                .iter()
                .filter(|f| f.contains(" hinge cup ") && f.ends_with(" (half overlay)"))
                .count() as u64,
        ),
        (
            "Drawer slide, pair",
            (bodies.iter().filter(drawers).count() as u64).saturating_sub(slides.values().sum()),
        ),
        (
            "Shelf pin, 5 mm",
            // four under each shelf; eight under a corner cabinet's L-shaped one
            cabinets(" Side L pins")
                .map(|c| {
                    let corner = features.contains(&format!("{c} Back return pins"));
                    shelves(c) * if corner { 8 } else { 4 }
                })
                .sum(),
        ),
        (
            // four under each shelf on pilaster strips (#264)
            "Shelf clip",
            // (eight under a corner cabinet's, which has strips in its backs too)
            cabinets(" Side L pilaster dado front")
                .map(|c| {
                    let corner = features.contains(&format!("{c} Back return pilaster dado front"));
                    shelves(c) * if corner { 8 } else { 4 }
                })
                .sum(),
        ),
        (
            "Confirmat screw, 7 x 50 mm",
            cabinets(" joint Side L Bottom pilot").map(holes).sum(),
        ),
        (
            "Dowel, 8 x 35 mm",
            cabinets(" joint Side L Bottom dowel end").map(holes).sum(),
        ),
        (
            "Dowel, 8 x 60 mm", // a split corner board's joints
            features
                .iter()
                .filter(|f| f.contains(" return dowel "))
                .count() as u64,
        ),
        (
            "Adjustable leg",
            bodies.iter().filter(|b| crate::fittings::is_leg(b)).count() as u64,
        ),
        (
            "Connector bolt, M6",
            features
                .iter()
                .filter(|f| f.contains(" connector bolt "))
                .count() as u64,
        ),
        (
            // one under the bolt's head and one under its nut (#260), also for a bolt drilled
            // before the counterbores
            "Washer, M6",
            2 * features
                .iter()
                .filter(|f| f.contains(" connector bolt "))
                .count() as u64,
        ),
        (
            "Frame screw, 4 x 50 mm",
            features
                .iter()
                .filter(|f| f.contains(" frame screw "))
                .count() as u64,
        ),
        (
            "Caster, locking",
            bodies
                .iter()
                .filter(|b| crate::fittings::is_caster(b))
                .count() as u64,
        ),
        ("Knob", (ending(" handle 1") - pulls) as u64),
        ("Pull, 128 mm", pulls as u64),
    ];
    let bought = counts.iter().filter(|(_, qty)| *qty > 0);
    let mut list: Vec<Value> = bought
        .map(|(item, qty)| json!({"item": item, "qty": qty}))
        .collect();
    // pilaster strips by their length, in their models' names: `<board> pilaster front (652 mm)`
    let mut strips: BTreeMap<&str, u64> = BTreeMap::new();
    for length in features
        .iter()
        .filter_map(|f| crate::hardware::strip_length(f))
    {
        *strips.entry(length).or_default() += 1;
    }
    for (length, qty) in strips {
        list.push(json!({"item": format!("Shelf pilaster strip, {length}"), "qty": qty}));
    }
    // glass doors' panes by size, the two longer sides of each pane's box (or its own size)
    let mut panes: BTreeMap<String, u64> = BTreeMap::new();
    let all = measure["bodies"].as_array().into_iter().flatten();
    for pane in all.filter(|b| crate::fittings::is_glass(b["name"].as_str().unwrap_or(""))) {
        let side = |i: usize| {
            let (max, min) = (
                pane["bbox"]["max"][i].as_f64(),
                pane["bbox"]["min"][i].as_f64(),
            );
            max.zip(min).map_or(0.0, |(max, min)| max - min)
        };
        // a pane standing open is sized in its own component, as a turned board is (`turned`)
        let name = pane["name"].as_str().unwrap_or_default();
        let mut sides = (local.get(name).copied()).unwrap_or([side(0), side(1), side(2)]);
        sides.sort_by(|a, b| b.total_cmp(a));
        let item = format!(
            "Glass, {} mm, {} x {} mm",
            crate::fittings::GLASS_T,
            sides[0].round(),
            sides[1].round()
        );
        *panes.entry(item).or_default() += 1;
    }
    list.extend(
        panes
            .into_iter()
            .map(|(item, qty)| json!({"item": item, "qty": qty})),
    );
    // after the hinges
    let hinge = |h: &&Value| {
        h["item"]
            .as_str()
            .is_some_and(|i| i.starts_with("Hinge, cup"))
    };
    let at = list.iter().take_while(hinge).count();
    for (slide, qty) in slides.into_iter().rev() {
        let (length, kind) = slide.split_once(", ").unwrap_or((slide, ""));
        let item = format!("Drawer slide, {kind}, {length}, pair").replace(", ,", ",");
        list.insert(at, json!({"item": item, "qty": qty}));
    }
    // The joinery chosen when a cabinet was built counts its fasteners in its parameters
    // (`joint::hardware`); the old Joinery function's line of the same item takes them in.
    // and a base's frame joints (#292), counted the same way
    let cabinets = (bodies.iter())
        .filter_map(|b| b.strip_suffix(" Side L").or(b.strip_suffix(" Frame front")));
    for cabinet in cabinets {
        for (item, qty) in crate::joint::hardware(&crate::kit::prefix(cabinet), &design["params"]) {
            match list.iter_mut().find(|line| line["item"] == item.as_str()) {
                Some(line) => line["qty"] = json!(line["qty"].as_u64().unwrap_or(0) + qty),
                None => list.push(json!({"item": item, "qty": qty})),
            }
        }
    }
    // A cabinet on a steel rail has `<Prefix>_wall_rail`, its width (0 once an edit took the
    // rail away), and a corner cabinet `_wall_rail_return` too: a rail bought to that length
    // and two hangers each. Only for a cabinet that is
    // still there, as a deleted cabinet's parameters stay.
    let standing: Vec<String> = (bodies.iter())
        .filter_map(|b| b.strip_suffix(" Side L"))
        .map(crate::kit::prefix)
        .collect();
    let mut rails: BTreeMap<i64, u64> = BTreeMap::new();
    for p in design["params"].as_array().into_iter().flatten() {
        let (Some(name), Some(mm)) = (p["name"].as_str(), p["value"].as_f64()) else {
            continue;
        };
        // a corner cabinet has one on each wall
        let cabinet = (name.strip_suffix("_wall_rail")).or(name.strip_suffix("_wall_rail_return"));
        if mm > 0.0 && cabinet.is_some_and(|c| standing.iter().any(|s| s == c)) {
            *rails.entry(mm.round() as i64).or_default() += 1;
        }
    }
    for (length, qty) in &rails {
        list.push(json!({"item": format!("Steel wall rail, {length} mm"), "qty": qty}));
    }
    let hangers: u64 = rails.values().sum::<u64>() * 2;
    if hangers > 0 {
        list.push(json!({"item": "Cabinet hanger", "qty": hangers}));
    }
    Value::from(list)
}

/// The sides cut with a toe-kick notch, from the features that cut them (`<Side> notch`) in
/// `timeline` (`document.inspect`'s reply): the cut list gives such a board's size over the
/// notch and says so.
pub fn notched(design: &Value) -> Vec<String> {
    let features = design["timeline"].as_array().into_iter().flatten();
    let sides = features.filter_map(|f| f["name"].as_str()?.strip_suffix(" notch"));
    sides
        .filter(|s| s.ends_with(" Side L") || s.ends_with(" Side R"))
        .map(String::from)
        .collect()
}

/// What a notched side's line in the cut list says.
pub const NOTCHED: &str = "notched for the toe kick; size over the notch";

/// The CSV's lines for `clashes`, a quoted field each (quotes in a name doubled).
pub fn clash_csv(clashes: &[String]) -> String {
    let lines = clashes.iter().map(|c| {
        format!(
            "Clash,\"{}\"
",
            c.replace('"', "\"\"")
        )
    });
    lines.collect()
}

/// Doors that can hit another cabinet's front when both are open (#140). A box cabinet's door
/// hinged on a side (the side has `hinge plate` holes) turns about its front edge there; opened
/// past 90 degrees, as every hinge opening does (95 to 165), it swings in front of the next
/// cabinet, and meets a door or a drawer front standing right beside its hinge edge when that
/// is open too. One line per pair: "<door> (open) meets <front> (open)". Fronts are told by
/// their names (` Door`, ` Front`) and must be shut: a board thin across the front.
/// The bodies are the whole design's, not only Woodwork's own (#334): the door is ours (only a
/// Woodwork cabinet has the `hinge plate` feature that names it), but the front it meets may be
/// the user's own.
/// ponytail: box cabinets in quarter turns only, and doors already open in the design (not
/// thin) are skipped; a door hinged on a divider never reaches past its cabinet.
pub fn clashes(measure: &Value, design: &Value) -> Vec<String> {
    let bodies: Vec<(&str, [f64; 6])> = (measure["bodies"].as_array().into_iter().flatten())
        .filter_map(|b| {
            let get = |k: &str, i: usize| b["bbox"][k][i].as_f64();
            let mut bx = [0.0; 6];
            for i in 0..3 {
                bx[i] = get("min", i)?;
                bx[i + 3] = get("max", i)?;
            }
            Some((b["name"].as_str()?, bx))
        })
        .collect();
    let find = |name: &str| bodies.iter().find(|b| b.0 == name).map(|b| b.1);
    let mid = |b: [f64; 6], i: usize| (b[i] + b[i + 3]) / 2.0;
    let features = design["timeline"].as_array().into_iter().flatten();
    let names: Vec<&str> = features.filter_map(|f| f["name"].as_str()).collect();
    // a shut front: thin (a board's thickness) across the axis `across`, the other one along
    let shut = |b: [f64; 6], across: usize| b[across + 3] - b[across] <= 40.0;
    // an integrated drawer front is the box's `Box front`, its drawer with no `Front` (#163)
    let is_front = |n: &str| {
        let integrated = n
            .strip_suffix(" Box front")
            .is_some_and(|d| find(&format!("{d} Front")).is_none());
        n.contains(" Door") || n.ends_with(" Front") || integrated
    };
    let mut found = Vec::new();
    for (side_name, side) in bodies.iter().filter(|b| b.0.ends_with(" Side L")) {
        let cabinet = &side_name[..side_name.len() - " Side L".len()];
        let Some(other) = find(&format!("{cabinet} Side R")) else {
            continue;
        };
        if find(&format!("{cabinet} Back return")).is_some() {
            continue; // a corner cabinet
        }
        // the width runs between the sides; the fronts face along the other horizontal axis
        let along = usize::from(
            (mid(*side, 1) - mid(other, 1)).abs() > (mid(*side, 0) - mid(other, 0)).abs(),
        );
        let across = 1 - along;
        let own = |n: &&(&str, [f64; 6])| {
            n.0.starts_with(&format!("{cabinet} Door")) && shut(n.1, across)
        };
        for (hinge, toward) in [("Side L", *side), ("Side R", other)] {
            let plate = format!("{cabinet} {hinge} hinge plate ");
            if !names.iter().any(|n| n.starts_with(&plate)) {
                continue;
            }
            // the door nearest that side, and its edge there
            let centre = (mid(*side, along) + mid(other, along)) / 2.0;
            let sign = if mid(toward, along) < centre {
                -1.0
            } else {
                1.0
            };
            let edge = |b: [f64; 6]| if sign < 0.0 { b[along] } else { b[along + 3] };
            let door = bodies
                .iter()
                .filter(own)
                .max_by(|a, b| (sign * edge(a.1)).total_cmp(&(sign * edge(b.1))));
            let Some((door, d)) = door else { continue };
            let hinge_edge = edge(*d);
            for (front, f) in bodies
                .iter()
                .filter(|b| is_front(b.0) && !b.0.starts_with(&format!("{cabinet} ")))
            {
                // beside the hinge edge, outwards, at most 60 mm on (an integrated front starts
                // a side and a slide's gap in); in the same front plane
                // and overlapping in height
                let near = if sign < 0.0 { f[along + 3] } else { f[along] };
                let gap = sign * (near - hinge_edge);
                let plane = (mid(*f, across) - mid(*d, across)).abs() <= 30.0;
                let height = f[2] < d[5] && d[2] < f[5];
                if shut(*f, across) && (0.0..=60.0).contains(&gap) && plane && height {
                    found.push(format!("{door} (open) meets {front} (open)"));
                }
            }
        }
    }
    found
}

/// Refuse the entire file set before the first write. The diagnostic reply keeps
/// both directions of a clash, but the operator needs each pair only once.
pub fn check_export(list: &Value, dxf: bool) -> Result<(), String> {
    let items = |key: &str| list[key].as_array().into_iter().flatten();
    let mut pairs = BTreeSet::new();
    let mut problems = Vec::new();
    for clash in items("clashes") {
        let text = clash.as_str().unwrap_or("collision non identifiée");
        if let Some((a, b)) = text
            .strip_suffix(" (open)")
            .and_then(|s| s.split_once(" (open) meets "))
        {
            if pairs.insert((a.min(b), a.max(b))) {
                problems.push(format!("collision à l’ouverture entre « {a} » et « {b} » (changer le côté des charnières ou ajouter un fileur)"));
            }
        } else {
            problems.push(format!("collision : {text}"));
        }
    }
    for p in items("oversize") {
        let name = p["part"].as_str().unwrap_or("?");
        problems.push(format!(
            "« {name} » ne tient pas sur le panneau (vérifier le format, la marge et le fil)"
        ));
    }
    for rule in items("off_rules").filter(|r| r["reason"] == "thickness") {
        let names = rule["parts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        problems.push(format!("épaisseur hors règles pour {names} (vérifier le matériau et les épaisseurs autorisées)"));
    }
    if dxf {
        for p in items("dxf_holes_skipped") {
            let name = p.as_str().unwrap_or("?");
            problems.push(format!(
                "perçages DXF omis pour « {name} » (réduire le lot)"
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

/// The sides grooved for wooden drawer runners (`<Side> runner <n>`), as `notched`.
pub fn grooved(design: &Value) -> Vec<String> {
    let features = design["timeline"].as_array().into_iter().flatten();
    let sides = features.filter_map(|f| Some(f["name"].as_str()?.split_once(" runner ")?.0));
    let mut sides: Vec<String> = sides.map(String::from).collect();
    sides.dedup();
    sides
}

/// A corner cabinet's one-piece L-shaped boards, from the box cut that makes each one's open
/// corner (`<Board> notch`; a side's toe kick is named so too, and left out), as `notched`.
pub fn l_boards(design: &Value) -> Vec<String> {
    let features = design["timeline"].as_array().into_iter().flatten();
    let boards = features.filter_map(|f| f["name"].as_str()?.strip_suffix(" notch"));
    boards
        .filter(|s| !s.ends_with(" Side L") && !s.ends_with(" Side R"))
        .map(String::from)
        .collect()
}

/// An L-shaped board's open corner from `model.mesh` (in its own component, square to it):
/// its size along X, Y and Z (0 across the thickness), at the corner of its box that no point
/// reaches: along each edge of the box through that corner the points stop short of it by the
/// corner's size. None when every corner is filled.
pub fn open_corner(mesh: &Value) -> Option<[f64; 3]> {
    let points: Vec<[f64; 3]> = (mesh["positions"].as_array().into_iter().flatten())
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?, p[2].as_f64()?]))
        .collect();
    let lo = |i: usize| points.iter().map(|p| p[i]).fold(f64::MAX, f64::min);
    let hi = |i: usize| points.iter().map(|p| p[i]).fold(f64::MIN, f64::max);
    let mut axes = [0, 1, 2];
    axes.sort_by(|&i, &j| (hi(i) - lo(i)).total_cmp(&(hi(j) - lo(j))));
    let [_, a, b] = axes;
    // How far the points on the box's edge where `across` is `at` stay from `end` along `along`.
    let short = |along: usize, end: f64, across: usize, at: f64| {
        let on = points.iter().filter(|p| (p[across] - at).abs() < 0.01);
        on.map(|p| (p[along] - end).abs()).fold(f64::MAX, f64::min)
    };
    for ea in [lo(a), hi(a)] {
        for eb in [lo(b), hi(b)] {
            let (sa, sb) = (short(a, ea, b, eb), short(b, eb, a, ea));
            if sa > 1.0 && sb > 1.0 && sa < f64::MAX && sb < f64::MAX {
                let mut size = [0.0; 3];
                (size[a], size[b]) = (sa, sb);
                return Some(size);
            }
        }
    }
    None
}

/// The boards with finger joints (`<Board> finger <other board>`), as `notched`.
pub fn fingered(design: &Value) -> Vec<String> {
    let features = design["timeline"].as_array().into_iter().flatten();
    let boards = features.filter_map(|f| Some(f["name"].as_str()?.split_once(" finger ")?.0));
    let mut boards: Vec<String> = boards.map(String::from).collect();
    boards.sort();
    boards.dedup();
    boards
}

/// What a finger-jointed board's line in the cut list says.
pub const FINGERED: &str = "finger jointed; size over the fingers";

/// What the line of a board the user makes or has already says (`supplied`): listed and
/// numbered, but not laid out on the sheets nor bought.
pub const SUPPLIED: &str = "supplied by you, not bought";

/// What the line of a board the user cuts by hand from solid timber says (`manual`): listed,
/// numbered and given its rough size apart, not laid out on the sheets.
pub const MANUAL: &str = "cut by hand from solid timber";

/// The Supplied text as keys (`crate::cost::key`): materials (`Medium décor chêne`), materials
/// with their thickness (`Medium décor chêne 19`) or part names, separated by `;` or new lines.
pub fn supplied_keys(text: &str) -> Vec<String> {
    let entries = text.split([';', '\n']).map(str::trim);
    entries
        .filter(|e| !e.is_empty())
        .map(crate::cost::key)
        .collect()
}

/// What a grooved side's line in the cut list says.
pub const GROOVED: &str = "grooved for the drawer runners";

/// The folder grant in `plugin.json` that a cut list is saved into.
pub const FOLDER: &str = "cutlists";

/// The reply's lists that grow with the parts: the CSV text, the cutting layouts and the parts
/// grouped by size. A `short` reply leaves them out (`shorten`).
const LONG: [&str; 3] = ["csv", "layouts", "parts"];

/// A cut list's reply as its `reply` field asks: whole (`full`, the default), or `short`, without
/// the lists that grow with the parts (`LONG`), for a script or an agent whose reader cuts a long
/// reply: the counts, the sheets, the warnings, the cost and what was saved stay. Run after the
/// file is saved, which takes them.
pub fn shorten(entry: &str, params: &Value, result: &mut Value) -> Result<(), String> {
    if entry != "cutlist" {
        return Ok(());
    }
    match params["reply"].as_str().unwrap_or("full") {
        "full" => Ok(()),
        "short" => {
            if let Some(all) = result.as_object_mut() {
                for key in LONG {
                    all.remove(key);
                }
            }
            result["reply"] = json!("short");
            Ok(())
        }
        _ => Err("reply must be full or short".into()),
    }
}

/// The file the cut list is to be saved as, from its `file` field (none when that is empty)
/// and its `format`, `pdf` (the default), `csv`, `labels` (a PDF too) or `dxf` (`save` writes one
/// file per sheet from it), which gives the ending. A name only, since
/// the folder is the one the user approved; an ending typed in the name gives way to the format.
pub fn file_name(entry: &str, params: &Value) -> Result<Option<String>, String> {
    let name = params["file"].as_str().unwrap_or("").trim();
    if entry != "cutlist" || name.is_empty() {
        return Ok(None);
    }
    let plain = |c: char| c.is_alphanumeric() || " -_.".contains(c);
    if !name.chars().all(plain) || name.starts_with('.') {
        return Err(
            "file: a file name of letters, digits, spaces, - _ and . only, such as kitchen".into(),
        );
    }
    let format = params["format"].as_str().unwrap_or("pdf");
    let ending = match format {
        "pdf" | "labels" => "pdf",
        "csv" => "csv",
        "dxf" => "dxf",
        _ => return Err("format must be pdf, csv, labels or dxf".into()),
    };
    let lower = name.to_lowercase();
    let typed = [".csv", ".pdf", ".dxf"].iter().any(|e| lower.ends_with(e));
    let stem = if typed { &name[..name.len() - 4] } else { name };
    Ok(Some(format!("{stem}.{ending}")))
}

/// Which edges of a part are banded, and the axis its grain runs along, by its name in its
/// cabinet (`Side L`, `Shelf 2.1`): `width` is the cabinet's width axis. The banded edges are
/// none, all four, the front edge, which runs along the grain axis, or an end panel's front
/// and top edges. The grain axis is up for an upright board, the cabinet's width for one lying
/// flat, and none (the longest side) for a plinth, a drawer box's side, front or back, or a
/// part we do not know.
fn role(part: &str, width: usize) -> (Edges, Option<usize>) {
    // ponytail: by name only, no per-part override (that needs storage@0.1 or a body property).
    let drawer = part.starts_with("Drawer ");
    match part {
        "Side L" | "Side R" => (Edges::Front, Some(2)),
        "Top" | "Bottom" | "Rail front" | "Rail" => (Edges::Front, Some(width)),
        // a split corner board's return piece: its front edge runs front to back
        "Top return" | "Bottom return" => (Edges::Front, Some(1 - width)),
        _ if part.starts_with("Shelf ") && part.ends_with(" return") => {
            (Edges::Front, Some(1 - width))
        }
        "Rail back" => (Edges::None, Some(width)), // hidden under the worktop
        // the bottom rails (#304): the front one banded on its front edge, the back one hidden
        // behind the drawers; the back rails (#306) banded nowhere
        "Rail bottom front" => (Edges::Front, Some(width)),
        "Rail bottom back" | "Rail back top" | "Rail back bottom" => (Edges::None, Some(width)),
        _ if part.starts_with("Shelf ") => (Edges::Front, Some(width)),
        _ if part.starts_with("Divider ") => (Edges::Front, Some(2)),
        // a shaker front's boards (`fittings::front`): rails across, stiles and panel upright
        // a corner's return door's rails run along its return, across the cabinet's width
        _ if part.ends_with(" rail top") || part.ends_with(" rail bottom") => {
            let along = if part.starts_with("Door return ") {
                1 - width
            } else {
                width
            };
            (Edges::All, Some(along))
        }
        _ if part.ends_with(" stile") => (Edges::All, Some(2)),
        _ if part.ends_with(" panel") && (part.starts_with("Door") || drawer) => {
            (Edges::None, Some(2))
        }
        _ if part.starts_with("Door") || drawer && part.ends_with(" Front") => {
            (Edges::All, Some(2))
        }
        _ if drawer && part.ends_with(" Bottom") => (Edges::None, Some(width)),
        "Back" | "Back return" => (Edges::None, Some(2)),
        // panels: an end panel shows its front and top edges, a filler its front, its return
        // is hidden behind it
        _ if part.starts_with("End panel ") => (Edges::FrontTop, Some(2)),
        _ if part.starts_with("Filler ") && part.ends_with(" return") => (Edges::None, Some(2)),
        _ if part.starts_with("Filler ") => (Edges::Front, Some(2)),
        // plinths, a drawer box's sides, front and back (grain along the box), and what we
        // do not know
        _ => (Edges::None, None),
    }
}

enum Edges {
    None,
    Front,
    FrontTop, // an upright board's front (along the length) and top edges
    All,
}

/// The banded edges as the lists mark them: `L2 W2`, `L1`, `` for none. L counts the edges
/// along the length, W those along the width.
pub fn mark(length: u64, width: u64) -> String {
    let marks = [("L", length), ("W", width)];
    let banded = marks.iter().filter(|(_, n)| *n > 0);
    banded
        .map(|(edge, n)| format!("{edge}{n}"))
        .collect::<Vec<_>>()
        .join(" ")
}

const BANDING_WASTE: f64 = 0.10; // ends trimmed off each edge

/// The sheet sizes the dialog offers, length and width in mm.
pub const SHEETS: [(&str, [f64; 2]); 4] = [
    ("2440x1220", [2440.0, 1220.0]),
    ("2500x1250", [2500.0, 1250.0]),
    ("2800x2070", [2800.0, 2070.0]),
    ("3050x1530", [3050.0, 1530.0]),
];

/// Sheet size by material until the settings say otherwise: the common sheets, each material
/// on its own sheet (solid timber is cut by hand, `MANUAL`).
pub const DEFAULT_SHEETS: &str =
    "Épicéa 3 plis = 2500x1250; Mélaminé blanc = 2800x2070; Medium décor chêne = 2800x2070; White melamine = 2800x2070";

/// Woodwork settings' sheet sizes by material, a text of `material = length x width` entries in
/// mm (`Spruce 3-ply = 2500x1250; White melamine = 2800 x 2070`), separated by `;` or new lines:
/// each material's name as `cost::key` makes it (case and spaces aside), and its sheet, the
/// longer side first. A material it does not name is laid out on the dialog's `sheet`.
pub fn sheet_sizes(text: &str) -> Result<Vec<(String, [f64; 2])>, String> {
    let entries = text
        .split([';', '\n'])
        .map(str::trim)
        .filter(|e| !e.is_empty());
    entries
        .map(|entry| {
            let wrong = || {
                format!("sheet size `{entry}` (Sheet size by material, in the cut list or its settings): write it as material = length x width, in mm, one material to an entry, separated by ;")
            };
            let (name, size) = entry.rsplit_once('=').ok_or_else(wrong)?;
            if name.contains('=') {
                return Err(wrong());
            }
            let size = size.replace(['×', 'X', '*'], "x").replace(',', ".");
            let (a, b) = size.split_once('x').ok_or_else(wrong)?;
            let side = |v: &str| v.trim().trim_end_matches("mm").trim().parse::<f64>().ok();
            let (a, b) = side(a).zip(side(b)).ok_or_else(wrong)?;
            if name.trim().is_empty() || ![a, b].iter().all(|v| (100.0..=6000.0).contains(v)) {
                return Err(format!(
                    "sheet size `{entry}` (Sheet size by material, in the cut list or its settings): a material, and sides from 100 to 6000 mm"
                ));
            }
            Ok((crate::cost::key(name), [a.max(b), a.min(b)]))
        })
        .collect::<Result<Vec<_>, String>>()
        .and_then(|sizes| {
            let mut seen = BTreeSet::new();
            match sizes.iter().find(|(name, _)| !seen.insert(name.as_str())) {
                Some((name, _)) => Err(format!(
                    "sheet size: `{name}` is given twice (Sheet size by material, in the cut list or its settings)"
                )),
                None => Ok(sizes),
            }
        })
}

/// The thicknesses each material is worked in until the settings say otherwise: the shop's rule
/// of few thicknesses (a carcass in 19 mm spruce 3-ply, drawers in 19 mm melamine on 10 mm
/// bottoms, fronts in 19 mm, small inner parts in 10 mm MDF).
pub const DEFAULT_THICKNESSES: &str =
    "Épicéa 3 plis = 19; Mélaminé blanc = 10, 19; Médium = 10, 19; Medium décor chêne = 19";

/// Woodwork settings' thicknesses by material, a text of `material = 19` or `material = 10, 19`
/// entries in mm, separated by `;` or new lines, each name as `cost::key` makes it. A board of a
/// listed material in another thickness is to check (`off_rules`).
pub fn thicknesses(text: &str) -> Result<Vec<(String, Vec<f64>)>, String> {
    let entries = text
        .split([';', '\n'])
        .map(str::trim)
        .filter(|e| !e.is_empty());
    let mut seen = BTreeSet::new();
    entries
        .map(|entry| {
            let wrong = || {
                format!("thickness `{entry}` (Thicknesses by material, in the cut list settings): write it as material = 19, or material = 10, 19 for several, in mm, one material to an entry, separated by ;")
            };
            let (name, list) = entry.split_once('=').ok_or_else(wrong)?;
            let values: Option<Vec<f64>> = (list.split(',').map(str::trim))
                .map(|v| v.trim_end_matches("mm").trim().parse::<f64>().ok())
                .collect();
            let values = values.ok_or_else(wrong)?;
            if name.trim().is_empty() || !values.iter().all(|v| (1.0..=200.0).contains(v)) {
                return Err(format!(
                    "thickness `{entry}` (Thicknesses by material, in the cut list settings): a material, and thicknesses from 1 to 200 mm"
                ));
            }
            let name = crate::cost::key(name);
            if !seen.insert(name.clone()) {
                return Err(format!(
                    "thickness: `{name}` is given twice (Thicknesses by material, in the cut list settings)"
                ));
            }
            Ok((name, values))
        })
        .collect()
}

/// A board group outside the shop's thicknesses: material, thickness in tenths of a mm, rows,
/// pieces, reason (`thickness`, `thicknesses` or `few`) and the thicknesses allowed in mm.
pub type OffRule = (String, i64, Vec<usize>, usize, &'static str, Vec<f64>);

/// The sheet boards to check against the shop's rule of few thicknesses: `boards` holds each
/// board laid out on a sheet as (material, thickness in tenths of a mm, row). A material named in
/// `allowed` (`thicknesses`) is to check in a thickness it does not list; any other, by the
/// generic rule: worked in more than two thicknesses, or in a thickness of the design that one or
/// two boards alone have. One entry per material and thickness: (material, thickness, rows,
/// pieces, reason, the thicknesses allowed).
pub fn off_rules(boards: &[(String, i64, usize)], allowed: &[(String, Vec<f64>)]) -> Vec<OffRule> {
    let mut groups: BTreeMap<(String, i64), (Vec<usize>, usize)> = BTreeMap::new();
    for (material, t, row) in boards {
        let group = groups.entry((material.clone(), *t)).or_default();
        if !group.0.contains(row) {
            group.0.push(*row);
        }
        group.1 += 1;
    }
    let at = |t: i64| boards.iter().filter(|b| b.1 == t).count();
    let thick: BTreeSet<i64> = boards.iter().map(|b| b.1).collect();
    // `Oak` and `oak` are one material, as the settings name it
    let of = |m: &str| {
        let key = crate::cost::key(m);
        groups
            .keys()
            .filter(|(g, _)| crate::cost::key(g) == key)
            .count()
    };
    let mut off = Vec::new();
    for ((material, t), (rows, pieces)) in &groups {
        let listed = allowed
            .iter()
            .find(|(n, _)| *n == crate::cost::key(material));
        let reason = match listed {
            Some((_, list)) if !list.iter().any(|v| (v * 10.0).round() as i64 == *t) => "thickness",
            Some(_) => continue,
            None if of(material) > 2 => "thicknesses",
            None if thick.len() > 1 && at(*t) <= 2 => "few",
            None => continue,
        };
        let list = listed.map(|(_, l)| l.clone()).unwrap_or_default();
        off.push((material.clone(), *t, rows.clone(), *pieces, reason, list));
    }
    off
}

/// SolidCraft's default body name, `Body1`, `Body 7` or `Body1 (2)`: the board was never named.
pub fn default_name(name: &str) -> bool {
    let digits = |d: &str| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit());
    let base = match name.rsplit_once(" (") {
        Some((base, n)) if n.strip_suffix(')').is_some_and(digits) => base,
        _ => name,
    };
    (base.strip_prefix("Body")).is_some_and(|d| digits(d.strip_prefix(' ').unwrap_or(d)))
}

/// `local` holds the sizes of the turned bodies, measured in their own component. `params` is
/// the dialog: `banding` (the tape's thickness, `none`, `0.4`, `1` or `2` mm), `size`
/// (`finished`, or `cut`: less the tape on each banded edge), and for the cutting layouts
/// `sheet` (one of `SHEETS`), `kerf` and `trim` in mm, and `diagrams` (`yes` or `no`, read by
/// the PDF); and `_notched`, the boards `notched` found. Legs are hardware, not boards.
/// `_left_out` holds the names of the bodies the list leaves out (the ones that are not
/// Woodwork's own, #340): the reply names them, and a design with none of Woodwork's own
/// bodies has no boards to list, so the reply is empty rather than a refusal.
pub fn cutlist(
    measure: &Value,
    local: &BTreeMap<String, [f64; 3]>,
    imperial: bool,
    params: &Value,
) -> Result<Value, String> {
    let band = match params["banding"].as_str().unwrap_or("1") {
        "none" => 0,
        "0.4" => 4,
        "1" => 10,
        "2" => 20,
        _ => return Err("banding must be none, 0.4, 1 or 2".into()),
    }; // in tenths of a mm
    let cut = match params["size"].as_str().unwrap_or("finished") {
        "finished" => false,
        "cut" => true,
        _ => return Err("size must be finished or cut".into()),
    };
    let sheet_name = params["sheet"].as_str().unwrap_or("2440x1220");
    let sheet = match SHEETS.iter().find(|(name, _)| *name == sheet_name) {
        Some((_, size)) => *size,
        None => return Err("sheet must be 2440x1220, 2500x1250, 2800x2070 or 3050x1530".into()),
    };
    // a material's own sheet (Woodwork settings' `sheets`), else `sheet`
    let sizes = sheet_sizes(params["sheets"].as_str().unwrap_or_default())?;
    let sheet_of = |material: &str| {
        let key = crate::cost::key(material);
        sizes
            .iter()
            .find(|(name, _)| *name == key)
            .map_or(sheet, |(_, size)| *size)
    };
    let millimetres = |key: &str, default: f64, max: f64| match &params[key] {
        Value::Null => Ok(default),
        v => (v.as_f64().filter(|n| (0.0..=max).contains(n)))
            .ok_or(format!("{key} must be a number of mm from 0 to {max}")),
    };
    let kerf = millimetres("kerf", 4.0, 10.0)?;
    let trim = millimetres("trim", 3.0, 50.0)?;
    if !matches!(params["diagrams"].as_str().unwrap_or("yes"), "yes" | "no") {
        return Err("diagrams must be yes or no".into());
    }
    // checked before anything is saved (`shorten` takes it after the file is written)
    if !matches!(params["reply"].as_str().unwrap_or("full"), "full" | "short") {
        return Err("reply must be full or short".into());
    }
    let bodies: Vec<&Value> = (measure["bodies"].as_array())
        .ok_or("inspect.measure returned no bodies")?
        .iter()
        .filter(|b| {
            let name = b["name"].as_str().unwrap_or("");
            !crate::fittings::is_foot(name) && !crate::fittings::is_glass(name)
        })
        .collect();
    // The boards the user makes or already has (Supplied): by material, material and
    // thickness, or part name.
    let supplied_keys = supplied_keys(params["supplied"].as_str().unwrap_or_default());
    let mut supplied_used = vec![false; supplied_keys.len()];
    let mut is_supplied = |name: &str, material: &str, thickness: f64| {
        let keys = [
            crate::cost::key(material),
            crate::cost::key(&format!("{material} {thickness}")),
            crate::cost::key(name),
        ];
        let mut found = false;
        for (i, k) in supplied_keys.iter().enumerate() {
            if keys.contains(k) {
                supplied_used[i] = true;
                found = true;
            }
        }
        found
    };
    // The boards the user cuts by hand from solid timber (Cut by hand), keyed the same way,
    // and the rough size over their finished one: along the length, then across.
    let manual_keys = self::supplied_keys(params["manual"].as_str().unwrap_or_default());
    let mut manual_used = vec![false; manual_keys.len()];
    let mut is_manual = |name: &str, material: &str, thickness: f64| {
        let keys = [
            crate::cost::key(material),
            crate::cost::key(&format!("{material} {thickness}")),
            crate::cost::key(name),
        ];
        let mut found = false;
        for (i, k) in manual_keys.iter().enumerate() {
            if keys.contains(k) {
                manual_used[i] = true;
                found = true;
            }
        }
        found
    };
    let over_length = millimetres("manual_length", 20.0, 200.0)?;
    let over_width = millimetres("manual_margin", 3.0, 20.0)?;
    // A board's note: notched for the toe kick, grooved for runners, or both.
    let noted = |name: &str, supplied: bool, manual: bool| {
        let has = |key: &str| (params[key].as_array().into_iter().flatten()).any(|n| n == name);
        let notes = [
            (has("_notched"), NOTCHED),
            (has("_grooved"), GROOVED),
            (has("_fingered"), FINGERED),
            (crate::base::is_block(name), "caster block"),
            (supplied, SUPPLIED),
            (manual, MANUAL),
        ];
        let notes: Vec<&str> = notes.iter().filter(|n| n.0).map(|n| n.1).collect();
        notes.join("; ")
    };
    // The bodies the list leaves out: the ones that are not Woodwork's own (#340). A design
    // with none of Woodwork's own bodies has no boards to list, but the bodies it left out
    // are named, so the reply is empty rather than a refusal. A design with no bodies at all
    // is refused.
    let others: Vec<&str> = (params["_left_out"].as_array().into_iter().flatten())
        .filter_map(|name| name.as_str())
        .collect();
    // A board's grain: `GRAINED` for ours, a guess by its material's name for the user's own
    // boards (`_theirs`, by name), board by board, so ours of the same material keep theirs.
    let theirs: Vec<&str> = (params["_theirs"].as_array().into_iter().flatten())
        .filter_map(|name| name.as_str())
        .collect();
    // The user's own lengths of timber (`Theirs::Bar`, by name): bought by the metre.
    let bars: Vec<&str> = (params["_bars"].as_array().into_iter().flatten())
        .filter_map(|name| name.as_str())
        .collect();
    if bodies.is_empty() && others.is_empty() {
        return Err("the design has no boards to list".into());
    }
    let size = |body: &Value| -> Result<[f64; 3], String> {
        let name = body["name"].as_str().unwrap_or("?");
        let mut size = [0.0; 3];
        for (i, s) in size.iter_mut().enumerate() {
            let max = body["bbox"]["max"][i].as_f64().ok_or("body without bbox")?;
            let min = body["bbox"]["min"][i].as_f64().ok_or("body without bbox")?;
            *s = local.get(name).map_or(max - min, |own| own[i]);
        }
        Ok(size)
    };
    // A cabinet's width axis: across its Side L. A turned board is measured in its own
    // component, whose X is the cabinet's width.
    // Along its Back first: a left corner's Side L is the return's end, across the back leg.
    let width_axis = |cabinet: &str, name: &str| -> Result<usize, String> {
        let find = |part: &str| {
            let part = format!("{cabinet} {part}");
            let found = bodies.iter().find(|b| b["name"] == part.as_str());
            found.filter(|_| !local.contains_key(name) && !local.contains_key(&part))
        };
        Ok(match (find("Back"), find("Side L")) {
            (Some(back), _) => {
                let s = size(back)?;
                usize::from(s[1] > s[0])
            }
            (None, Some(side)) => {
                let s = size(side)?;
                usize::from(s[1] < s[0])
            }
            _ => 0,
        })
    };
    // Key: thickness, length, width in tenths of a mm, material, the banded edges along the
    // length and along the width, whether it is notched, and whether it has a grain.
    type Key = (i64, i64, i64, String, u64, u64, String, bool);
    let mut rows: BTreeMap<Key, Vec<String>> = BTreeMap::new();
    let mm = |tenths: i64| tenths as f64 / 10.0;
    let mut supplied_names: Vec<String> = Vec::new();
    let mut corners: BTreeMap<String, [f64; 2]> = BTreeMap::new(); // L boards' open corners
    for &body in &bodies {
        let name = body["name"].as_str().unwrap_or("?").to_string();
        let tenths = size(body)?.map(|mm| (mm * 10.0).round() as i64);
        let material = body["material"].as_str().unwrap_or("").to_string();
        // A drawer box's front with no `Drawer <n> Front` is the front (integrated, #163).
        let front = format!("{} Front", name.strip_suffix(" Box front").unwrap_or(&name));
        let part = match name.ends_with(" Box front") && !bodies.iter().any(|b| b["name"] == *front)
        {
            true => &front,
            false => &name,
        };
        let (edges, grain) = match crate::select::owner(measure, &name) {
            Some(cabinet) => role(&part[cabinet.len() + 1..], width_axis(cabinet, &name)?),
            None => (Edges::None, None),
        };
        // Thinnest axis is the thickness; the length runs along the grain on a grained board,
        // else along the longest side.
        let mut axes = [0, 1, 2];
        axes.sort_by_key(|&i| tenths[i]);
        let (t, mut l, mut w) = (axes[0], axes[2], axes[1]);
        let grained = match theirs.contains(&name.as_str()) {
            true => crate::material::grained(&material),
            false => crate::material::GRAINED.contains(&material.as_str()),
        };
        if grained && grain == Some(w) {
            (l, w) = (w, l);
        }
        let (le, we) = match edges {
            Edges::None => (0, 0),
            _ if band == 0 => (0, 0),
            Edges::All => (2, 2),
            Edges::FrontTop => (1, 1),
            Edges::Front if grain == Some(w) => (0, 1),
            Edges::Front => (1, 0),
        };
        let corner = |i: usize| params["_corners"][name.as_str()][i].as_f64();
        if let (Some(cl), Some(cw)) = (corner(l), corner(w)) {
            corners.insert(name.clone(), [cl, cw]);
        }
        let supplied = is_supplied(&name, &material, mm(tenths[t]));
        // a board the user supplies is not cut at all, by hand or otherwise
        let manual = !supplied && is_manual(&name, &material, mm(tenths[t]));
        let key = (
            tenths[t],
            tenths[l],
            tenths[w],
            material,
            le,
            we,
            noted(&name, supplied, manual),
            grained,
        );
        rows.entry(key).or_default().push(name);
    }

    // A size as the list shows it: a number of mm, or inches as text.
    let shown = |tenths: i64| {
        if imperial {
            json!(inches(mm(tenths)))
        } else {
            json!(mm(tenths))
        }
    };
    // For the CSV: `702`, not JSON's `702.0`.
    let text = |v: &Value| {
        v.as_f64()
            .map_or_else(|| v.as_str().unwrap().into(), |n| n.to_string())
    };
    let quoted = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let units = if imperial { "in" } else { "mm" };
    let sized = if cut { "Cut" } else { "Finished" };
    let mut parts = Vec::new();
    let mut csv = format!(
        "Qty,{sized} length ({units}),{sized} width ({units}),Thickness ({units}),Material,Grain,Banding,Parts\n"
    );
    let mut area_m2 = 0.0;
    let mut stock: BTreeMap<(String, i64), f64> = BTreeMap::new(); // area per material and thickness
    let mut tape: BTreeMap<(String, i64), f64> = BTreeMap::new(); // banding in mm, the same
    type Laid = (crate::nesting::Part, String, usize); // a part, its name and its row
    let mut pieces: BTreeMap<(String, i64), Vec<Laid>> = BTreeMap::new(); // to lay out, the same
    let mut worktops = Vec::new();
    let mut timber = Vec::new();
    let mut manual = Vec::new(); // the rows cut by hand, with their rough size
    let mut rough: BTreeMap<(String, i64, i64), f64> = BTreeMap::new(); // their metres, per rough section
    let mut metres: BTreeMap<(String, i64, i64), f64> = BTreeMap::new(); // timber per material and section, in tenths of a mm
    let mut stock_pieces: BTreeMap<(String, i64), Vec<f64>> = BTreeMap::new(); // worktop lengths, mm
    let mut sheet_boards: Vec<(String, i64, usize)> = Vec::new(); // laid out: to check (`off_rules`)
    let stock_depth = params["_stock_depth"].as_f64().unwrap_or(610.0);
    // a bar's section: thin and narrow, and long for its width
    let bar_sized = |t: i64, l: i64, w: i64| {
        let (bt, bw) = (mm(t), mm(w));
        !(bt <= 50.0 && bw >= 2.0 * bt) && bw <= 150.0 && mm(l) >= 3.0 * bw
    };
    // the materials and thicknesses the design has boards in: a bar of one of them can be cut
    // from those boards' sheets, a bar of another thickness cannot
    let boards: std::collections::BTreeSet<(String, i64)> = (rows.iter())
        .filter(|((t, l, w, ..), names)| {
            !bar_sized(*t, *l, *w) || names.iter().any(|n| !bars.contains(&n.as_str()))
        })
        .map(|((t, _, _, material, ..), _)| (material.clone(), *t))
        .collect();
    for ((t, l, w, material, le, we, notch, grain), names) in &rows {
        let qty = names.len();
        let row_m2 = mm(*l) * mm(*w) * qty as f64 / 1e6;
        area_m2 += row_m2;
        let banded = (*le as f64 * mm(*l) + *we as f64 * mm(*w)) * qty as f64;
        if banded > 0.0 {
            *tape.entry((material.clone(), *t)).or_insert(0.0) += banded;
        }
        // Banding on the edges along the length takes from the width, and the other way round.
        let (cl, cw) = match cut {
            true => (l - *we as i64 * band, w - *le as i64 * band),
            false => (*l, *w),
        };
        let grain = *grain;
        let (row, one_m2) = (parts.len(), mm(*l) * mm(*w) / 1e6);
        // cut by hand: its row and its rough size, over the finished one, apart from the sheets
        if notch.contains(MANUAL) && !notch.contains(SUPPLIED) {
            let over = |v: f64| (v * 10.0).round() as i64;
            let (rl, rw, rt) = (
                l + over(over_length),
                w + over(over_width),
                t + over(over_width),
            );
            manual.push(
                json!({"row": row + 1, "qty": qty, "parts": names, "material": material,
                               "length": shown(*l), "width": shown(*w), "thickness": shown(*t),
                               "rough_length": shown(rl), "rough_width": shown(rw),
                               "rough_thickness": shown(rt)}),
            );
            *rough.entry((material.clone(), rt, rw)).or_insert(0.0) += mm(rl) * qty as f64 / 1000.0;
        }
        for name in names {
            // a board the user supplies is listed, not laid out nor bought
            if notch.contains(SUPPLIED) {
                supplied_names.push(name.clone());
                continue;
            }
            // cut by hand: listed apart (`manual`), not laid out nor bought to length
            if notch.contains(MANUAL) {
                continue;
            }
            // A worktop, or solid timber (a base's frame): bought to length. A worktop in a sheet
            // material is laid out on the sheets like a board (#295).
            let sheet = crate::material::SHEETS.contains(&material.as_str());
            // a bar of the user's goes by its name; a board that shares it (by `kind_of`'s
            // test) keeps to the sheets
            // a bar in a material given a sheet size (`sheets`) is cut from those sheets, when
            // the design has boards of its thickness in it
            let in_sheets = sizes.iter().any(|(n, _)| *n == crate::cost::key(material))
                && boards.contains(&(material.clone(), *t));
            let timbered = material == crate::material::TIMBER.0
                || (bar_sized(*t, *l, *w) && bars.contains(&name.as_str()) && !in_sheets);
            let bought = match worktop(name) {
                _ if timbered => Some(&mut timber),
                true if !sheet => Some(&mut worktops),
                _ => None,
            };
            if let Some(list) = bought {
                let mut piece = json!({"part": name, "material": material, "thickness": shown(*t),
                                       "length": shown(cl), "width": shown(cw)});
                // a base's caster block is a piece of its own size, not a length of a
                // section, so it stays out of the running metres
                if crate::base::is_block(name) {
                    piece["note"] = json!("caster block");
                } else if timbered {
                    *metres.entry((material.clone(), *t, *w)).or_insert(0.0) += mm(*l) / 1000.0;
                } else {
                    // a wing too; along the stock's length whichever side can lie that way
                    stock_pieces
                        .entry((material.clone(), *t))
                        .or_default()
                        .push(along_stock(mm(*l), mm(*w), stock_depth));
                }
                list.push(piece);
                continue;
            }
            *stock.entry((material.clone(), *t)).or_insert(0.0) += one_m2;
            let part = crate::nesting::Part {
                length: mm(cl),
                width: mm(cw),
                grain,
            };
            sheet_boards.push((material.clone(), *t, row + 1));
            let laid = pieces.entry((material.clone(), *t)).or_default();
            laid.push((part, name.clone(), row));
        }
        let (l, w, t) = (shown(cl), shown(cw), shown(*t));
        csv += &format!(
            "{qty},{},{},{},{},{},{},{}\n",
            text(&l),
            text(&w),
            text(&t),
            quoted(material),
            if grain { "yes" } else { "" },
            mark(*le, *we),
            quoted(&match notch.is_empty() {
                false => format!("{} ({notch})", names.join(", ")),
                true => names.join(", "),
            })
        );
        let mut part = json!({
            "qty": qty, "length": l, "width": w, "thickness": t,
            "material": material, "grain": grain,
            "banding": {"length": le, "width": we}, "parts": names,
        });
        if !notch.is_empty() {
            part["note"] = json!(notch);
        }
        parts.push(part);
    }
    let round = |v: f64| (v * 1000.0).round() / 1000.0;
    // The sheets to buy are those of the cutting layouts, in mm whatever the design's units.
    let tenth = |v: f64| (v * 10.0).round() / 10.0;
    let percent = |used: f64, sheets: usize, sheet: [f64; 2]| {
        tenth(used / (sheets as f64 * sheet[0] * sheet[1]) * 100.0)
    };
    let (mut sheets, mut layouts, mut oversize) = (Vec::new(), Vec::new(), Vec::new());
    for ((material, t), m2) in &stock {
        let sheet = sheet_of(material);
        let group = &pieces[&(material.clone(), *t)];
        let parts: Vec<crate::nesting::Part> = (group.iter()).map(|(p, ..)| *p).collect();
        let (laid, big) = crate::nesting::nest(&parts, sheet, kerf, trim);
        let area =
            |placed: &[crate::nesting::Placed]| placed.iter().map(|p| p.w * p.h).sum::<f64>();
        let used: f64 = laid.iter().map(|placed| area(placed)).sum();
        sheets.push(json!({
            "material": material, "thickness": shown(*t), "thickness_mm": mm(*t), "area_m2": round(*m2),
            "sheets": laid.len(), "yield_pct": if laid.is_empty() { 0.0 } else { percent(used, laid.len(), sheet) },
            "size_mm": sheet,
        }));
        for placed in &laid {
            let parts: Vec<Value> = (placed.iter())
                .map(|p| {
                    let (_, name, row) = &group[p.part];
                    let mut laid = json!({"part": name, "row": row, "x": tenth(p.x), "y": tenth(p.y), "w": tenth(p.w),
                           "h": tenth(p.h), "rotated": p.rotated});
                    // An L board's open corner, along x and y, at the part's far corner (the
                    // board turned or over to suit): drawn, not laid out on.
                    if let Some(&[cl, cw]) = corners.get(name) {
                        let (cx, cy) = if p.rotated { (cw, cl) } else { (cl, cw) };
                        laid["corner"] = json!([tenth(cx), tenth(cy)]);
                    }
                    laid
                })
                .collect();
            layouts.push(json!({
                "material": material, "thickness": mm(*t), "size": sheet,
                "yield_pct": percent(area(placed), 1, sheet), "parts": parts,
            }));
        }
        let room = [sheet[0] - 2.0 * trim, sheet[1] - 2.0 * trim];
        for i in big {
            let (p, name, _) = &group[i];
            let turned = p.grain && p.width <= room[0] && p.length <= room[1];
            let reason = match turned {
                true => "does not fit with its grain along the sheet",
                false => "bigger than the sheet less its trim",
            };
            oversize.push(
                json!({"part": name, "material": material, "thickness": mm(*t),
                                 "length": p.length, "width": p.width, "reason": reason}),
            );
        }
    }
    let feet = |m: f64| round(m / 0.3048);
    let banding: Vec<Value> = (tape.iter())
        .map(|((material, t), mm)| {
            let m = round(mm / 1000.0 * (1.0 + BANDING_WASTE));
            let mut total = json!({"material": material, "thickness": shown(*t), "metres": m});
            if imperial {
                total["feet"] = json!(feet(m));
            }
            total
        })
        .collect();
    if !banding.is_empty() {
        let length = if imperial { "Feet" } else { "Metres" };
        csv += &format!(
            "\nEdge banding {} mm,Thickness ({units}),{length} with 10 % waste\n",
            mm(band)
        );
        for total in &banding {
            let figure = if imperial {
                &total["feet"]
            } else {
                &total["metres"]
            };
            let material = total["material"].as_str().unwrap_or("");
            csv += &format!(
                "{},{},{}\n",
                quoted(material),
                text(&total["thickness"]),
                text(figure)
            );
        }
    }
    // Timber to buy: the metres of each section, as a timber yard sells it.
    let lengths: Vec<Value> = (metres.iter())
        .map(|((material, t, w), m)| {
            json!({"material": material, "section": format!("{} x {} mm", mm(*t), mm(*w)),
                   "thickness_mm": mm(*t), "width_mm": mm(*w), "metres": round(*m)})
        })
        .collect();
    if !lengths.is_empty() {
        csv += "\nTimber,Section,Metres\n";
        for total in &lengths {
            csv += &format!(
                "{},{},{}\n",
                quoted(total["material"].as_str().unwrap_or("")),
                total["section"].as_str().unwrap_or(""),
                text(&total["metres"])
            );
        }
    }
    // Worktop stock to buy: the pieces' lengths fitted into stock lengths (`_stock_length`, mm).
    let stock_length = params["_stock_length"].as_f64().unwrap_or(3000.0);
    let worktop_stock: Vec<Value> = (stock_pieces.iter())
        .map(|((material, t), lengths)| {
            json!({"material": material, "thickness_mm": mm(*t), "length_mm": stock_length,
                   "count": stock_count(lengths, stock_length, kerf)})
        })
        .collect();
    if !worktop_stock.is_empty() {
        csv += "
Worktop stock,Thickness (mm),Length (mm),Count
";
        for s in &worktop_stock {
            csv += &format!(
                "{},{},{},{}
",
                quoted(s["material"].as_str().unwrap_or("")),
                text(&s["thickness_mm"]),
                text(&s["length_mm"]),
                s["count"]
            );
        }
    }
    // The user's hollow bodies (`Theirs::Hollow`, by name): named, as the list cannot split them.
    let hollow: Vec<&str> = (params["_hollow"].as_array().into_iter().flatten())
        .filter_map(|name| name.as_str())
        .collect();
    // The user's bodies shaped like a part but with no material (`without_material`), by name.
    let no_material: Vec<&str> = (params["_no_material"].as_array().into_iter().flatten())
        .filter_map(|name| name.as_str())
        .collect();
    // The listed boards still under SolidCraft's default name (`Body1`, `Body1 (2)`): the label
    // and the cutting diagram name them, so a default name cannot be found in the shop.
    let unnamed: Vec<&str> = (bodies.iter())
        .filter_map(|b| b["name"].as_str())
        .filter(|name| default_name(name))
        .collect();
    // What the list does not lay out or cannot split heads the CSV, as it heads the PDF, so
    // that it is not missed.
    let mut head = String::new();
    if !oversize.is_empty() {
        head += "Not laid out,Material,Thickness (mm),Length (mm),Width (mm),Reason\n";
        for o in &oversize {
            head += &format!(
                "{},{},{},{},{},{}\n",
                quoted(o["part"].as_str().unwrap_or_default()),
                quoted(o["material"].as_str().unwrap_or_default()),
                text(&o["thickness"]),
                text(&o["length"]),
                text(&o["width"]),
                quoted(o["reason"].as_str().unwrap_or_default())
            );
        }
        head += "\n";
    }
    if !hollow.is_empty() {
        head += "Hollow bodies: draw them as separate parts\n";
        for name in &hollow {
            head += &format!("{}\n", quoted(name));
        }
        head += "\n";
    }
    let csv = head + &csv;
    // sheet sizes for a material none of the boards is in: most likely a misspelt name, unless
    // they are the default list, made for every design
    let materials: Vec<String> = rows.keys().map(|k| crate::cost::key(&k.3)).collect();
    let listed = params["sheets"] != DEFAULT_SHEETS;
    let unused: Vec<&str> = (sizes.iter())
        .map(|(name, _)| name.as_str())
        .filter(|name| listed && !materials.iter().any(|m| m == name))
        .collect();
    // Cut by hand: the rough metres per material and section, and the entries matching no board
    let manual_metres: Vec<Value> = (rough.iter())
        .map(|((material, t, w), m)| {
            json!({"material": material, "section": format!("{} x {} mm", mm(*t), mm(*w)),
                   "thickness": shown(*t), "width": shown(*w), "metres": round(*m),
                   "metres_with_waste": round(*m * 1.1)})
        })
        .collect();
    let unused_manual: Vec<&str> = (params["manual"].as_str().unwrap_or_default())
        .split([';', '\n'])
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .zip(&manual_used)
        .filter(|(_, used)| !**used)
        .map(|(e, _)| e)
        .collect();
    // Supplied entries that match no board: most likely a misspelt name
    let unused_supplied: Vec<&str> = (params["supplied"].as_str().unwrap_or_default())
        .split([';', '\n'])
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .zip(&supplied_used)
        .filter(|(_, used)| !**used)
        .map(|(e, _)| e)
        .collect();
    // Boards outside the shop's thicknesses (Woodwork settings' `thicknesses`; left empty, the
    // generic rule)
    let allowed = thicknesses(params["thicknesses"].as_str().unwrap_or_default())?;
    let off_rules: Vec<Value> = (off_rules(&sheet_boards, &allowed).into_iter())
        .map(|(material, t, rows, pieces, reason, list)| {
            let names: Vec<&str> = (rows.iter())
                .filter_map(|r| parts.get(r - 1))
                .flat_map(|p| p["parts"].as_array().into_iter().flatten())
                .filter_map(Value::as_str)
                .collect();
            json!({"material": material, "thickness": shown(t), "rows": rows, "pieces": pieces,
                   "parts": names, "reason": reason, "allowed_mm": list})
        })
        .collect();
    let mut list = json!({
        "units": units,
        "worktop_stock": worktop_stock,
        "timber": timber,
        "timber_metres": lengths,
        "size": if cut { "cut" } else { "finished" },
        "banding_mm": mm(band),
        "sheets": sheets,
        "sheet_mm": sheet,
        "kerf_mm": kerf,
        "trim_mm": trim,
        "layout_units": "mm",
        "layouts": layouts,
        "oversize": oversize,
        "hollow": hollow,
        "no_material": no_material,
        "supplied": supplied_names,
        "unused_supplied": unused_supplied,
        "manual": manual,
        "manual_metres": manual_metres,
        "manual_mm": [over_length, over_width],
        "unused_manual": unused_manual,
        "unnamed": unnamed,
        "unused_sheet_sizes": unused,
        "off_rules": off_rules,
        "worktops": worktops,
        "banding": banding,
        "parts": parts,
        "boards": bodies.len(),
        "area_m2": round(area_m2),
        "csv": csv,
    });
    if imperial {
        list["area_ft2"] = json!(round(area_m2 * 10.7639));
    }
    // The bodies the list left out are named, so that nothing disappears without notice
    // (#340): a body the user added is not one of ours.
    list["left_out"] = json!(others);
    // Each part of the message has its share, under the app's 1024 bytes a log line all told:
    // the parts with no material first, then the hollow bodies, what is too big, the sheet sizes
    // unused, the listed parts still under the app's default name, and the other bodies left
    // out.
    let mut said = Vec::new();
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    if !no_material.is_empty() {
        said.push(format!(
            "{} with no material, not in the cut list: give the real boards among them a material (Woodwork Material) to list them: {}",
            plural(no_material.len(), "part", "parts"),
            crate::some_names(&no_material, 200)
        ));
    }
    if !hollow.is_empty() {
        said.push(format!(
            "{} not split into parts, draw them as separate boards or bars: {}",
            plural(hollow.len(), "hollow body", "hollow bodies"),
            crate::some_names(&hollow, 200)
        ));
    }
    if !oversize.is_empty() {
        let big: Vec<&str> = oversize.iter().filter_map(|o| o["part"].as_str()).collect();
        said.push(format!(
            "{} not laid out, too big for the sheet: {}",
            plural(big.len(), "part", "parts"),
            crate::some_names(&big, 120)
        ));
    }
    if !supplied_names.is_empty() {
        let names: Vec<&str> = supplied_names.iter().map(String::as_str).collect();
        said.push(format!(
            "{} supplied by you, listed but not laid out nor bought: {}",
            plural(names.len(), "part", "parts"),
            crate::some_names(&names, 120)
        ));
    }
    let by_hand: Vec<&str> = (manual.iter())
        .flat_map(|m| m["parts"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    if !by_hand.is_empty() {
        said.push(format!(
            "{} cut by hand from solid timber, listed apart with their rough size: {}",
            plural(by_hand.len(), "part", "parts"),
            crate::some_names(&by_hand, 120)
        ));
    }
    if !unused_manual.is_empty() {
        said.push(format!(
            "cut by hand entries matching no board: {}",
            crate::some_names(&unused_manual, 80)
        ));
    }
    if !unused_supplied.is_empty() {
        said.push(format!(
            "supplied entries matching no board: {}",
            crate::some_names(&unused_supplied, 80)
        ));
    }
    if !unused.is_empty() {
        said.push(format!(
            "sheet sizes for no material of the boards: {}",
            crate::some_names(&unused, 80)
        ));
    }
    if !off_rules.is_empty() {
        let off: Vec<String> = (off_rules.iter())
            .map(|o| {
                let t = match &o["thickness"] {
                    Value::Number(n) => format!("{} {units}", n.as_f64().unwrap_or_default()),
                    t => t.as_str().unwrap_or_default().to_string(),
                };
                format!("{} {t}", o["material"].as_str().unwrap_or_default())
            })
            .collect();
        let off: Vec<&str> = off.iter().map(String::as_str).collect();
        said.push(format!(
            "boards outside the shop's thicknesses, to check (off_rules): {}",
            crate::some_names(&off, 120)
        ));
    }
    if !unnamed.is_empty() {
        said.push(format!(
            "{} under a default name, rename them (body.rename): {}",
            plural(unnamed.len(), "part", "parts"),
            crate::some_names(&unnamed, 80)
        ));
    }
    // the parts with no material are already named above
    let rest: Vec<&str> = (others.iter().copied())
        .filter(|name| !no_material.contains(name))
        .collect();
    if !rest.is_empty() {
        said.push(format!(
            "{} left out of the cut list: {}",
            plural(rest.len(), "body", "bodies"),
            crate::some_names(&rest, 300)
        ));
    }
    if !said.is_empty() {
        list["message"] = json!(said.join(". "));
    }
    Ok(list)
}

#[cfg(test)]
mod tests;
