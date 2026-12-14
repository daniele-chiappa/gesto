//! Bodies of any build. For one gender Anny's shape is multilinear in its
//! muscle, weight and height between the anchors of its phenotype grid, so
//! the preset's grid of bodies (`assets/anny/anny-<preset>-shapes.bin`, from
//! `tools/assets/export_anny.py --shapes`) gives every build in between
//! exactly. The bones keep the preset's axes and move their heads with the
//! shape: an angle means the same on every body.
//!
//! On top of the grid, single measures move by MakeHuman's local changes
//! ([`LOCALS`], a block's `build.shape`): fixed offsets, one for the positive
//! values and one for the negative, that add to any build. The file also
//! carries Anny's COCO keypoints as blends of vertices, for the photo wizard.

use std::collections::BTreeMap;

use glam::{Mat4, Vec3};

use crate::{Body, load, motion, spec};

/// The measures a build's `shape` moves, head to feet, each -1..1: Anny's
/// local changes of the same names in `tools/assets/export_anny.py`.
pub const LOCALS: [&str; 18] = [
    "neck",
    "neck_length",
    "shoulders",
    "bust",
    "underbust",
    "waist",
    "hips",
    "belly",
    "buttocks",
    "torso_length",
    "waist_to_hip",
    "upperarm",
    "upperarm_length",
    "forearm_length",
    "thigh",
    "thigh_length",
    "calf",
    "shin_length",
];

/// A value for each of [`LOCALS`], in its order; zero leaves the measure
/// the build's.
pub type Locals = [f32; LOCALS.len()];

/// One side of a local change: the vertices it moves, their offsets (in
/// the file's unit) and the bones' heads' offsets.
#[derive(Clone, Default)]
struct Delta {
    idx: Vec<u16>,
    off: Vec<[i16; 3]>,
    heads: Vec<Vec3>,
}

/// A keypoint as a blend of Anny vertices (weights adding up to one).
#[derive(Clone, Debug)]
pub struct Keypoint {
    pub name: String,
    pub verts: Vec<(u32, f32)>,
}

/// Anny's phenotype values of a build, each 0..1 (0.5 the model's average).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub muscle: f32,
    pub weight: f32,
    pub height: f32,
}

/// A preset's grid of bodies.
#[derive(Clone)]
pub struct Shapes {
    quant: f32,
    preset: Params,
    axes: [Vec<f32>; 3],
    /// The Anny vertex of each of the preset body's vertices.
    map: Vec<u32>,
    anny: usize,
    bones: usize,
    /// Each node's offsets from the preset, `anny` × 3 a node, in `quant`.
    offsets: Vec<i16>,
    /// Each node's bone heads, `bones` a node.
    heads: Vec<Vec3>,
    /// The local changes in [`LOCALS`]' order, +1 then -1 (none moves
    /// nothing: a file of version 1).
    locals: Vec<[Delta; 2]>,
    local_quant: f32,
    keypoints: Vec<Keypoint>,
}

/// A build worked out from a height, a mass and a muscle.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub params: Params,
    /// The body's height (m) and mass (kg).
    pub height: f32,
    pub kg: f32,
    /// The heights the preset reaches, and the masses at this height and
    /// the muscle asked (the muscle found may differ: see `params`).
    pub height_range: (f32, f32),
    pub kg_range: (f32, f32),
    /// The measures moved (`build.shape`).
    pub locals: Locals,
    /// What could not be had as asked, for the report.
    pub notes: Vec<(String, String)>,
}

struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let s = self.b.get(self.at..self.at + n).ok_or("shapes: the file ends early")?;
        self.at += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn name(&mut self) -> Result<String, String> {
        let n = self.take(1)?[0] as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "shapes: a name is not UTF-8".to_string())
    }
    fn u16s(&mut self, n: usize) -> Result<Vec<u16>, String> {
        Ok(self
            .take(n * 2)?
            .chunks_exact(2)
            .map(|x| u16::from_le_bytes(x.try_into().unwrap()))
            .collect())
    }
    fn vec3s(&mut self, n: usize) -> Result<Vec<Vec3>, String> {
        Ok(self
            .take(n * 12)?
            .chunks_exact(12)
            .map(|x| {
                let f = |i: usize| f32::from_le_bytes(x[i..i + 4].try_into().unwrap());
                Vec3::new(f(0), f(4), f(8))
            })
            .collect())
    }
}

impl Shapes {
    pub fn from_bytes(b: &[u8]) -> Result<Shapes, String> {
        let mut c = Cursor { b, at: 0 };
        if c.take(4)? != b"GSHP" {
            return Err("shapes: not a grid of bodies".into());
        }
        let version = c.u32()?;
        if !(1..=2).contains(&version) {
            return Err("shapes: unknown version".into());
        }
        let (anny, glb, bones, nodes) = (
            c.u32()? as usize,
            c.u32()? as usize,
            c.u32()? as usize,
            c.u32()? as usize,
        );
        let quant = c.f32()?;
        let preset = Params {
            muscle: c.f32()?,
            weight: c.f32()?,
            height: c.f32()?,
        };
        let mut axes: [Vec<f32>; 3] = Default::default();
        for a in &mut axes {
            let n = c.u32()? as usize;
            for _ in 0..n {
                a.push(c.f32()?);
            }
        }
        if axes.iter().map(Vec::len).product::<usize>() != nodes {
            return Err("shapes: the nodes are not the axes' grid".into());
        }
        let map: Vec<u32> = c
            .take(glb * 4)?
            .chunks_exact(4)
            .map(|x| u32::from_le_bytes(x.try_into().unwrap()))
            .collect();
        if map.iter().any(|&a| a as usize >= anny) {
            return Err("shapes: a vertex maps outside the body".into());
        }
        let offsets = c
            .take(nodes * anny * 3 * 2)?
            .chunks_exact(2)
            .map(|x| i16::from_le_bytes(x.try_into().unwrap()))
            .collect();
        let heads = c.vec3s(nodes * bones)?;
        let mut locals: Vec<[Delta; 2]> = Vec::new();
        let mut local_quant = 0.0;
        let mut keypoints = Vec::new();
        if version >= 2 {
            locals = LOCALS.iter().map(|_| Default::default()).collect();
            let n = c.u32()? as usize;
            local_quant = c.f32()?;
            for _ in 0..n {
                let name = c.name()?;
                let mut sides: [Delta; 2] = Default::default();
                for d in &mut sides {
                    let m = c.u32()? as usize;
                    d.idx = c.u16s(m)?;
                    let off = c.u16s(m * 3)?;
                    d.off = off
                        .chunks_exact(3)
                        .map(|x| [x[0] as i16, x[1] as i16, x[2] as i16])
                        .collect();
                    d.heads = c.vec3s(bones)?;
                    if d.idx.iter().any(|&i| i as usize >= anny) {
                        return Err("shapes: a local change moves a vertex outside the body".into());
                    }
                }
                // A change the engine does not know is left out.
                if let Some(k) = LOCALS.iter().position(|l| *l == name) {
                    locals[k] = sides;
                }
            }
            let k = c.u32()? as usize;
            for _ in 0..k {
                let name = c.name()?;
                let m = c.u32()? as usize;
                let idx = c.u16s(m)?;
                let w: Vec<f32> = c
                    .take(m * 4)?
                    .chunks_exact(4)
                    .map(|x| f32::from_le_bytes(x.try_into().unwrap()))
                    .collect();
                if idx.iter().any(|&i| i as usize >= anny) {
                    return Err("shapes: a keypoint outside the body".into());
                }
                keypoints.push(Keypoint {
                    name,
                    verts: idx.iter().map(|&i| i as u32).zip(w).collect(),
                });
            }
        }
        Ok(Shapes {
            quant,
            preset,
            axes,
            map,
            anny,
            bones,
            offsets,
            heads,
            locals,
            local_quant,
            keypoints,
        })
    }

    /// Whether the file has the local changes (`build.shape`).
    pub fn has_locals(&self) -> bool {
        !self.locals.is_empty()
    }

    /// Anny's COCO keypoints (none in a file of version 1).
    pub fn keypoints(&self) -> &[Keypoint] {
        &self.keypoints
    }

    /// How many vertices Anny's mesh has, and the Anny vertex of each of
    /// the preset body's (the body splits them at UV seams).
    pub fn anny(&self) -> (usize, &[u32]) {
        (self.anny, &self.map)
    }

    /// The preset body's triangles on Anny's vertices.
    pub fn triangles(&self, preset: &Body) -> Vec<[u32; 3]> {
        preset
            .indices
            .chunks_exact(3)
            .map(|t| [0, 1, 2].map(|k| self.map[t[k] as usize]))
            .collect()
    }

    /// A block's `shape` as values in [`LOCALS`]' order, and what is wrong
    /// with it (an unknown measure, a value out of -1..1: left out or
    /// clamped).
    pub fn locals_of(shape: &BTreeMap<String, f32>) -> (Locals, Vec<(String, String)>) {
        let mut l = [0.0; LOCALS.len()];
        let mut notes = Vec::new();
        for (k, v) in shape {
            match LOCALS.iter().position(|x| x == k) {
                Some(i) => {
                    l[i] = v.clamp(-1.0, 1.0);
                    if l[i] != *v {
                        notes.push((
                            format!("build.shape.{k}"),
                            format!("{v} is not between -1 and 1: {} it is", l[i]),
                        ));
                    }
                }
                None => notes.push((
                    format!("build.shape.{k}"),
                    format!("not a measure, left out; they are {}", LOCALS.join(", ")),
                )),
            }
        }
        (l, notes)
    }

    /// Values in [`LOCALS`]' order as a block's `shape`: the ones that move,
    /// to the hundredth.
    pub fn shape_of(l: &Locals) -> BTreeMap<String, f32> {
        LOCALS
            .iter()
            .zip(l)
            .map(|(k, v)| (k.to_string(), (v * 100.0).round() / 100.0))
            .filter(|(_, v)| *v != 0.0)
            .collect()
    }

    /// The build of the preset itself.
    pub fn preset(&self) -> Params {
        self.preset
    }

    /// The nodes around a build, with their weights (adding up to one).
    fn corners(&self, p: Params) -> Vec<(usize, f32)> {
        let hat = |x: f32, a: &[f32]| -> Vec<(usize, f32)> {
            let x = x.clamp(a[0], a[a.len() - 1]);
            for i in 0..a.len() - 1 {
                if x <= a[i + 1] {
                    let t = (x - a[i]) / (a[i + 1] - a[i]);
                    return vec![(i, 1.0 - t), (i + 1, t)];
                }
            }
            vec![(a.len() - 1, 1.0)]
        };
        let (m, w, h) = (
            hat(p.muscle, &self.axes[0]),
            hat(p.weight, &self.axes[1]),
            hat(p.height, &self.axes[2]),
        );
        let (nw, nh) = (self.axes[1].len(), self.axes[2].len());
        let mut out = Vec::new();
        for &(i, a) in &m {
            for &(j, b) in &w {
                for &(k, c) in &h {
                    if a * b * c > 0.0 {
                        out.push(((i * nw + j) * nh + k, a * b * c));
                    }
                }
            }
        }
        out
    }

    /// The preset's Anny vertices, from its body.
    pub(crate) fn base(&self, preset: &Body) -> Result<Vec<Vec3>, String> {
        if preset.vertices.len() != self.map.len() {
            return Err("shapes: made for another body".into());
        }
        let mut base = vec![Vec3::ZERO; self.anny];
        for (v, &a) in preset.vertices.iter().zip(&self.map) {
            base[a as usize] = Vec3::from(v.position);
        }
        Ok(base)
    }

    /// A build's Anny vertices.
    pub(crate) fn positions(&self, base: &[Vec3], p: Params, l: &Locals) -> Vec<Vec3> {
        let mut out = base.to_vec();
        for (n, w) in self.corners(p) {
            let s = w * self.quant;
            let o = &self.offsets[n * self.anny * 3..(n + 1) * self.anny * 3];
            for (v, d) in out.iter_mut().zip(o.chunks_exact(3)) {
                *v += Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32) * s;
            }
        }
        self.add_locals(&mut out, l);
        out
    }

    /// Some of a build's Anny vertices, by index.
    pub(crate) fn positions_at(&self, base: &[Vec3], p: Params, l: &Locals, idx: &[u32]) -> Vec<Vec3> {
        let corners = self.corners(p);
        idx.iter()
            .map(|&i| {
                let i = i as usize;
                let mut v = base[i];
                for &(n, w) in &corners {
                    let d = &self.offsets[(n * self.anny + i) * 3..(n * self.anny + i) * 3 + 3];
                    v += Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32) * (w * self.quant);
                }
                for (sides, &x) in self.locals.iter().zip(l) {
                    if x == 0.0 {
                        continue;
                    }
                    let d = &sides[if x > 0.0 { 0 } else { 1 }];
                    if let Ok(k) = d.idx.binary_search(&(i as u16)) {
                        let o = d.off[k];
                        v += Vec3::new(o[0] as f32, o[1] as f32, o[2] as f32) * (x.abs() * self.local_quant);
                    }
                }
                v
            })
            .collect()
    }

    /// Adds the local changes' offsets to Anny vertices.
    pub(crate) fn add_locals(&self, out: &mut [Vec3], l: &Locals) {
        for (sides, &v) in self.locals.iter().zip(l) {
            if v == 0.0 {
                continue;
            }
            let d = &sides[if v > 0.0 { 0 } else { 1 }];
            let s = v.abs() * self.local_quant;
            for (&i, o) in d.idx.iter().zip(&d.off) {
                out[i as usize] += Vec3::new(o[0] as f32, o[1] as f32, o[2] as f32) * s;
            }
        }
    }

    /// A build's bone heads.
    pub(crate) fn heads(&self, p: Params, l: &Locals) -> Vec<Vec3> {
        let mut heads = vec![Vec3::ZERO; self.bones];
        for (n, w) in self.corners(p) {
            for (h, x) in heads.iter_mut().zip(&self.heads[n * self.bones..(n + 1) * self.bones]) {
                *h += *x * w;
            }
        }
        for (sides, &v) in self.locals.iter().zip(l) {
            if v == 0.0 {
                continue;
            }
            let d = &sides[if v > 0.0 { 0 } else { 1 }];
            for (h, x) in heads.iter_mut().zip(&d.heads) {
                *h += *x * v.abs();
            }
        }
        heads
    }

    /// The height (m) and mass (kg) of a build.
    fn measure(&self, preset: &Body, base: &[Vec3], p: Params, l: &Locals) -> (f32, f32) {
        let pos = self.positions(base, p, l);
        let (lo, hi) = pos
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v.y), hi.max(v.y)));
        let at = |i: u32| pos[self.map[i as usize] as usize].as_dvec3();
        let vol: f64 = preset
            .indices
            .chunks_exact(3)
            .map(|t| at(t[0]).dot(at(t[1]).cross(at(t[2]))))
            .sum::<f64>()
            / 6.0;
        (hi - lo, (vol.abs() * load::BODY_DENSITY) as f32)
    }

    /// The body of a build: the preset's skin and skeleton reshaped.
    pub fn body(&self, preset: &Body, p: Params, l: &Locals) -> Result<Body, String> {
        let base = self.base(preset)?;
        let pos = self.positions(&base, p, l);
        let mut body = preset.clone();
        self.skin_onto(&mut body, &pos);
        let heads = self.heads(p, l);
        Self::reshape_bones(&mut body, &heads)?;
        Ok(body)
    }

    /// Puts Anny vertices on a body of the preset: positions, and normals
    /// over Anny's vertices (none breaks at a UV seam).
    pub(crate) fn skin_onto(&self, body: &mut Body, pos: &[Vec3]) {
        let mut normals = vec![Vec3::ZERO; self.anny];
        for t in body.indices.chunks_exact(3) {
            let a = [0, 1, 2].map(|k| self.map[t[k] as usize] as usize);
            let n = (pos[a[1]] - pos[a[0]]).cross(pos[a[2]] - pos[a[0]]);
            for i in a {
                normals[i] += n;
            }
        }
        for (v, &a) in body.vertices.iter_mut().zip(&self.map) {
            v.position = pos[a as usize].to_array();
            v.normal = normals[a as usize].normalize_or_zero().to_array();
        }
        let (min, max) = body.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| {
            let p = Vec3::from(v.position);
            (lo.min(p), hi.max(p))
        });
        (body.min, body.max) = (min, max);
    }

    /// The bones of a body moved to new heads, keeping their axes: the
    /// rest transforms and the inverse binds.
    pub(crate) fn reshape_bones(body: &mut Body, heads: &[Vec3]) -> Result<(), String> {
        if heads.len() != body.bones.len() {
            return Err("shapes: made for another skeleton".into());
        }
        let mut world: Vec<Mat4> = Vec::with_capacity(body.bones.len());
        for b in &body.bones {
            let local = Mat4::from_scale_rotation_translation(b.scale, b.rotation, b.translation);
            world.push(b.parent.map_or(local, |p| world[p] * local));
        }
        let reshaped: Vec<Mat4> = world
            .iter()
            .zip(heads)
            .map(|(w, h)| {
                let (s, r, _) = w.to_scale_rotation_translation();
                Mat4::from_scale_rotation_translation(s, r, *h)
            })
            .collect();
        for (i, b) in body.bones.iter_mut().enumerate() {
            let local = b.parent.map_or(reshaped[i], |p| reshaped[p].inverse() * reshaped[i]);
            let (s, r, t) = local.to_scale_rotation_translation();
            (b.scale, b.rotation, b.translation) = (s, r, t);
            b.inverse_bind = reshaped[i].inverse();
        }
        Ok(())
    }

    /// The build nearest to a height (m), a mass (kg) and a muscle (0..1);
    /// what is not given stays the preset's. Anny's weight moves the mass
    /// little at an average muscle: a mass out of the muscle's reach takes
    /// the nearest muscle that reaches it, and says so.
    pub fn fit(&self, preset: &Body, want: &spec::Build) -> Result<Fit, String> {
        let base = self.base(preset)?;
        let (locals, mut notes) = Self::locals_of(&want.shape);
        if !self.has_locals() && locals.iter().any(|&v| v != 0.0) {
            notes.push((
                "build.shape".into(),
                "this body has no measures to move: left out".into(),
            ));
        }
        let wanted = want.muscle.unwrap_or(self.preset.muscle).clamp(0.0, 1.0);
        let mut p = Params {
            muscle: wanted,
            ..self.preset
        };
        let measure = |p: Params| self.measure(preset, &base, p, &locals);
        let reach = |p: Params| {
            (
                measure(Params { weight: 0.0, ..p }).1,
                measure(Params { weight: 1.0, ..p }).1,
            )
        };
        // The height is linear in Anny's height for the rest fixed: two
        // measures place it. The muscle moves it much, the weight little:
        // each muscle tried has its height placed first, and rounds go on
        // until nothing moves.
        let height_for = |q: Params| {
            let (h0, h1) = (
                measure(Params { height: 0.0, ..q }).0,
                measure(Params { height: 1.0, ..q }).0,
            );
            let t = want.height.map_or(q.height, |h| ((h - h0) / (h1 - h0)).clamp(0.0, 1.0));
            (t, (h0, h1))
        };
        let mut height_range = (0.0, 0.0);
        let mut kg_range = (0.0, 0.0);
        // The last round's mass: found with some muscle, or out of reach.
        let mut reached = None;
        // The muscles to try for a mass, nearest the one asked first.
        let mut order: Vec<f32> = std::iter::once(wanted)
            .chain((0..=50).map(|k| k as f32 / 50.0))
            .collect();
        order.sort_by(|a, b| (a - wanted).abs().total_cmp(&(b - wanted).abs()));
        for _ in 0..8 {
            let before = p;
            (p.height, height_range) = height_for(p);
            if let Some(kg) = want.weight {
                let found = order.iter().find_map(|&m| {
                    let mut q = Params { muscle: m, ..p };
                    q.height = height_for(q).0;
                    let (lo, hi) = reach(q);
                    (lo <= kg && kg <= hi).then_some((q, lo, hi))
                });
                reached = Some(found.is_some());
                let (q, lo, hi) = found.unwrap_or_else(|| {
                    let mut q = Params { muscle: wanted, ..p };
                    q.height = height_for(q).0;
                    let (lo, hi) = reach(q);
                    (q, lo, hi)
                });
                p = q;
                kg_range = (lo, hi);
                p.weight = if kg <= lo {
                    0.0
                } else if kg >= hi {
                    1.0
                } else {
                    // The mass grows with Anny's weight: halve the interval.
                    let (mut a, mut b) = (0.0f32, 1.0f32);
                    for _ in 0..24 {
                        let w = (a + b) / 2.0;
                        if measure(Params { weight: w, ..p }).1 < kg {
                            a = w;
                        } else {
                            b = w;
                        }
                    }
                    (a + b) / 2.0
                };
            }
            let moved =
                (p.height - before.height).abs() + (p.weight - before.weight).abs() + (p.muscle - before.muscle).abs();
            if moved < 1e-4 {
                break;
            }
        }
        if let Some(h) = want.height {
            let (h0, h1) = height_range;
            if !(h0 - 0.005..=h1 + 0.005).contains(&h) {
                notes.push((
                    "build.height".into(),
                    format!(
                        "this body goes from {h0:.2} to {h1:.2} m: {:.2} m it is",
                        h.clamp(h0, h1)
                    ),
                ));
            }
        }
        if let Some(kg) = want.weight {
            let (lo, hi) = kg_range;
            kg_range = reach(Params { muscle: wanted, ..p });
            if reached == Some(false) {
                notes.push((
                    "build.weight".into(),
                    format!(
                        "at this height the body weighs {lo:.0} to {hi:.0} kg: {:.0} kg it is",
                        kg.clamp(lo, hi)
                    ),
                ));
            } else if (p.muscle - wanted).abs() > 0.01 {
                let (lo, hi) = kg_range;
                notes.push((
                    "build.muscle".into(),
                    format!(
                        "{kg:.0} kg at this height is out of reach with muscle {wanted:.2} ({lo:.0} to {hi:.0} kg): the muscle is {:.2}",
                        p.muscle
                    ),
                ));
            }
        }
        let (height, kg) = measure(p);
        if want.weight.is_none() {
            kg_range = reach(Params { muscle: wanted, ..p });
        }
        Ok(Fit {
            params: p,
            height,
            kg,
            height_range,
            kg_range,
            locals,
            notes,
        })
    }
}

impl Fit {
    /// What could not be had as asked, as the report's warnings.
    pub fn warnings(&self) -> Vec<motion::Issue> {
        self.notes
            .iter()
            .map(|(at, message)| motion::Issue {
                level: motion::Level::Warning,
                at: at.clone(),
                message: message.clone(),
            })
            .collect()
    }
}

/// A build as the command line writes it: `height=1.80,weight=82,muscle=0.6`,
/// any of the three, and measures of [`LOCALS`] (`waist=0.3`).
pub fn parse_build(s: &str) -> Result<spec::Build, String> {
    let mut b = spec::Build::default();
    for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (k, v) = part
            .split_once('=')
            .ok_or_else(|| format!("build `{part}`: key=value"))?;
        let v: f32 = v.trim().parse().map_err(|_| format!("build `{part}`: not a number"))?;
        match k.trim() {
            "height" => b.height = Some(v),
            "weight" => b.weight = Some(v),
            "muscle" => b.muscle = Some(v),
            k if LOCALS.contains(&k) => {
                b.shape.insert(k.to_string(), v);
            }
            k => {
                return Err(format!(
                    "build `{k}`: height, weight, muscle or a measure ({})",
                    LOCALS.join(", ")
                ));
            }
        }
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Body, Shapes) {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/");
        let body = Body::from_glb(&std::fs::read(format!("{dir}anny-male.glb")).unwrap()).unwrap();
        let shapes = Shapes::from_bytes(&std::fs::read(format!("{dir}anny-male-shapes.bin")).unwrap()).unwrap();
        (body, shapes)
    }

    #[test]
    fn the_preset_build_is_the_preset() {
        let (preset, shapes) = setup();
        let body = shapes.body(&preset, shapes.preset(), &[0.0; LOCALS.len()]).unwrap();
        let far = preset
            .vertices
            .iter()
            .zip(&body.vertices)
            .map(|(a, b)| Vec3::from(a.position).distance(Vec3::from(b.position)))
            .fold(0.0f32, f32::max);
        assert!(far < 0.001, "{far}");
        for (a, b) in preset.bones.iter().zip(&body.bones) {
            assert!(a.translation.distance(b.translation) < 0.002, "{}", a.name);
            assert!(a.rotation.angle_between(b.rotation) < 0.01, "{}", a.name);
        }
        let n = preset
            .vertices
            .iter()
            .zip(&body.vertices)
            .map(|(a, b)| Vec3::from(a.normal).dot(Vec3::from(b.normal)))
            .fold(1.0f32, f32::min);
        assert!(n > 0.9, "{n}");
    }

    #[test]
    fn a_build_takes_its_height_and_weight() {
        let (preset, shapes) = setup();
        let want = spec::Build {
            height: Some(1.82),
            weight: Some(80.0),
            muscle: Some(0.5),
            ..Default::default()
        };
        let fit = shapes.fit(&preset, &want).unwrap();
        assert!(fit.notes.is_empty(), "{:?}", fit.notes);
        assert!((fit.height - 1.82).abs() < 0.005, "{fit:?}");
        assert!((fit.kg - 80.0).abs() < 0.5, "{fit:?}");
        let body = shapes.body(&preset, fit.params, &fit.locals).unwrap();
        assert!((body.max.y - body.min.y - 1.82).abs() < 0.005);
        assert!((load::body_mass(&body) - 80.0).abs() < 0.5);
        // The skeleton grows with it: the rig still builds and the feet stay
        // under the hips.
        let rig = crate::joints::Rig::new(&body).unwrap();
        let _ = rig;
        let heel = body.bones.iter().position(|b| b.name == "foot.L").unwrap();
        let hip = body.bones.iter().position(|b| b.name == "upperleg01.L").unwrap();
        let at = |i: usize| body.bones[i].inverse_bind.inverse().w_axis.truncate();
        assert!(at(hip).y - at(heel).y > 0.8, "{:?} {:?}", at(hip), at(heel));
    }

    #[test]
    fn a_heavy_build_takes_the_muscle_that_reaches_it() {
        let (preset, shapes) = setup();
        let want = spec::Build {
            height: Some(1.75),
            weight: Some(100.0),
            muscle: None,
            ..Default::default()
        };
        let fit = shapes.fit(&preset, &want).unwrap();
        assert_eq!(fit.notes.len(), 1, "{:?}", fit.notes);
        assert_eq!(fit.notes[0].0, "build.muscle");
        assert!((fit.height - 1.75).abs() < 0.005, "{fit:?}");
        assert!((fit.kg - 100.0).abs() < 0.5, "{fit:?}");
    }

    #[test]
    fn the_catalog_tells_the_presets_as_they_are() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/");
        let body = |name: &str| Body::from_glb(&std::fs::read(format!("{dir}anny-{name}.glb")).unwrap()).unwrap();
        let rig = crate::joints::Rig::new(&body("male")).unwrap();
        let catalog = crate::catalog::describe(&rig);
        for p in catalog["presets"].as_array().unwrap() {
            let b = body(p["name"].as_str().unwrap());
            let (m, kg) = (b.max.y - b.min.y, load::body_mass(&b));
            assert!((m - p["height_m"].as_f64().unwrap() as f32).abs() < 0.01, "{p} {m}");
            assert!((kg - p["kg"].as_f64().unwrap() as f32).abs() < 0.5, "{p} {kg}");
        }
    }

    #[test]
    fn a_squat_holds_on_a_tall_heavy_build() {
        let (preset, shapes) = setup();
        let want = spec::Build {
            height: Some(1.92),
            weight: Some(98.0),
            muscle: Some(0.7),
            ..Default::default()
        };
        let fit = shapes.fit(&preset, &want).unwrap();
        let body = shapes.body(&preset, fit.params, &fit.locals).unwrap();
        let rig = crate::joints::Rig::new(&body).unwrap();
        let text = crate::exercises::note("squat-libero").unwrap();
        let ex = spec::parse(&spec::block_of_note(text).unwrap()).unwrap();
        let (report, _) = motion::validate_on(&ex, &body, &rig, false);
        assert!(report.ok && report.warnings.is_empty(), "{:#?}", report.warnings);
        assert!((report.body_kg.unwrap() - 98.0).abs() < 1.0, "{:?}", report.body_kg);
    }

    #[test]
    fn out_of_reach_says_how_far_it_goes() {
        let (preset, shapes) = setup();
        let want = spec::Build {
            height: Some(1.70),
            weight: Some(200.0),
            muscle: Some(1.0),
            ..Default::default()
        };
        let fit = shapes.fit(&preset, &want).unwrap();
        assert_eq!(fit.notes.len(), 1, "{:?}", fit.notes);
        assert_eq!(fit.notes[0].0, "build.weight");
        assert!((fit.kg - fit.kg_range.1).abs() < 0.5);
    }
}
