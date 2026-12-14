//! Tape measures of a body at rest (Anny's: standing, the arms 40° out),
//! taken as a person takes them with a tape: the perimeter of the convex
//! hull of the body's section (a tape lies over hollows), on the part
//! measured, across the trunk or across the limb, at a place found from
//! the body's own keypoints. The photo
//! wizard reports them, and its tests measure the true bodies the same way.

use glam::{Vec2, Vec3};
use serde::Serialize;

use crate::{Body, load, shape::Shapes};

/// The part of the body a vertex belongs to, by its strongest bone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Torso,
    Head,
    ArmL,
    ArmR,
    LegL,
    LegR,
}

/// Whether a bone is the neck's, the head's or the face's.
pub(crate) fn is_head(bone: &str) -> bool {
    part_of(bone) == Part::Head
}

fn part_of(bone: &str) -> Part {
    let left = bone.ends_with(".L");
    let starts = |p: &[&str]| p.iter().any(|x| bone.starts_with(x));
    if starts(&["upperarm", "lowerarm", "wrist", "finger", "metacarpal"]) {
        if left { Part::ArmL } else { Part::ArmR }
    } else if starts(&["upperleg", "lowerleg", "foot", "toe"]) {
        if left { Part::LegL } else { Part::LegR }
    } else if starts(&[
        "neck",
        "head",
        "jaw",
        "eye",
        "tongue",
        "special",
        "oris",
        "levator",
        "orbicularis",
        "risorius",
        "temporalis",
        "mandible",
        "cheek",
        "nose",
        "lip",
        "brow",
        "ear",
    ]) {
        Part::Head
    } else {
        Part::Torso
    }
}

/// A body's measures, metres and kilograms; the limbs' are the mean of
/// left and right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Measures {
    pub height: f32,
    pub kg: f32,
    pub neck: f32,
    /// The chest at its fullest (the bust).
    pub chest: f32,
    /// At its narrowest between the chest and the hips.
    pub waist: f32,
    /// At their fullest, buttocks and both thighs.
    pub hips: f32,
    /// At its fullest under the crotch.
    pub thigh: f32,
    pub calf: f32,
    /// The upper arm at its fullest, hanging.
    pub upperarm: f32,
}

impl Measures {
    /// The tape measures as (name, metres), head to feet.
    pub fn tape(&self) -> [(&'static str, f32); 7] {
        [
            ("neck", self.neck),
            ("chest", self.chest),
            ("waist", self.waist),
            ("hips", self.hips),
            ("thigh", self.thigh),
            ("calf", self.calf),
            ("upperarm", self.upperarm),
        ]
    }
}

/// What measuring a body of one preset needs: its triangles, the part of
/// each vertex and the keypoints that place the heights.
pub struct Tape {
    tris: Vec<[u32; 3]>,
    parts: Vec<Part>,
    /// Keypoints by name, as blends of Anny vertices.
    keypoints: Vec<(String, Vec<(u32, f32)>)>,
}

impl Tape {
    pub fn new(shapes: &Shapes, preset: &Body) -> Result<Tape, String> {
        let (anny, map) = shapes.anny();
        let mut parts = vec![Part::Torso; anny];
        for (v, &a) in preset.vertices.iter().zip(map) {
            parts[a as usize] = part_of(&preset.bones[v.dominant_bone()].name);
        }
        let keypoints: Vec<_> = shapes
            .keypoints()
            .iter()
            .map(|k| (k.name.clone(), k.verts.clone()))
            .collect();
        for need in [
            "left_shoulder",
            "left_hip",
            "left_knee",
            "left_ankle",
            "left_elbow",
            "left_ear",
        ] {
            if !keypoints.iter().any(|(n, _)| n == need) {
                return Err(format!("measures: the body has no keypoint {need}"));
            }
        }
        Ok(Tape {
            tris: shapes.triangles(preset),
            parts,
            keypoints,
        })
    }

    /// A keypoint's position, the mean of its left and right ones when
    /// `name` has a side to fill in (`{}_hip`).
    fn key(&self, pos: &[Vec3], name: &str) -> Vec3 {
        let one = |n: &str| -> Vec3 {
            self.keypoints
                .iter()
                .find(|(k, _)| k == n)
                .map(|(_, v)| v.iter().map(|&(i, w)| pos[i as usize] * w).sum())
                .unwrap_or(Vec3::ZERO)
        };
        if name.contains("{}") {
            (one(&name.replace("{}", "left")) + one(&name.replace("{}", "right"))) / 2.0
        } else {
            one(name)
        }
    }

    /// The perimeter of the convex hull of the section of these triangles
    /// by the plane through `at` across the unit `axis`.
    fn girth(&self, pos: &[Vec3], tris: &[[u32; 3]], at: Vec3, axis: Vec3) -> f32 {
        let (u, v) = axis.any_orthonormal_pair();
        let mut pts = Vec::new();
        for t in tris {
            let p = t.map(|i| pos[i as usize]);
            let d = p.map(|x| (x - at).dot(axis));
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                if d[i] * d[j] < 0.0 {
                    let q = p[i] + (p[j] - p[i]) * (d[i] / (d[i] - d[j]));
                    pts.push(Vec2::new((q - at).dot(u), (q - at).dot(v)));
                }
            }
        }
        hull_perimeter(&mut pts)
    }

    /// The triangles of these parts that reach between two planes across
    /// the unit `axis`, at `lo` and `hi` along it from `from`.
    fn band(&self, pos: &[Vec3], parts: &[Part], from: Vec3, axis: Vec3, lo: f32, hi: f32) -> Vec<[u32; 3]> {
        self.tris
            .iter()
            .filter(|t| t.iter().all(|&i| parts.contains(&self.parts[i as usize])))
            .filter(|t| {
                let d = t.map(|i| (pos[i as usize] - from).dot(axis));
                d.iter().cloned().fold(f32::MAX, f32::min) <= hi && d.iter().cloned().fold(f32::MIN, f32::max) >= lo
            })
            .copied()
            .collect()
    }

    /// The fullest (or narrowest) girth across the segment from `a` to `b`,
    /// between the fractions `lo` and `hi` of its length, every 2 mm.
    fn extreme(&self, pos: &[Vec3], parts: &[Part], (a, b): (Vec3, Vec3), lo: f32, hi: f32, fullest: bool) -> f32 {
        let (axis, len) = ((b - a).normalize(), (b - a).length());
        let tris = self.band(pos, parts, a, axis, lo * len, hi * len);
        let steps = ((hi - lo) * len / 0.002).ceil().max(1.0) as usize;
        let girths = (0..=steps).map(|k| {
            let t = lo + (hi - lo) * k as f32 / steps as f32;
            self.girth(pos, &tris, a + (b - a) * t, axis)
        });
        if fullest {
            girths.fold(0.0, f32::max)
        } else {
            girths.filter(|&g| g > 0.0).fold(f32::MAX, f32::min)
        }
    }

    /// The trunk's fullest (or narrowest) girth between two heights.
    fn level(&self, pos: &[Vec3], parts: &[Part], lo: f32, hi: f32, fullest: bool) -> f32 {
        self.extreme(
            pos,
            parts,
            (Vec3::new(0.0, lo, 0.0), Vec3::new(0.0, hi, 0.0)),
            0.0,
            1.0,
            fullest,
        )
    }

    /// The measures of a body of this preset at rest, from its Anny
    /// vertices (glTF frame, Y up, metres).
    pub fn measure(&self, pos: &[Vec3]) -> Measures {
        use Part::*;
        let (lo, hi) = pos
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v.y), hi.max(v.y)));
        let shoulder = self.key(pos, "{}_shoulder").y;
        let hip = self.key(pos, "{}_hip").y;
        let ear = self.key(pos, "{}_ear").y;
        let torso = shoulder - hip;
        // The crotch: the torso's lowest point between the legs.
        let crotch = pos
            .iter()
            .zip(&self.parts)
            .filter(|(v, p)| **p == Torso && v.x.abs() < 0.03 && v.y < hip)
            .map(|(v, _)| v.y)
            .fold(hip, f32::min);
        let limb = |side: &str, arm: Part, leg: Part| -> (f32, f32, f32) {
            let at = |n: &str| self.key(pos, &format!("{side}_{n}"));
            let (hip, knee, ankle) = (at("hip"), at("knee"), at("ankle"));
            let (sh, elbow) = (at("shoulder"), at("elbow"));
            // Under the crotch: from where the thigh's axis passes its height.
            let below = ((hip.y - crotch) / (hip.y - knee.y)).clamp(0.0, 0.5);
            let thigh = self.extreme(pos, &[leg], (hip, knee), below + 0.03, below + 0.25, true);
            let calf = self.extreme(pos, &[leg], (knee, ankle), 0.15, 0.7, true);
            let upperarm = self.extreme(pos, &[arm], (sh, elbow), 0.3, 0.65, true);
            (thigh, calf, upperarm)
        };
        let l = limb("left", ArmL, LegL);
        let r = limb("right", ArmR, LegR);
        Measures {
            height: hi - lo,
            kg: self.mass(pos),
            neck: {
                let at = Vec3::new(0.0, shoulder + 0.4 * (ear - shoulder), 0.0);
                let tris = self.band(pos, &[Head, Torso], at, Vec3::Y, -0.001, 0.001);
                self.girth(pos, &tris, at, Vec3::Y)
            },
            chest: self.level(pos, &[Torso], shoulder - 0.5 * torso, shoulder - 0.25 * torso, true),
            waist: self.level(pos, &[Torso], hip + 0.2 * torso, hip + 0.6 * torso, false),
            hips: self.level(pos, &[Torso, LegL, LegR], hip - 0.25 * torso, hip + 0.1 * torso, true),
            thigh: (l.0 + r.0) / 2.0,
            calf: (l.1 + r.1) / 2.0,
            upperarm: (l.2 + r.2) / 2.0,
        }
    }

    /// The mass of the closed surface at the body's density.
    pub fn mass(&self, pos: &[Vec3]) -> f32 {
        let vol: f64 = self
            .tris
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| pos[i as usize].as_dvec3());
                a.dot(b.cross(c))
            })
            .sum::<f64>()
            / 6.0;
        (vol.abs() * load::BODY_DENSITY) as f32
    }
}

/// The perimeter of the convex hull of points in a plane (Andrew's chain).
fn hull_perimeter(pts: &mut [Vec2]) -> f32 {
    if pts.len() < 3 {
        return 0.0;
    }
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let cross = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    let mut hull: Vec<Vec2> = Vec::with_capacity(pts.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &Vec2>> = if pass == 0 {
            Box::new(pts.iter())
        } else {
            Box::new(pts.iter().rev())
        };
        for &p in iter {
            while hull.len() >= start + 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    (0..hull.len())
        .map(|i| hull[i].distance(hull[(i + 1) % hull.len()]))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::LOCALS;

    fn setup(preset: &str) -> (Body, Shapes) {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/");
        let body = Body::from_glb(&std::fs::read(format!("{dir}anny-{preset}.glb")).unwrap()).unwrap();
        let shapes = Shapes::from_bytes(&std::fs::read(format!("{dir}anny-{preset}-shapes.bin")).unwrap()).unwrap();
        (body, shapes)
    }

    #[test]
    fn a_square_and_a_circle_by_their_hulls() {
        let mut sq = vec![Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y, Vec2::splat(0.5)];
        assert!((hull_perimeter(&mut sq) - 4.0).abs() < 1e-6);
        let mut c: Vec<Vec2> = (0..360).map(|k| Vec2::from_angle((k as f32).to_radians())).collect();
        assert!((hull_perimeter(&mut c) - std::f32::consts::TAU).abs() < 1e-3);
    }

    #[test]
    fn the_presets_measure_like_adults() {
        for (name, chest, waist, hips) in [
            ("male", (0.85, 1.05), (0.70, 0.90), (0.85, 1.05)),
            ("female", (0.78, 0.98), (0.62, 0.82), (0.85, 1.05)),
        ] {
            let (body, shapes) = setup(name);
            let tape = Tape::new(&shapes, &body).unwrap();
            let base = shapes.base(&body).unwrap();
            let m = tape.measure(&base);
            eprintln!("{name}: {m:?}");
            assert!((m.height - (body.max.y - body.min.y)).abs() < 0.001);
            assert!((m.kg - load::body_mass(&body)).abs() < 0.5, "{m:?}");
            assert!((chest.0..chest.1).contains(&m.chest), "{name} chest {m:?}");
            assert!((waist.0..waist.1).contains(&m.waist), "{name} waist {m:?}");
            assert!((hips.0..hips.1).contains(&m.hips), "{name} hips {m:?}");
            assert!(m.waist < m.chest && m.waist < m.hips, "{m:?}");
            assert!(
                (0.30..0.45).contains(&m.neck) && (0.45..0.70).contains(&m.thigh),
                "{m:?}"
            );
            assert!(
                (0.30..0.45).contains(&m.calf) && (0.22..0.38).contains(&m.upperarm),
                "{m:?}"
            );
        }
    }

    #[test]
    fn a_measure_moves_its_own_girth() {
        let (body, shapes) = setup("male");
        let tape = Tape::new(&shapes, &body).unwrap();
        let base = shapes.base(&body).unwrap();
        let p = shapes.preset();
        let at = |name: &str, v: f32| {
            let mut l = [0.0; LOCALS.len()];
            l[LOCALS.iter().position(|x| *x == name).unwrap()] = v;
            tape.measure(&shapes.positions(&base, p, &l))
        };
        let m0 = tape.measure(&shapes.positions(&base, p, &[0.0; LOCALS.len()]));
        for (name, get) in [
            ("waist", (|m: &Measures| m.waist) as fn(&Measures) -> f32),
            ("hips", |m| m.hips),
            ("bust", |m| m.chest),
            ("thigh", |m| m.thigh),
            ("calf", |m| m.calf),
            ("upperarm", |m| m.upperarm),
            ("neck", |m| m.neck),
        ] {
            let (up, down) = (at(name, 0.8), at(name, -0.8));
            eprintln!("{name}: {:.3} {:.3} {:.3}", get(&down), get(&m0), get(&up));
            assert!(get(&up) > get(&m0) + 0.01 && get(&down) < get(&m0) - 0.01, "{name}");
        }
    }
}
