//! The body's parts keep out of each other: a hand or a forearm does not go
//! into the trunk, the thighs or the head.
//!
//! A region is a solid around an axis of bones (the spine, a femur, the
//! neck and the head). Each segment of the axis rides on its bone; around
//! it, the solid's radius is measured on the mesh in the anatomical
//! position, for every 2 cm along the segment and every 15° around it: the
//! farthest skin vertex the region has there. A point is inside when it is
//! nearer the axis than that radius, by the difference; the way out is
//! straight away from the axis. Star-shaped about their axis, the trunk, a
//! thigh and the head are close to that, and the coarse mesh is not much
//! finer.
//!
//! A part is a sample of its skin vertices, moved by the pose's skinning.
//! What already touches in the anatomical position (a hand by the thigh)
//! counts from there: only going deeper than at rest is a collision.

use std::f32::consts::TAU;

use glam::{Mat4, Vec3};

use crate::joints::Side;
use crate::{Body, Pose};

/// A part that moves into others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    Hand,
    Forearm,
}

#[derive(Clone, Debug)]
pub struct Part {
    /// `hand_l`, `forearm_r`…
    pub name: String,
    pub kind: PartKind,
    pub side: Side,
    verts: Vec<u32>,
}

/// A stretch of a region's axis, carried by its bone.
#[derive(Clone, Debug)]
struct Segment {
    bone: usize,
    /// Its ends in the bone's frame.
    a: Vec3,
    b: Vec3,
    /// A direction across the axis, in the bone's frame: where the sectors start.
    across: Vec3,
    /// The part of the segment the solid covers, in units of its length:
    /// past 0 or 1 at the region's ends (the buttocks below the pelvis).
    t0: f32,
    t1: f32,
    /// The solid's radius by bin along the segment, then by sector around it.
    radius: Vec<Vec<f32>>,
}

#[derive(Clone, Debug)]
pub struct Region {
    /// `trunk`, `thigh_l`, `thigh_r`, `head`.
    pub name: &'static str,
    segments: Vec<Segment>,
}

/// A part's deepest point inside a region.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub region: usize,
    /// Metres past what the anatomical position already has.
    pub depth: f32,
    /// The way out: straight away from the region's axis, world space.
    pub out: Vec3,
    /// The sample that is deepest, world space.
    pub at: Vec3,
}

/// The regions' axes placed for one pose: the arms move only themselves.
pub struct Skinned {
    /// By region, by segment: its ends and its across direction, world space.
    segments: Vec<Vec<(Vec3, Vec3, Vec3)>>,
}

#[derive(Clone, Debug)]
pub struct Collider {
    pub parts: Vec<Part>,
    pub regions: Vec<Region>,
    /// Depth of each part in each region in the anatomical position.
    rest: Vec<Vec<f32>>,
}

/// At most this many samples of a part.
const PART_SAMPLES: usize = 48;

/// A region: which bones' vertices make it, its axis (bones' joints), and
/// how far (metres) the solid reaches below its first point and above its
/// last; the head's last point is its joint raised by `above`. Its grid:
/// sectors around the axis and the length of a bin along it, as fine as
/// the mesh there is dense (the trunk's shape turns fast at the sides).
struct RegionDef {
    name: &'static str,
    owns: fn(&str) -> bool,
    axis: &'static [&'static str],
    below: f32,
    above: f32,
    sectors: usize,
    bin: f32,
}

fn trunk_bone(b: &str) -> bool {
    b.starts_with("spine")
        || b.starts_with("pelvis")
        || b.starts_with("clavicle")
        || b.starts_with("shoulder01")
        || b == "root"
}
fn thigh_l(b: &str) -> bool {
    b.starts_with("upperleg") && b.ends_with(".L")
}
fn thigh_r(b: &str) -> bool {
    b.starts_with("upperleg") && b.ends_with(".R")
}
fn head_bone(b: &str) -> bool {
    b == "head" || b.starts_with("neck")
}

const REGIONS: &[RegionDef] = &[
    RegionDef {
        name: "trunk",
        owns: trunk_bone,
        axis: &["spine05", "spine04", "spine03", "spine02", "spine01", "neck01"],
        below: 0.16,
        above: 0.0,
        sectors: 36,
        bin: 0.015,
    },
    RegionDef {
        name: "thigh_l",
        owns: thigh_l,
        axis: &["upperleg01.L", "upperleg02.L", "lowerleg01.L"],
        below: 0.0,
        above: 0.08,
        sectors: 18,
        bin: 0.03,
    },
    RegionDef {
        name: "thigh_r",
        owns: thigh_r,
        axis: &["upperleg01.R", "upperleg02.R", "lowerleg01.R"],
        below: 0.0,
        above: 0.08,
        sectors: 18,
        bin: 0.03,
    },
    RegionDef {
        name: "head",
        owns: head_bone,
        axis: &["neck01", "head"],
        below: 0.0,
        above: 0.2,
        sectors: 24,
        bin: 0.02,
    },
];

fn part_of(bone: &str) -> Option<(PartKind, Side)> {
    let side = if bone.ends_with(".L") {
        Side::Left
    } else if bone.ends_with(".R") {
        Side::Right
    } else {
        return None;
    };
    if bone.starts_with("wrist") || bone.starts_with("metacarpal") || bone.starts_with("finger") {
        Some((PartKind::Hand, side))
    } else if bone.starts_with("lowerarm") {
        Some((PartKind::Forearm, side))
    } else {
        None
    }
}

/// Where a point sits about a segment: along it (in units of its length),
/// the vector from the axis to it, and that vector's angle from the
/// across direction.
fn about(p: Vec3, a: Vec3, b: Vec3, across: Vec3) -> (f32, Vec3, f32) {
    let d = b - a;
    let len2 = d.length_squared().max(1e-8);
    let t = (p - a).dot(d) / len2;
    let radial = p - (a + d * t);
    let axis = d / len2.sqrt();
    let u = (across - axis * across.dot(axis)).normalize_or_zero();
    let w = axis.cross(u);
    let angle = radial.dot(w).atan2(radial.dot(u)).rem_euclid(TAU);
    (t, radial, angle)
}

/// The distance from a point to a segment's stretch nearest it.
fn to_segment(p: Vec3, a: Vec3, b: Vec3, t: f32) -> f32 {
    (p - (a + (b - a) * t.clamp(0.0, 1.0))).length()
}

impl Segment {
    fn bins(&self) -> usize {
        self.radius.len()
    }

    /// The solid's radius at `t` and `angle`, between the bins and sectors.
    fn radius_at(&self, t: f32, angle: f32) -> f32 {
        let n = self.bins();
        let x = ((t - self.t0) / (self.t1 - self.t0) * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
        let (i0, fi) = (x.floor() as usize, x.fract());
        let i1 = (i0 + 1).min(n - 1);
        let sectors = self.radius[0].len();
        let y = (angle / TAU * sectors as f32 - 0.5).rem_euclid(sectors as f32);
        let (j0, fj) = (y.floor() as usize % sectors, y.fract());
        let j1 = (j0 + 1) % sectors;
        let row = |i: usize| self.radius[i][j0] * (1.0 - fj) + self.radius[i][j1] * fj;
        row(i0) * (1.0 - fi) + row(i1) * fi
    }

    /// Fills the cells no vertex reached: an empty sector between the
    /// nearest filled ones, an empty bin as the nearest filled bin.
    fn fill_gaps(&mut self) {
        for row in &mut self.radius {
            let sectors = row.len();
            let filled: Vec<usize> = (0..sectors).filter(|&j| row[j] > 0.0).collect();
            if filled.is_empty() {
                continue;
            }
            let copy = row.clone();
            for j in 0..sectors {
                if copy[j] > 0.0 {
                    continue;
                }
                let gap = |from: usize, to: usize| (to as isize - from as isize).rem_euclid(sectors as isize) as f32;
                let after = *filled
                    .iter()
                    .min_by(|&&a, &&b| gap(j, a).total_cmp(&gap(j, b)))
                    .unwrap();
                let before = *filled
                    .iter()
                    .min_by(|&&a, &&b| gap(a, j).total_cmp(&gap(b, j)))
                    .unwrap();
                let (da, db) = (gap(j, after), gap(before, j));
                row[j] = (copy[after] * db + copy[before] * da) / (da + db).max(1.0);
            }
        }
        let n = self.radius.len();
        let empty = |r: &Vec<f32>| r.iter().all(|&x| x == 0.0);
        for i in 0..n {
            if empty(&self.radius[i]) {
                let near = (1..n).find_map(|k| {
                    [i.checked_sub(k), Some(i + k).filter(|&x| x < n)]
                        .into_iter()
                        .flatten()
                        .find(|&x| !empty(&self.radius[x]))
                });
                if let Some(x) = near {
                    self.radius[i] = self.radius[x].clone();
                }
            }
        }
    }
}

impl Collider {
    pub fn new(body: &Body, anatomical: &Pose) -> Collider {
        let world = anatomical.world(body);
        let mut mats = Vec::new();
        anatomical.joint_matrices(body, &mut mats);
        let skin: Vec<Vec3> = body.vertices.iter().map(|v| v.skinned(&mats)).collect();
        let joint = |n: &str| body.bone(n).map(|b| world[b].w_axis.truncate());

        let mut regions = Vec::new();
        for def in REGIONS {
            let Some(points) = def.axis.iter().map(|n| joint(n)).collect::<Option<Vec<Vec3>>>() else {
                continue;
            };
            let head = def.name == "head";
            let n = points.len() - if head { 0 } else { 1 };
            let mut segments: Vec<Segment> = (0..n)
                .map(|i| {
                    let bone = body.bone(def.axis[i]).unwrap();
                    let inv = world[bone].inverse();
                    let a = points[i];
                    let b = if i + 1 < points.len() {
                        points[i + 1]
                    } else {
                        a + Vec3::Y * def.above
                    };
                    let len = a.distance(b).max(1e-3);
                    // The head's own segment reaches down over the jaw.
                    let t0 = if i == 0 {
                        -def.below / len
                    } else if head {
                        -0.08 / len
                    } else {
                        0.0
                    };
                    let t1 = if i == n - 1 && !head {
                        1.0 + def.above / len
                    } else {
                        1.0
                    };
                    let bins = (((t1 - t0) * len / def.bin).ceil() as usize).max(1);
                    Segment {
                        bone,
                        a: inv.transform_point3(a),
                        b: inv.transform_point3(b),
                        across: inv.transform_vector3(Vec3::Z),
                        t0,
                        t1,
                        radius: vec![vec![0.0; def.sectors]; bins],
                    }
                })
                .collect();
            let placed: Vec<(Vec3, Vec3, Vec3)> = segments
                .iter()
                .map(|s| {
                    let m = &world[s.bone];
                    (
                        m.transform_point3(s.a),
                        m.transform_point3(s.b),
                        m.transform_vector3(s.across),
                    )
                })
                .collect();
            // Each of the region's vertices widens the solid where it is
            // nearest the axis.
            for (i, v) in body.vertices.iter().enumerate() {
                if !(def.owns)(&body.bones[v.dominant_bone()].name) {
                    continue;
                }
                let p = skin[i];
                let best = segments
                    .iter()
                    .zip(&placed)
                    .enumerate()
                    .filter_map(|(k, (s, &(a, b, across)))| {
                        let (t, radial, angle) = about(p, a, b, across);
                        (t >= s.t0 && t <= s.t1).then(|| (to_segment(p, a, b, t), k, t, radial.length(), angle))
                    })
                    .min_by(|x, y| x.0.total_cmp(&y.0));
                if let Some((_, k, t, r, angle)) = best {
                    let s = &mut segments[k];
                    let nb = s.bins();
                    let bin = ((t - s.t0) / (s.t1 - s.t0) * nb as f32)
                        .floor()
                        .clamp(0.0, (nb - 1) as f32) as usize;
                    let sector = (angle / TAU * def.sectors as f32).floor() as usize % def.sectors;
                    s.radius[bin][sector] = s.radius[bin][sector].max(r);
                }
            }
            for s in &mut segments {
                s.fill_gaps();
            }
            regions.push(Region {
                name: def.name,
                segments,
            });
        }

        let mut all: Vec<(PartKind, Side, Vec<u32>)> = Vec::new();
        for (i, v) in body.vertices.iter().enumerate() {
            if let Some((kind, side)) = part_of(&body.bones[v.dominant_bone()].name) {
                match all.iter_mut().find(|p| p.0 == kind && p.1 == side) {
                    Some(p) => p.2.push(i as u32),
                    None => all.push((kind, side, vec![i as u32])),
                }
            }
        }
        all.sort_by_key(|p| (p.1 == Side::Right, p.0 == PartKind::Forearm));
        let parts = all
            .into_iter()
            .map(|(kind, side, verts)| {
                let step = verts.len().div_ceil(PART_SAMPLES);
                Part {
                    name: format!(
                        "{}_{}",
                        if kind == PartKind::Hand { "hand" } else { "forearm" },
                        if side == Side::Left { "l" } else { "r" }
                    ),
                    kind,
                    side,
                    verts: verts.into_iter().step_by(step).collect(),
                }
            })
            .collect();

        let mut c = Collider {
            parts,
            regions,
            rest: Vec::new(),
        };
        let skinned = c.skin(body, anatomical);
        c.rest = (0..c.parts.len())
            .map(|p| {
                (0..c.regions.len())
                    .map(|r| c.raw_depth(body, &mats, &skinned, p, r).map(|h| h.depth).unwrap_or(0.0))
                    .collect()
            })
            .collect();
        c
    }

    pub fn part(&self, kind: PartKind, side: Side) -> Option<usize> {
        self.parts.iter().position(|p| p.kind == kind && p.side == side)
    }

    /// The regions' axes in a pose.
    pub fn skin(&self, body: &Body, pose: &Pose) -> Skinned {
        let world = pose.world(body);
        Skinned {
            segments: self
                .regions
                .iter()
                .map(|r| {
                    r.segments
                        .iter()
                        .map(|s| {
                            let m: &Mat4 = &world[s.bone];
                            (
                                m.transform_point3(s.a),
                                m.transform_point3(s.b),
                                m.transform_vector3(s.across),
                            )
                        })
                        .collect()
                })
                .collect(),
        }
    }

    /// How deep a point is in a region, and the way out, if it is inside.
    fn inside(&self, skinned: &Skinned, region: usize, p: Vec3) -> Option<(f32, Vec3)> {
        let r = &self.regions[region];
        let (_, k, t, radial, angle) = r
            .segments
            .iter()
            .zip(&skinned.segments[region])
            .enumerate()
            .filter_map(|(k, (s, &(a, b, across)))| {
                let (t, radial, angle) = about(p, a, b, across);
                (t >= s.t0 && t <= s.t1).then(|| (to_segment(p, a, b, t), k, t, radial, angle))
            })
            .min_by(|x, y| x.0.total_cmp(&y.0))?;
        let radius = r.segments[k].radius_at(t, angle);
        let dist = radial.length();
        (dist < radius).then(|| (radius - dist, radial.normalize_or_zero()))
    }

    /// The deepest point of a part inside a region, the anatomical position's included.
    fn raw_depth(&self, body: &Body, mats: &[Mat4], skinned: &Skinned, part: usize, region: usize) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        for &i in &self.parts[part].verts {
            let p = body.vertices[i as usize].skinned(mats);
            if let Some((depth, out)) = self.inside(skinned, region, p) {
                if best.is_none_or(|h| depth > h.depth) {
                    best = Some(Hit {
                        region,
                        depth,
                        out,
                        at: p,
                    });
                }
            }
        }
        best
    }

    /// The part's deepest point inside any region but `skip` (the one a
    /// hand rests on), past the anatomical position's.
    pub fn depth(&self, body: &Body, mats: &[Mat4], skinned: &Skinned, part: usize, skip: &[usize]) -> Option<Hit> {
        (0..self.regions.len())
            .filter(|r| !skip.contains(r))
            .filter_map(|r| {
                let mut h = self.raw_depth(body, mats, skinned, part, r)?;
                h.depth -= self.rest[part][r];
                (h.depth > 0.0).then_some(h)
            })
            .max_by(|a, b| a.depth.total_cmp(&b.depth))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::joints::{Rig, Table};

    fn setup() -> (Body, Rig) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/anny-male.glb");
        let body = Body::from_glb(&std::fs::read(path).unwrap()).unwrap();
        let rig = Rig::new(&body).unwrap();
        (body, rig)
    }

    fn hit(body: &Body, rig: &Rig, c: &Collider, table: &Table, part: &str) -> Option<Hit> {
        let pose = rig.pose_table(body, table);
        let mut mats = Vec::new();
        pose.joint_matrices(body, &mut mats);
        let skinned = c.skin(body, &pose);
        let p = c.parts.iter().position(|x| x.name == part).unwrap();
        c.depth(body, &mats, &skinned, p, &[])
    }

    fn set(rig: &Rig, t: &mut Table, j: &str, row: [f32; 3]) {
        t[rig.joint_index(j).unwrap()] = row;
    }

    #[test]
    fn the_skin_is_the_solids_edge() {
        let (body, rig) = setup();
        let anat = rig.pose_table(&body, &rig.zero());
        let c = Collider::new(&body, &anat);
        let skinned = c.skin(&body, &anat);
        let mut mats = Vec::new();
        anat.joint_matrices(&body, &mut mats);
        for (ri, def) in REGIONS.iter().enumerate() {
            let (mut total, mut inside_5mm, mut outside_5mm) = (0, 0, 0);
            for v in &body.vertices {
                if !(def.owns)(&body.bones[v.dominant_bone()].name) {
                    continue;
                }
                total += 1;
                let p = v.skinned(&mats);
                let axis = skinned.segments[ri]
                    .iter()
                    .map(|&(a, b, _)| {
                        let d = b - a;
                        let t = ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
                        a + d * t
                    })
                    .min_by(|x, y| x.distance(p).total_cmp(&y.distance(p)))
                    .unwrap();
                let toward = (axis - p).normalize_or_zero();
                // A skin point moved 5 mm in is inside, moved 5 mm out is not (mostly).
                if c.inside(&skinned, ri, p + toward * 0.005).is_some() {
                    inside_5mm += 1;
                }
                if c.inside(&skinned, ri, p - toward * 0.005).is_some() {
                    outside_5mm += 1;
                }
            }
            let mut over: Vec<f32> = Vec::new();
            for v in &body.vertices {
                if !(def.owns)(&body.bones[v.dominant_bone()].name) {
                    continue;
                }
                let p = v.skinned(&mats);
                let mut d = 0.0;
                while d < 0.1 && c.inside(&skinned, ri, p + Vec3::ZERO).is_some() {
                    let axis = skinned.segments[ri]
                        .iter()
                        .map(|&(a, b, _)| {
                            let dd = b - a;
                            let t = ((p - a).dot(dd) / dd.length_squared()).clamp(0.0, 1.0);
                            a + dd * t
                        })
                        .min_by(|x, y| x.distance(p).total_cmp(&y.distance(p)))
                        .unwrap();
                    let away = (p - axis).normalize_or_zero();
                    if c.inside(&skinned, ri, p + away * d).is_none() {
                        break;
                    }
                    d += 0.002;
                }
                over.push(d);
            }
            over.sort_by(|a, b| a.total_cmp(b));
            let q = |f: f32| over[((over.len() - 1) as f32 * f) as usize];
            assert!(inside_5mm * 10 > total * 9, "{}: {inside_5mm} of {total} in", def.name);
            // Coarse cells over a shape that turns fast leave the solid a
            // little wider than its skin in places, not much. The head's
            // mouth and eye sockets are skin inside the head: further in.
            let most = if def.name == "head" { 0.015 } else { 0.01 };
            assert!(
                q(0.75) <= most,
                "{}: 5 mm out, {outside_5mm} of {total} still in; p75 {}",
                def.name,
                q(0.75)
            );
        }
    }

    #[test]
    fn a_hand_into_the_pelvis_is_found_and_a_free_one_is_not() {
        let (body, rig) = setup();
        let anat = rig.pose_table(&body, &rig.zero());
        let c = Collider::new(&body, &anat);
        assert_eq!(
            c.parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["hand_l", "forearm_l", "hand_r", "forearm_r"]
        );
        // Standing: nothing, and little at rest.
        for p in ["hand_l", "forearm_l", "hand_r", "forearm_r"] {
            assert!(hit(&body, &rig, &c, &rig.zero(), p).is_none(), "{p}");
        }
        for (p, row) in c.parts.iter().zip(&c.rest) {
            for (r, d) in c.regions.iter().zip(row) {
                // The palm touches the thigh at rest.
                assert!(*d < 0.035, "{} in {} at rest: {d}", p.name, r.name);
            }
        }
        // The lunge's hands on the hips as written: into the trunk, in
        // front of the pelvis, and out is forward.
        let mut t = rig.zero();
        for side in ["l", "r"] {
            set(&rig, &mut t, &format!("shoulder_{side}"), [0.0, 45.0, 80.0]);
            set(&rig, &mut t, &format!("elbow_{side}"), [95.0, 0.0, 0.0]);
        }
        let h = hit(&body, &rig, &c, &t, "hand_l").expect("hand_l inside");
        assert_eq!(c.regions[h.region].name, "trunk", "{h:?}");
        assert!(h.depth > 0.02, "{h:?}");
        assert!(h.out.z > 0.5, "{h:?}");
        // Arms out to the side: free.
        let mut t = rig.zero();
        set(&rig, &mut t, "shoulder_l", [0.0, 90.0, 0.0]);
        assert!(hit(&body, &rig, &c, &t, "hand_l").is_none());
    }
}
