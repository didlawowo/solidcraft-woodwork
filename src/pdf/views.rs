//! The two pages that open a PDF cut list: the whole piece of furniture seen from two corners
//! and in three flat views with its overall sizes, then exploded with every board numbered by
//! its row in the list, so that the list reads against the drawing.
//!
//! The boards are drawn as their boxes in the design (`inspect.measure`'s `bbox`, world mm),
//! filled and outlined, the farthest first so that the nearer ones hide them. A board drawn at
//! an angle (a door drawn open) is shown closed against the furniture (`closed`), and page 1
//! says which.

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
    /// its row's table in the list (material and thickness, `super::groups`): its colour in
    /// the exploded view
    tint: Option<usize>,
    /// a board at an angle (a door drawn open): the directions its box's x, y and z take, the
    /// box `lo`..`hi` turned about its centre
    axes: Option<[[f64; 3]; 3]>,
    /// its place in the list's `_views`, whose name says which assembly it is in
    view: usize,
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

/// From the front, left and above: the front of the furniture (-Y) faces down and right.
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

/// The exploded view's colours, one a table of the list (material and thickness), on the faces
/// seen from above: light, apart in hue, so that they print and the numbers stay readable.
const TINTS: [[f64; 3]; 8] = [
    [0.96, 0.88, 0.70],
    [0.72, 0.84, 0.96],
    [0.76, 0.91, 0.74],
    [0.97, 0.76, 0.72],
    [0.85, 0.78, 0.95],
    [0.99, 0.92, 0.52],
    [0.72, 0.92, 0.91],
    [0.88, 0.88, 0.88],
];

/// How much darker a tinted face is by the axis it faces: the sides, the front and back, the tops.
const SHADE: [f64; 3] = [0.84, 0.92, 1.0];

/// The colour of table `k` of the list.
pub(crate) fn tint(k: usize) -> [f64; 3] {
    TINTS[k % TINTS.len()]
}

/// How far apart the exploded view sets the boards: each one's centre moves away from the
/// whole's by this share of its distance, its size kept, so boards that touched no longer do.
const EXPLODE: f64 = 0.85;

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A page rectangle: left, bottom, width, height.
#[derive(Clone, Copy)]
struct Frame(f64, f64, f64, f64);

/// The three sizes of a box, smallest first.
fn sorted(mut sizes: [f64; 3]) -> [f64; 3] {
    sizes.sort_by(f64::total_cmp);
    sizes
}

/// Whether `name` is a drawer's board, `<Cabinet> Drawer <n> …`: a cabinet named `Tall Drawer`
/// is not one.
fn in_drawer(name: &str) -> bool {
    (name.match_indices("Drawer ")).any(|(at, word)| {
        let rest = &name[at + word.len()..];
        name[..at].ends_with(' ') && rest.starts_with(|c: char| c.is_ascii_digit())
    })
}

/// The boards of `list["_views"]` (name, `min` and `max` in world mm), numbered by the row of
/// `list["parts"]` that names them; a body with no size is skipped. A name on several rows (two
/// bodies of yours named alike, of other sizes) takes the row whose sizes are nearest its box's.
fn boards(list: &Value) -> Vec<Board> {
    let none = vec![];
    // each name's rows, with the row's sizes sorted
    type Rows = Vec<(usize, Option<[f64; 3]>)>;
    let mut rows: HashMap<&str, Rows> = HashMap::new();
    for (i, row) in list["parts"].as_array().unwrap_or(&none).iter().enumerate() {
        let size = |key: &str| row[key].as_f64();
        let sizes = (|| {
            Some(sorted([
                size("length")?,
                size("width")?,
                size("thickness")?,
            ]))
        })();
        for name in row["parts"].as_array().unwrap_or(&none) {
            if let Some(name) = name.as_str() {
                let seen = rows.entry(name).or_default();
                if seen.last().is_none_or(|&(at, _)| at != i + 1) {
                    seen.push((i + 1, sizes));
                }
            }
        }
    }
    let number = |name: &str, lo: [f64; 3], hi: [f64; 3]| {
        let found = rows.get(name)?;
        let boxed = sorted([0, 1, 2].map(|i| hi[i] - lo[i]));
        let off = |sizes: &Option<[f64; 3]>| match sizes {
            Some(s) => (0..3).map(|i| (s[i] - boxed[i]).abs()).sum::<f64>(),
            None => f64::INFINITY,
        };
        (found.iter())
            .min_by(|a, b| off(&a.1).total_cmp(&off(&b.1)))
            .map(|&(num, _)| num)
    };
    // each row's table, by its number
    let parts = list["parts"].as_array().unwrap_or(&none);
    let groups = super::groups(parts);
    let tables: HashMap<usize, usize> = (parts.iter().enumerate())
        .filter_map(|(i, p)| {
            let same =
                |g: &&Value| g["material"] == p["material"] && g["thickness"] == p["thickness"];
            Some((i + 1, groups.iter().position(same)?))
        })
        .collect();
    let point =
        |v: &Value| -> Option<[f64; 3]> { Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]) };
    (list["_views"].as_array().unwrap_or(&none).iter())
        .enumerate()
        .filter_map(|(view, b)| {
            let (lo, hi) = (point(&b["min"])?, point(&b["max"])?);
            let name = b["name"].as_str().unwrap_or_default();
            let num = number(name, lo, hi);
            let drawer = in_drawer(name);
            let tint = num.and_then(|n| tables.get(&n).copied());
            let axes = (|| {
                let a = b["axes"].as_array()?;
                Some([point(a.first()?)?, point(a.get(1)?)?, point(a.get(2)?)?])
            })();
            Some(Board {
                lo,
                hi,
                num,
                drawer,
                tint,
                axes,
                view,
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

/// The boards moved apart for the exploded view (`EXPLODE`), the drawers (front and box) pulled
/// out of the front by the furniture's depth, so that their boards are not hidden in the cabinet.
/// `boards` moved apart by `factor` (`EXPLODE` on the whole), the drawers pulled out.
fn exploded(boards: &[Board], factor: f64) -> Vec<Board> {
    let (lo, hi) = extent(boards);
    let mid = [0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0);
    let out = hi[1] - lo[1];
    (boards.iter())
        .map(|b| {
            let mut shift = [0, 1, 2].map(|i| ((b.lo[i] + b.hi[i]) / 2.0 - mid[i]) * factor);
            if b.drawer {
                shift[1] -= out;
            }
            Board {
                lo: [0, 1, 2].map(|i| b.lo[i] + shift[i]),
                hi: [0, 1, 2].map(|i| b.hi[i] + shift[i]),
                ..*b
            }
        })
        .collect()
}

/// How an assembly's page sets its boards apart: their centres this share further from its
/// middle, so that it still reads as built, ...
const APART: f64 = 0.2;
/// ... and each board lying face to face with one nearer the middle this share of the
/// assembly's size further out again, so that boards side by side (a drawer's front on its
/// box, a tray on its battens) are told apart.
const APART_GAP: f64 = 0.04;
/// How near two faces lie (mm) to be face to face: a board drawn a little into the next (a
/// front thickened over its drawer's box) still is.
const TOUCH: f64 = 3.0;
/// Seen from above, a board standing before another hides a gap narrower than this share of
/// their height: boards side by side are set this much further apart.
const HIDE: f64 = 0.6;
/// How near (mm) a board lies over another to be stacked on it, and slid out to the front
/// until wholly before it: boards further apart already show both.
const STACK: f64 = 50.0;

/// `boards` set apart for an assembly's page (`APART`, `APART_GAP`), the drawers pulled out.
fn apart(boards: &[Board], share: f64) -> Vec<Board> {
    let (lo, hi) = extent(boards);
    let mid = [0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0);
    let size = (0..3).map(|i| hi[i] - lo[i]).fold(0.0, f64::max);
    let gap = (size * APART_GAP).max(15.0);
    let spans: Vec<Span> = boards.iter().map(standing).collect();
    let centre = |s: &Span, k: usize| (s.0[k] + s.1[k]) / 2.0;
    let mut push = vec![[0.0f64; 3]; boards.len()];
    for k in 0..3 {
        let side = |i: usize| (centre(&spans[i], k) - mid[k]).signum();
        let mut order: Vec<usize> = (0..boards.len()).collect();
        order.sort_by(|&a, &b| {
            let far = |i: usize| (centre(&spans[i], k) - mid[k]).abs();
            far(a).total_cmp(&far(b))
        });
        for (n, &a) in order.iter().enumerate() {
            for &b in &order[n + 1..] {
                let (sa, sb) = (&spans[a], &spans[b]);
                let sign = side(b);
                // along `sign`: a's face toward b, b's face toward a, how far each moves
                let (face_a, face_b) = match sign > 0.0 {
                    true => (sa.1[k], sb.0[k]),
                    false => (-sa.0[k], -sb.1[k]),
                };
                let moves = |i: usize| {
                    let away = match side(i) == sign {
                        true => push[i][k],
                        false => -push[i][k],
                    };
                    sign * (centre(&spans[i], k) - mid[k]) * share + away
                };
                let beside = (0..3)
                    .filter(|&j| j != k)
                    .all(|j| sa.1[j].min(sb.1[j]) - sa.0[j].max(sb.0[j]) > 2.0);
                if sign == 0.0 || !beside || face_b < face_a - TOUCH {
                    continue;
                }
                // face to face, set apart; further out, kept clear of a as it moves
                let extra = match face_b - face_a <= TOUCH {
                    // side by side, the nearer board hides the gap unless it is a share of
                    // their height
                    true => {
                        let high = |s: &Span| s.1[2] - s.0[2];
                        gap + if k == 2 {
                            0.0
                        } else {
                            HIDE * high(sa).min(high(sb))
                        }
                    }
                    false => 0.0,
                };
                let own = (centre(sb, k) - mid[k]).abs() * share;
                let need = face_a + moves(a) + extra - face_b - own;
                push[b][k] = push[b][k].max(need);
            }
        }
    }
    let out = hi[1] - lo[1];
    let mut shifts: Vec<[f64; 3]> = (boards.iter().zip(&spans).zip(&push))
        .map(|((b, s), p)| {
            let mut shift = [0, 1, 2].map(|k| {
                let off = centre(s, k) - mid[k];
                off * share + off.signum() * p[k]
            });
            if b.drawer {
                shift[1] -= out;
            }
            shift
        })
        .collect();
    // a board lying flat on another or nearly (a tray over its shelf) slides out to the front
    // until wholly before the lower one, as a drawer does, so that a whole stack shows
    let flat = |s: &Span| (0..2).all(|j| s.1[2] - s.0[2] < s.1[j] - s.0[j]);
    let mut up: Vec<usize> = (0..boards.len()).filter(|&i| flat(&spans[i])).collect();
    up.sort_by(|&a, &b| spans[a].0[2].total_cmp(&spans[b].0[2]));
    for (n, &lower) in up.iter().enumerate() {
        let sl = &spans[lower];
        let on: Vec<usize> = (up[n + 1..].iter().copied())
            .filter(|&i| {
                let su = &spans[i];
                let over = (0..2).all(|j| su.1[j].min(sl.1[j]) - su.0[j].max(sl.0[j]) > 2.0);
                let rise = su.0[2] - sl.1[2];
                over && rise > -TOUCH && rise < STACK
            })
            .collect();
        // all the boards on one shelf slide as far, the farthest a board needs to clear it
        let past = (on.iter())
            .map(|&i| spans[i].1[1] + shifts[i][1] - (sl.0[1] + shifts[lower][1]))
            .fold(0.0, f64::max);
        for &i in &on {
            shifts[i][1] -= past;
        }
    }
    (boards.iter().zip(&shifts))
        .map(|(b, shift)| Board {
            lo: [0, 1, 2].map(|i| b.lo[i] + shift[i]),
            hi: [0, 1, 2].map(|i| b.hi[i] + shift[i]),
            ..*b
        })
        .collect()
}

fn corners(b: &Board) -> [[f64; 3]; 8] {
    std::array::from_fn(|k| {
        turned(
            b,
            [0, 1, 2].map(|i| if k >> i & 1 == 1 { b.hi[i] } else { b.lo[i] }),
        )
    })
}

/// A point of `b`'s box where the board stands: turned about the box's centre for a board at
/// an angle.
fn turned(b: &Board, p: [f64; 3]) -> [f64; 3] {
    let Some(axes) = b.axes else {
        return p;
    };
    let c = [0, 1, 2].map(|i| (b.lo[i] + b.hi[i]) / 2.0);
    [0, 1, 2].map(|j| c[j] + (0..3).map(|i| (p[i] - c[i]) * axes[i][j]).sum::<f64>())
}

/// The world box round `b`'s corners where it stands.
fn standing(b: &Board) -> Span {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in corners(b) {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    (lo, hi)
}

/// A world box: its least and greatest corners.
type Span = ([f64; 3], [f64; 3]);

/// How far a closed group may be slid off the boards it would go into: a frame's hinge stile or
/// a door's cup can stand a few millimetres proud of the rest, so that the pose about its box's
/// edge goes into the shelves it closes against.
const SLIDE: f64 = 5.0;

/// The boxes `moved`, or slid by the least amount (at most `SLIDE`) along one of the axes of
/// `plane` so that none goes more than 2 mm into a box of `fixed` on all three axes; `None`
/// when no such slide clears them.
fn slid(moved: &[Span], fixed: &[Span], plane: [usize; 2]) -> Option<Vec<Span>> {
    let into = |boxes: &[Span]| -> Vec<(Span, Span)> {
        let mut hits = Vec::new();
        for m in boxes {
            for f in fixed {
                if (0..3).all(|k| m.1[k].min(f.1[k]) - m.0[k].max(f.0[k]) > 2.0) {
                    hits.push((*m, *f));
                }
            }
        }
        hits
    };
    let hits = into(moved);
    if hits.is_empty() {
        return Some(moved.to_vec());
    }
    let mut best: Option<(f64, Vec<Span>)> = None;
    for k in plane {
        for sign in [1.0, -1.0] {
            let need = (hits.iter())
                .map(|(m, f)| {
                    if sign > 0.0 {
                        f.1[k] - m.0[k]
                    } else {
                        m.1[k] - f.0[k]
                    }
                })
                .fold(0.0, f64::max);
            if need > SLIDE || best.as_ref().is_some_and(|b| b.0 <= need) {
                continue;
            }
            let shifted: Vec<Span> = (moved.iter())
                .map(|&(mut lo, mut hi)| {
                    lo[k] += sign * need;
                    hi[k] += sign * need;
                    (lo, hi)
                })
                .collect();
            if into(&shifted).is_empty() {
                best = Some((need, shifted));
            }
        }
    }
    best.map(|b| b.1)
}

/// Whether two boxes come within `gap` of each other on all three axes.
fn near(a: Span, b: Span, gap: f64) -> bool {
    (0..3).all(|i| a.0[i] - b.1[i] <= gap && b.0[i] - a.1[i] <= gap)
}

/// The boards with those drawn at an angle (a door drawn open) closed against the furniture,
/// and the numbers of the boards it closed, and of those only set square where they stand;
/// `None` for a board with no number.
///
/// Boards at an angle that share their axes and touch (within 2 mm) move as one group. A group
/// turned about one world axis (its hinge) is turned back about one of its box's four edges
/// along that axis, by its angle or by its angle and a quarter turn either way (a door open at
/// 60 degrees reads as -30): of these twelve poses, the one that sticks out least from the
/// square boards, without going through any of them by more than 2 mm, ties (1 mm) going to the
/// smallest turn. A pose that goes into a square board by at most `SLIDE` is first slid off it.
/// A group turned about no world axis, or with no pose left, is set square about
/// its centre where it stands. With no square board, or none at an angle, `boards` is kept.
/// ponytail: the hinge edge is guessed from the box; an unusual fitting may close the wrong way,
/// and the overview's note names the boards so that it shows.
fn closed(boards: &[Board]) -> (Vec<Board>, Vec<Option<usize>>, Vec<Option<usize>>) {
    let fixed: Vec<Board> = (boards.iter())
        .filter(|b| b.axes.is_none())
        .copied()
        .collect();
    let tilted: Vec<usize> = (0..boards.len())
        .filter(|&i| boards[i].axes.is_some())
        .collect();
    let mut out = boards.to_vec();
    let (mut shut, mut squared) = (Vec::new(), Vec::new());
    if fixed.is_empty() || tilted.is_empty() {
        return (out, shut, squared);
    }
    let same = |a: &Board, b: &Board| match (a.axes, b.axes) {
        (Some(x), Some(y)) => (0..3).all(|k| dot(x[k], y[k]) > 0.999),
        _ => false,
    };
    // the groups, joined as long as a board links two of them
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for &i in &tilted {
        let (linked, rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(|g| {
            g.iter().any(|&j| {
                same(&boards[i], &boards[j])
                    && near(standing(&boards[i]), standing(&boards[j]), 2.0)
            })
        });
        let mut joined: Vec<usize> = linked.into_iter().flatten().collect();
        joined.push(i);
        groups = rest;
        groups.push(joined);
    }
    let (flo, fhi) = extent(&fixed);
    let fixed_boxes: Vec<Span> = fixed.iter().map(|b| (b.lo, b.hi)).collect();
    for group in groups {
        let Some(axes) = boards[group[0]].axes else {
            continue;
        };
        let points: Vec<[f64; 3]> = group.iter().flat_map(|&i| corners(&boards[i])).collect();
        let hinge = (0..3).find(|&h| axes[h][h].abs() > 0.999);
        let pose = hinge.and_then(|h| {
            let (p, q) = ((h + 1) % 3, (h + 2) % 3);
            let theta = axes[p][q].atan2(axes[p][p]);
            let (u, v) = (axes[p], axes[q]);
            let span = |d: [f64; 3]| {
                let along = points.iter().map(|x| dot(*x, d));
                [
                    along.clone().fold(f64::INFINITY, f64::min),
                    along.fold(f64::NEG_INFINITY, f64::max),
                ]
            };
            let (su, sv) = (span(u), span(v));
            let quarter = std::f64::consts::FRAC_PI_2;
            // (overflow, turn, each board's box)
            let mut poses: Vec<(f64, f64, Vec<Span>)> = Vec::new();
            for a in su {
                for b in sv {
                    let pivot = [0, 1, 2].map(|i| a * u[i] + b * v[i]);
                    for phi in [-theta, -theta + quarter, -theta - quarter] {
                        let (sin, cos) = phi.sin_cos();
                        let turn = |x: [f64; 3]| {
                            let (dp, dq) = (x[p] - pivot[p], x[q] - pivot[q]);
                            let mut y = x;
                            y[p] = pivot[p] + cos * dp - sin * dq;
                            y[q] = pivot[q] + sin * dp + cos * dq;
                            y
                        };
                        let moved: Vec<Span> = (group.iter())
                            .map(|&i| {
                                let mut lo = [f64::INFINITY; 3];
                                let mut hi = [f64::NEG_INFINITY; 3];
                                for c in corners(&boards[i]).map(turn) {
                                    for k in 0..3 {
                                        lo[k] = lo[k].min(c[k]);
                                        hi[k] = hi[k].max(c[k]);
                                    }
                                }
                                (lo, hi)
                            })
                            .collect();
                        let Some(moved) = slid(&moved, &fixed_boxes, [p, q]) else {
                            continue;
                        };
                        let (glo, ghi) = moved.iter().fold(
                            ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
                            |(lo, hi), m| {
                                (
                                    [0, 1, 2].map(|k| lo[k].min(m.0[k])),
                                    [0, 1, 2].map(|k| hi[k].max(m.1[k])),
                                )
                            },
                        );
                        let overflow: f64 = (0..3)
                            .map(|k| (flo[k] - glo[k]).max(0.0) + (ghi[k] - fhi[k]).max(0.0))
                            .sum();
                        poses.push((overflow, phi.abs(), moved));
                    }
                }
            }
            let least = poses.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
            (poses.into_iter())
                .filter(|p| p.0 <= least + 1.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|p| p.2)
        });
        match pose {
            Some(moved) => {
                for (&i, (lo, hi)) in group.iter().zip(moved) {
                    out[i] = Board {
                        lo,
                        hi,
                        axes: None,
                        ..boards[i]
                    };
                    shut.push(boards[i].num);
                }
            }
            None => {
                // set square about the group's centre: its boards keep their places in it
                let (glo, ghi) = points.iter().fold(
                    ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
                    |(lo, hi), x| {
                        (
                            [0, 1, 2].map(|k| lo[k].min(x[k])),
                            [0, 1, 2].map(|k| hi[k].max(x[k])),
                        )
                    },
                );
                let g = [0, 1, 2].map(|k| (glo[k] + ghi[k]) / 2.0);
                for &i in &group {
                    let b = &boards[i];
                    let c = [0, 1, 2].map(|k| (b.lo[k] + b.hi[k]) / 2.0 - g[k]);
                    let centre = [0, 1, 2].map(|k| g[k] + dot(axes[k], c));
                    let half = [0, 1, 2].map(|k| (b.hi[k] - b.lo[k]) / 2.0);
                    out[i] = Board {
                        lo: [0, 1, 2].map(|k| centre[k] - half[k]),
                        hi: [0, 1, 2].map(|k| centre[k] + half[k]),
                        axes: None,
                        ..*b
                    };
                    squared.push(b.num);
                }
            }
        }
    }
    (out, shut, squared)
}

/// How far a group of boards must stand in front of the furniture to be a drawer drawn pulled
/// out: more than a front's thickness, a plinth's or a worktop's overhang.
const PULLED: f64 = 40.0;

/// The boards with the drawers drawn pulled out pushed back in, and the numbers of the boards
/// pushed; `None` for a board with no number.
///
/// The boards fall into groups of boards that touch (within 2 mm); the group with the most
/// boards is the furniture. Another group whose front stands more than `PULLED` in front of the
/// furniture's (toward -Y) is pushed back (+Y) until it meets a board behind it, never further
/// than the furniture's front.
fn pushed_in(boards: &[Board]) -> (Vec<Board>, Vec<Option<usize>>) {
    let mut out = boards.to_vec();
    let mut pushed = Vec::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in 0..boards.len() {
        let (linked, rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(|g| {
            (g.iter()).any(|&j| {
                near(
                    (boards[i].lo, boards[i].hi),
                    (boards[j].lo, boards[j].hi),
                    2.0,
                )
            })
        });
        let mut joined: Vec<usize> = linked.into_iter().flatten().collect();
        joined.push(i);
        groups = rest;
        groups.push(joined);
    }
    let Some(main) = (0..groups.len()).max_by_key(|&g| groups[g].len()) else {
        return (out, pushed);
    };
    let front = |g: &[usize]| {
        g.iter()
            .map(|&i| boards[i].lo[1])
            .fold(f64::INFINITY, f64::min)
    };
    let furniture = front(&groups[main]);
    for (g, group) in groups.iter().enumerate() {
        let ahead = furniture - front(group);
        if g == main || ahead <= PULLED {
            continue;
        }
        let mut push = ahead;
        for &i in group {
            let b = &boards[i];
            for (j, f) in boards.iter().enumerate() {
                let facing = [0, 2]
                    .iter()
                    .all(|&k| b.hi[k].min(f.hi[k]) - b.lo[k].max(f.lo[k]) > 2.0);
                if !group.contains(&j) && facing && f.lo[1] >= b.hi[1] - 2.0 {
                    push = push.min(f.lo[1] - b.hi[1]);
                }
            }
        }
        if push <= 2.0 {
            continue;
        }
        for &i in group {
            out[i].lo[1] += push;
            out[i].hi[1] += push;
            pushed.push(boards[i].num);
        }
    }
    (out, pushed)
}

/// The boards `nums` name for a note: `n° 12, 14`, with those with no number counted.
fn numbered(nums: &[Option<usize>]) -> String {
    let mut named: Vec<usize> = nums.iter().flatten().copied().collect();
    named.sort_unstable();
    named.dedup();
    let unnamed = nums.iter().filter(|n| n.is_none()).count();
    let mut said = Vec::new();
    if !named.is_empty() {
        let list: Vec<String> = named.iter().map(usize::to_string).collect();
        said.push(format!("n° {}", list.join(", ")));
    }
    match unnamed {
        0 => {}
        1 => said.push("1 pièce sans numéro".to_string()),
        n => said.push(format!("{n} pièces sans numéro")),
    }
    said.join(" et ")
}

/// What page 1 says of the boards `closed` moved: nothing when it moved none.
fn closed_note(
    shut: &[Option<usize>],
    squared: &[Option<usize>],
    pushed: &[Option<usize>],
) -> String {
    let mut note = String::new();
    if !shut.is_empty() {
        note += &format!(
            " Pièces dessinées ouvertes, refermées pour les vues : {}.",
            numbered(shut)
        );
    }
    if !squared.is_empty() {
        note += &format!(" Redressées sur place : {}.", numbered(squared));
    }
    if !pushed.is_empty() {
        note += &format!(
            " Tiroirs dessinés tirés, repoussés pour les vues : {}.",
            numbered(pushed)
        );
    }
    note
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
    match (w > 0.0, h > 0.0) {
        (true, true) => (frame.2 / w).min(frame.3 / h),
        (true, false) => frame.2 / w,
        (false, true) => frame.3 / h,
        (false, false) => 1.0,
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
    // A flat view goes by the face it sees (a back in its groove stays behind the sides it sits
    // between), a corner view by the centres.
    let flat = cam.toward.iter().filter(|t| t.abs() > 1e-9).count() == 1;
    let depth: Vec<f64> = (boards.iter())
        .map(|b| match flat {
            true => (0..3)
                .map(|k| {
                    cam.toward[k]
                        * if cam.toward[k] > 0.0 {
                            b.hi[k]
                        } else {
                            b.lo[k]
                        }
                })
                .sum(),
            false => dot([0, 1, 2].map(|i| (b.lo[i] + b.hi[i]) / 2.0), cam.toward),
        })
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
            // every axis that parts them; two that disagree (boxes apart along both, crossing
            // on the page) say nothing about which hides the other
            let mut nears = (0..3)
                .filter(|&k| cam.toward[k].abs() > 1e-9)
                .filter_map(|k| {
                    let eye = cam.toward[k] > 0.0;
                    if boards[i].hi[k] <= boards[j].lo[k] + EPS {
                        Some(if eye { j } else { i })
                    } else if boards[j].hi[k] <= boards[i].lo[k] + EPS {
                        Some(if eye { i } else { j })
                    } else {
                        None
                    }
                });
            let near = nears
                .next()
                .filter(|&first| nears.all(|other| other == first));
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
    /// each numbered board's anchor on the page, a point of it no later board covers, with its
    /// number and its place in the boards drawn, in the order drawn
    centres: Vec<(f64, f64, usize, usize)>,
    /// the numbers of the boards wholly hidden by others in this view
    hidden: Vec<usize>,
    /// the boards (places in the boards drawn) with room for their sizes under their anchor: the
    /// board and the half width (points) of that room, on its face and clear of later boards
    wide: Vec<(usize, f64)>,
}

/// The half widths (points) tried for a board's sizes under its anchor, and that room's top
/// and bottom below the anchor.
const SIZES_ROOM: [f64; 3] = [18.0, 24.0, 30.0];
const SIZES_TOP: f64 = 12.0;
const SIZES_FOOT: f64 = 20.0;

type Quad = [(f64, f64); 4];

/// Whether `p` is inside the convex `quad` (corners in order round it, either way).
fn inside(quad: &Quad, p: (f64, f64)) -> bool {
    let mut sign = 0.0;
    for k in 0..4 {
        let (a, b) = (quad[k], quad[(k + 1) % 4]);
        let cross = (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        if cross.abs() < 1e-9 {
            continue;
        }
        if sign * cross < 0.0 {
            return false;
        }
        sign = cross;
    }
    sign != 0.0
}

/// Points spread over `quad`, its middle first.
fn samples(quad: &Quad) -> Vec<(f64, f64)> {
    let at = |s: f64, t: f64| {
        let mix =
            |a: (f64, f64), b: (f64, f64), k: f64| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
        mix(mix(quad[0], quad[1], s), mix(quad[3], quad[2], s), t)
    };
    let mut out = vec![at(0.5, 0.5)];
    for s in [0.2, 0.35, 0.5, 0.65, 0.8] {
        for t in [0.2, 0.35, 0.5, 0.65, 0.8] {
            out.push(at(s, t));
        }
    }
    out
}

/// `boards` seen by `cam`, `scale` points a mm, centred in `frame`; `tinted`, each in its
/// table's colour (`tint`), else in light wood.
/// Where a point of `boards` drawn by `draw` goes on the page.
fn on_page(
    boards: &[Board],
    cam: &Camera,
    frame: Frame,
    scale: f64,
) -> impl Fn([f64; 3]) -> (f64, f64) {
    let all = bounds(boards, cam);
    let (cx, cy) = ((all[0] + all[2]) / 2.0, (all[1] + all[3]) / 2.0);
    let (fx, fy) = (frame.0 + frame.2 / 2.0, frame.1 + frame.3 / 2.0);
    let (right, up) = (cam.right, cam.up);
    move |p: [f64; 3]| {
        (
            fx + (dot(p, right) - cx) * scale,
            fy + (dot(p, up) - cy) * scale,
        )
    }
}

fn draw(boards: &[Board], cam: &Camera, frame: Frame, scale: f64, tinted: bool) -> Drawn {
    let page = on_page(boards, cam, frame, scale);
    let mut drawn = Drawn {
        ops: b"0.22 G 0.45 w 1 j\n".to_vec(),
        centres: Vec::new(),
        hidden: Vec::new(),
        wide: Vec::new(),
    };
    // each board's faces as drawn, in the order drawn
    let mut faces: Vec<Vec<Quad>> = Vec::new();
    let order = order(boards, cam);
    for &i in &order {
        let b = &boards[i];
        let mut own = Vec::new();
        for axis in 0..3 {
            let side = match b.axes {
                Some(axes) => dot(axes[axis], cam.toward),
                None => cam.toward[axis],
            };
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
                page(turned(b, p))
            });
            own.push(quad);
            let [r, g, bl] = match (tinted, b.tint) {
                (true, Some(k)) => tint(k).map(|c| c * SHADE[axis]),
                _ => WOOD[axis],
            };
            let _ = write!(drawn.ops, "{r} {g} {bl} rg ");
            for (k, (x, y)) in quad.iter().enumerate() {
                let op = if k == 0 { "m" } else { "l" };
                let _ = write!(drawn.ops, "{x:.2} {y:.2} {op} ");
            }
            drawn.ops.extend_from_slice(b"h B\n");
        }
        faces.push(own);
    }
    // A number goes on a point of its board that the boards drawn later leave in sight, the
    // middle of its biggest face first; a board with none in sight is listed as hidden.
    for (k, &i) in order.iter().enumerate() {
        let Some(num) = boards[i].num else {
            continue;
        };
        let area = |q: &Quad| {
            let (a, b, c) = (q[0], q[1], q[3]);
            ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs()
        };
        let mut own = faces[k].clone();
        own.sort_by(|a, b| area(b).total_cmp(&area(a)));
        let later = &faces[k + 1..];
        let seen = own.iter().find_map(|q| {
            let free = samples(q).into_iter();
            let free = free.filter(|&p| !later.iter().flatten().any(|o| inside(o, p)));
            free.map(|p| (p, q)).next()
        });
        // the widest room under the anchor on no other board: its middle on the anchor's face
        // in sight, its ends there too or on the page's ground
        let others = |p: (f64, f64)| {
            (faces.iter().enumerate()).any(|(j, f)| j != k && f.iter().any(|o| inside(o, p)))
        };
        let on_face = |q: &Quad, p| inside(q, p) && !later.iter().flatten().any(|o| inside(o, p));
        let clear = |q: &Quad, x: f64, y: f64, half: f64| {
            let (top, foot) = (y - SIZES_TOP, y - SIZES_FOOT);
            // every 6 points across, so that no narrow board in front slips between
            let steps = (half / 3.0).ceil() as i32;
            let across = (-steps..=steps).map(|n| x + half * n as f64 / steps as f64);
            let points: Vec<(f64, f64)> = across.flat_map(|px| [(px, top), (px, foot)]).collect();
            [(x, top), (x, foot)].iter().all(|&p| on_face(q, p))
                && points.iter().all(|&p| on_face(q, p) || !others(p))
        };
        match seen {
            Some(((x, y), q)) => {
                drawn.centres.push((x, y, num, i));
                let room = SIZES_ROOM.iter().rev().find(|&&h| clear(q, x, y, h));
                if let Some(&half) = room {
                    drawn.wide.push((i, half));
                }
            }
            None => drawn.hidden.push(num),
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
fn overview(boards: &[Board], title: &str, imperial: bool, moved: &str) -> Vec<u8> {
    let (lo, hi) = extent(boards);
    let size = |i: usize| length(hi[i] - lo[i], imperial);
    let unit = if imperial { "" } else { " mm" };
    let mut ops = Vec::new();
    head(
        &mut ops,
        &format!("{title} — Vue d'ensemble"),
        &format!(
            "Hors tout : largeur {} × profondeur {} × hauteur {}{unit}. Les numéros des pièces sont \
             sur les pages suivantes.{moved}",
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
        ops.extend(draw(boards, cam, frame, scale, false).ops);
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
        ops.extend(draw(boards, cam, frame, scale, false).ops);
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
/// The colours of the exploded view, one a table of the list (`tables`: its heading's words),
/// in rows across the foot of the page from `y` down; the baseline of the last row.
fn legend(ops: &mut Vec<u8>, tables: &[String], y: f64) -> f64 {
    let (mut x, mut y) = (M, y);
    for (k, text) in tables.iter().enumerate() {
        let wide = 13.0 + width(text, 8.0) + 16.0;
        if x > M && x + wide > W - M {
            (x, y) = (M, y - 13.0);
        }
        let [r, g, b] = tint(k);
        let _ = writeln!(
            ops,
            "{r} {g} {b} rg {GREY} G 0.5 w {x:.1} {:.1} 9 9 re B",
            y - 1.5
        );
        ops.extend(label(x + 13.0, y, 8.0, false, INK, text, false));
        x += wide;
    }
    y
}

/// The bubbles of numbers that sit closer than this (points) to each other on a page are hard
/// to tell apart: past `CROWDED` of them about one, their boards are drawn again in a detail.
const NEAR: f64 = 26.0;
const CROWDED: usize = 2;
/// The fewest boards a detail is drawn for, and the most details.
const DETAIL_BOARDS: usize = 5;
const DETAILS: usize = 3;
/// How far apart a detail sets its boards: further than the whole, its boards being few.
const DETAIL_EXPLODE: f64 = 1.8;

/// The numbers' bubbles at `anchors` (x, y, number): each on its anchor, else, to keep clear of
/// those already set, moved aside on a short leader.
fn bubbles(ops: &mut Vec<u8>, anchors: &[(f64, f64, String)]) {
    bubbles_clear_of(ops, anchors, Vec::new());
}

/// `bubbles`, clear also of the discs `placed` (x, y, radius) already on the page.
fn bubbles_clear_of(
    ops: &mut Vec<u8>,
    anchors: &[(f64, f64, String)],
    mut placed: Vec<(f64, f64, f64)>,
) {
    for (x, y, text) in anchors {
        let (x, y) = (*x, *y);
        let r = (width(text, 7.5) / 2.0 + 3.0).max(6.0);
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
        disc(ops, at.0, at.1, r);
        let x = at.0 - width(text, 7.5) * 0.53;
        ops.extend(label(x, at.1 - 2.7, 7.5, true, INK, text, false));
        placed.push((at.0, at.1, r));
    }
}

/// The groups of boards whose numbers crowd each other at `anchors` (x, y, number, board), each
/// grown to the numbered boards that lie within its boxes in the design, the biggest first.
fn crowds(boards: &[Board], anchors: &[(f64, f64, usize, usize)]) -> Vec<Vec<usize>> {
    let near = |a: &(f64, f64, usize, usize), b: &(f64, f64, usize, usize)| {
        (a.0 - b.0).hypot(a.1 - b.1) < NEAR
    };
    let crowded: Vec<usize> = (0..anchors.len())
        .filter(|&k| (anchors.iter()).filter(|o| near(o, &anchors[k])).count() > CROWDED)
        .collect();
    // crowded bubbles a little apart still make one crowd
    let mut group = vec![usize::MAX; anchors.len()];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for &k in &crowded {
        if group[k] != usize::MAX {
            continue;
        }
        group[k] = groups.len();
        let (mut members, mut next) = (vec![k], 0);
        while next < members.len() {
            let a = anchors[members[next]];
            for &o in &crowded {
                if group[o] == usize::MAX
                    && (a.0 - anchors[o].0).hypot(a.1 - anchors[o].1) < 1.6 * NEAR
                {
                    group[o] = groups.len();
                    members.push(o);
                }
            }
            next += 1;
        }
        groups.push(members.iter().map(|&m| anchors[m].3).collect());
    }
    let mut details: Vec<Vec<usize>> = Vec::new();
    for members in groups {
        let set: Vec<Board> = members.iter().map(|&i| boards[i]).collect();
        let (lo, hi) = extent(&set);
        let within = |b: &Board| (0..3).all(|i| b.lo[i] >= lo[i] - 1.0 && b.hi[i] <= hi[i] + 1.0);
        let all: Vec<usize> = (0..boards.len())
            .filter(|&i| boards[i].num.is_some() && within(&boards[i]))
            .filter(|i| !details.iter().flatten().any(|d| d == i))
            .collect();
        if all.len() >= DETAIL_BOARDS {
            details.push(all);
        }
    }
    details.sort_by_key(|d| std::cmp::Reverse(d.len()));
    details.truncate(DETAILS);
    details
}

/// The most assemblies a detail page holds, and the most detail pages.
const CELLS: usize = 6;
const DETAIL_PAGES: usize = 2;
/// The fewest numbered boards an assembly is drawn for in a detail.
const ASSEMBLY_BOARDS: usize = 3;

/// An assembly drawn in a detail: its name, its boards (one copy of it), every copy's boards (to
/// frame them on the exploded view) and how many identical copies the design has.
struct Assembly {
    name: String,
    boards: Vec<usize>,
    copies: Vec<Vec<usize>>,
}

/// The assembly a board's `name` puts it in: its first word (`sechoir` for
/// `sechoir-traverse-basse`), with the first later word that has a digit, which tells copies
/// apart (`plateau` and `g1` for `plateau-g1-montant-g`).
fn assembly_of(name: &str) -> (String, String) {
    let mut words = name.split(['-', '_', ' ', '.']).filter(|w| !w.is_empty());
    let first = words.next().unwrap_or_default().to_lowercase();
    let copy = words.find(|w| w.chars().any(|c| c.is_ascii_digit()));
    (first, copy.unwrap_or_default().to_string())
}

/// The assemblies the boards' names (`names`, by board) make, those of `ASSEMBLY_BOARDS` numbered
/// boards or more and less than most of the design; identical copies (the same numbers) drawn
/// once, the biggest first.
fn assemblies(boards: &[Board], names: &[&str], components: &[Vec<&str>]) -> Vec<Assembly> {
    let numbered = boards.iter().filter(|b| b.num.is_some()).count();
    // each numbered board's assembly, its component placed in the design; but a component
    // outside which fewer than `ASSEMBLY_BOARDS` boards are left is the furniture itself (a
    // cabinet the plugin built), its own components the assemblies
    let mut depth: Vec<usize> = vec![1; boards.len()];
    let path = |i: usize, d: usize| components.get(i).filter(|p| p.len() >= d).map(|p| &p[..d]);
    let mut placed: Vec<(&[&str], Vec<usize>)> = Vec::new();
    for _ in 0..8 {
        placed.clear();
        for (i, b) in boards.iter().enumerate() {
            let Some(key) = path(i, depth[i]).filter(|_| b.num.is_some()) else {
                continue;
            };
            match placed.iter_mut().find(|(c, _)| *c == key) {
                Some((_, members)) => members.push(i),
                None => placed.push((key, vec![i])),
            }
        }
        let Some((_, whole)) = placed
            .iter()
            .find(|(_, m)| numbered - m.len() < ASSEMBLY_BOARDS)
        else {
            break;
        };
        for &i in whole.clone().iter() {
            depth[i] += 1;
        }
    }
    // the components of `ASSEMBLY_BOARDS` boards or more, under their own name
    let mut found: Vec<Assembly> = (placed.into_iter())
        .filter(|(key, m)| {
            m.len() >= ASSEMBLY_BOARDS && numbered - m.len() >= ASSEMBLY_BOARDS && !key.is_empty()
        })
        .map(|(key, members)| Assembly {
            name: key.last().copied().unwrap_or_default().to_string(),
            boards: members.clone(),
            copies: vec![members],
        })
        .collect();
    // a design kept in components says what its assemblies are: the rest is its carcass,
    // whatever their names (`tablette-bas`, `tablette-dc` are shelves of the carcass)
    if !found.is_empty() {
        found.truncate(CELLS * DETAIL_PAGES);
        return found;
    }
    named_assemblies(boards, names)
}

/// The assemblies of the boards named alike (`assembly_of`).
fn named_assemblies(boards: &[Board], names: &[&str]) -> Vec<Assembly> {
    let numbered = boards.iter().filter(|b| b.num.is_some()).count();
    let mut copies: Vec<((String, String), Vec<usize>)> = Vec::new();
    for (i, b) in boards.iter().enumerate() {
        if b.num.is_none() {
            continue;
        }
        let key = assembly_of(names.get(i).copied().unwrap_or_default());
        // a board with no name is in no assembly
        if key.0.is_empty() {
            continue;
        }
        match copies.iter_mut().find(|(k, _)| *k == key) {
            Some((_, members)) => members.push(i),
            None => copies.push((key, vec![i])),
        }
    }
    let signature = |members: &[usize]| {
        let mut nums: Vec<usize> = members.iter().filter_map(|&i| boards[i].num).collect();
        nums.sort_unstable();
        nums
    };
    let mut found: Vec<(Vec<usize>, Assembly)> = Vec::new();
    for ((first, copy), members) in copies {
        if members.len() < ASSEMBLY_BOARDS || 2 * members.len() > numbered {
            continue;
        }
        let sign = signature(&members);
        match found
            .iter_mut()
            .find(|(s, a)| *s == sign && a.name.starts_with(&first))
        {
            Some((_, a)) => a.copies.push(members),
            None => {
                let name = match copy.is_empty() {
                    true => first.clone(),
                    false => format!("{first}-{copy}"),
                };
                found.push((
                    sign,
                    Assembly {
                        name,
                        boards: members.clone(),
                        copies: vec![members],
                    },
                ))
            }
        }
    }
    let mut found: Vec<Assembly> = found.into_iter().map(|(_, a)| a).collect();
    found.sort_by_key(|a| std::cmp::Reverse(a.boards.len()));
    found.truncate(CELLS * DETAIL_PAGES);
    found
}

/// Under a drawing: the numbers of the boards hidden in it, but those shown or in a detail.
fn hidden_list(ops: &mut Vec<u8>, drawn: &[&Drawn], shown_elsewhere: &[usize]) {
    let mut hidden: Vec<usize> = drawn.iter().flat_map(|d| d.hidden.clone()).collect();
    hidden.sort_unstable();
    hidden.dedup();
    let shown = |n: usize| drawn.iter().any(|d| d.centres.iter().any(|c| c.2 == n));
    hidden.retain(|&n| !shown(n) && !shown_elsewhere.contains(&n));
    if hidden.is_empty() {
        return;
    }
    let list: Vec<String> = hidden.iter().map(|n| n.to_string()).collect();
    let text = format!("Cachées par d'autres dans cette vue : {}.", list.join(", "));
    for (k, line) in wrap(&text, 8.5, W - 2.0 * M).iter().enumerate() {
        ops.extend(label(
            M,
            M + 14.0 - 10.0 * k as f64,
            8.5,
            false,
            GREY,
            line,
            false,
        ));
    }
}

/// The drawing frame of an exploded page, under its head and above its legend, after the legend.
fn exploded_frame(ops: &mut Vec<u8>, tables: &[String]) -> Frame {
    let top = M + 30.0 + 13.0 * (tables.len().saturating_sub(1) / 3) as f64;
    if !tables.is_empty() {
        legend(ops, tables, top);
    }
    let bottom = if tables.is_empty() {
        M + 20.0
    } else {
        top + 16.0
    };
    Frame(M + 10.0, bottom, W - 2.0 * M - 20.0, H - M - 80.0 - bottom)
}

/// The detail's letter: A, B, C.
fn letter(k: usize) -> char {
    char::from(b'A' + (k % 26) as u8)
}

/// The exploded view, then a page for each detail: a crowd of small boards whose numbers would
/// tread on each other, drawn again bigger and further apart, framed on the view with its letter.
fn exploded_pages(
    boards: &[Board],
    names: &[&str],
    components: &[Vec<&str>],
    parts: &[Value],
    title: &str,
    tables: &[String],
    first: usize,
) -> Vec<Vec<u8>> {
    let groups = assemblies(boards, names, components);
    if !groups.is_empty() {
        return assembly_pages(boards, groups, names, parts, title, tables, first);
    }
    let parts = exploded(boards, EXPLODE);
    let mut ops = Vec::new();
    head(
        &mut ops,
        &format!("{title} — Vue éclatée"),
        "Chaque pièce porte le numéro de sa ligne dans la liste de débit (colonne N°) : les pièces \
         identiques partagent le même.",
    );
    let frame = exploded_frame(&mut ops, tables);
    let scale = fit(bounds(&parts, &FRONT_LEFT), frame);
    let drawn = draw(&parts, &FRONT_LEFT, frame, scale, true);
    ops.extend(&drawn.ops);
    let details = crowds(&parts, &drawn.centres);
    let in_detail = |i: usize| details.iter().flatten().any(|&d| d == i);
    // a framed detail, its letter and its page on the view
    let page = on_page(&parts, &FRONT_LEFT, frame, scale);
    for (k, detail) in details.iter().enumerate() {
        let set: Vec<Board> = detail.iter().map(|&i| parts[i]).collect();
        let corners: Vec<(f64, f64)> = set.iter().flat_map(corners).map(&page).collect();
        let (x0, y0) = corners.iter().fold((f64::INFINITY, f64::INFINITY), |a, p| {
            (a.0.min(p.0), a.1.min(p.1))
        });
        let (x1, y1) = corners
            .iter()
            .fold((f64::NEG_INFINITY, f64::NEG_INFINITY), |a, p| {
                (a.0.max(p.0), a.1.max(p.1))
            });
        let (x0, y0, x1, y1) = (x0 - 4.0, y0 - 4.0, x1 + 4.0, y1 + 4.0);
        let _ = writeln!(
            ops,
            "0.55 0.38 0.22 RG 1 w [4 3] 0 d {x0:.2} {y0:.2} {:.2} {:.2} re S [] 0 d",
            x1 - x0,
            y1 - y0
        );
        let text = format!("Détail {}, page {}", letter(k), first + 1 + k);
        let _ = writeln!(
            ops,
            "1 g {:.2} {:.2} {:.2} 11 re f",
            x0,
            y1,
            width(&text, 8.0) * 1.06 + 6.0
        );
        ops.extend(label(x0 + 3.0, y1 + 2.5, 8.0, true, INK, &text, false));
    }
    let anchors = one_each(&drawn, &parts, |i| !in_detail(i));
    let detailed: Vec<usize> = (details.iter().flatten())
        .filter_map(|&i| parts[i].num)
        .collect();
    hidden_list(&mut ops, &[&drawn], &detailed);
    bubbles(&mut ops, &anchors);
    let mut pages = vec![ops];
    // each detail from the design's boards, exploded among themselves
    for (k, detail) in details.iter().enumerate() {
        let set: Vec<Board> = detail.iter().map(|&i| boards[i]).collect();
        let set = exploded(&set, DETAIL_EXPLODE);
        let mut ops = Vec::new();
        head(
            &mut ops,
            &format!("{title} — Détail {}", letter(k)),
            &format!(
                "La zone encadrée {} de la vue éclatée, agrandie : ses pièces, numérotées comme \
                 dans la liste de débit.",
                letter(k)
            ),
        );
        let frame = exploded_frame(&mut ops, tables);
        let scale = fit(bounds(&set, &FRONT_LEFT), frame);
        let drawn = draw(&set, &FRONT_LEFT, frame, scale, true);
        ops.extend(&drawn.ops);
        hidden_list(&mut ops, &[&drawn], &[]);
        bubbles(&mut ops, &one_each(&drawn, &set, |_| true));
        pages.push(ops);
    }
    pages
}

/// One bubble a number on a drawing: on the biggest of the boards that carry it, among those
/// `keep` takes (by their place in the boards drawn).
fn one_each(
    drawn: &Drawn,
    boards: &[Board],
    keep: impl Fn(usize) -> bool,
) -> Vec<(f64, f64, String)> {
    let size = |i: usize| {
        (0..3)
            .map(|k| boards[i].hi[k] - boards[i].lo[k])
            .product::<f64>()
    };
    let mut best: Vec<(f64, f64, usize, usize)> = Vec::new();
    for &c in drawn.centres.iter().filter(|c| keep(c.3)) {
        match best.iter_mut().find(|b| b.2 == c.2) {
            Some(b) if size(c.3) > size(b.3) => *b = c,
            Some(_) => {}
            None => best.push(c),
        }
    }
    best.iter().map(|c| (c.0, c.1, c.2.to_string())).collect()
}

/// Under each number of `anchors` (from `one_each`) with room on its board (`drawn.wide`), its
/// row's length × width in the list (`parts`, rows numbered from 1), so that a big board's size
/// reads on the drawing; where the sizes went, as discs for `bubbles` to keep clear of. None
/// where another number stands.
fn sizes(
    ops: &mut Vec<u8>,
    drawn: &Drawn,
    anchors: &[(f64, f64, String)],
    parts: &[Value],
) -> Vec<(f64, f64, f64)> {
    let mut taken = Vec::new();
    for (k, (x, y, _)) in anchors.iter().enumerate() {
        let (x, y) = (*x, *y);
        let Some(c) = (drawn.centres.iter()).find(|c| c.0 == x && c.1 == y) else {
            continue;
        };
        let room = drawn.wide.iter().find(|w| w.0 == c.3).map(|w| w.1);
        let row = (c.2.checked_sub(1).and_then(|n| parts.get(n))).unwrap_or(&Value::Null);
        let (Some(room), false) = (room, row["length"].is_null()) else {
            continue;
        };
        let (l, w) = (
            super::fr::num(&row["length"]),
            super::fr::num(&row["width"]),
        );
        let text = format!("{l} × {w}");
        let half = width(&text, 7.0) * 0.53;
        let mid = y - (SIZES_TOP + SIZES_FOOT) / 2.0;
        let near =
            |o: &(f64, f64, String)| (o.0 - x).abs() < half + 9.0 && (o.1 - mid).abs() < 13.0;
        let crowded = (anchors.iter().enumerate()).any(|(j, o)| j != k && near(o));
        // discs along the sizes, under their own number's disc
        let r = (SIZES_FOOT - SIZES_TOP) / 2.0;
        let mut discs = Vec::new();
        let mut at = -half + r;
        while at < half {
            discs.push((x + at, mid, r));
            at += r;
        }
        discs.push((x + half - r, mid, r));
        let on_sizes = (discs.iter()).any(|d| {
            (taken.iter()).any(|t: &(f64, f64, f64)| (d.0 - t.0).hypot(d.1 - t.1) < d.2 + t.2)
        });
        if half > room || crowded || on_sizes {
            continue;
        }
        ops.extend(label(x - half, y - 17.5, 7.0, false, INK, &text, false));
        taken.extend(discs);
    }
    taken
}

/// The rows of a nomenclature of the boards `set` (places in `boards`): for each number, the
/// number, how many of `set` carry it, their names, the row's sizes and material in the list
/// (`parts`, its rows numbered from 1).
fn nomenclature_rows(
    boards: &[Board],
    set: &[usize],
    names: &[&str],
    parts: &[Value],
) -> Vec<[String; 5]> {
    let mut nums: Vec<usize> = set.iter().filter_map(|&i| boards[i].num).collect();
    nums.sort_unstable();
    nums.dedup();
    nums.iter()
        .map(|&n| {
            let of_n: Vec<usize> = set
                .iter()
                .copied()
                .filter(|&i| boards[i].num == Some(n))
                .collect();
            let mut called: Vec<&str> = (of_n.iter())
                .filter_map(|&i| names.get(i).copied())
                .filter(|name| !name.is_empty())
                .collect();
            called.sort_unstable();
            called.dedup();
            let row = (n.checked_sub(1).and_then(|k| parts.get(k))).unwrap_or(&Value::Null);
            let sizes = format!(
                "{} × {} × {}",
                super::fr::num(&row["length"]),
                super::fr::num(&row["width"]),
                super::fr::num(&row["thickness"])
            );
            let material = match row["material"].as_str().unwrap_or("") {
                "" => "Sans matériau".to_string(),
                m => super::fr::material(m),
            };
            [
                n.to_string(),
                of_n.len().to_string(),
                called.join(", "),
                sizes,
                material,
            ]
        })
        .collect()
}

/// The columns of a nomenclature: title, left edge, right aligned, and the room of a wrapped
/// cell.
const NOMENCLATURE: [(&str, f64, bool, f64); 5] = [
    ("N°", M + 16.0, true, 0.0),
    ("QTÉ", M + 44.0, true, 0.0),
    ("DÉSIGNATION", M + 56.0, false, 214.0),
    ("DIMENSIONS (L × l × ép.)", M + 276.0, false, 0.0),
    ("MATÉRIAU", M + 390.0, false, W - 2.0 * M - 390.0),
];

/// A row of a nomenclature as its cells' lines.
fn cells(row: &[String; 5]) -> Vec<Vec<String>> {
    (row.iter().zip(NOMENCLATURE))
        .map(|(cell, (_, _, _, room))| match room > 0.0 {
            true => wrap(cell, 8.0, room),
            false => vec![cell.clone()],
        })
        .collect()
}

/// The height (points) a row of a nomenclature takes, and its heading's.
fn row_height(row: &[String; 5]) -> f64 {
    let lines = cells(row).iter().map(Vec::len).max().unwrap_or(1).max(1);
    4.0 + 9.5 * lines as f64
}
const NOMENCLATURE_HEAD: f64 = 14.0;

/// A nomenclature of `rows` from `top` down, under the page's head; the height it takes.
fn nomenclature(ops: &mut Vec<u8>, rows: &[[String; 5]], top: f64) -> f64 {
    let mut y = top - 10.0;
    for &(title, x, right, _) in &NOMENCLATURE {
        let x = if right { x - width(title, 7.0) } else { x };
        ops.extend(label(x, y, 7.0, true, GREY, title, false));
    }
    y -= 4.0;
    let _ = writeln!(ops, "{INK} G 0.6 w {M} {y:.1} m {} {y:.1} l S", W - M);
    for row in rows {
        let cells = cells(row);
        for (cell, &(_, x, right, _)) in cells.iter().zip(&NOMENCLATURE) {
            for (k, line) in cell.iter().enumerate() {
                let x = if right { x - width(line, 8.0) } else { x };
                let base = y - 10.0 - 9.5 * k as f64;
                ops.extend(label(x, base, 8.0, k == 0 && right, INK, line, false));
            }
        }
        y -= row_height(row);
        let _ = writeln!(ops, "0.8 G 0.3 w {M} {y:.1} m {} {y:.1} l S", W - M);
    }
    top - y
}

/// The scale a drawing is drawn to, `scale` points a mm, as a ratio of paper to wood.
fn scale_text(scale: f64) -> String {
    if !(scale.is_finite() && scale > 0.0) {
        return String::new();
    }
    let ratio = 72.0 / 25.4 / scale;
    let ratio = match ratio < 10.0 {
        true => (ratio * 2.0).round() / 2.0,
        false => ratio.round(),
    };
    // drawn bigger than the wood: the scale reads the other way round
    if ratio < 1.0 {
        let up = (1.0 / (72.0 / 25.4 / scale) * 2.0).round() / 2.0;
        return format!("Échelle {}:1", up.to_string().replace('.', ","));
    }
    format!("Échelle 1:{}", ratio.to_string().replace('.', ","))
}

/// The least height (points) a drawing is given under a nomenclature on the same page; with
/// less room left, it goes on a page of its own.
const DRAWING_ROOM: f64 = 260.0;

/// The pages of a set of boards exploded on its own: its head, its nomenclature (over more
/// pages when long), its legend and the boards as big as the room left lets them, one bubble a
/// number, the scale above them; on a page of their own when the nomenclature leaves them less
/// than `DRAWING_ROOM`. None for no boards.
#[allow(clippy::too_many_arguments)]
fn set_pages(
    boards: &[Board],
    set: &[usize],
    names: &[&str],
    parts: &[Value],
    tables: &[String],
    title: &str,
    note: &str,
    explode: fn(&[Board]) -> Vec<Board>,
) -> Vec<Vec<u8>> {
    if set.is_empty() {
        return Vec::new();
    }
    let lines = wrap(note, 9.0, W - 2.0 * M).len() as f64;
    let top = H - M - 56.0 - 11.0 * lines;
    let rows = nomenclature_rows(boards, set, names, parts);
    // the rows that fit on a page, down to the foot's legend
    let floor = exploded_frame(&mut Vec::new(), tables).1;
    let mut chunks: Vec<&[[String; 5]]> = Vec::new();
    let mut start = 0;
    while start < rows.len() {
        let mut used = NOMENCLATURE_HEAD;
        let mut end = start;
        while end < rows.len() && (end == start || top - used - row_height(&rows[end]) > floor) {
            used += row_height(&rows[end]);
            end += 1;
        }
        chunks.push(&rows[start..end]);
        start = end;
    }
    let mut pages: Vec<Vec<u8>> = Vec::new();
    let mut used = 0.0;
    for (k, chunk) in chunks.iter().enumerate() {
        let mut ops = Vec::new();
        match k {
            0 => head(&mut ops, title, note),
            _ => head(&mut ops, &format!("{title} (suite)"), note),
        }
        used = nomenclature(&mut ops, chunk, top);
        pages.push(ops);
    }
    // the drawing under the last of the table, else on a page of its own
    let mut frame = exploded_frame(&mut Vec::new(), tables);
    let (mut ops, above) = match top - used - 30.0 - frame.1 >= DRAWING_ROOM {
        true => (pages.pop().unwrap_or_default(), top - used),
        false => {
            let mut ops = Vec::new();
            head(&mut ops, &format!("{title} (suite)"), note);
            (ops, top)
        }
    };
    exploded_frame(&mut ops, tables);
    frame.3 = (above - 30.0 - frame.1).max(40.0);
    let chosen: Vec<Board> = set.iter().map(|&i| boards[i]).collect();
    let chosen = explode(&chosen);
    let scale = fit(bounds(&chosen, &FRONT_LEFT), frame);
    ops.extend(label(
        M,
        above - 14.0,
        8.0,
        true,
        GREY,
        &scale_text(scale),
        false,
    ));
    let drawn = draw(&chosen, &FRONT_LEFT, frame, scale, true);
    ops.extend(&drawn.ops);
    hidden_list(&mut ops, &[&drawn], &[]);
    let anchors = one_each(&drawn, &chosen, |_| true);
    let taken = sizes(&mut ops, &drawn, &anchors, parts);
    bubbles_clear_of(&mut ops, &anchors, taken);
    pages.push(ops);
    pages
}

/// The least height (points) of an assembly's drawing on a page it shares with others; an
/// assembly whose nomenclature alone leaves it less goes on pages of its own (`set_pages`).
const PACKED_ROOM: f64 = 170.0;
/// The most assemblies drawn on one page.
const PACKED_MOST: usize = 4;

/// The assemblies on as few pages as they fit, up to `PACKED_MOST` on a page: one nomenclature
/// of all its boards, then a cell for each assembly (two abreast), its name, how many identical
/// copies the design has and its scale over its boards set apart, at least `PACKED_ROOM` high.
/// Each page with the places in `groups` it draws.
fn packed_pages(
    boards: &[Board],
    groups: &[Assembly],
    names: &[&str],
    parts: &[Value],
    tables: &[String],
    title: &str,
) -> Vec<(Vec<u8>, Vec<usize>)> {
    let note = "Les ensembles éclatés chacun seul, leurs pièces numérotées comme dans la liste de \
                débit.";
    let top = H - M - 56.0 - 11.0 * wrap(note, 9.0, W - 2.0 * M).len() as f64;
    let floor = exploded_frame(&mut Vec::new(), tables).1;
    let set = |on: &[usize]| -> Vec<usize> {
        (on.iter())
            .flat_map(|&g| groups[g].boards.iter().copied())
            .collect()
    };
    let rows = |on: &[usize]| nomenclature_rows(boards, &set(on), names, parts);
    let table = |on: &[usize]| NOMENCLATURE_HEAD + rows(on).iter().map(row_height).sum::<f64>();
    // the height each cell gets with `on` on a page
    let cell = |on: &[usize]| {
        let lines = on.len().div_ceil(if on.len() == 1 { 1 } else { 2 });
        (top - table(on) - 10.0 - floor) / lines as f64
    };
    let mut pages = Vec::new();
    let mut k = 0;
    while k < groups.len() {
        let mut on = vec![k];
        while on.len() < PACKED_MOST && k + on.len() < groups.len() {
            let more: Vec<usize> = (k..=k + on.len()).collect();
            if cell(&more) < PACKED_ROOM {
                break;
            }
            on = more;
        }
        k += on.len();
        if on.len() == 1 && cell(&on) < PACKED_ROOM {
            let group = &groups[on[0]];
            let copies = match group.copies.len() {
                1 => String::new(),
                n => format!(" Il revient {n} fois à l'identique dans le meuble."),
            };
            let alone = set_pages(
                boards,
                &group.boards,
                names,
                parts,
                tables,
                &format!("{title} — {}", group.name),
                &format!(
                    "L'ensemble {} éclaté seul, ses pièces numérotées comme dans la liste de \
                     débit.{copies}",
                    group.name
                ),
                |b| apart(b, APART),
            );
            pages.extend(alone.into_iter().map(|page| (page, on.clone())));
            continue;
        }
        let mut ops = Vec::new();
        head(&mut ops, &format!("{title} — Ensembles"), note);
        let above = top - nomenclature(&mut ops, &rows(&on), top) - 10.0;
        let frame = exploded_frame(&mut ops, tables);
        let cols = if on.len() == 1 { 1 } else { 2 };
        let (wide, high) = (frame.2 / cols as f64, cell(&on));
        let (mut drawn, mut anchors, mut taken) = (Vec::new(), Vec::new(), Vec::new());
        for (n, &g) in on.iter().enumerate() {
            let (x, y) = (
                frame.0 + wide * (n % cols) as f64,
                above - high * (n / cols + 1) as f64,
            );
            let chosen: Vec<Board> = groups[g].boards.iter().map(|&i| boards[i]).collect();
            let chosen = apart(&chosen, APART);
            let copies = match groups[g].copies.len() {
                1 => String::new(),
                n => format!(" — {n} exemplaires"),
            };
            // a long name wraps within its cell, the drawing under it
            let name = wrap(&format!("{}{copies}", groups[g].name), 9.0, wide - 12.0);
            let mut line = y + high - 12.0;
            for part in &name {
                ops.extend(label(x, line, 9.0, true, INK, part, false));
                line -= 11.0;
            }
            let room = Frame(x + 6.0, y + 6.0, wide - 12.0, line - y - 18.0);
            let scale = fit(bounds(&chosen, &FRONT_LEFT), room);
            ops.extend(label(x, line, 8.0, false, GREY, &scale_text(scale), false));
            let one = draw(&chosen, &FRONT_LEFT, room, scale, true);
            ops.extend(&one.ops);
            let mine = one_each(&one, &chosen, |_| true);
            taken.extend(sizes(&mut ops, &one, &mine, parts));
            anchors.extend(mine);
            drawn.push(one);
        }
        // the page's bubbles at once, so that those of two cells keep clear of each other and
        // of the sizes written
        bubbles_clear_of(&mut ops, &anchors, taken);
        hidden_list(&mut ops, &drawn.iter().collect::<Vec<_>>(), &[]);
        pages.push((ops, on));
    }
    pages
}

/// The front of the furniture closed, square on, with the number of each front: a board at
/// the front (within `FRONT_DEPTH` of it) no thicker than that and wider and taller than
/// `FRONT_SIZE`. None when it has no front.
const FRONT_DEPTH: f64 = 30.0;
const FRONT_SIZE: f64 = 100.0;

fn fronts_page(boards: &[Board], title: &str, tables: &[String]) -> Option<Vec<u8>> {
    let (lo, _) = extent(boards);
    let front = |b: &Board| {
        b.num.is_some()
            && b.lo[1] - lo[1] < FRONT_DEPTH
            && b.hi[1] - b.lo[1] <= FRONT_DEPTH
            && b.hi[0] - b.lo[0] > FRONT_SIZE
            && b.hi[2] - b.lo[2] > FRONT_SIZE
    };
    if !boards.iter().any(front) {
        return None;
    }
    let mut ops = Vec::new();
    head(
        &mut ops,
        &format!("{title} — Façades"),
        "Le meuble fermé, vu de face : chaque façade porte le numéro de sa ligne dans la liste de \
         débit, à sa place.",
    );
    let mut frame = exploded_frame(&mut ops, tables);
    frame.3 -= 14.0;
    let scale = fit(bounds(boards, &FRONT), frame);
    ops.extend(label(
        M,
        frame.1 + frame.3 + 6.0,
        8.0,
        true,
        GREY,
        &scale_text(scale),
        false,
    ));
    let drawn = draw(boards, &FRONT, frame, scale, true);
    ops.extend(&drawn.ops);
    // every front its bubble: two doors of one row are two doors to find on the furniture
    let anchors: Vec<(f64, f64, String)> = (drawn.centres.iter())
        .filter(|c| front(&boards[c.3]))
        .map(|c| (c.0, c.1, c.2.to_string()))
        .collect();
    bubbles(&mut ops, &anchors);
    Some(ops)
}

/// Whether two boards are joined: in contact (within `CONTACT` on every axis) along a face, or
/// one into the other, not merely side by side across a gap.
fn joined(a: &Board, b: &Board) -> bool {
    let gaps = [0, 1, 2].map(|k| (b.lo[k] - a.hi[k]).max(a.lo[k] - b.hi[k]));
    gaps.iter().all(|&g| g <= CONTACT) && gaps.iter().filter(|&&g| g < -CONTACT).count() >= 2
}
const CONTACT: f64 = 0.5;

/// Whether an assembly is boards apart, none joined to another (a row of fronts, doors, loose
/// battens): nothing to show by exploding it. Never with a board drawn turned, whose box is not
/// where it stands.
fn loose(boards: &[Board], set: &[usize]) -> bool {
    if set.iter().any(|&i| boards[i].axes.is_some()) {
        return false;
    }
    let pairs = set
        .iter()
        .enumerate()
        .flat_map(|(k, &i)| set[k + 1..].iter().map(move |&j| (i, j)));
    !pairs
        .into_iter()
        .any(|(i, j)| joined(&boards[i], &boards[j]))
}

/// The furniture's carcass exploded on its own, the boards outside the assemblies, numbered,
/// with its nomenclature, then the assemblies, several on a page (`packed_pages`).
#[allow(clippy::too_many_arguments)]
fn assembly_pages(
    boards: &[Board],
    groups: Vec<Assembly>,
    names: &[&str],
    parts: &[Value],
    title: &str,
    tables: &[String],
    first: usize,
) -> Vec<Vec<u8>> {
    let grouped = |i: usize| {
        groups
            .iter()
            .flat_map(|g| g.copies.iter().flatten())
            .any(|&d| d == i)
    };
    let carcass: Vec<usize> = (0..boards.len())
        .filter(|&i| boards[i].num.is_some() && !grouped(i))
        .collect();
    // boards apart get no exploded view, only a word in the carcass's note (so not without a
    // carcass)
    let (groups, apart_only): (Vec<Assembly>, Vec<Assembly>) = (groups.into_iter())
        .partition(|g| carcass.is_empty() || !g.copies.iter().all(|c| loose(boards, c)));
    let alone: Vec<String> = (apart_only.iter())
        .map(|g| {
            let mut nums: Vec<usize> = g.boards.iter().filter_map(|&i| boards[i].num).collect();
            nums.sort_unstable();
            nums.dedup();
            let nums: Vec<String> = nums.iter().map(usize::to_string).collect();
            format!("{} ({})", g.name, nums.join(", "))
        })
        .collect();
    let alone = match alone.is_empty() {
        true => String::new(),
        false => format!(" Pièces seules, sans éclaté : {}.", alone.join(", ")),
    };
    let packed = packed_pages(boards, &groups, names, parts, tables, title);
    // the carcass's pages first, their count known once drawn: twice at most, a page more
    // moving the numbers its note gives
    let mut carcass_pages: Vec<Vec<u8>> = Vec::new();
    let mut count = usize::from(!carcass.is_empty());
    for _ in 0..3 {
        let mut at = first + count;
        // each page with the assemblies it starts, an assembly over pages named on its first
        let mut listed: Vec<String> = Vec::new();
        let mut named: Vec<usize> = Vec::new();
        for (_, on) in &packed {
            let fresh: Vec<&str> = (on.iter())
                .filter(|g| !named.contains(g))
                .map(|&g| groups[g].name.as_str())
                .collect();
            if !fresh.is_empty() {
                listed.push(format!("page {at} : {}", fresh.join(", ")));
            }
            named.extend(on);
            at += 1;
        }
        let pages = match listed.is_empty() {
            true => String::new(),
            false => format!(" Les ensembles suivent, {}.", listed.join(" ; ")),
        };
        let note = format!(
            "Le châssis seul, éclaté : chaque pièce porte le numéro de sa ligne dans la liste de \
             débit (colonne N°).{pages}{alone}"
        );
        carcass_pages = set_pages(
            boards,
            &carcass,
            names,
            parts,
            tables,
            &format!("{title} — Châssis"),
            &note,
            |b| apart(b, EXPLODE),
        );
        if carcass_pages.len() == count {
            break;
        }
        count = carcass_pages.len();
    }
    carcass_pages
        .into_iter()
        .chain(packed.into_iter().map(|(page, _)| page))
        .collect()
}

/// The view pages for `list`, none when it carries no boards to draw (`_views`).
pub(crate) fn pages(list: &Value, title: &str) -> Vec<Vec<u8>> {
    let (boards, shut, squared) = closed(&boards(list));
    let (boards, pushed) = pushed_in(&boards);
    if boards.is_empty() {
        return Vec::new();
    }
    let imperial = list["units"] == "in";
    let parts = list["parts"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let units = list["units"].as_str().unwrap_or("mm");
    let tables: Vec<String> = (super::groups(parts).iter())
        .map(|g| {
            let material = match g["material"].as_str().unwrap_or("") {
                "" => "Sans matériau".to_string(),
                m => super::fr::material(m),
            };
            let thick = format!("{} {units}", super::fr::num(&g["thickness"]));
            // a material named by its thickness (`Fond 5 mm`) is not told it twice
            match material.contains(&thick) {
                true => material,
                false => format!("{material} {thick}"),
            }
        })
        .collect();
    let moved = closed_note(&shut, &squared, &pushed);
    let mut pages = vec![overview(&boards, title, imperial, &moved)];
    let views = list["_views"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let field = |key: &str| -> Vec<&str> {
        (boards.iter())
            .map(|b| {
                views
                    .get(b.view)
                    .and_then(|v| v[key].as_str())
                    .unwrap_or_default()
            })
            .collect()
    };
    let names = field("name");
    let components: Vec<Vec<&str>> = (boards.iter())
        .map(|b| {
            let path = views.get(b.view).and_then(|v| v["component"].as_array());
            path.into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect()
        })
        .collect();
    pages.extend(fronts_page(&boards, title, &tables));
    let first = pages.len() + 1;
    pages.extend(exploded_pages(
        &boards,
        &names,
        &components,
        parts,
        title,
        &tables,
        first,
    ));
    pages
}

/// Each body's components, from the one placed in the design itself down to the one that holds
/// it, from `component.list`'s reply with the bodies' names (`tree`); none for a body of the
/// design itself.
fn owners(tree: &Value) -> HashMap<String, Vec<String>> {
    let all: Vec<&Value> = tree["components"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let root = all.iter().find(|c| c["parent"].is_null()).map(|c| &c["id"]);
    let mut out = HashMap::new();
    for c in &all {
        let mut path = Vec::new();
        let mut at = Some(*c);
        // up to the design, as many levels as there are components at most
        for _ in 0..all.len() {
            match at {
                Some(p) if Some(&p["id"]) != root => {
                    path.insert(0, p["name"].as_str().unwrap_or_default().to_string());
                    at = all.iter().find(|q| q["id"] == p["parent"]).copied();
                }
                _ => break,
            }
        }
        if path.is_empty() {
            continue;
        }
        for body in c["bodies"].as_array().into_iter().flatten() {
            if let Some(body) = body.as_str() {
                out.insert(body.to_string(), path.clone());
            }
        }
    }
    out
}

/// The boards the views draw, as `cutlist`'s entry hands them on in `_views`: each listed body's
/// name and box, and its components from the top down (`component`) by `tree`,
/// `component.list`'s reply with the bodies' names.
pub fn of(bodies: &Value, tree: &Value) -> Value {
    let owners = owners(tree);
    let all = bodies.as_array().into_iter().flatten();
    json!(all
        .filter(|b| b["bbox"]["min"].is_array() && b["bbox"]["max"].is_array())
        // as the cut list: no feet, casters or glass
        .filter(|b| {
            let name = b["name"].as_str().unwrap_or("");
            !crate::fittings::is_foot(name) && !crate::fittings::is_glass(name)
        })
        .map(|b| {
            let mut view =
                json!({"name": b["name"], "min": b["bbox"]["min"], "max": b["bbox"]["max"]});
            if b["axes"].is_array() {
                view["axes"] = b["axes"].clone();
            }
            if let Some(top) = b["name"].as_str().and_then(|n| owners.get(n)) {
                view["component"] = json!(top);
            }
            view
        })
        .collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_board_has_its_sizes_under_its_number() {
        let parts = [json!({"length": 546, "width": 540, "thickness": 10})];
        let written = |hi: [f64; 3]| {
            let b = [Board {
                num: Some(1),
                ..board([0.0; 3], hi, false)
            }];
            let drawn = draw(&b, &FRONT_LEFT, Frame(0.0, 0.0, 400.0, 400.0), 0.5, true);
            let mut ops = Vec::new();
            !sizes(&mut ops, &drawn, &one_each(&drawn, &b, |_| true), &parts).is_empty()
        };
        assert!(written([546.0, 540.0, 10.0]));
        assert!(!written([546.0, 40.0, 10.0]));
    }

    #[test]
    fn boards_apart_are_loose_boards_in_contact_are_not() {
        let door = |x: f64| board([x, 0.0, 0.0], [x + 400.0, 19.0, 700.0], false);
        assert!(loose(&[door(0.0), door(403.0)], &[0, 1]));
        let shelf = board([0.0, 19.0, 0.0], [400.0, 500.0, 19.0], false);
        assert!(!loose(&[door(0.0), shelf], &[0, 1]));
        let open = Board {
            axes: Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
            ..door(0.0)
        };
        assert!(!loose(&[open, door(403.0)], &[0, 1]));
    }

    fn board(lo: [f64; 3], hi: [f64; 3], drawer: bool) -> Board {
        let num = None;
        Board {
            lo,
            hi,
            num,
            drawer,
            tint: None,
            axes: None,
            view: 0,
        }
    }

    #[test]
    fn a_body_belongs_to_the_component_placed_in_the_design() {
        let tree = json!({"components": [
            {"id": 1, "name": "meuble", "parent": null, "bodies": ["cote-g"]},
            {"id": 2, "name": "Tiroirs", "parent": 1, "bodies": ["facade"]},
            {"id": 3, "name": "tiroir-1", "parent": 2, "bodies": ["fond-1"]},
        ]});
        let found = owners(&tree);
        assert_eq!(found["facade"], ["Tiroirs"]);
        assert_eq!(found["fond-1"], ["Tiroirs", "tiroir-1"]);
        assert_eq!(found.get("cote-g"), None);
        let bodies = json!([{"name": "fond-1", "bbox": {"min": [0, 0, 0], "max": [1, 1, 1]}}]);
        assert_eq!(
            of(&bodies, &tree)[0]["component"],
            json!(["Tiroirs", "tiroir-1"])
        );
        assert_eq!(owners(&Value::Null), HashMap::new());
    }

    #[test]
    fn every_front_of_a_row_carries_its_number() {
        let door = |x: f64| Board {
            num: Some(7),
            ..board([x, 0.0, 0.0], [x + 300.0, 19.0, 700.0], false)
        };
        let ops = fronts_page(&[door(0.0), door(310.0)], "t", &[]).unwrap_or_default();
        let bubble = b"BT /F2 7.5 Tf";
        assert_eq!(ops.windows(bubble.len()).filter(|w| w == bubble).count(), 2);
    }

    #[test]
    fn the_scale_reads_as_paper_to_wood() {
        let at = |ratio: f64| scale_text(72.0 / 25.4 / ratio);
        assert_eq!(
            [at(10.0), at(23.4), at(4.0), at(2.3)],
            [
                "Échelle 1:10",
                "Échelle 1:23",
                "Échelle 1:4",
                "Échelle 1:2,5"
            ]
        );
        // drawn four times the wood's size
        assert_eq!(scale_text(4.0 * 72.0 / 25.4), "Échelle 4:1");
    }

    #[test]
    fn components_make_the_assemblies_under_their_whole_name() {
        let numbered = |n| Board {
            num: Some(n),
            ..board([0.0; 3], [1.0; 3], false)
        };
        let boards: Vec<Board> = [1, 1, 2, 3, 4, 5, 6, 7].map(numbered).to_vec();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
        let rack = vec!["Séchoir à linge"];
        let parts = [
            vec![],
            vec![],
            vec![],
            vec![],
            rack.clone(),
            rack.clone(),
            rack,
            vec!["Étagère"],
        ];
        let found = assemblies(&boards, &names, &parts);
        let summary: Vec<(&str, &[usize])> = (found.iter())
            .map(|a| (a.name.as_str(), a.boards.as_slice()))
            .collect();
        // fewer than three boards make no assembly of their own
        assert_eq!(summary, [("Séchoir à linge", &[4, 5, 6][..])]);
        // a cabinet holding all the boards but one is the furniture: its drawer is the assembly
        let cabinet = vec!["Cabinet"];
        let drawer = vec!["Cabinet", "Drawer 1"];
        let mut parts = vec![cabinet.clone(); 4];
        parts.extend([drawer.clone(), drawer.clone(), drawer, vec![]]);
        let found = assemblies(&boards, &names, &parts);
        let summary: Vec<(&str, &[usize])> = (found.iter())
            .map(|a| (a.name.as_str(), a.boards.as_slice()))
            .collect();
        assert_eq!(summary, [("Drawer 1", &[4, 5, 6][..])]);
    }

    #[test]
    fn an_assembly_sets_a_front_clear_of_its_box_but_keeps_close() {
        let b = |lo, hi| Board {
            lo,
            hi,
            num: Some(1),
            drawer: false,
            tint: None,
            axes: None,
            view: 0,
        };
        let (front, side) = (
            b([0.0, 0.0, 0.0], [600.0, 19.0, 200.0]),
            b([0.0, 19.0, 0.0], [600.0, 38.0, 150.0]),
        );
        let back = b([0.0, 400.0, 0.0], [600.0, 419.0, 150.0]);
        let moved = apart(&[front, side, back], APART);
        assert!(
            moved[1].lo[1] - moved[0].hi[1] > 0.6 * 150.0,
            "{:?}",
            moved[0]
        );
        assert!(moved[2].lo[1] - moved[1].hi[1] < 2.0 * (back.lo[1] - side.hi[1]));
    }

    #[test]
    fn an_assembly_set_apart_puts_no_board_into_the_next() {
        let b = |z: f64| Board {
            lo: [0.0, 0.0, z],
            hi: [600.0, 600.0, z + 20.0],
            num: Some(1),
            drawer: false,
            tint: None,
            axes: None,
            view: 0,
        };
        let moved = apart(&[b(-20.0), b(130.0), b(150.0), b(180.0)], APART);
        for w in moved.windows(2) {
            assert!(w[1].lo[2] >= w[0].hi[2] - 1e-9, "{:?}", moved);
        }
    }

    #[test]
    fn a_tray_over_its_shelf_slides_out_so_the_shelf_shows() {
        let shelf = board([0.0, 0.0, 0.0], [1400.0, 600.0, 19.0], false);
        let tray = board([0.0, 0.0, 29.0], [550.0, 550.0, 48.0], false);
        let top = board([0.0, 0.0, 58.0], [550.0, 550.0, 77.0], false);
        let moved = apart(&[shelf, tray, top], EXPLODE);
        assert!(moved[1].hi[1] <= moved[0].lo[1] + 1e-6, "{:?}", moved);
        assert!(moved[2].hi[1] <= moved[1].lo[1] + 1e-6, "{:?}", moved);
        let back = board([0.0, 300.0, 29.0], [550.0, 600.0, 48.0], false);
        let back = Board {
            hi: [550.0, 650.0, 48.0],
            ..back
        };
        let front = board([0.0, 0.0, 29.0], [550.0, 300.0, 48.0], false);
        let moved = apart(&[shelf, back, front], EXPLODE);
        assert!(moved[1].hi[1] <= moved[0].lo[1] + 1e-6, "{:?}", moved);
        assert!(moved[2].hi[1] <= moved[1].lo[1] + 1e-6, "{:?}", moved);
    }

    #[test]
    fn small_assemblies_share_a_page() {
        let at = |x: f64, n| Board {
            num: Some(n),
            ..board([x, 0.0, 0.0], [x + 400.0, 400.0, 19.0], false)
        };
        let boards: Vec<Board> = (0..6).map(|i| at(500.0 * i as f64, i + 1)).collect();
        let group = |g: usize| Assembly {
            name: format!("tiroir {g}"),
            boards: vec![2 * g, 2 * g + 1],
            copies: vec![vec![2 * g, 2 * g + 1]],
        };
        let groups: Vec<Assembly> = (0..3).map(group).collect();
        let pages = packed_pages(&boards, &groups, &[], &[], &[], "Meuble");
        assert_eq!(
            pages.iter().map(|p| p.1.clone()).collect::<Vec<_>>(),
            [vec![0, 1, 2]]
        );
    }

    #[test]
    fn a_shared_page_writes_the_sizes_of_its_big_boards() {
        let parts = [json!({"length": 546, "width": 540, "thickness": 10})];
        let fond = Board {
            num: Some(1),
            ..board([0.0; 3], [546.0, 540.0, 10.0], false)
        };
        let groups = [Assembly {
            name: "tiroir".into(),
            boards: vec![0],
            copies: vec![vec![0]],
        }];
        let pages = packed_pages(&[fond], &groups, &[], &parts, &[], "Meuble");
        // once in the nomenclature, once under the board's number
        assert_eq!(
            String::from_utf8_lossy(&pages[0].0).matches("546").count(),
            2
        );
    }

    #[test]
    fn with_components_the_names_make_no_assembly() {
        let numbered = |n| Board {
            num: Some(n),
            ..board([0.0; 3], [1.0; 3], false)
        };
        let boards: Vec<Board> = (1..=9).map(numbered).collect();
        let names = [
            "t-a", "t-b", "t-c", "p-g1-a", "p-g1-b", "p-g1-c", "x", "y", "z",
        ];
        let drawers = vec!["Tiroirs"];
        let mut parts = vec![drawers.clone(), drawers.clone(), drawers];
        parts.extend(vec![vec![]; 6]);
        let found = assemblies(&boards, &names, &parts);
        let summary: Vec<(&str, &[usize])> = (found.iter())
            .map(|a| (a.name.as_str(), a.boards.as_slice()))
            .collect();
        assert_eq!(summary, [("Tiroirs", &[0, 1, 2][..])]);
        // without the component, the names make them
        let found = assemblies(&boards, &names, &[]);
        let names: Vec<&str> = found.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["t", "p-g1"]);
    }

    #[test]
    fn identical_assemblies_are_drawn_once_with_their_count() {
        let numbered = |n| Board {
            num: Some(n),
            ..board([0.0; 3], [1.0; 3], false)
        };
        let boards: Vec<Board> = [1, 2, 3, 1, 2, 3, 7, 8, 9, 4].map(numbered).to_vec();
        let names = ["p-g1-a", "p-g1-b", "p-g1-c", "p-g2-a", "p-g2-b", "p-g2-c"];
        let names: Vec<&str> = names
            .into_iter()
            .chain(["t-a", "t-b", "t-c", "cote"])
            .collect();
        let found = assemblies(&boards, &names, &[]);
        let summary: Vec<(&str, usize)> = found
            .iter()
            .map(|a| (a.name.as_str(), a.copies.len()))
            .collect();
        assert_eq!(summary, [("p-g1", 2), ("t", 1)]);
        assert_eq!(
            (found[0].boards.as_slice(), found[1].boards.as_slice()),
            (&[0, 1, 2][..], &[6, 7, 8][..])
        );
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
        let moved = exploded(&[left, right, drawer], EXPLODE);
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

    fn numbered(views: Value, parts: Value) -> Vec<Board> {
        boards(&json!({"_views": views, "parts": parts}))
    }

    #[test]
    fn two_bodies_named_alike_take_the_row_of_their_size() {
        let row = |l: f64, w: f64| json!({"length": l, "width": w, "thickness": 18.0, "parts": ["Panneau"]});
        let parts = json!([row(720.0, 560.0), {"length": 100.0, "width": 50.0, "thickness": 6.0, "parts": ["Other"]}, row(300.0, 200.0)]);
        let views = json!([
            {"name": "Panneau", "min": [0, 0, 0], "max": [300.0, 18.0, 200.0]},
            {"name": "Panneau", "min": [0, 0, 0], "max": [18.0, 560.0, 720.0]},
            {"name": "Nobody", "min": [0, 0, 0], "max": [1.0, 1.0, 1.0]},
        ]);
        let nums: Vec<Option<usize>> = numbered(views, parts).iter().map(|b| b.num).collect();
        assert_eq!(nums, [Some(3), Some(1), None]);
    }

    #[test]
    fn a_drawers_boards_and_not_a_cabinet_named_drawer() {
        assert!(in_drawer("Cabinet Drawer 1 Front"));
        assert!(in_drawer("Tall Drawer Drawer 2 Left"));
        assert!(!in_drawer("Tall Drawer Side L"));
        assert!(!in_drawer("Cabinet Drawers"));
    }

    #[test]
    fn a_number_goes_where_its_board_shows_or_is_listed_as_hidden() {
        let frame = Frame(0.0, 0.0, 400.0, 400.0);
        // a small board right behind a big door, seen from the front: hidden
        let mut back = board([100.0, 50.0, 100.0], [200.0, 68.0, 200.0], false);
        back.num = Some(2);
        let mut door = board([0.0, -20.0, 0.0], [600.0, -2.0, 700.0], false);
        door.num = Some(1);
        let drawn = draw(&[back, door], &FRONT, frame, 0.5, false);
        assert_eq!(drawn.hidden, [2]);
        assert_eq!(drawn.centres.iter().map(|c| c.2).collect::<Vec<_>>(), [1]);
        // half behind a narrower door: its number on the half in sight
        let mut narrow = board([0.0, -20.0, 0.0], [150.0, -2.0, 700.0], false);
        narrow.num = Some(1);
        let drawn = draw(&[back, narrow], &FRONT, frame, 1.0, false);
        let shown = drawn.centres.iter().find(|c| c.2 == 2).copied();
        let Some((x, ..)) = shown else {
            panic!("{:?}", drawn.hidden)
        };
        // the page centre is the middle of 0..200 mm, at 200 pt: x 150 mm is at 150 pt
        assert!(x > 150.0, "{x}");
    }

    #[test]
    fn each_view_looks_as_its_name_says() {
        let front = [0.0, -1.0, 0.0];
        // European projection: the left side's view shows the front on the right, the top's at
        // the bottom of the page, the corner view from the front left shows the front facing right
        assert!(dot(front, LEFT.right) > 0.0 && dot(LEFT.toward, [-1.0, 0.0, 0.0]) > 0.0);
        assert!(dot(front, TOP.up) < 0.0 && TOP.toward[2] > 0.0);
        assert!(dot(front, FRONT_LEFT.right) > 0.0 && dot(front, FRONT_LEFT.toward) > 0.0);
        assert!(dot(front, BACK_RIGHT.toward) < 0.0);
        for cam in [&FRONT_LEFT, &BACK_RIGHT, &FRONT, &LEFT, &TOP] {
            // right × up points to the eye: no view is a mirror
            let (r, u) = (cam.right, cam.up);
            let eye = [
                r[1] * u[2] - r[2] * u[1],
                r[2] * u[0] - r[0] * u[2],
                r[0] * u[1] - r[1] * u[0],
            ];
            assert!((dot(eye, cam.toward) - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn feet_and_glass_are_not_drawn() {
        let bbox = json!({"min": [0, 0, 0], "max": [1, 1, 1]});
        let bodies = json!([{"name": "Cabinet Side L", "bbox": bbox}, {"name": "Cabinet Leg 1", "bbox": bbox},
                            {"name": "Cabinet Door L glass", "bbox": bbox}, {"name": "Cabinet Top"}]);
        let names: Vec<Value> = of(&bodies, &Value::Null)
            .as_array()
            .into_iter()
            .flatten()
            .map(|b| b["name"].clone())
            .collect();
        assert_eq!(names, [json!("Cabinet Side L")]);
    }

    /// A caisson 600 x 500 x 700 standing at the origin, its front at y = 0: two sides, a
    /// bottom, a top and a back.
    fn caisson() -> Vec<Board> {
        vec![
            board([0.0, 0.0, 0.0], [18.0, 500.0, 700.0], false),
            board([582.0, 0.0, 0.0], [600.0, 500.0, 700.0], false),
            board([18.0, 0.0, 0.0], [582.0, 500.0, 18.0], false),
            board([18.0, 0.0, 682.0], [582.0, 500.0, 700.0], false),
            board([18.0, 482.0, 18.0], [582.0, 500.0, 682.0], false),
        ]
    }

    /// `p` turned by `deg` degrees about the world axis `h` through `pivot`.
    fn rotate(p: [f64; 3], h: usize, deg: f64, pivot: [f64; 3]) -> [f64; 3] {
        let (a, b) = ((h + 1) % 3, (h + 2) % 3);
        let (sin, cos) = deg.to_radians().sin_cos();
        let (da, db) = (p[a] - pivot[a], p[b] - pivot[b]);
        let mut q = p;
        q[a] = pivot[a] + cos * da - sin * db;
        q[b] = pivot[b] + sin * da + cos * db;
        q
    }

    fn unit(i: usize) -> [f64; 3] {
        [0, 1, 2].map(|j| if i == j { 1.0 } else { 0.0 })
    }

    /// A board as the cut list hands it on: its box of half sizes `half` square round its real
    /// centre `c`, `axes` its turned directions.
    fn tilted(c: [f64; 3], half: [f64; 3], axes: [[f64; 3]; 3], num: usize) -> Board {
        Board {
            num: Some(num),
            axes: Some(axes),
            ..board(
                [0, 1, 2].map(|i| c[i] - half[i]),
                [0, 1, 2].map(|i| c[i] + half[i]),
                false,
            )
        }
    }

    /// The board `lo`..`hi` opened by `deg` degrees (-45 to 45) about the world axis `h`
    /// through `pivot`.
    fn opened(
        lo: [f64; 3],
        hi: [f64; 3],
        h: usize,
        deg: f64,
        pivot: [f64; 3],
        num: usize,
    ) -> Board {
        let c = rotate([0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0), h, deg, pivot);
        let half = [0, 1, 2].map(|i| (hi[i] - lo[i]) / 2.0);
        let axes = [0, 1, 2].map(|i| rotate(unit(i), h, deg, [0.0; 3]));
        tilted(c, half, axes, num)
    }

    fn close_to(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1.0)
    }

    const DOOR: ([f64; 3], [f64; 3]) = ([0.0, -19.0, 0.0], [600.0, 0.0, 700.0]);

    #[test]
    fn a_door_drawn_open_is_closed_against_the_front() {
        let mut boards = caisson();
        // Opened about its bottom front edge, the top falling forward (-Y).
        boards.push(opened(DOOR.0, DOOR.1, 0, 30.0, DOOR.0, 4));
        let (shut, closed_nums, squared) = closed(&boards);
        let door = shut[5];
        assert!(
            close_to(door.lo, DOOR.0) && close_to(door.hi, DOOR.1),
            "{door:?}"
        );
        assert_eq!(door.axes, None);
        assert_eq!(shut[..5], caisson()[..]);
        let (lo, hi) = extent(&shut);
        assert!(
            (hi[1] - lo[1] - 519.0).abs() < 1.0,
            "depth {}",
            hi[1] - lo[1]
        );
        assert_eq!(closed_nums, [Some(4)]);
        assert!(squared.is_empty());
    }

    #[test]
    fn a_door_open_past_45_degrees_closes_too() {
        // Open by 60 degrees, the cut list reads it as turned by -30 with its height and
        // thickness swapped.
        let centre = [0, 1, 2].map(|i| (DOOR.0[i] + DOOR.1[i]) / 2.0);
        let c = rotate(centre, 0, 60.0, DOOR.0);
        let axes = [0, 1, 2].map(|i| rotate(unit(i), 0, -30.0, [0.0; 3]));
        let mut boards = caisson();
        boards.push(tilted(c, [300.0, 350.0, 9.5], axes, 4));
        let (shut, closed_nums, _) = closed(&boards);
        let door = shut[5];
        assert!(
            close_to(door.lo, DOOR.0) && close_to(door.hi, DOOR.1),
            "{door:?}"
        );
        assert_eq!(closed_nums, [Some(4)]);
    }

    #[test]
    fn a_pose_through_the_furniture_is_never_kept() {
        // A low flap: laid flat into the caisson it would stick out less than shut, but
        // through the bottom.
        let flap = ([0.0, -19.0, 0.0], [600.0, 0.0, 300.0]);
        let mut boards = caisson();
        boards.push(opened(flap.0, flap.1, 0, 30.0, flap.0, 5));
        let (shut, closed_nums, _) = closed(&boards);
        let b = shut[5];
        assert!(close_to(b.lo, flap.0) && close_to(b.hi, flap.1), "{b:?}");
        assert_eq!(closed_nums, [Some(5)]);
    }

    #[test]
    fn a_board_with_no_clear_pose_is_set_square_where_it_stands() {
        // Inside a solid block every closed pose goes through it.
        let block = board([0.0, 0.0, 0.0], [600.0, 500.0, 700.0], false);
        let shelf = ([100.0, 200.0, 300.0], [500.0, 300.0, 318.0]);
        let tilted = opened(shelf.0, shelf.1, 0, 20.0, [300.0, 250.0, 309.0], 9);
        let (shut, closed_nums, squared) = closed(&[block, tilted]);
        let b = shut[1];
        assert!(close_to(b.lo, shelf.0) && close_to(b.hi, shelf.1), "{b:?}");
        assert_eq!(b.axes, None);
        assert_eq!(squared, [Some(9)]);
        assert!(closed_nums.is_empty());
    }

    #[test]
    fn a_frame_drawn_open_closes_in_one_piece() {
        let bars = [
            ([0.0, -38.0, 100.0], [38.0, 0.0, 600.0]),
            ([562.0, -38.0, 100.0], [600.0, 0.0, 600.0]),
            ([38.0, -38.0, 100.0], [562.0, 0.0, 138.0]),
            ([38.0, -38.0, 562.0], [562.0, 0.0, 600.0]),
        ];
        let mut boards = caisson();
        for (k, (lo, hi)) in bars.iter().enumerate() {
            // Swung open about its left edge, the right side coming forward.
            boards.push(opened(*lo, *hi, 2, -30.0, [0.0, -38.0, 0.0], 10 + k));
        }
        let (shut, closed_nums, squared) = closed(&boards);
        for (k, (lo, hi)) in bars.iter().enumerate() {
            let bar = shut[5 + k];
            assert!(
                close_to(bar.lo, *lo) && close_to(bar.hi, *hi),
                "bar {k}: {bar:?}"
            );
            assert_eq!(bar.axes, None);
        }
        let mut nums = closed_nums.clone();
        nums.sort();
        assert_eq!(nums, [Some(10), Some(11), Some(12), Some(13)]);
        assert!(squared.is_empty());
    }

    #[test]
    fn a_frame_whose_hinge_stile_stands_proud_closes_flush() {
        // The drying rack's frame of the laundry unit, open by 70 degrees: its hinge stile's box
        // stands 1.6 mm proud, so its pose shut goes 3 mm into the shelves and is slid off them.
        let axes = [[0.9397, 0.342, 0.0], [-0.342, 0.9397, 0.0], [0.0, 0.0, 1.0]];
        let frame = [
            ([-830.7, -1604.1, 904.3], [-811.7, -608.1, 964.3], 20),
            ([-830.7, -1604.1, 1449.3], [-811.7, -608.1, 1509.3], 20),
            ([-992.4, -696.3, 904.3], [-973.4, -636.3, 1509.3], 14),
            ([-670.6, -1576.9, 904.3], [-651.6, -1516.9, 1509.3], 14),
        ];
        let mut boards = vec![
            board([-981.5, -623.7, 901.3], [-19.5, -8.7, 920.3], false),
            board([-981.5, -623.7, 1501.3], [-19.5, -8.7, 1520.3], false),
            board([-510.0, -623.7, 920.3], [-491.0, -8.7, 1501.3], false),
            board([-1000.5, -623.7, 1.3], [-981.5, -8.7, 2481.3], false),
            board([-19.5, -623.7, 1.3], [-0.5, -8.7, 2481.3], false),
        ];
        let fixed = boards.clone();
        for (lo, hi, num) in frame {
            boards.push(Board {
                num: Some(num),
                axes: Some(axes),
                ..board(lo, hi, false)
            });
        }
        let (shut, closed_nums, squared) = closed(&boards);
        assert_eq!(shut[..5], fixed[..]);
        assert_eq!(closed_nums, [Some(20), Some(20), Some(14), Some(14)]);
        assert!(squared.is_empty());
        let (lo, hi) = extent(&shut);
        assert!(hi[0] - lo[0] < 1003.0, "width {}", hi[0] - lo[0]);
        for bar in &shut[5..] {
            assert_eq!(bar.axes, None);
            assert!(bar.hi[1] <= -623.0, "{bar:?}");
        }
        for rail in &shut[5..7] {
            assert!(rail.hi[0] - rail.lo[0] > 990.0, "{rail:?}");
        }
    }

    /// A drawer drawn pulled out 300 mm: its front and one side, apart from the caisson.
    fn pulled_drawer() -> Vec<Board> {
        let mut front = board([0.0, -319.0, 200.0], [600.0, -300.0, 300.0], false);
        front.num = Some(21);
        let mut side = board([30.0, -300.0, 200.0], [48.0, 100.0, 280.0], false);
        side.num = Some(13);
        vec![front, side]
    }

    #[test]
    fn a_drawer_drawn_pulled_out_is_pushed_back_flush() {
        let mut boards = caisson();
        // a shelf above the drawer, behind its side's end: not in its way, so not a stop
        boards.push(board([18.0, 150.0, 400.0], [582.0, 500.0, 418.0], false));
        boards.extend(pulled_drawer());
        let (shut, pushed) = pushed_in(&boards);
        assert_eq!(shut[..6], boards[..6]);
        let shut = [&shut[..5], &shut[6..]].concat();
        // the front meets the caisson's front edges, the side clear of the back
        assert!(close_to(shut[5].lo, [0.0, -19.0, 200.0]), "{:?}", shut[5]);
        assert!(close_to(shut[6].hi, [48.0, 400.0, 280.0]), "{:?}", shut[6]);
        assert_eq!(pushed, [Some(21), Some(13)]);
        let (lo, hi) = extent(&shut);
        assert!(
            (hi[1] - lo[1] - 519.0).abs() < 1.0,
            "depth {}",
            hi[1] - lo[1]
        );
    }

    #[test]
    fn a_drawer_stops_at_the_first_board_behind_it() {
        let mut boards = caisson();
        // a long side, 500 behind its front: the back stops it 18 mm before the front is flush
        let mut drawer = pulled_drawer();
        drawer[1].hi[1] = 200.0;
        boards.extend(drawer);
        let (shut, _) = pushed_in(&boards);
        assert!((shut[6].hi[1] - 482.0).abs() < 1e-6, "{:?}", shut[6]);
        assert!((shut[5].lo[1] - -37.0).abs() < 1e-6, "{:?}", shut[5]);
    }

    #[test]
    fn boards_just_in_front_or_part_of_the_furniture_stay_put() {
        // a plinth board standing apart, 30 mm in front: less than a drawer pulled out
        let mut boards = caisson();
        boards.push(board([0.0, -30.0, -100.0], [600.0, -11.0, -10.0], false));
        let (shut, pushed) = pushed_in(&boards);
        assert_eq!(shut, boards);
        assert!(pushed.is_empty());
        // a board far in front but touching the caisson belongs to the furniture
        let mut boards = caisson();
        boards.push(board([0.0, -400.0, 0.0], [18.0, 0.0, 700.0], false));
        let (shut, pushed) = pushed_in(&boards);
        assert_eq!(shut, boards);
        assert!(pushed.is_empty());
        let (shut, pushed) = pushed_in(&[]);
        assert!(shut.is_empty() && pushed.is_empty());
    }

    #[test]
    fn boards_none_drawn_at_an_angle_are_kept() {
        let (shut, closed_nums, squared) = closed(&caisson());
        assert_eq!(shut, caisson());
        assert!(closed_nums.is_empty() && squared.is_empty());

        let alone = [opened(DOOR.0, DOOR.1, 0, 30.0, DOOR.0, 4)];
        let (shut, closed_nums, squared) = closed(&alone);
        assert_eq!(shut, alone);
        assert!(closed_nums.is_empty() && squared.is_empty());
    }

    #[test]
    fn a_board_turned_about_no_world_axis_is_set_square_where_it_stands() {
        let pair = [
            ([0.0, 0.0, 0.0], [100.0, 18.0, 300.0]),
            ([100.0, 0.0, 0.0], [200.0, 18.0, 300.0]),
        ];
        let g = [100.0, 9.0, 150.0];
        let twice =
            |p: [f64; 3], pivot: [f64; 3]| rotate(rotate(p, 0, 20.0, pivot), 2, 20.0, pivot);
        let axes = [0, 1, 2].map(|i| twice(unit(i), [0.0; 3]));
        let mut boards: Vec<Board> = caisson()
            .into_iter()
            .map(|b| Board {
                lo: [b.lo[0] + 2000.0, b.lo[1], b.lo[2]],
                hi: [b.hi[0] + 2000.0, b.hi[1], b.hi[2]],
                ..b
            })
            .collect();
        for (k, (lo, hi)) in pair.iter().enumerate() {
            let c = twice([0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0), g);
            let half = [0, 1, 2].map(|i| (hi[i] - lo[i]) / 2.0);
            boards.push(tilted(c, half, axes, 7 + k));
        }
        let (shut, closed_nums, squared) = closed(&boards);
        for (k, (lo, hi)) in pair.iter().enumerate() {
            let b = shut[5 + k];
            assert!(
                close_to(b.lo, *lo) && close_to(b.hi, *hi),
                "board {k}: {b:?}"
            );
            assert_eq!(b.axes, None);
        }
        let mut nums = squared.clone();
        nums.sort();
        assert_eq!(nums, [Some(7), Some(8)]);
        assert!(closed_nums.is_empty());
    }

    #[test]
    fn the_note_names_the_boards_closed_and_counts_those_with_no_number() {
        assert_eq!(
            closed_note(&[Some(14), Some(4), None, Some(4)], &[], &[]),
            " Pièces dessinées ouvertes, refermées pour les vues : n° 4, 14 et 1 pièce sans numéro."
        );
        assert_eq!(
            closed_note(&[], &[Some(7)], &[]),
            " Redressées sur place : n° 7."
        );
        assert_eq!(
            closed_note(&[], &[], &[Some(21), Some(13), Some(13)]),
            " Tiroirs dessinés tirés, repoussés pour les vues : n° 13, 21."
        );
        assert_eq!(closed_note(&[], &[], &[]), "");
    }
}
