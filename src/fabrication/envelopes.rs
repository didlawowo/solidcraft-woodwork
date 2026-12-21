use super::*;

/// A pull spans its fixing screws, a knob has just one. The handle drilling
/// command cuts from the back to the outside of the moving front.
pub(super) fn handle(
    faces: &Value,
    front: Rect,
    count: usize,
    projection: f64,
    width: f64,
) -> Option<(Rect, P)> {
    let screws = faces["faces"]
        .as_array()?
        .iter()
        .filter_map(|f| {
            let c = &f["cylinder"];
            let u = xy(&c["axis"])?;
            let p = xy(&c["origin"])?;
            let z = c["origin"][2].as_f64()?;
            if (2. * c["radius"].as_f64()? - crate::fittings::HANDLE_D).abs() > EPS
                || dot(u, front.u).abs() < 0.999
            {
                return None;
            }
            let offset = front.radius(u) - dot(add(p, scale(front.center, -1.)), u);
            Some((add(p, scale(u, offset + projection / 2.)), z, u))
        })
        .collect::<Vec<_>>();
    if screws.len() != count || !(1..=2).contains(&count) {
        return None;
    }
    let &(a, z, u) = screws.first()?;
    let &(b, w, v) = screws.last()?;
    if dot(u, v) < 0.999 {
        return None;
    }
    let span = dot(add(a, scale(b, -1.)), cross(u)).abs();
    Some((
        Rect {
            center: scale(add(a, b), 0.5),
            u,
            half: [projection / 2., (span + width) / 2.],
        },
        [z.min(w) - width / 2., z.max(w) + width / 2.],
    ))
}

fn fixed(name: &str, b: &Value) -> Option<Front> {
    let lo = xy(&b["min"])?;
    let hi = xy(&b["max"])?;
    let rect = Rect {
        center: scale(add(lo, hi), 0.5),
        half: scale(add(hi, scale(lo, -1.)), 0.5),
        u: [1., 0.],
    };
    let travel = Travel {
        axis: [0.; 2],
        pivot: [0.; 2],
        sign: 0.,
        current: 0.,
        limits: [0.; 2],
    };
    Some(Front {
        name: name.into(),
        travel,
        z: [b["min"][2].as_f64()?, b["max"][2].as_f64()?],
        parent: None,
        poses: vec![rect, rect],
    })
}
fn hit(a: &Front, b: &Front, kind: &str) -> Option<Value> {
    let mut issue = compare(a, b)?;
    if issue["kind"] != "collision" {
        return None;
    }
    issue["kind"] = json!(kind);
    if kind == "obstacle" {
        issue["at"][1] = Value::Null;
        issue["units"][1] = Value::Null;
    }
    Some(issue)
}

// Axis-aligned bounds fill the open corner of an L shelf. Use the actual
// horizontal outline where the panel has a closed straight-sided perimeter.
fn outline(edges: &Value, z: f64) -> Option<Vec<(P, P)>> {
    let mut segments = Vec::new();
    for e in edges["edges"].as_array()? {
        let (a, b) = (&e["start"], &e["end"]);
        if (a[2].as_f64()? - z).abs() > EPS || (b[2].as_f64()? - z).abs() > EPS {
            continue;
        }
        let (a, b) = (xy(a)?, xy(b)?);
        if ((b[0] - a[0]).hypot(b[1] - a[1]) - e["length"].as_f64()?).abs() > EPS {
            continue;
        }
        segments.push((a, b));
    }
    // Trace only the outer loop, ignoring internal pockets and bolt holes.
    let first = segments
        .iter()
        .min_by(|a, b| a.0[0].min(a.1[0]).total_cmp(&b.0[0].min(b.1[0])))?;
    let start = if first.0[0] < first.1[0] {
        first.0
    } else {
        first.1
    };
    let mut out = Vec::new();
    let mut p = start;
    let near = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]) < EPS;
    loop {
        let index = segments
            .iter()
            .position(|&(a, b)| near(p, a) || near(p, b))?;
        let (a, b) = segments.swap_remove(index);
        let q = if near(p, a) { b } else { a };
        out.push((p, q));
        p = q;
        if near(p, start) {
            return (out.len() >= 3).then_some(out);
        }
    }
}

fn intersects(rect: Rect, segments: &[(P, P)]) -> bool {
    let [x, y] = rect.center;
    let mut inside = false;
    for &(a, b) in segments {
        if (a[1] > y) != (b[1] > y) && x < a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) {
            inside = !inside;
        }
        // Clip each segment against the open rectangle in its local frame.
        let mut lo: f64 = 0.;
        let mut hi: f64 = 1.;
        for (u, h) in [rect.u, cross(rect.u)].into_iter().zip(rect.half) {
            let h = h - EPS;
            let p = dot(add(a, scale(rect.center, -1.)), u);
            let d = dot(add(b, scale(a, -1.)), u);
            if d.abs() < 1e-9 {
                if p.abs() >= h {
                    hi = -1.;
                    break;
                }
            } else {
                let (s, t) = ((-h - p) / d, (h - p) / d);
                lo = lo.max(s.min(t));
                hi = hi.min(s.max(t));
            }
        }
        if lo < hi {
            return true;
        }
    }
    inside
}

impl Audit {
    pub(super) fn surroundings(
        &mut self,
        fronts: &[Front],
        handles: &[Front],
        bodies: &BTreeMap<&str, &Value>,
        run: Run,
        left: &mut usize,
    ) -> Result<(), String> {
        for (i, h) in handles.iter().enumerate() {
            for b in fronts.iter().chain(&handles[..i]) {
                if let Some(issue) = hit(h, b, "handle") {
                    self.problems.push(issue);
                }
            }
        }
        let drawers: Vec<_> = fronts
            .iter()
            .filter(|f| f.travel.sign == 0.)
            .filter_map(|f| {
                f.name
                    .strip_suffix(" Box front")
                    .or_else(|| f.name.strip_suffix(" Front"))
            })
            .collect();
        for (&name, b) in bodies {
            if crate::hardware::is_model(name)
                || name.starts_with("HW ")
                || fronts.iter().any(|f| f.name == name)
                // a frame door's other pieces (stile, rails, panel or glass) swing with it
                || fronts.iter().any(|f| {
                    f.travel.sign != 0.
                        && bodies.contains_key(format!("{} stile", f.name).as_str())
                        && name.strip_prefix(f.name.as_str()).is_some_and(|s| s.starts_with(' '))
                })
                || drawers
                    .iter()
                    .any(|base| name.strip_prefix(base).is_some_and(|s| s.starts_with(' ')))
            {
                continue;
            }
            let Some(obstacle) = fixed(name, b) else {
                continue;
            };
            self.obstacles += 1;
            let mut contour = None;
            let mut fetched = false;
            for a in fronts.iter().chain(handles) {
                let Some(mut issue) = hit(a, &obstacle, "obstacle") else {
                    continue;
                };
                if !fetched && obstacle.z[1] - obstacle.z[0] <= 100. && *left > 0 {
                    *left -= 1;
                    fetched = true;
                    // no outline on an error: the box alone, a possible false positive
                    contour = run("model.edges", json!({"body":name}))
                        .ok()
                        .and_then(|edges| outline(&edges, obstacle.z[1]));
                }
                if let Some(ref loop_edges) = contour {
                    let Some(k) = a.poses.iter().position(|r| intersects(*r, loop_edges)) else {
                        continue;
                    };
                    issue["at"][0] = json!(a.travel.value(k as f64 / (a.poses.len() - 1) as f64));
                    issue["geometry"] = json!("outline");
                    issue["axis_gap_mm"] = Value::Null;
                } else {
                    issue["geometry"] = json!("box");
                }
                self.problems.push(issue);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corner_void_and_contact_are_clear() {
        let points = [
            [0., 0.],
            [8., 0.],
            [8., 2.],
            [2., 2.],
            [2., 8.],
            [0., 8.],
            [0., 0.],
        ];
        let edges: Vec<_> = points.windows(2).map(|p| (p[0], p[1])).collect();
        let hits = |x| {
            intersects(
                Rect {
                    center: [x, 5.],
                    u: [1., 0.],
                    half: [0.5, 0.5],
                },
                &edges,
            )
        };
        assert!(hits(1.) && hits(2.4));
        assert!(!hits(2.5) && !hits(5.));
    }

    #[test]
    fn pull_spans_both_screws_and_extends_outward() {
        let face = |y| json!({"cylinder":{"origin":[-9,y,60],"axis":[1,0,0],"radius":crate::fittings::HANDLE_D/2.}});
        let faces = json!({"faces":[face(-64),face(64)]});
        let panel = Rect {
            center: [0., 0.],
            u: [1., 0.],
            half: [9., 200.],
        };
        assert!(handle(&faces, panel, 1, 40., 20.).is_none());
        let (r, z) = handle(&faces, panel, 2, 40., 20.).unwrap();
        assert_eq!(r.center, [29., 0.]);
        assert_eq!(r.half, [20., 74.]);
        assert_eq!(z, [50., 70.]);
    }
}
