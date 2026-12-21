//! Closed configuration in mm, from the front corner at the hinge.
//! X points towards the free edge, Y into the cabinet. A,B are on the
//! carcass, C,D on the leaf. The rigid links are AC and BD.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Linkage(pub [P; 4]);

impl Linkage {
    pub fn offset(self, angle: f64) -> Option<P> {
        let [a, b, c, d] = self.0;
        let sub = |p, q| add(p, scale(q, -1.));
        let norm2 = |p| dot(p, p);
        let ac = sub(a, c);
        let bd = sub(b, d);
        let side = dot(cross(ac), bd);
        if side.abs() < 1e-6 || norm2(sub(a, b)) < 1e-6 || norm2(sub(c, d)) < 1e-6 {
            return None;
        }
        // The translation lies on both circles. Keep the assembly branch
        // through zero, reject singular and unreachable configurations.
        let p = sub(a, rotate(c, -angle.to_radians()));
        let q = sub(b, rotate(d, -angle.to_radians()));
        let v = sub(q, p);
        let len = norm2(v).sqrt();
        if len < 1e-6 {
            return None;
        }
        let u = scale(v, 1. / len);
        let x = (norm2(ac) - norm2(bd) + len * len) / (2. * len);
        let h2 = norm2(ac) - x * x;
        if h2 <= 1e-8 {
            return None;
        }
        Some(add(
            p,
            add(scale(u, x), scale(cross(u), side.signum() * h2.sqrt())),
        ))
    }
}

#[derive(Default)]
pub(super) struct Profiles(pub BTreeMap<String, Linkage>);
impl Profiles {
    pub fn read(params: &Value) -> Result<Self, String> {
        let s = params
            .get("hinge_paths")
            .map_or(Some(""), Value::as_str)
            .ok_or("hinge_paths")?
            .trim();
        if s.is_empty() {
            return Ok(Self::default());
        }
        let map: BTreeMap<String, [P; 4]> =
            serde_json::from_str(s).map_err(|_| "hinge_paths : quatre axes [x,y] par porte")?;
        if map.is_empty() {
            return Err("hinge_paths : profil vide".into());
        }
        let mut out = BTreeMap::new();
        for (name, p) in map {
            let link = Linkage(p);
            if p.iter().flatten().any(|x| x.abs() > 500.) || link.offset(0.).is_none() {
                return Err(format!("axes invalides : {name}"));
            }
            out.insert(name, link);
        }
        Ok(Self(out))
    }
    pub fn shifts(&self, name: &str, t: Travel, rect: Rect, n: usize) -> Result<Vec<P>, String> {
        if self.0.is_empty() {
            return Ok(vec![[0.; 2]; n + 1]);
        }
        let link = self
            .0
            .get(name)
            .or_else(|| self.0.get("*"))
            .ok_or_else(|| format!("charnière manquante : {name}"))?;
        let closed = rect.turn(t.pivot, (-t.sign * t.current).to_radians());
        let mut x = cross(closed.u);
        if dot(x, add(closed.center, scale(t.pivot, -1.))) < 0. {
            x = scale(x, -1.);
        }
        let y = scale(cross(x), -t.sign);
        (0..=n)
            .map(|i| {
                let angle = t.value(i as f64 / n as f64);
                let [dx, dy] = link
                    .offset(angle)
                    .ok_or_else(|| format!("charnière en butée : {name} à {angle}°"))?;
                Ok(add(scale(x, dx), scale(y, dy)))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_links_hold_their_lengths_and_mirror_on_open_doors() {
        let model = Linkage([[35., 22.], [28., 43.], [12., 10.], [7., 12.]]);
        let [a, b, c, d] = model.0;
        for i in 0..=110 {
            let angle = i as f64;
            let shift = model.offset(angle).unwrap();
            if i == 0 {
                assert!(dot(shift, shift) < 1e-14);
            }
            for (fixed, mobile) in [(a, c), (b, d)] {
                let initial = add(mobile, scale(fixed, -1.));
                let now = add(
                    add(rotate(mobile, -angle.to_radians()), shift),
                    scale(fixed, -1.),
                );
                assert!((dot(initial, initial) - dot(now, now)).abs() < 1e-8);
            }
        }
        let profiles = Profiles(BTreeMap::from([("*".into(), model)]));
        for sign in [-1., 1.] {
            let travel = Travel {
                pivot: [0.; 2],
                axis: [0.; 2],
                sign,
                current: 30.,
                limits: [0., 110.],
            };
            let rect = Rect {
                center: [-sign * 200., 9.],
                u: [0., 1.],
                half: [9., 200.],
            }
            .turn(travel.pivot, (sign * 30.).to_radians());
            let shift = profiles.shifts("Door", travel, rect, 110).unwrap()[90];
            let [x, y] = model.offset(90.).unwrap();
            assert!((shift[0] + sign * x).abs() < 1e-8 && (shift[1] - y).abs() < 1e-8);
        }
    }
    #[test]
    fn reject_invalid_or_disconnected_mechanisms() {
        for raw in ["{}", "bad", r#"{"*":[[1,2],[1,2],[3,4],[5,6]]}"#] {
            assert!(Profiles::read(&json!({"hinge_paths":raw})).is_err());
        }
        let link = Linkage([[0., 0.], [10., 0.], [0., 1.], [10., 1.]]);
        assert!(link.offset(90.).is_none());
    }
}
