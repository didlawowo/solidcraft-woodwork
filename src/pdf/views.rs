//! The two pages that open a PDF cut list: the whole piece of furniture seen from two corners
//! and in three flat views with its overall sizes, then exploded with every board numbered by
//! its row in the list, so that the list reads against the drawing.
//!
//! The boards are drawn as their boxes in the design (`inspect.measure`'s `bbox`, world mm),
//! filled and outlined, the farthest first so that the nearer ones hide them. A board standing
//! at an angle (an open door) is drawn as the box around it, square to the axes.

use super::{escaped, width, wrap, GREY, H, INK, M, W};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;

/// A board as the views draw it: its box in world mm and its number in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Board {
    lo: [f64; 3],
    hi: [f64; 3],
    num: Option<usize>,
    /// in a drawer (`<Cabinet> Drawer <n> …`): pulled out in the exploded view
    drawer: bool,
}

/// Where a view looks from: `toward` points from the model to the eye, `right` and `up` are the
/// page's axes.
struct Camera {
    toward: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
}

const S2: f64 = std::f64::consts::SQRT_2;
const S3: f64 = 1.732_050_807_568_877_2;
const S6: f64 = 2.449_489_742_783_178;

/// From the front, left and above: the front of the furniture (-Y) faces down and left.
const FRONT_LEFT: Camera = Camera {
    toward: [-1.0 / S3, -1.0 / S3, 1.0 / S3],
    right: [1.0 / S2, -1.0 / S2, 0.0],
    up: [1.0 / S6, 1.0 / S6, 2.0 / S6],
};
/// From the back, right and above.
const BACK_RIGHT: Camera = Camera {
    toward: [1.0 / S3, 1.0 / S3, 1.0 / S3],
    right: [-1.0 / S2, 1.0 / S2, 0.0],
    up: [-1.0 / S6, -1.0 / S6, 2.0 / S6],
};
const FRONT: Camera = Camera {
    toward: [0.0, -1.0, 0.0],
    right: [1.0, 0.0, 0.0],
    up: [0.0, 0.0, 1.0],
};
/// From the left: the front is on the right.
const LEFT: Camera = Camera {
    toward: [-1.0, 0.0, 0.0],
    right: [0.0, -1.0, 0.0],
    up: [0.0, 0.0, 1.0],
};
const TOP: Camera = Camera {
    toward: [0.0, 0.0, 1.0],
    right: [1.0, 0.0, 0.0],
    up: [0.0, 1.0, 0.0],
};

/// A face's colour by the axis it faces: the sides, the front and back, the tops. Light wood.
const WOOD: [[f64; 3]; 3] = [[0.83, 0.73, 0.58], [0.90, 0.82, 0.68], [0.96, 0.92, 0.84]];

/// How far apart the exploded view sets the boards: each one's centre moves away from the
/// whole's by this share of its distance, its size kept, so boards that touched no longer do.
const EXPLODE: f64 = 0.55;

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A page rectangle: left, bottom, width, height.
#[derive(Clone, Copy)]
struct Frame(f64, f64, f64, f64);

/// The boards of `list["_views"]` (name, `min` and `max` in world mm), numbered by the row of
/// `list["parts"]` that names them; a body with no size is skipped.
fn boards(list: &Value) -> Vec<Board> {
    let none = vec![];
    let mut nums: HashMap<&str, usize> = HashMap::new();
    for (i, row) in list["parts"].as_array().unwrap_or(&none).iter().enumerate() {
        for name in row["parts"].as_array().unwrap_or(&none) {
            if let Some(name) = name.as_str() {
                nums.entry(name).or_insert(i + 1);
            }
        }
    }
    let point =
        |v: &Value| -> Option<[f64; 3]> { Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]) };
    (list["_views"].as_array().unwrap_or(&none).iter())
        .filter_map(|b| {
            let (lo, hi) = (point(&b["min"])?, point(&b["max"])?);
            let name = b["name"].as_str().unwrap_or_default();
            let num = nums.get(name).copied();
            let drawer = name.contains(" Drawer ");
            Some(Board {
                lo,
                hi,
                num,
                drawer,
            })
        })
        .collect()
}

/// The overall box of `boards`.
fn extent(boards: &[Board]) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for b in boards {
        for i in 0..3 {
            lo[i] = lo[i].min(b.lo[i]);
            hi[i] = hi[i].max(b.hi[i]);
        }
    }
    (lo, hi)
}

/// The boards moved apart for the exploded view (`EXPLODE`), the drawers pulled out of the
/// front by the furniture's depth, so that their boxes are not hidden behind their fronts.
fn exploded(boards: &[Board]) -> Vec<Board> {
    let (lo, hi) = extent(boards);
    let mid = [0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0);
    let out = hi[1] - lo[1];
    (boards.iter())
        .map(|b| {
            let mut shift = [0, 1, 2].map(|i| ((b.lo[i] + b.hi[i]) / 2.0 - mid[i]) * EXPLODE);
            if b.drawer {
                shift[1] -= out;
            }
            Board {
                lo: [0, 1, 2].map(|i| b.lo[i] + shift[i]),
                hi: [0, 1, 2].map(|i| b.hi[i] + shift[i]),
                num: b.num,
                drawer: b.drawer,
            }
        })
        .collect()
}

fn corners(b: &Board) -> [[f64; 3]; 8] {
    std::array::from_fn(|k| [0, 1, 2].map(|i| if k >> i & 1 == 1 { b.hi[i] } else { b.lo[i] }))
}

/// The page box of `boards` seen by `cam`, unscaled: left, bottom, right, top.
fn bounds(boards: &[Board], cam: &Camera) -> [f64; 4] {
    let mut r = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in boards.iter().flat_map(corners) {
        let (u, v) = (dot(p, cam.right), dot(p, cam.up));
        r = [r[0].min(u), r[1].min(v), r[2].max(u), r[3].max(v)];
    }
    r
}

/// The scale that fits `bounds` in `frame`.
fn fit(bounds: [f64; 4], frame: Frame) -> f64 {
    let (w, h) = (bounds[2] - bounds[0], bounds[3] - bounds[1]);
    match w > 0.0 && h > 0.0 {
        true => (frame.2 / w).min(frame.3 / h),
        false => 1.0,
    }
}

/// The order to draw `boards` in for `cam`, the farthest first. A board that lies wholly on the
/// eye's side of another along an axis the view looks along can never be hidden by it, so it
/// comes after; boards that overlap on the page with no such axis (their boxes cross) go by
/// their centres' depth, as does a ring of boards that each hide the next.
fn order(boards: &[Board], cam: &Camera) -> Vec<usize> {
    const EPS: f64 = 0.05;
    let n = boards.len();
    let rects: Vec<[f64; 4]> = (boards.iter())
        .map(|b| bounds(std::slice::from_ref(b), cam))
        .collect();
    let depth: Vec<f64> = (boards.iter())
        .map(|b| dot([0, 1, 2].map(|i| (b.lo[i] + b.hi[i]) / 2.0), cam.toward))
        .collect();
    let mut after: Vec<Vec<usize>> = vec![Vec::new(); n]; // after[i]: drawn once i is
    let mut waiting = vec![0usize; n];
    for i in 0..n {
        for j in i + 1..n {
            let (a, b) = (rects[i], rects[j]);
            if a[2] <= b[0] + EPS || b[2] <= a[0] + EPS || a[3] <= b[1] + EPS || b[3] <= a[1] + EPS
            {
                continue; // apart on the page
            }
            let near = (0..3)
                .filter(|&k| cam.toward[k].abs() > 1e-9)
                .find_map(|k| {
                    let eye = cam.toward[k] > 0.0;
                    if boards[i].hi[k] <= boards[j].lo[k] + EPS {
                        Some(if eye { j } else { i })
                    } else if boards[j].hi[k] <= boards[i].lo[k] + EPS {
                        Some(if eye { i } else { j })
                    } else {
                        None
                    }
                });
            if let Some(near) = near {
                let far = if near == i { j } else { i };
                after[far].push(near);
                waiting[near] += 1;
            }
        }
    }
    let mut done = vec![false; n];
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let farthest = |free: bool| {
            (0..n)
                .filter(|&i| !done[i] && (!free || waiting[i] == 0))
                .min_by(|&a, &b| depth[a].total_cmp(&depth[b]))
        };
        let Some(next) = farthest(true).or_else(|| farthest(false)) else {
            break;
        };
        done[next] = true;
        out.push(next);
        for &k in &after[next] {
            waiting[k] = waiting[k].saturating_sub(1);
        }
    }
    out
}

/// A drawing of `boards` seen by `cam`, its page box centred in `frame` at `scale`.
struct Drawn {
    ops: Vec<u8>,
    /// each numbered board's centre on the page, with its number, in the order drawn
    centres: Vec<(f64, f64, usize)>,
}

fn draw(boards: &[Board], cam: &Camera, frame: Frame, scale: f64) -> Drawn {
    let all = bounds(boards, cam);
    let (cx, cy) = ((all[0] + all[2]) / 2.0, (all[1] + all[3]) / 2.0);
    let (fx, fy) = (frame.0 + frame.2 / 2.0, frame.1 + frame.3 / 2.0);
    let page = |p: [f64; 3]| {
        (
            fx + (dot(p, cam.right) - cx) * scale,
            fy + (dot(p, cam.up) - cy) * scale,
        )
    };
    let mut drawn = Drawn {
        ops: b"0.22 G 0.45 w 1 j\n".to_vec(),
        centres: Vec::new(),
    };
    for i in order(boards, cam) {
        let b = &boards[i];
        for axis in 0..3 {
            let side = cam.toward[axis];
            if side.abs() < 1e-9 {
                continue;
            }
            // the face on the eye's side, its corners in order round it
            let at = if side > 0.0 { b.hi[axis] } else { b.lo[axis] };
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let quad = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, c)| {
                let mut p = [0.0; 3];
                p[axis] = at;
                p[u] = if a == 1 { b.hi[u] } else { b.lo[u] };
                p[v] = if c == 1 { b.hi[v] } else { b.lo[v] };
                page(p)
            });
            let [r, g, bl] = WOOD[axis];
            let _ = write!(drawn.ops, "{r} {g} {bl} rg ");
            for (k, (x, y)) in quad.iter().enumerate() {
                let op = if k == 0 { "m" } else { "l" };
                let _ = write!(drawn.ops, "{x:.2} {y:.2} {op} ");
            }
            drawn.ops.extend_from_slice(b"h B\n");
        }
        if let Some(num) = b.num {
            let (x, y) = page([0, 1, 2].map(|i| (b.lo[i] + b.hi[i]) / 2.0));
            drawn.centres.push((x, y, num));
        }
    }
    drawn
}

/// Text in WinAnsi at `x`, `y`, turned a quarter to read upwards when `up`.
fn label(x: f64, y: f64, size: f64, bold: bool, grey: f64, text: &str, up: bool) -> Vec<u8> {
    let font = if bold { 2 } else { 1 };
    let at = match up {
        true => format!("0 1 -1 0 {x:.1} {y:.1} Tm"),
        false => format!("{x:.1} {y:.1} Td"),
    };
    let mut ops = format!("BT /F{font} {size} Tf {grey} g {at} (").into_bytes();
    ops.extend(escaped(text));
    ops.extend_from_slice(b") Tj ET\n");
    ops
}

/// A length as the list shows it: mm to the unit, or inches as text.
fn length(mm: f64, imperial: bool) -> String {
    match imperial {
        true => format!("{} in", crate::cutlist::inches(mm)),
        false => format!("{}", (mm * 10.0).round() / 10.0).replace('.', ","),
    }
}

/// A dimension line from `a` to `b` (page points) with its ticks and `text`: under the drawing
/// when it runs across the page, left of it when it runs up.
fn dimension(ops: &mut Vec<u8>, a: (f64, f64), b: (f64, f64), text: &str) {
    let across = (a.1 - b.1).abs() < 1e-6;
    let _ = writeln!(
        ops,
        "{GREY} G 0.5 w {:.2} {:.2} m {:.2} {:.2} l S",
        a.0, a.1, b.0, b.1
    );
    for p in [a, b] {
        let (dx, dy) = if across { (0.0, 3.0) } else { (3.0, 0.0) };
        let _ = writeln!(
            ops,
            "{:.2} {:.2} m {:.2} {:.2} l S",
            p.0 - dx,
            p.1 - dy,
            p.0 + dx,
            p.1 + dy
        );
    }
    let w = width(text, 7.5);
    ops.extend(match across {
        true => label(
            (a.0 + b.0 - w) / 2.0,
            a.1 - 10.0,
            7.5,
            false,
            INK,
            text,
            false,
        ),
        false => label(
            a.0 - 3.5,
            (a.1 + b.1 - w) / 2.0,
            7.5,
            false,
            INK,
            text,
            true,
        ),
    });
}

/// The rule and title at the head of a view page, as the list's first page has them.
fn head(ops: &mut Vec<u8>, title: &str, note: &str) {
    let _ = writeln!(
        ops,
        "0.55 0.38 0.22 RG 2.5 w {M} {} m {} {} l S",
        H - M,
        M + 72.0,
        H - M
    );
    ops.extend(label(M, H - M - 34.0, 20.0, true, INK, title, false));
    for (k, line) in wrap(note, 9.0, W - 2.0 * M).iter().enumerate() {
        let y = H - M - 50.0 - 11.0 * k as f64;
        ops.extend(label(M, y, 9.0, false, GREY, line, false));
    }
}

/// A view's name, centred under `frame`.
fn caption(ops: &mut Vec<u8>, frame: Frame, text: &str) {
    let x = frame.0 + (frame.2 - width(text, 8.5) * 1.06) / 2.0;
    ops.extend(label(x, frame.1 - 14.0, 8.5, true, GREY, text, false));
}

/// Page 1: two corners above; below, drawn to one scale as a plan in European projection, the
/// front, the left side on its right and the top under it, with the overall sizes.
fn overview(boards: &[Board], title: &str, imperial: bool) -> Vec<u8> {
    let (lo, hi) = extent(boards);
    let size = |i: usize| length(hi[i] - lo[i], imperial);
    let unit = if imperial { "" } else { " mm" };
    let mut ops = Vec::new();
    head(
        &mut ops,
        &format!("{title} — Vue d'ensemble"),
        &format!(
            "Hors tout : largeur {} × profondeur {} × hauteur {}{unit}. Les numéros des pièces sont \
             sur la vue éclatée, page suivante.",
            size(0),
            size(1),
            size(2)
        ),
    );
    let gap = 16.0;
    let half = (W - 2.0 * M - gap) / 2.0;
    for (k, (cam, name)) in [
        (&FRONT_LEFT, "Avant gauche"),
        (&BACK_RIGHT, "Arrière droite"),
    ]
    .into_iter()
    .enumerate()
    {
        let frame = Frame(M + k as f64 * (half + gap), 440.0, half, 290.0);
        let scale = fit(bounds(boards, cam), frame);
        ops.extend(draw(boards, cam, frame, scale).ops);
        caption(&mut ops, frame, name);
    }
    // the plan: room left of each view for its height, under it for its width and name
    let [x, y, z] = [0, 1, 2].map(|i| (hi[i] - lo[i]).max(1.0));
    let (side, under, between) = (24.0, 34.0, 30.0);
    let (left, bottom, top) = (M + side, M + under, 400.0);
    let scale = ((W - M - left - between - side) / (x + y)).min((top - bottom - under) / (z + y));
    let (fw, depth, fh) = (x * scale, y * scale, z * scale);
    let row = bottom + depth + under;
    let views = [
        (&FRONT, "Face", Frame(left, row, fw, fh), (0, 2)),
        (
            &LEFT,
            "Côté gauche",
            Frame(left + fw + between + side, row, depth, fh),
            (1, 2),
        ),
        (&TOP, "Dessus", Frame(left, bottom, fw, depth), (0, 1)),
    ];
    for (cam, name, frame, (across, up)) in views {
        ops.extend(draw(boards, cam, frame, scale).ops);
        let (x0, y0) = (frame.0, frame.1);
        let (x1, y1) = (x0 + frame.2, y0 + frame.3);
        dimension(&mut ops, (x0, y0 - 8.0), (x1, y0 - 8.0), &size(across));
        dimension(&mut ops, (x0 - 8.0, y0), (x0 - 8.0, y1), &size(up));
        caption(&mut ops, Frame(x0, y0 - 14.0, frame.2, 0.0), name);
    }
    ops
}

/// A disc of radius `r` round `x`, `y`, white with a dark rim.
fn disc(ops: &mut Vec<u8>, x: f64, y: f64, r: f64) {
    let k = r * 0.552_284_75; // a quarter circle as a Bézier curve
    let _ = writeln!(
        ops,
        "1 g {INK} G 0.6 w {:.2} {y:.2} m \
         {:.2} {:.2} {:.2} {:.2} {x:.2} {:.2} c \
         {:.2} {:.2} {:.2} {:.2} {:.2} {y:.2} c \
         {:.2} {:.2} {:.2} {:.2} {x:.2} {:.2} c \
         {:.2} {:.2} {:.2} {:.2} {:.2} {y:.2} c B",
        x + r,
        x + r,
        y + k,
        x + k,
        y + r,
        y + r,
        x - k,
        y + r,
        x - r,
        y + k,
        x - r,
        x - r,
        y - k,
        x - k,
        y - r,
        y - r,
        x + k,
        y - r,
        x + r,
        y - k,
        x + r,
    );
}

/// Page 2: the boards moved apart, each with its number in a disc; a disc that would cover
/// another moves aside on a short leader.
fn exploded_page(boards: &[Board], title: &str) -> Vec<u8> {
    let parts = exploded(boards);
    let mut ops = Vec::new();
    head(
        &mut ops,
        &format!("{title} — Vue éclatée"),
        "Chaque pièce porte le numéro de sa ligne dans la liste de débit (colonne N°) : les pièces \
         identiques partagent le même.",
    );
    let frame = Frame(M + 10.0, M + 20.0, W - 2.0 * M - 20.0, H - 2.0 * M - 100.0);
    let scale = fit(bounds(&parts, &FRONT_LEFT), frame);
    let drawn = draw(&parts, &FRONT_LEFT, frame, scale);
    ops.extend(drawn.ops);
    let mut placed: Vec<(f64, f64, f64)> = Vec::new();
    for (x, y, num) in drawn.centres {
        let text = num.to_string();
        let r = (width(&text, 7.5) / 2.0 + 3.0).max(6.0);
        let free = |px: f64, py: f64| {
            (placed.iter()).all(|&(qx, qy, qr)| (px - qx).hypot(py - qy) > r + qr + 1.0)
        };
        let mut at = (x, y);
        'search: for ring in [0.0, 18.0, 32.0, 46.0] {
            for step in 0..8 {
                let a = step as f64 * std::f64::consts::FRAC_PI_4 + std::f64::consts::FRAC_PI_8;
                let p = (x + ring * a.cos(), y + ring * a.sin());
                if free(p.0, p.1) {
                    at = p;
                    break 'search;
                }
                if ring == 0.0 {
                    break;
                }
            }
        }
        if (at.0 - x).hypot(at.1 - y) > 0.5 {
            let _ = writeln!(
                ops,
                "{INK} G 0.4 w {x:.2} {y:.2} m {:.2} {:.2} l S {INK} g {:.2} {:.2} 1.2 1.2 re f",
                at.0,
                at.1,
                x - 0.6,
                y - 0.6
            );
        }
        disc(&mut ops, at.0, at.1, r);
        let x = at.0 - width(&text, 7.5) * 0.53;
        ops.extend(label(x, at.1 - 2.7, 7.5, true, INK, &text, false));
        placed.push((at.0, at.1, r));
    }
    ops
}

/// The view pages for `list`, none when it carries no boards to draw (`_views`).
pub(crate) fn pages(list: &Value, title: &str) -> Vec<Vec<u8>> {
    let boards = boards(list);
    if boards.is_empty() {
        return Vec::new();
    }
    let imperial = list["units"] == "in";
    vec![
        overview(&boards, title, imperial),
        exploded_page(&boards, title),
    ]
}

/// The boards the views draw, as `cutlist`'s entry hands them on in `_views`: each listed body's
/// name and box.
pub fn of(bodies: &Value) -> Value {
    let all = bodies.as_array().into_iter().flatten();
    json!(all
        .filter(|b| b["bbox"]["min"].is_array() && b["bbox"]["max"].is_array())
        .map(|b| json!({"name": b["name"], "min": b["bbox"]["min"], "max": b["bbox"]["max"]}))
        .collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(lo: [f64; 3], hi: [f64; 3], drawer: bool) -> Board {
        let num = None;
        Board {
            lo,
            hi,
            num,
            drawer,
        }
    }

    #[test]
    fn the_nearer_board_is_drawn_over_the_farther() {
        // a door at the front and the back behind it, overlapping on the page
        let door = board([0.0, -20.0, 0.0], [600.0, -2.0, 700.0], false);
        let back = board([0.0, 500.0, 0.0], [600.0, 518.0, 700.0], false);
        assert_eq!(order(&[door, back], &FRONT_LEFT), [1, 0]);
        assert_eq!(order(&[door, back], &FRONT), [1, 0]);
        assert_eq!(order(&[back, door], &BACK_RIGHT), [1, 0]);
        // a shelf over the bottom, seen from above: the bottom first
        let bottom = board([0.0, 0.0, 0.0], [600.0, 500.0, 18.0], false);
        let shelf = board([0.0, 0.0, 300.0], [600.0, 500.0, 318.0], false);
        assert_eq!(order(&[shelf, bottom], &TOP), [1, 0]);
    }

    #[test]
    fn exploding_parts_boards_keeps_their_sizes_and_pulls_drawers_out() {
        let left = board([0.0, 0.0, 0.0], [18.0, 500.0, 700.0], false);
        let right = board([18.0, 0.0, 0.0], [36.0, 500.0, 700.0], false);
        let drawer = board([0.0, 0.0, 0.0], [36.0, 500.0, 100.0], true);
        let moved = exploded(&[left, right, drawer]);
        assert!(moved[1].lo[0] - moved[0].hi[0] > 5.0, "{moved:?}");
        for (was, now) in [left, right, drawer].iter().zip(&moved) {
            for i in 0..3 {
                assert!(((now.hi[i] - now.lo[i]) - (was.hi[i] - was.lo[i])).abs() < 1e-9);
            }
        }
        // out of the front by the whole depth, plus the spread
        assert!(moved[2].hi[1] <= drawer.hi[1] - 500.0, "{moved:?}");
        assert!(moved[0].hi[1] > 0.0);
    }
}
