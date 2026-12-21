//! Axis matching for edge and inclined drillings. Work in world mm. A face's
//! cylinder origin can lie outside its panel, so use the centre of its cut.
use super::{json, Value, EPS};
type V = [f64; 3];
fn delta(a: V, b: V) -> V {
    [0, 1, 2].map(|i| a[i] - b[i])
}
fn dot(a: V, b: V) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn mag(a: V) -> f64 {
    dot(a, a).sqrt()
}
#[derive(Clone)]
pub(crate) struct Axis {
    pub origin: V,
    pub direction: V,
    pub centre: V,
    pub diameter: f64,
    pub edge: bool,
    pub margin: f64,
}
struct Cut {
    name: String,
    lo: V,
    hi: V,
    hole: Axis,
}
fn vector(v: &Value) -> Option<V> {
    Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?])
}
impl Cut {
    fn meets(&self, b: &Self) -> bool {
        if self.name == b.name {
            return false;
        }
        let a = &self.hole;
        let other = &b.hole;
        if dot(a.direction, other.direction).abs() < 0.99999 {
            return false;
        }
        // Require a shared board interface, then project both axes onto it.
        for k in 0..3 {
            let u = a.direction[k];
            if u.abs() < 0.01 {
                continue;
            }
            for (p, q) in [(self.lo[k], b.hi[k]), (self.hi[k], b.lo[k])] {
                if (p - q).abs() > 0.1
                    || (a.centre[k] - p).abs() > (self.hi[k] - self.lo[k]) / 2. + 0.1
                    || (other.centre[k] - q).abs() > (b.hi[k] - b.lo[k]) / 2. + 0.1
                {
                    continue;
                }
                let at = |h: &Axis| -> V {
                    [0, 1, 2]
                        .map(|i| h.origin[i] + (p - h.origin[k]) * h.direction[i] / h.direction[k])
                };
                let pt = at(a);
                if mag(delta(pt, at(other))) > 0.1 {
                    continue;
                }
                if (0..3).all(|i| {
                    pt[i] >= self.lo[i].max(b.lo[i]) - EPS && pt[i] <= self.hi[i].min(b.hi[i]) + EPS
                }) {
                    return true;
                }
            }
        }
        false
    }
}
fn diameter_matches(a: f64, b: f64) -> bool {
    // Dowel, confirmat pilot, cam bolt and angled pocket counterbore.
    (a - b).abs() <= 0.1
        || [(5., 7.), (8., 5.), (9.5, 3.5)]
            .iter()
            .any(|&(from, to)| (a - from).abs() < 0.1 && (b - to).abs() < 0.1)
}
#[derive(Default)]
pub(super) struct Cuts(Vec<Cut>);
impl Cuts {
    pub(super) fn add(&mut self, name: &str, bbox: &Value, holes: Vec<Axis>) {
        if let (Some(lo), Some(hi)) = (vector(&bbox["min"]), vector(&bbox["max"])) {
            self.0.extend(holes.into_iter().map(|hole| Cut {
                name: name.into(),
                lo,
                hi,
                hole,
            }));
        }
    }
    pub(super) fn check(&self, problems: &mut Vec<Value>) -> Vec<Value> {
        let mut results = Vec::new();
        for a in self.0.iter().filter(|x| x.hole.edge) {
            let h = &a.hole;
            let mate = self
                .0
                .iter()
                .filter(|b| diameter_matches(h.diameter, b.hole.diameter) && a.meets(b))
                .min_by(|x, y| {
                    mag(delta(x.hole.centre, h.centre))
                        .total_cmp(&mag(delta(y.hole.centre, h.centre)))
                });
            let reason = if h.margin < -EPS {
                Some("breakout")
            } else if mate.is_none() {
                Some("no_mate")
            } else {
                None
            };
            if let Some(reason) = reason {
                problems.push(
                    json!({"kind":"edge","parts":[a.name],"reason":reason,"centre_mm":h.centre}),
                );
            }
            results.push(json!({"part":a.name,"diameter_mm":h.diameter,"centre_mm":h.centre,"axis":h.direction,
                "mate":mate.map(|b|&b.name),"mate_diameter_mm":mate.map(|b|b.hole.diameter),"error":reason}));
        }
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_matching_bore_across_the_interface_clears_the_check() {
        let check = |offset: f64, diameter: f64, margin: f64, gap: f64, tilt: f64| {
            let mut cuts = Cuts::default();
            let a = Axis {
                origin: [0., 0., 0.],
                direction: [1., 0., 0.],
                centre: [10., 0., 0.],
                diameter: 8.,
                edge: true,
                margin,
            };
            let b = Axis {
                origin: [0., offset, 0.],
                direction: [-(1. - tilt * tilt).sqrt(), tilt, 0.],
                centre: [-5., offset, 0.],
                diameter,
                edge: false,
                margin: 0.,
            };
            cuts.add(
                "Shelf",
                &json!({"min":[0,-50,-9],"max":[600,50,9]}),
                vec![a],
            );
            cuts.add(
                "Side",
                &json!({"min":[-18,-50,-9],"max":[-gap,50,9]}),
                vec![b],
            );
            let mut problems = Vec::new();
            cuts.check(&mut problems);
            problems
        };
        assert!(check(0., 8., 5., 0., 0.).is_empty());
        for result in [
            check(0.2, 8., 5., 0., 0.),
            check(0., 6., 5., 0., 0.),
            check(0., 8., -0.2, 0., 0.),
            check(0., 8., 5., 3., 0.),
            check(0., 8., 5., 0., 0.1),
        ] {
            assert_eq!(result.len(), 1);
        }
    }
}
