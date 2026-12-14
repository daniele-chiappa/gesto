//! The photo wizard (F8): a body from photos of a person standing in an
//! A-pose, front and side (the back optional), and their height.
//!
//! The browser finds the person (MediaPipe: 33 landmarks and a mask) and
//! hands each photo over as a [`Photo`]; nothing of it leaves the page.
//! Here the preset's body takes the person's shape: Anny's build (muscle,
//! weight; the height is the one declared) and the measures of
//! [`crate::shape::LOCALS`], while each photo has its own camera and its own
//! pose of the arms and legs. What is matched:
//!
//! - Anny's COCO keypoints, projected, against MediaPipe's landmarks;
//! - the body's outline against the mask's, both ways: the points of the
//!   body's smooth silhouette (where the surface turns away from the
//!   camera, along the mesh's edges) lie on the mask's edge, and each point
//!   of the mask's edge has a silhouette point on it.
//!
//! A Levenberg–Marquardt on all of it, with numerical derivatives: the
//! camera first, then the pose, then everything; the silhouette's points
//! and their pairs are found again at each round. The steps are small, so a
//! page can run them between frames ([`Fitter::step`]).

use glam::{Mat3, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::{
    Body,
    joints::{Dof, Rig},
    measure::{Measures, Tape},
    shape::{LOCALS, Locals, Params, Shapes},
    spec,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Front,
    Side,
    Back,
}

/// One photo: the person's mask (0..255 a pixel, the person's share),
/// MediaPipe's 33 landmarks in the mask's pixels (x, y and visibility 0..1)
/// and the focal length in the same pixels when the photo says it (EXIF).
#[derive(Clone, Debug)]
pub struct Photo {
    pub kind: Kind,
    pub w: usize,
    pub h: usize,
    pub mask: Vec<u8>,
    pub landmarks: Vec<[f32; 3]>,
    pub focal: Option<f32>,
}

/// A phone's main camera when the photo does not say: 26 mm (35 mm film).
pub const DEFAULT_F35: f32 = 26.0;

/// The focal length in pixels for a 35 mm-equivalent one and an image size.
pub fn focal_px(f35: f32, w: usize, h: usize) -> f32 {
    f35 / 43.266_6 * (w as f32).hypot(h as f32)
}

/// Anny's COCO keypoints, MediaPipe's landmark for each, and how loosely
/// the two agree (a factor on the landmarks' sigma): the face and the feet
/// are drawn a little apart, the hips much (MediaPipe puts them higher).
const MP: [(&str, usize, f32); 21] = [
    ("nose", 0, 1.5),
    ("left_eye", 2, 1.5),
    ("right_eye", 5, 1.5),
    ("left_ear", 7, 1.5),
    ("right_ear", 8, 1.5),
    ("left_shoulder", 11, 1.0),
    ("right_shoulder", 12, 1.0),
    ("left_elbow", 13, 1.0),
    ("right_elbow", 14, 1.0),
    ("left_wrist", 15, 1.0),
    ("right_wrist", 16, 1.0),
    ("left_hip", 23, 2.5),
    ("right_hip", 24, 2.5),
    ("left_knee", 25, 1.0),
    ("right_knee", 26, 1.0),
    ("left_ankle", 27, 1.0),
    ("right_ankle", 28, 1.0),
    ("left_heel", 29, 1.5),
    ("right_heel", 30, 1.5),
    ("left_big_toe", 31, 2.0),
    ("right_big_toe", 32, 2.0),
];

/// MediaPipe's landmark on the other side (a photo whose left and right
/// came out swapped: a back, often).
fn mirror(i: usize) -> usize {
    match i {
        0 => 0,
        1..=6 => {
            if i <= 3 {
                i + 3
            } else {
                i - 3
            }
        }
        7 | 8 => 15 - i,
        9 | 10 => 19 - i,
        11..=32 => {
            if i % 2 == 1 {
                i + 1
            } else {
                i - 1
            }
        }
        _ => i,
    }
}

/// The pose a photo is fitted with: the arms and the legs.
const ANGLES: [(&str, Dof, f32); 10] = [
    ("shoulder_l", Dof::Flexion, 0.0),
    ("shoulder_l", Dof::Abduction, 35.0),
    ("shoulder_r", Dof::Flexion, 0.0),
    ("shoulder_r", Dof::Abduction, 35.0),
    ("elbow_l", Dof::Flexion, 5.0),
    ("elbow_r", Dof::Flexion, 5.0),
    ("hip_l", Dof::Flexion, 0.0),
    ("hip_l", Dof::Abduction, 4.0),
    ("hip_r", Dof::Flexion, 0.0),
    ("hip_r", Dof::Abduction, 4.0),
];

/// The parameters: muscle, weight, the measures, the focal length's log
/// scale; then each photo's camera (a turn, a position) and pose.
const G: usize = 2 + LOCALS.len() + 1;
const FOCAL: usize = G - 1;
const PER_VIEW: usize = 6 + ANGLES.len();

/// Pixels of the mask a silhouette's point may be off (its sigma), and
/// the landmarks' share of the person's height in pixels.
const SIGMA_EDGE: f32 = 2.0;
const SIGMA_LANDMARK: f32 = 0.012;
/// Residuals beyond this many sigmas count linearly (Huber).
const HUBER: f32 = 2.5;
/// How closely the body keeps the weight declared, kg.
const WEIGHT_SIGMA: f32 = 0.25;
/// Points of each kind a photo keeps.
const SAMPLES: usize = 1500;
/// Rounds of the shape's stage that move the build alone, and the most.
const BUILD_ROUNDS: usize = 10;
const SHAPE_ROUNDS: usize = 60;

/// A pinhole camera: world to camera (x right, y down, z forward), its
/// position, focal length and centre in pixels.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub rot: Quat,
    pub pos: Vec3,
    pub f: f32,
    pub c: Vec2,
}

impl Camera {
    pub fn project(&self, p: Vec3) -> Vec2 {
        let q = self.rot * (p - self.pos);
        Vec2::new(q.x, q.y) / q.z.max(1e-3) * self.f + self.c
    }

    fn depth(&self, p: Vec3) -> f32 {
        (self.rot * (p - self.pos)).z
    }

    /// A camera at `from` looking at `at`, upright.
    pub fn look(from: Vec3, at: Vec3, f: f32, c: Vec2) -> Camera {
        let fwd = (at - from).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let down = fwd.cross(right);
        Camera {
            rot: Quat::from_mat3(&Mat3::from_cols(right, down, fwd).transpose()),
            pos: from,
            f,
            c,
        }
    }
}

/// A signed distance to a mask's edge, in pixels, positive outside.
struct Field {
    w: usize,
    h: usize,
    d: Vec<f32>,
}

/// Distances to the nearest seed pixel (Felzenszwalb and Huttenlocher's
/// exact Euclidean transform, a pass a direction).
fn edt(seed: &[bool], w: usize, h: usize) -> Vec<f32> {
    const INF: f32 = 1e20;
    let mut g: Vec<f32> = seed.iter().map(|&s| if s { 0.0 } else { INF }).collect();
    let n = w.max(h);
    let (mut f, mut d, mut v, mut z) = (vec![0.0; n], vec![0.0; n], vec![0usize; n], vec![0.0f32; n + 1]);
    let mut pass = |g: &mut [f32], len: usize, stride: usize, start: usize| {
        for i in 0..len {
            f[i] = g[start + i * stride];
        }
        let mut k = 0;
        v[0] = 0;
        z[0] = -INF;
        z[1] = INF;
        for q in 1..len {
            loop {
                let p = v[k];
                let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2.0 * (q as f32 - p as f32));
                if s <= z[k] && k > 0 {
                    k -= 1;
                    continue;
                }
                if s <= z[k] {
                    // k == 0: the new parabola is below everywhere.
                    v[0] = q;
                    z[0] = -INF;
                    z[1] = INF;
                    break;
                }
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = INF;
                break;
            }
        }
        k = 0;
        for (q, dq) in d.iter_mut().enumerate().take(len) {
            while z[k + 1] < q as f32 {
                k += 1;
            }
            let p = v[k];
            *dq = (q as f32 - p as f32).powi(2) + f[p];
        }
        for i in 0..len {
            g[start + i * stride] = d[i];
        }
    };
    for y in 0..h {
        pass(&mut g, w, 1, y * w);
    }
    for x in 0..w {
        pass(&mut g, h, w, x);
    }
    g.iter().map(|x| x.sqrt()).collect()
}

impl Field {
    fn new(inside: &[bool], w: usize, h: usize) -> Field {
        let to_in = edt(inside, w, h);
        let outside: Vec<bool> = inside.iter().map(|b| !b).collect();
        let to_out = edt(&outside, w, h);
        let d = (0..w * h)
            .map(|i| if inside[i] { 0.5 - to_out[i] } else { to_in[i] - 0.5 })
            .collect();
        Field { w, h, d }
    }

    fn get(&self, x: isize, y: isize) -> f32 {
        let (cx, cy) = (x.clamp(0, self.w as isize - 1), y.clamp(0, self.h as isize - 1));
        // Off the image: as far again as it is out.
        self.d[cy as usize * self.w + cx as usize] + ((x - cx).abs() + (y - cy).abs()) as f32
    }

    /// Bilinear, between pixel centres.
    fn at(&self, p: Vec2) -> f32 {
        let (x, y) = (p.x - 0.5, p.y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = (x - x0, y - y0);
        let (x0, y0) = (x0 as isize, y0 as isize);
        let a = self.get(x0, y0) * (1.0 - tx) + self.get(x0 + 1, y0) * tx;
        let b = self.get(x0, y0 + 1) * (1.0 - tx) + self.get(x0 + 1, y0 + 1) * tx;
        a * (1.0 - ty) + b * ty
    }

    fn grad(&self, p: Vec2) -> Vec2 {
        Vec2::new(
            self.at(p + Vec2::X) - self.at(p - Vec2::X),
            self.at(p + Vec2::Y) - self.at(p - Vec2::Y),
        )
        .normalize_or_zero()
    }
}

/// Triangles drawn into a pixel grid: the nearest triangle at each pixel's
/// centre, or -1.
fn rasterize(p: &[Vec2], z: &[f32], tris: &[[u32; 3]], w: usize, h: usize) -> Vec<i32> {
    rasterize_depth(p, z, tris, w, h).0
}

/// [`rasterize`], with the depth at each pixel.
fn rasterize_depth(p: &[Vec2], z: &[f32], tris: &[[u32; 3]], w: usize, h: usize) -> (Vec<i32>, Vec<f32>) {
    let mut ids = vec![-1i32; w * h];
    let mut zb = vec![f32::MAX; w * h];
    for (k, t) in tris.iter().enumerate() {
        let [a, b, c] = t.map(|i| p[i as usize]);
        let [za, zb_, zc] = t.map(|i| z[i as usize]);
        if za <= 0.01 || zb_ <= 0.01 || zc <= 0.01 {
            continue;
        }
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-9 {
            continue;
        }
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        let x0 = (lo.x - 0.5).floor().max(0.0) as usize;
        let y0 = (lo.y - 0.5).floor().max(0.0) as usize;
        let x1 = ((hi.x - 0.5).ceil() as isize).min(w as isize - 1);
        let y1 = ((hi.y - 0.5).ceil() as isize).min(h as isize - 1);
        if x1 < 0 || y1 < 0 {
            continue;
        }
        for y in y0..=y1 as usize {
            for x in x0..=x1 as usize {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w0 = (c - b).perp_dot(q - b) / area;
                let w1 = (a - c).perp_dot(q - c) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                    let d = w0 * za + w1 * zb_ + w2 * zc;
                    let i = y * w + x;
                    if d < zb[i] {
                        zb[i] = d;
                        ids[i] = k as i32;
                    }
                }
            }
        }
    }
    (ids, zb)
}

/// A build with its rest vertices and skeleton.
struct Shaped {
    params: Params,
    locals: Locals,
    rest: Vec<Vec3>,
    skel: Body,
    /// The height asked was out of the preset's reach.
    height_clamped: bool,
}

/// A point of the body's silhouette: on the edge from `a` to `b` at `t`.
#[derive(Clone, Copy, Debug)]
struct Edge {
    a: u32,
    b: u32,
    t: f32,
    w: f32,
}

/// A point of the mask's edge: where, its outward normal, its weight.
#[derive(Clone, Copy, Debug)]
struct Sample {
    q: Vec2,
    n: Vec2,
    w: f32,
}

struct View {
    kind: Kind,
    w: usize,
    h: usize,
    inside: Vec<bool>,
    field: Field,
    samples: Vec<Sample>,
    landmarks: Vec<[f32; 3]>,
    /// Whether the landmarks agree with the mask (a person standing, where
    /// the mask is): if not, the photo counts by its outline alone.
    trusted: bool,
    /// The mask's box: its top and bottom rows and its middle (pixels).
    top: f32,
    bottom: f32,
    centre: Vec2,
    /// The focal length from the photo (or the default), pixels.
    f0: f32,
    focal_known: bool,
    base_rot: Quat,
    swap: bool,
    /// The person's height in pixels, about.
    tall: f32,
    /// This round's silhouette points and the mask's points paired with them.
    edges: Vec<Edge>,
    pairs: Vec<(usize, usize)>,
    /// The vertices this round needs posed.
    needed: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Camera,
    Pose,
    Shape,
    Done,
}

/// How the fit went in one photo.
#[derive(Clone, Debug, Serialize)]
pub struct ViewFit {
    pub kind: Kind,
    /// Overlap of the body's outline and the mask (0..1).
    pub iou: f32,
    /// Mean distance of the mask's edge from the body's (mm on the body).
    pub edge_mm: f32,
    /// Points of the body's outline in the photo's pixels, for an overlay.
    pub outline: Vec<[f32; 2]>,
    /// The pose found (degrees), as `ANGLES` names them.
    pub angles: Vec<(String, f32)>,
    /// Where the camera was, metres from the body's feet, and how far.
    pub camera_height: f32,
    pub distance: f32,
    pub f35: f32,
    /// Where the camera stood (the body's frame) and whether the photo's
    /// left and right came out swapped.
    pub camera: [f32; 3],
    pub swapped: bool,
}

/// A person's body from the photos.
#[derive(Clone, Debug, Serialize)]
pub struct PhotoFit {
    pub build: spec::Build,
    pub measures: Measures,
    pub views: Vec<ViewFit>,
    pub notes: Vec<(String, String)>,
}

/// A landmark the fit uses: MediaPipe's index, its sigma's factor, the
/// Anny vertices (and weights) of the keypoint it stands for.
type Key = (usize, f32, Vec<(u32, f32)>);

/// The fit in small steps.
pub struct Fitter {
    shapes: Shapes,
    preset: Body,
    rig: Rig,
    tape: Tape,
    base: Vec<Vec3>,
    tris: Vec<[u32; 3]>,
    edges: Vec<[u32; 2]>,
    infl: Vec<[(u8, f32); 8]>,
    /// A vertex's weight in the outline: less for the head (hair), the
    /// hands (fingers) and the feet (shadows).
    vw: Vec<f32>,
    keys: Vec<Key>,
    tops: Vec<u32>,
    bottoms: Vec<u32>,
    angle_at: Vec<(usize, usize)>,
    forward: Vec3,
    height: f32,
    weight: Option<f32>,
    views: Vec<View>,
    x: Vec<f32>,
    stage: Stage,
    round: usize,
    lambda: f32,
    last: f32,
    calm: usize,
    notes: Vec<(String, String)>,
}

impl Fitter {
    pub fn new(
        shapes: Shapes,
        preset: Body,
        height: f32,
        weight: Option<f32>,
        photos: Vec<Photo>,
    ) -> Result<Fitter, String> {
        let (shapes, preset) = (&shapes, &preset);
        if !shapes.has_locals() || shapes.keypoints().is_empty() {
            return Err("photo: this body's file has no measures or keypoints".into());
        }
        if !(1.0..=2.5).contains(&height) {
            return Err(format!("photo: a height of {height} m?"));
        }
        if !photos.iter().any(|p| p.kind == Kind::Front) || !photos.iter().any(|p| p.kind == Kind::Side) {
            return Err("photo: a photo from the front and one from the side are needed".into());
        }
        let rig = Rig::new(preset)?;
        let tape = Tape::new(shapes, preset)?;
        let base = shapes.base(preset)?;
        let tris = shapes.triangles(preset);
        let (anny, map) = shapes.anny();
        let mut edges: Vec<[u32; 2]> = tris
            .iter()
            .flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]])
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        edges.sort_unstable();
        edges.dedup();
        let mut infl = vec![[(0u8, 0.0f32); 8]; anny];
        let mut vw = vec![1.0f32; anny];
        let mut seen = vec![false; anny];
        for (v, &a) in preset.vertices.iter().zip(map) {
            let a = a as usize;
            if seen[a] {
                continue;
            }
            seen[a] = true;
            for (k, (j, w)) in v.influences().enumerate() {
                infl[a][k] = (j as u8, w);
            }
            let name = &preset.bones[v.dominant_bone()].name;
            vw[a] = if ["wrist", "finger", "metacarpal"].iter().any(|p| name.starts_with(p)) {
                0.3
            } else if ["foot", "toe"].iter().any(|p| name.starts_with(p)) {
                0.5
            } else if crate::measure::is_head(name) {
                0.3
            } else {
                1.0
            };
        }
        // The keypoints from their strongest vertices: thirty keep their place.
        let mut keys = Vec::new();
        for &(name, mp, loose) in &MP {
            let k = shapes
                .keypoints()
                .iter()
                .find(|k| k.name == name)
                .ok_or_else(|| format!("photo: no keypoint {name}"))?;
            let mut v = k.verts.clone();
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            v.truncate(30);
            let s: f32 = v.iter().map(|x| x.1).sum();
            keys.push((mp, loose, v.into_iter().map(|(i, w)| (i, w / s)).collect::<Vec<_>>()));
        }
        let (lo, hi) = base
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v.y), hi.max(v.y)));
        let tops = (0..anny as u32).filter(|&i| base[i as usize].y > hi - 0.03).collect();
        let bottoms = (0..anny as u32).filter(|&i| base[i as usize].y < lo + 0.03).collect();
        let mut angle_at = Vec::new();
        for &(joint, dof, _) in &ANGLES {
            let j = rig
                .joint_index(joint)
                .ok_or_else(|| format!("photo: no joint {joint}"))?;
            let d = rig.joints[j]
                .dofs
                .iter()
                .position(|x| x.dof == dof)
                .ok_or_else(|| format!("photo: {joint} has no {}", dof.name()))?;
            angle_at.push((j, d));
        }
        // Which way the body faces: from the ears to the nose.
        let key = |n: &str| -> Vec3 {
            keys.iter()
                .zip(&MP)
                .find(|(_, m)| m.0 == n)
                .map(|(k, _)| k.2.iter().map(|&(i, w)| base[i as usize] * w).sum())
                .unwrap()
        };
        let f = key("nose") - (key("left_ear") + key("right_ear")) / 2.0;
        let forward = if f.z >= 0.0 { Vec3::Z } else { Vec3::NEG_Z };

        let mut views = Vec::new();
        let mut fit_notes = Vec::new();
        for p in photos {
            if p.mask.len() != p.w * p.h || p.landmarks.len() < 33 {
                return Err("photo: a mask or the landmarks do not fit the photo".into());
            }
            let inside: Vec<bool> = p.mask.iter().map(|&m| m >= 128).collect();
            let field = Field::new(&inside, p.w, p.h);
            let lm = &p.landmarks;
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for (i, _) in inside.iter().enumerate().filter(|(_, b)| **b) {
                let q = Vec2::new((i % p.w) as f32, (i / p.w) as f32);
                lo = lo.min(q);
                hi = hi.max(q + 1.0);
            }
            if hi.y - lo.y < p.h as f32 * 0.2 {
                return Err(format!(
                    "{:?} photo: the person found is too small, or not there",
                    p.kind
                ));
            }
            let tall = hi.y - lo.y;
            let trusted = landmarks_agree(lm, &field, lo.y, hi.y);
            if !trusted {
                fit_notes.push((
                    format!("photo.{}", serde_json::to_value(p.kind).unwrap().as_str().unwrap()),
                    "the landmarks found do not agree with the outline: the outline alone counts".into(),
                ));
            }
            let (shoulders, ankles, wrists) = if trusted {
                (
                    (lm[11][1] + lm[12][1]) / 2.0,
                    (lm[27][1] + lm[28][1]) / 2.0,
                    vec![Vec2::new(lm[15][0], lm[15][1]), Vec2::new(lm[16][0], lm[16][1])],
                )
            } else {
                (lo.y + 0.18 * tall, lo.y + 0.95 * tall, Vec::new())
            };
            let mut samples = Vec::new();
            for y in 1..p.h - 1 {
                for x in 1..p.w - 1 {
                    let i = y * p.w + x;
                    if inside[i] && (!inside[i - 1] || !inside[i + 1] || !inside[i - p.w] || !inside[i + p.w]) {
                        let c = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                        let n = field.grad(c);
                        let q = c - n * field.at(c);
                        let w = if q.y < shoulders - 0.02 * tall || wrists.iter().any(|w| w.distance(q) < 0.06 * tall) {
                            0.3
                        } else if q.y > ankles {
                            0.5
                        } else {
                            1.0
                        };
                        samples.push(Sample { q, n, w });
                    }
                }
            }
            let stride = samples.len().div_ceil(SAMPLES).max(1);
            let samples = samples.into_iter().step_by(stride).collect();
            views.push(View {
                kind: p.kind,
                w: p.w,
                h: p.h,
                inside,
                field,
                samples,
                landmarks: p.landmarks,
                trusted,
                top: lo.y,
                bottom: hi.y,
                centre: (lo + hi) / 2.0,
                f0: p.focal.unwrap_or(focal_px(DEFAULT_F35, p.w, p.h)),
                focal_known: p.focal.is_some(),
                base_rot: Quat::IDENTITY,
                swap: false,
                tall,
                edges: Vec::new(),
                pairs: Vec::new(),
                needed: Vec::new(),
            });
        }
        let mut x = vec![0.0; G + PER_VIEW * views.len()];
        let pre = shapes.preset();
        x[0] = pre.muscle;
        x[1] = pre.weight;
        if let Some(kg) = weight {
            // Start from the build of that weight.
            let fit = shapes.fit(
                preset,
                &spec::Build {
                    height: Some(height),
                    weight: Some(kg),
                    ..Default::default()
                },
            )?;
            x[0] = fit.params.muscle;
            x[1] = fit.params.weight;
        }
        for v in 0..views.len() {
            for (k, a) in ANGLES.iter().enumerate() {
                x[G + PER_VIEW * v + 6 + k] = a.2;
            }
        }
        let mut fitter = Fitter {
            shapes: shapes.clone(),
            preset: preset.clone(),
            rig,
            tape,
            base,
            tris,
            edges,
            infl,
            vw,
            keys,
            tops,
            bottoms,
            angle_at,
            forward,
            height,
            weight,
            views,
            x,
            stage: Stage::Camera,
            round: 0,
            lambda: 1e-2,
            last: f32::MAX,
            calm: 0,
            notes: fit_notes,
        };
        fitter.keys_needed();
        for v in 0..fitter.views.len() {
            fitter.place_camera(v);
        }
        Ok(fitter)
    }

    fn locals(x: &[f32]) -> Locals {
        let mut l = [0.0; LOCALS.len()];
        l.copy_from_slice(&x[2..2 + LOCALS.len()]);
        l
    }

    /// The build of the parameters, at the height declared.
    fn shaped(&self, x: &[f32]) -> Shaped {
        let l = Self::locals(x);
        let mut p = Params {
            muscle: x[0],
            weight: x[1],
            height: 0.0,
        };
        let extent = |p: Params| {
            let top = self.shapes.positions_at(&self.base, p, &l, &self.tops);
            let bottom = self.shapes.positions_at(&self.base, p, &l, &self.bottoms);
            top.iter().map(|v| v.y).fold(f32::MIN, f32::max) - bottom.iter().map(|v| v.y).fold(f32::MAX, f32::min)
        };
        let (h0, h1) = (extent(p), extent(Params { height: 1.0, ..p }));
        let t = (self.height - h0) / (h1 - h0);
        p.height = t.clamp(0.0, 1.0);
        let rest = self.shapes.positions(&self.base, p, &l);
        let heads = self.shapes.heads(p, &l);
        let mut skel = Body {
            vertices: Vec::new(),
            indices: Vec::new(),
            bones: self.preset.bones.clone(),
            min: self.preset.min,
            max: self.preset.max,
        };
        Shapes::reshape_bones(&mut skel, &heads).expect("the preset's skeleton");
        Shaped {
            params: p,
            locals: l,
            rest,
            skel,
            height_clamped: t != p.height,
        }
    }

    fn camera(&self, x: &[f32], v: usize) -> Camera {
        let o = G + PER_VIEW * v;
        let view = &self.views[v];
        Camera {
            rot: Quat::from_scaled_axis(Vec3::new(x[o], x[o + 1], x[o + 2])) * view.base_rot,
            pos: Vec3::new(x[o + 3], x[o + 4], x[o + 5]),
            f: view.f0 * x[FOCAL].exp(),
            c: Vec2::new(view.w as f32, view.h as f32) / 2.0,
        }
    }

    /// The skinning matrices of a photo's pose on a build.
    fn joints(&self, sh: &Shaped, x: &[f32], v: usize) -> Vec<glam::Mat4> {
        let o = G + PER_VIEW * v + 6;
        let mut table = self.rig.zero();
        for (k, &(j, d)) in self.angle_at.iter().enumerate() {
            table[j][d] = x[o + k];
        }
        let pose = self.rig.pose_table(&self.preset, &table);
        let mut mats = Vec::new();
        pose.joint_matrices(&sh.skel, &mut mats);
        mats
    }

    fn skin(&self, rest: &[Vec3], mats: &[glam::Mat4], a: usize) -> Vec3 {
        let p = rest[a];
        self.infl[a]
            .iter()
            .filter(|(_, w)| *w > 0.0)
            .map(|&(j, w)| mats[j as usize].transform_point3(p) * w)
            .sum()
    }

    /// The posed vertices a photo needs this round (the rest left at zero).
    fn posed(&self, sh: &Shaped, x: &[f32], v: usize, all: bool) -> Vec<Vec3> {
        let mats = self.joints(sh, x, v);
        let mut out = vec![Vec3::ZERO; sh.rest.len()];
        if all {
            for (a, o) in out.iter_mut().enumerate() {
                *o = self.skin(&sh.rest, &mats, a);
            }
        } else {
            for &a in &self.views[v].needed {
                out[a as usize] = self.skin(&sh.rest, &mats, a as usize);
            }
        }
        out
    }

    fn landmark(&self, v: usize, mp: usize) -> [f32; 3] {
        let view = &self.views[v];
        view.landmarks[if view.swap { mirror(mp) } else { mp }]
    }

    /// A photo's residuals: landmarks, then (from the pose on) the
    /// silhouette's points and the mask's, then the pose's prior.
    fn view_res(&self, sh: &Shaped, x: &[f32], v: usize, out: &mut Vec<f32>) {
        let view = &self.views[v];
        let cam = self.camera(x, v);
        let posed = self.posed(sh, x, v, false);
        let sl = SIGMA_LANDMARK * view.tall;
        for (mp, loose, verts) in &self.keys {
            let lm = self.landmark(v, *mp);
            let w = if view.trusted && lm[2] > 0.5 {
                1.0 / (sl * loose)
            } else {
                0.0
            };
            let k: Vec3 = verts.iter().map(|&(i, wt)| posed[i as usize] * wt).sum();
            let p = cam.project(k);
            out.push((p.x - lm[0]) * w);
            out.push((p.y - lm[1]) * w);
        }
        let point = |e: &Edge| cam.project(posed[e.a as usize].lerp(posed[e.b as usize], e.t));
        for e in &view.edges {
            out.push(view.field.at(point(e)) / SIGMA_EDGE * e.w);
        }
        for &(s, e) in &view.pairs {
            let s = &view.samples[s];
            out.push((point(&view.edges[e]) - s.q).dot(s.n) / SIGMA_EDGE * s.w);
        }
        // The pose's prior: loose, but tight where this photo cannot see
        // (the arms' and legs' swing forward from the front, their opening
        // from the side).
        let o = G + PER_VIEW * v;
        for (k, a) in ANGLES.iter().enumerate() {
            let blind = match view.kind {
                Kind::Front | Kind::Back => a.1 == Dof::Flexion && a.0 != "elbow_l" && a.0 != "elbow_r",
                Kind::Side => a.1 == Dof::Abduction,
            };
            out.push((x[o + 6 + k] - a.2) / if blind { 8.0 } else { 30.0 });
        }
    }

    /// The build's priors, and the weight declared.
    fn global_res(&self, sh: &Shaped, x: &[f32], out: &mut Vec<f32>) {
        out.push((x[0] - 0.5) / 0.5);
        out.push((x[1] - 0.5) / 0.5);
        for l in &x[2..2 + LOCALS.len()] {
            out.push(l / 0.5);
        }
        let known = self.views.iter().all(|v| v.focal_known);
        out.push(x[FOCAL] / if known { 0.03 } else { 0.3 });
        if let Some(kg) = self.weight {
            out.push((self.tape.mass(&sh.rest) - kg) / WEIGHT_SIGMA);
        }
    }

    fn residuals(&self, x: &[f32], views: &[usize]) -> (Vec<f32>, Vec<usize>) {
        let sh = self.shaped(x);
        let mut out = Vec::new();
        let mut starts = Vec::new();
        self.global_res(&sh, x, &mut out);
        for &v in views {
            starts.push(out.len());
            self.view_res(&sh, x, v, &mut out);
        }
        (out, starts)
    }

    /// The parameters a stage moves, for these photos.
    fn active(&self, views: &[usize]) -> Vec<usize> {
        let mut a = Vec::new();
        if self.stage == Stage::Shape {
            // The build first, then the measures on it: the measures alone
            // would make a fat body of a lean one by its waist and hips.
            a.extend(0..if self.round < BUILD_ROUNDS { 2 } else { FOCAL });
        }
        if self.stage != Stage::Camera || views.len() > 1 {
            a.push(FOCAL);
        }
        for &v in views {
            let o = G + PER_VIEW * v;
            a.extend(o..o + 6);
            if self.stage != Stage::Camera {
                a.extend(o + 6..o + PER_VIEW);
            }
        }
        a
    }

    fn step_size(i: usize) -> f32 {
        if i < 2 {
            0.005
        } else if i < FOCAL {
            0.01
        } else if i == FOCAL {
            1e-3
        } else {
            match (i - G) % PER_VIEW {
                0..=2 => 2e-4,
                3..=5 => 1e-3,
                _ => 0.3,
            }
        }
    }

    /// A parameter's bounds.
    fn bounds(i: usize) -> (f32, f32) {
        if i < 2 {
            (0.0, 1.0)
        } else if i < FOCAL {
            (-1.0, 1.0)
        } else if i == FOCAL {
            (-0.5, 0.5)
        } else if (i - G) % PER_VIEW >= 6 {
            (-60.0, 120.0)
        } else {
            (f32::MIN, f32::MAX)
        }
    }

    fn clamp(x: &mut [f32]) {
        for (i, v) in x.iter_mut().enumerate() {
            let (lo, hi) = Self::bounds(i);
            *v = v.clamp(lo, hi);
        }
    }

    /// The cost of the residuals: the first `plain` (the priors and the
    /// weight declared) squared, the photos' with Huber's robust loss.
    fn cost(r: &[f32], plain: usize) -> f32 {
        r.iter()
            .enumerate()
            .map(|(i, &r)| {
                let a = r.abs();
                if i < plain || a <= HUBER {
                    0.5 * r * r
                } else {
                    HUBER * (a - 0.5 * HUBER)
                }
            })
            .sum()
    }

    /// One Levenberg–Marquardt iteration on these photos; the cost after.
    fn lm(&mut self, views: &[usize]) -> f32 {
        let active = self.active(views);
        let (r0, starts) = self.residuals(&self.x, views);
        // The priors and the weight declared hold as they are: Huber's
        // loss would let a large miss of the weight go cheap.
        let plain = starts.first().copied().unwrap_or(r0.len());
        let cost0 = Self::cost(&r0, plain);
        let rows = r0.len();
        let n = active.len();
        // IRLS weights for Huber.
        let wts: Vec<f32> = r0
            .iter()
            .enumerate()
            .map(|(i, &r)| {
                if i < plain || r.abs() <= HUBER {
                    1.0
                } else {
                    HUBER / r.abs()
                }
            })
            .collect();
        let sh0 = self.shaped(&self.x);
        let mut jac = vec![0.0f32; rows * n];
        for (c, &pi) in active.iter().enumerate() {
            let h = Self::step_size(pi);
            let mut x1 = self.x.clone();
            x1[pi] += h;
            if pi < G {
                let (r1, _) = self.residuals(&x1, views);
                for i in 0..rows {
                    jac[i * n + c] = (r1[i] - r0[i]) / h;
                }
            } else {
                let v = (pi - G) / PER_VIEW;
                let Some(slot) = views.iter().position(|&w| w == v) else {
                    continue;
                };
                let mut r1 = Vec::new();
                self.view_res(&sh0, &x1, v, &mut r1);
                let s = starts[slot];
                for (i, r) in r1.iter().enumerate() {
                    jac[(s + i) * n + c] = (r - r0[s + i]) / h;
                }
            }
        }
        let mut jtj = vec![0.0f64; n * n];
        let mut jtr = vec![0.0f64; n];
        for i in 0..rows {
            let w = wts[i] as f64;
            let row = &jac[i * n..(i + 1) * n];
            for a in 0..n {
                if row[a] == 0.0 {
                    continue;
                }
                let ja = row[a] as f64 * w;
                jtr[a] += ja * r0[i] as f64;
                for b in a..n {
                    jtj[a * n + b] += ja * row[b] as f64;
                }
            }
        }
        for a in 0..n {
            for b in 0..a {
                jtj[a * n + b] = jtj[b * n + a];
            }
        }
        // A parameter on its bound that the descent pushes further out stays
        // where it is this time (its row and column out of the system).
        let pinned: Vec<bool> = active
            .iter()
            .enumerate()
            .map(|(c, &pi)| {
                let (lo, hi) = Self::bounds(pi);
                (self.x[pi] <= lo + 1e-6 && jtr[c] > 0.0) || (self.x[pi] >= hi - 1e-6 && jtr[c] < 0.0)
            })
            .collect();
        self.lambda = self.lambda.clamp(1e-4, 1.0);
        for _ in 0..5 {
            let mut m = jtj.clone();
            let mut rhs = jtr.clone();
            for a in 0..n {
                m[a * n + a] += self.lambda as f64 * (jtj[a * n + a] + 1e-6);
                if pinned[a] {
                    for b in 0..n {
                        m[a * n + b] = 0.0;
                        m[b * n + a] = 0.0;
                    }
                    m[a * n + a] = 1.0;
                    rhs[a] = 0.0;
                }
            }
            let jtr = &rhs;
            let Some(d) = solve(&mut m, jtr, n) else {
                self.lambda *= 10.0;
                continue;
            };
            let mut x1 = self.x.clone();
            for (c, &pi) in active.iter().enumerate() {
                x1[pi] -= d[c] as f32;
            }
            Self::clamp(&mut x1);
            let (r1, _) = self.residuals(&x1, views);
            let cost1 = Self::cost(&r1, plain);
            if cost1 < cost0 {
                self.x = x1;
                self.lambda = (self.lambda / 3.0).max(1e-6);
                return cost1;
            }
            self.lambda *= 4.0;
        }
        cost0
    }

    /// A first camera for a photo: in front of the body (or behind, or at a
    /// side), at the distance that makes the person as tall as they are in
    /// it; then the side and the left and right that fit its landmarks best.
    fn place_camera(&mut self, v: usize) {
        let sh = self.shaped(&self.x);
        // The body from its head's top to its soles, standing as the mask's
        // box: the camera that far, the box's middle where it is.
        let top = self
            .tops
            .iter()
            .map(|&i| sh.rest[i as usize].y)
            .fold(f32::MIN, f32::max);
        let feet = self
            .bottoms
            .iter()
            .map(|&i| sh.rest[i as usize].y)
            .fold(f32::MAX, f32::min);
        let view = &self.views[v];
        let f = view.f0;
        let dist = f * (top - feet) / (view.bottom - view.top);
        let shift = (view.centre - Vec2::new(view.w as f32, view.h as f32) / 2.0) * dist / f;
        let trusted = view.trusted;
        let at = Vec3::new(0.0, (top + feet) / 2.0, 0.0);
        let side = Vec3::Y.cross(self.forward);
        let dirs: Vec<Vec3> = match view.kind {
            Kind::Front => vec![self.forward],
            Kind::Back => vec![-self.forward],
            Kind::Side => vec![side, -side],
        };
        let mut best: Option<(f32, Vec<f32>, Quat, bool)> = None;
        let views = [v];
        for dir in dirs {
            // Without landmarks left and right are the outline's: no swap.
            for swap in if trusted { vec![false, true] } else { vec![false] } {
                let mut cam = Camera::look(at + dir * dist, at, f, Vec2::ZERO);
                let to_world = cam.rot.inverse();
                cam.pos -= to_world * Vec3::new(shift.x, shift.y, 0.0);
                self.views[v].base_rot = cam.rot;
                self.views[v].swap = swap;
                let o = G + PER_VIEW * v;
                self.x[o..o + 3].fill(0.0);
                self.x[o + 3..o + 6].copy_from_slice(&cam.pos.to_array());
                self.lambda = 1e-2;
                self.stage = Stage::Camera;
                let cost = if trusted {
                    let mut cost = f32::MAX;
                    for _ in 0..12 {
                        cost = self.lm(&views);
                    }
                    cost
                } else {
                    // The outline's points, found again as the camera moves;
                    // the options compared by how far the outlines lie apart.
                    for _ in 0..4 {
                        self.outline(v);
                        for _ in 0..4 {
                            self.lm(&views);
                        }
                    }
                    self.outline(v);
                    self.outline_gap(v)
                };
                if best.as_ref().is_none_or(|b| cost < b.0) {
                    best = Some((cost, self.x.clone(), self.views[v].base_rot, swap));
                }
            }
        }
        let (_, x, rot, swap) = best.unwrap();
        self.x = x;
        self.views[v].base_rot = rot;
        self.views[v].swap = swap;
        if !trusted {
            self.outline(v);
        } else {
            self.views[v].edges.clear();
            self.views[v].pairs.clear();
        }
    }

    /// How far the body's outline lies from the mask's in a photo: the mean
    /// over the mask's points, pixels (those with no body point near, far).
    fn outline_gap(&self, v: usize) -> f32 {
        let sh = self.shaped(&self.x);
        let posed = self.posed(&sh, &self.x, v, false);
        let cam = self.camera(&self.x, v);
        let view = &self.views[v];
        let point = |e: &Edge| cam.project(posed[e.a as usize].lerp(posed[e.b as usize], e.t));
        let near: f32 = view
            .pairs
            .iter()
            .map(|&(s, e)| (point(&view.edges[e]) - view.samples[s].q).dot(view.samples[s].n).abs())
            .sum();
        let far = (view.samples.len() - view.pairs.len()) as f32 * 0.03 * view.tall;
        (near + far) / view.samples.len().max(1) as f32
    }

    /// The silhouette's points of a photo for this round, and the mask's
    /// points paired with them.
    fn outline(&mut self, v: usize) {
        let sh = self.shaped(&self.x);
        let posed = self.posed(&sh, &self.x, v, true);
        let cam = self.camera(&self.x, v);
        let view = &self.views[v];
        let mut normals = vec![Vec3::ZERO; posed.len()];
        for t in &self.tris {
            let [a, b, c] = t.map(|i| posed[i as usize]);
            let n = (b - a).cross(c - a);
            for &i in t {
                normals[i as usize] += n;
            }
        }
        let proj: Vec<Vec2> = posed.iter().map(|&p| cam.project(p)).collect();
        let depth: Vec<f32> = posed.iter().map(|&p| cam.depth(p)).collect();
        let ids = rasterize(&proj, &depth, &self.tris, view.w, view.h);
        let filled = |p: Vec2| -> bool {
            let (x, y) = (p.x.floor(), p.y.floor());
            x >= 0.0
                && y >= 0.0
                && (x as usize) < view.w
                && (y as usize) < view.h
                && ids[y as usize * view.w + x as usize] >= 0
        };
        let g: Vec<f32> = posed
            .iter()
            .zip(&normals)
            .map(|(&p, n)| n.normalize_or_zero().dot((cam.pos - p).normalize_or_zero()))
            .collect();
        let mut found = Vec::new();
        for &[a, b] in &self.edges {
            let (ga, gb) = (g[a as usize], g[b as usize]);
            if ga * gb >= 0.0 {
                continue;
            }
            let t = ga / (ga - gb);
            let p3 = posed[a as usize].lerp(posed[b as usize], t);
            let n3 = normals[a as usize]
                .normalize_or_zero()
                .lerp(normals[b as usize].normalize_or_zero(), t);
            let p = cam.project(p3);
            let out = (cam.project(p3 + n3.normalize_or_zero() * 0.01) - p).normalize_or_zero();
            if out == Vec2::ZERO || filled(p + out * 2.0) || !filled(p - out * 2.0) {
                continue;
            }
            found.push(Edge {
                a,
                b,
                t,
                w: self.vw[a as usize].min(self.vw[b as usize]),
            });
        }
        let stride = found.len().div_ceil(2 * SAMPLES).max(1);
        let edges: Vec<Edge> = found.into_iter().step_by(stride).collect();
        let pts: Vec<Vec2> = edges
            .iter()
            .map(|e| cam.project(posed[e.a as usize].lerp(posed[e.b as usize], e.t)))
            .collect();
        let mut pairs = Vec::new();
        for (s, sample) in view.samples.iter().enumerate() {
            let near = pts
                .iter()
                .enumerate()
                .map(|(i, p)| (i, p.distance_squared(sample.q)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, d2)) = near {
                if d2 < (0.03 * view.tall).powi(2) {
                    pairs.push((s, i));
                }
            }
        }
        let mut needed: Vec<u32> = edges.iter().flat_map(|e| [e.a, e.b]).collect();
        for (_, _, verts) in &self.keys {
            needed.extend(verts.iter().map(|x| x.0));
        }
        needed.sort_unstable();
        needed.dedup();
        let view = &mut self.views[v];
        view.edges = edges;
        view.pairs = pairs;
        view.needed = needed;
    }

    fn keys_needed(&mut self) {
        let mut needed: Vec<u32> = self.keys.iter().flat_map(|k| k.2.iter().map(|x| x.0)).collect();
        needed.sort_unstable();
        needed.dedup();
        for v in &mut self.views {
            if v.edges.is_empty() {
                v.needed = needed.clone();
            }
        }
    }

    /// One step of the fit; false when it is over.
    pub fn step(&mut self) -> bool {
        let all: Vec<usize> = (0..self.views.len()).collect();
        self.keys_needed();
        // A photo with no landmarks to go by keeps to its outline throughout.
        if matches!(self.stage, Stage::Camera | Stage::Pose) {
            for v in 0..self.views.len() {
                if !self.views[v].trusted {
                    self.outline(v);
                }
            }
        }
        match self.stage {
            Stage::Camera => {
                self.lm(&all);
                self.round += 1;
                if self.round >= 6 {
                    (self.stage, self.round, self.lambda) = (Stage::Pose, 0, 1e-2);
                }
            }
            Stage::Pose => {
                self.lm(&all);
                self.round += 1;
                if self.round >= 8 {
                    (self.stage, self.round, self.lambda) = (Stage::Shape, 0, 1e-2);
                }
            }
            Stage::Shape => {
                for v in 0..self.views.len() {
                    self.outline(v);
                }
                let cost = self.lm(&all);
                self.round += 1;
                if (self.last - cost).abs() < 1e-3 * cost {
                    self.calm += 1;
                } else {
                    self.calm = 0;
                }
                self.last = cost;
                if self.round == BUILD_ROUNDS {
                    (self.calm, self.lambda) = (0, 1e-2);
                }
                if self.round >= SHAPE_ROUNDS || (self.round >= BUILD_ROUNDS + 8 && self.calm >= 3) {
                    self.stage = Stage::Done;
                }
            }
            Stage::Done => return false,
        }
        self.stage != Stage::Done
    }

    /// How far along the fit is, 0..1.
    pub fn progress(&self) -> f32 {
        match self.stage {
            Stage::Camera => 0.1 * self.round as f32 / 6.0,
            Stage::Pose => 0.1 + 0.1 * self.round as f32 / 8.0,
            Stage::Shape => 0.2 + 0.8 * (self.round as f32 / 35.0).min(0.95),
            Stage::Done => 1.0,
        }
    }

    /// The body as fitted so far.
    pub fn result(&mut self) -> PhotoFit {
        let sh = self.shaped(&self.x);
        let measures = self.tape.measure(&sh.rest);
        let mut notes = self.notes.clone();
        if sh.height_clamped {
            notes.push((
                "build.height".into(),
                format!(
                    "this body does not reach {:.2} m: {:.2} m it is",
                    self.height, measures.height
                ),
            ));
        }
        let mut views = Vec::new();
        for v in 0..self.views.len() {
            if self.views[v].edges.is_empty() {
                self.outline(v);
            }
            let posed = self.posed(&sh, &self.x, v, true);
            let cam = self.camera(&self.x, v);
            let view = &self.views[v];
            let proj: Vec<Vec2> = posed.iter().map(|&p| cam.project(p)).collect();
            let depth: Vec<f32> = posed.iter().map(|&p| cam.depth(p)).collect();
            let ids = rasterize(&proj, &depth, &self.tris, view.w, view.h);
            let (mut both, mut either) = (0usize, 0usize);
            for (i, &id) in ids.iter().enumerate() {
                let (a, b) = (id >= 0, view.inside[i]);
                both += (a && b) as usize;
                either += (a || b) as usize;
            }
            let point = |e: &Edge| cam.project(posed[e.a as usize].lerp(posed[e.b as usize], e.t));
            let body_depth = cam.depth(Vec3::new(
                0.0,
                (sh.rest.iter().map(|p| p.y).fold(f32::MIN, f32::max)
                    + sh.rest.iter().map(|p| p.y).fold(f32::MAX, f32::min))
                    / 2.0,
                0.0,
            ));
            let mm = body_depth / cam.f * 1000.0;
            let errs: Vec<f32> = view
                .pairs
                .iter()
                .map(|&(s, e)| (point(&view.edges[e]) - view.samples[s].q).dot(view.samples[s].n).abs())
                .collect();
            let floor = sh.rest.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            let o = G + PER_VIEW * v;
            views.push(ViewFit {
                kind: view.kind,
                iou: both as f32 / either.max(1) as f32,
                edge_mm: errs.iter().sum::<f32>() / errs.len().max(1) as f32 * mm,
                outline: view.edges.iter().map(|e| point(e).to_array()).collect(),
                angles: ANGLES
                    .iter()
                    .enumerate()
                    .map(|(k, a)| (format!("{}.{}", a.0, a.1.name()), self.x[o + 6 + k]))
                    .collect(),
                camera_height: cam.pos.y - floor,
                distance: Vec2::new(cam.pos.x, cam.pos.z).length(),
                f35: cam.f / (view.w as f32).hypot(view.h as f32) * 43.266_6,
                camera: cam.pos.to_array(),
                swapped: view.swap,
            });
        }
        let kg = self.weight.unwrap_or(measures.kg);
        PhotoFit {
            build: spec::Build {
                height: Some((self.height * 100.0).round() / 100.0),
                weight: Some((kg * 10.0).round() / 10.0),
                muscle: Some((sh.params.muscle * 100.0).round() / 100.0),
                shape: Shapes::shape_of(&sh.locals),
            },
            measures,
            views,
            notes,
        }
    }

    /// Which way the body faces, at rest (a front photo's camera is that way).
    pub fn forward(&self) -> Vec3 {
        self.forward
    }

    /// The fitted body's rest vertices (Anny's, glTF frame) and its posed
    /// ones and camera in each photo, for the texture and the tests.
    pub fn bodies(&self) -> (Vec<Vec3>, Vec<(Vec<Vec3>, Camera)>) {
        let sh = self.shaped(&self.x);
        let posed = (0..self.views.len())
            .map(|v| (self.posed(&sh, &self.x, v, true), self.camera(&self.x, v)))
            .collect();
        (sh.rest, posed)
    }
}

impl Fitter {
    /// The skin's colours from the photos (`rgba`, one a photo in their
    /// order, the masks' size), on the body's UV map: `size` × `size` RGBA.
    /// Each texel takes each photo that sees it, the more the straighter it
    /// faces the camera, away from the outline; the photos' colours are
    /// matched to the front's first; what no photo sees takes the colours
    /// around (a pyramid's push and pull).
    pub fn texture(&self, rgba: &[Vec<u8>], size: usize) -> Result<Vec<u8>, String> {
        if rgba.len() != self.views.len() || rgba.iter().zip(&self.views).any(|(c, v)| c.len() != v.w * v.h * 4) {
            return Err("texture: one image a photo, the masks' size".into());
        }
        let (_, map) = self.shapes.anny();
        // The texels of each triangle of the UV map.
        let uv: Vec<Vec2> = self
            .preset
            .vertices
            .iter()
            .map(|v| Vec2::from(v.uv) * size as f32)
            .collect();
        let uv_tris: Vec<[u32; 3]> = self
            .preset
            .indices
            .chunks_exact(3)
            .map(|t| [t[0], t[1], t[2]])
            .collect();
        let ones = vec![1.0f32; uv.len()];
        let (ids, _) = rasterize_depth(&uv, &ones, &uv_tris, size, size);
        let texels: Vec<(usize, usize, [f32; 3])> = ids
            .iter()
            .enumerate()
            .filter(|(_, id)| **id >= 0)
            .map(|(i, &id)| {
                let t = uv_tris[id as usize];
                let q = Vec2::new((i % size) as f32 + 0.5, (i / size) as f32 + 0.5);
                let [a, b, c] = t.map(|k| uv[k as usize]);
                let area = (b - a).perp_dot(c - a);
                let w0 = (c - b).perp_dot(q - b) / area;
                let w1 = (a - c).perp_dot(q - c) / area;
                (i, id as usize, [w0, w1, 1.0 - w0 - w1])
            })
            .collect();
        let sh = self.shaped(&self.x);
        // Each photo's colour and weight at each texel it sees.
        let mut seen: Vec<Vec<(usize, Vec3, f32)>> = Vec::new();
        for (v, img) in rgba.iter().enumerate() {
            let view = &self.views[v];
            let posed = self.posed(&sh, &self.x, v, true);
            let cam = self.camera(&self.x, v);
            let mut normals = vec![Vec3::ZERO; posed.len()];
            for t in &self.tris {
                let [a, b, c] = t.map(|i| posed[i as usize]);
                let n = (b - a).cross(c - a);
                for &i in t {
                    normals[i as usize] += n;
                }
            }
            let proj: Vec<Vec2> = posed.iter().map(|&p| cam.project(p)).collect();
            let depth: Vec<f32> = posed.iter().map(|&p| cam.depth(p)).collect();
            let (_, zb) = rasterize_depth(&proj, &depth, &self.tris, view.w, view.h);
            let colour = |p: Vec2| -> Vec3 {
                let (x, y) = (p.x - 0.5, p.y - 0.5);
                let (x0, y0) = (x.floor(), y.floor());
                let (tx, ty) = (x - x0, y - y0);
                let at = |x: f32, y: f32| {
                    let (x, y) = (
                        (x as isize).clamp(0, view.w as isize - 1) as usize,
                        (y as isize).clamp(0, view.h as isize - 1) as usize,
                    );
                    let i = (y * view.w + x) * 4;
                    Vec3::new(img[i] as f32, img[i + 1] as f32, img[i + 2] as f32)
                };
                let a = at(x0, y0).lerp(at(x0 + 1.0, y0), tx);
                let b = at(x0, y0 + 1.0).lerp(at(x0 + 1.0, y0 + 1.0), tx);
                a.lerp(b, ty)
            };
            let mut out = Vec::new();
            for &(i, tri, w) in &texels {
                let t = &self.preset.indices[tri * 3..tri * 3 + 3];
                let anny = [0, 1, 2].map(|k| map[t[k] as usize] as usize);
                let p3: Vec3 = (0..3).map(|k| posed[anny[k]] * w[k]).sum();
                let n3: Vec3 = (0..3).map(|k| normals[anny[k]].normalize_or_zero() * w[k]).sum();
                let facing = n3.normalize_or_zero().dot((cam.pos - p3).normalize_or_zero());
                if facing <= 0.1 {
                    continue;
                }
                let p = cam.project(p3);
                if p.x < 0.0 || p.y < 0.0 || p.x >= view.w as f32 || p.y >= view.h as f32 {
                    continue;
                }
                let px = p.y as usize * view.w + p.x as usize;
                if cam.depth(p3) > zb[px] + 0.01 {
                    continue;
                }
                // Inside the mask, and away from its edge (the background).
                let edge = view.field.at(p);
                if edge > -2.0 {
                    continue;
                }
                let away = ((-edge - 2.0) / 6.0).min(1.0);
                out.push((i, colour(p), facing.powi(3) * away));
            }
            seen.push(out);
        }
        // Each photo's colours scaled to the front's, where both see well.
        let front = self.views.iter().position(|v| v.kind == Kind::Front).unwrap_or(0);
        let mut by_texel = vec![Vec3::NEG_ONE; size * size];
        for &(i, c, w) in &seen[front] {
            if w > 0.3 {
                by_texel[i] = c;
            }
        }
        let mut gains = vec![Vec3::ONE; seen.len()];
        for (v, out) in seen.iter().enumerate() {
            if v == front {
                continue;
            }
            let (mut a, mut b, mut n) = (Vec3::ZERO, Vec3::ZERO, 0);
            for &(i, c, w) in out {
                if w > 0.3 && by_texel[i].x >= 0.0 {
                    a += by_texel[i];
                    b += c;
                    n += 1;
                }
            }
            if n > 200 {
                gains[v] = (a / b.max(Vec3::ONE)).clamp(Vec3::splat(0.7), Vec3::splat(1.4));
            }
        }
        let mut sum = vec![[0.0f32; 4]; size * size];
        for (v, out) in seen.iter().enumerate() {
            for &(i, c, w) in out {
                let c = c * gains[v] * w;
                sum[i] = [sum[i][0] + c.x, sum[i][1] + c.y, sum[i][2] + c.z, sum[i][3] + w];
            }
        }
        let known: Vec<[f32; 4]> = sum
            .iter()
            .map(|s| {
                if s[3] > 1e-4 {
                    [s[0] / s[3], s[1] / s[3], s[2] / s[3], 1.0]
                } else {
                    [0.0; 4]
                }
            })
            .collect();
        let filled = push_pull(&known, size);
        Ok(filled
            .iter()
            .flat_map(|c| {
                [
                    c[0].round().clamp(0.0, 255.0) as u8,
                    c[1].round().clamp(0.0, 255.0) as u8,
                    c[2].round().clamp(0.0, 255.0) as u8,
                    255,
                ]
            })
            .collect())
    }
}

/// Fills a grid's holes (weight 0, the last value) from what is around:
/// averages down a pyramid, then back up where nothing was known.
fn push_pull(known: &[[f32; 4]], size: usize) -> Vec<[f32; 4]> {
    if size <= 1 {
        return known.to_vec();
    }
    let half = size.div_ceil(2);
    let mut down = vec![[0.0f32; 4]; half * half];
    for y in 0..size {
        for x in 0..size {
            let k = known[y * size + x];
            if k[3] > 0.0 {
                let d = &mut down[(y / 2) * half + x / 2];
                for c in 0..3 {
                    d[c] += k[c] * k[3];
                }
                d[3] += k[3];
            }
        }
    }
    for d in &mut down {
        if d[3] > 0.0 {
            for c in 0..3 {
                d[c] /= d[3];
            }
            d[3] = d[3].min(1.0);
        }
    }
    let coarse = push_pull(&down, half);
    (0..size * size)
        .map(|i| {
            let k = known[i];
            if k[3] > 0.0 {
                k
            } else {
                let c = coarse[((i / size) / 2) * half + (i % size) / 2];
                [c[0], c[1], c[2], 0.0]
            }
        })
        .collect()
}

/// Whether MediaPipe's landmarks agree with the mask: a person standing,
/// the head over the shoulders over the hips over the knees over the ankles
/// at about their places in the mask's height, and the landmarks inside it.
fn landmarks_agree(lm: &[[f32; 3]], field: &Field, top: f32, bottom: f32) -> bool {
    let tall = bottom - top;
    let y = |a: usize, b: usize| ((lm[a][1] + lm[b][1]) / 2.0 - top) / tall;
    let (nose, shoulders, hips, knees, ankles) = ((lm[0][1] - top) / tall, y(11, 12), y(23, 24), y(25, 26), y(27, 28));
    let placed = (0.0..0.16).contains(&nose)
        && (0.1..0.3).contains(&shoulders)
        && (0.38..0.62).contains(&hips)
        && (0.6..0.84).contains(&knees)
        && (0.82..1.02).contains(&ankles);
    let body = [0, 11, 12, 13, 14, 23, 24, 25, 26, 27, 28];
    let inside = body
        .iter()
        .filter(|&&i| field.at(Vec2::new(lm[i][0], lm[i][1])) < 0.02 * tall)
        .count();
    placed && inside * 10 >= body.len() * 8
}

/// Solves a symmetric positive system by Cholesky (`m` is overwritten).
fn solve(m: &mut [f64], b: &[f64], n: usize) -> Option<Vec<f64>> {
    for j in 0..n {
        let mut d = m[j * n + j];
        for k in 0..j {
            d -= m[j * n + k] * m[j * n + k];
        }
        if d <= 0.0 {
            return None;
        }
        let d = d.sqrt();
        m[j * n + j] = d;
        for i in j + 1..n {
            let mut s = m[i * n + j];
            for k in 0..j {
                s -= m[i * n + k] * m[j * n + k];
            }
            m[i * n + j] = s / d;
        }
    }
    let mut y = vec![0.0; n];
    for i in 0..n {
        let mut s = b[i];
        for k in 0..i {
            s -= m[i * n + k] * y[k];
        }
        y[i] = s / m[i * n + i];
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = y[i];
        for k in i + 1..n {
            s -= m[k * n + i] * x[k];
        }
        x[i] = s / m[i * n + i];
    }
    Some(x)
}

/// Draws a body's mask and MediaPipe's landmarks as a camera sees it: the
/// photos of the tests, and of [`synthetic`].
pub fn render_photo(
    shapes: &Shapes,
    preset: &Body,
    posed: &[Vec3],
    cam: &Camera,
    kind: Kind,
    w: usize,
    h: usize,
) -> Photo {
    let tris = shapes.triangles(preset);
    let proj: Vec<Vec2> = posed.iter().map(|&p| cam.project(p)).collect();
    let depth: Vec<f32> = posed.iter().map(|&p| cam.depth(p)).collect();
    let ids = rasterize(&proj, &depth, &tris, w, h);
    let mask = ids.iter().map(|&i| if i >= 0 { 255 } else { 0 }).collect();
    let mut landmarks = vec![[0.0, 0.0, 0.0]; 33];
    for &(name, mp, _) in &MP {
        if let Some(k) = shapes.keypoints().iter().find(|k| k.name == name) {
            let p: Vec3 = k.verts.iter().map(|&(i, wt)| posed[i as usize] * wt).sum();
            let q = cam.project(p);
            landmarks[mp] = [q.x, q.y, 1.0];
        }
    }
    Photo {
        kind,
        w,
        h,
        mask,
        landmarks,
        focal: Some(cam.f),
    }
}

/// A body of the model posed in an A-pose (degrees as `ANGLES` has them),
/// for the tests: its rest and posed Anny vertices.
pub fn pose_body(
    shapes: &Shapes,
    preset: &Body,
    p: Params,
    l: &Locals,
    angles: &[f32; 10],
) -> Result<(Vec<Vec3>, Vec<Vec3>), String> {
    let mut f = Fitter::new(
        shapes.clone(),
        preset.clone(),
        1.7,
        None,
        vec![blank(Kind::Front), blank(Kind::Side)],
    )?;
    f.x[0] = p.muscle;
    f.x[1] = p.weight;
    f.x[2..FOCAL].copy_from_slice(l);
    let mut sh = f.shaped(&f.x);
    // The height parameter as given, not the one of 1.7 m.
    sh.rest = shapes.positions(&f.base, p, l);
    let heads = shapes.heads(p, l);
    Shapes::reshape_bones(&mut sh.skel, &heads)?;
    let o = G;
    f.x[o + 6..o + PER_VIEW].copy_from_slice(angles);
    let posed = f.posed(&sh, &f.x, 0, true);
    Ok((sh.rest, posed))
}

fn blank(kind: Kind) -> Photo {
    let mut landmarks = vec![[0.0, 0.0, 0.0]; 33];
    landmarks[0] = [50.0, 10.0, 1.0];
    landmarks[29] = [50.0, 90.0, 1.0];
    landmarks[30] = [50.0, 90.0, 1.0];
    // A bar for the person: the fitter wants one, this one only poses.
    let mask = (0..100 * 100)
        .map(|i| {
            if (40..60).contains(&(i % 100)) && (5..95).contains(&(i / 100)) {
                255
            } else {
                0
            }
        })
        .collect();
    Photo {
        kind,
        w: 100,
        h: 100,
        mask,
        landmarks,
        focal: Some(100.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(preset: &str) -> (Body, Shapes) {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/");
        let body = Body::from_glb(&std::fs::read(format!("{dir}anny-{preset}.glb")).unwrap()).unwrap();
        let shapes = Shapes::from_bytes(&std::fs::read(format!("{dir}anny-{preset}-shapes.bin")).unwrap()).unwrap();
        (body, shapes)
    }

    #[test]
    fn the_distance_transform_is_exact() {
        let (w, h) = (9, 7);
        let mut seed = vec![false; w * h];
        seed[3 * w + 4] = true;
        let d = edt(&seed, w, h);
        for y in 0..h {
            for x in 0..w {
                let e = ((x as f32 - 4.0).powi(2) + (y as f32 - 3.0).powi(2)).sqrt();
                assert!((d[y * w + x] - e).abs() < 1e-4, "{x} {y}");
            }
        }
    }

    #[test]
    fn a_camera_looks_where_it_is_told() {
        let cam = Camera::look(
            Vec3::new(0.0, 1.0, 3.0),
            Vec3::new(0.0, 1.0, 0.0),
            1000.0,
            Vec2::new(500.0, 500.0),
        );
        assert!(cam.project(Vec3::new(0.0, 1.0, 0.0)).distance(Vec2::new(500.0, 500.0)) < 1e-3);
        // Right is right, up is up.
        let p = cam.project(Vec3::new(0.3, 1.3, 0.0));
        assert!(p.x > 500.0 && p.y < 500.0, "{p}");
    }

    /// A body of the model photographed by known cameras: the fit finds it
    /// again from the masks and the landmarks.
    #[test]
    fn a_body_of_the_model_comes_back_from_its_photos() {
        let (preset, shapes) = setup("female");
        let tape = Tape::new(&shapes, &preset).unwrap();
        let p = Params {
            muscle: 0.4,
            weight: 0.7,
            height: 0.3,
        };
        let mut l = [0.0; LOCALS.len()];
        for (name, v) in [
            ("waist", 0.4),
            ("hips", -0.3),
            ("thigh", 0.5),
            ("bust", 0.3),
            ("calf", -0.4),
            ("upperarm", 0.3),
        ] {
            l[LOCALS.iter().position(|x| *x == name).unwrap()] = v;
        }
        let views = [
            (Kind::Front, [5.0, 38.0, 0.0, 42.0, 8.0, 3.0, 0.0, 5.0, 0.0, 6.0], 0.0),
            (Kind::Side, [10.0, 35.0, 5.0, 36.0, 5.0, 5.0, 0.0, 4.0, 0.0, 4.0], 90.0),
            (Kind::Back, [0.0, 40.0, 0.0, 33.0, 3.0, 10.0, 0.0, 5.0, 0.0, 5.0], 180.0),
        ];
        let (w, h) = (720, 960);
        let mut photos = Vec::new();
        let mut images = Vec::new();
        let mut truth = None;
        let tris = shapes.triangles(&preset);
        // The skin coloured by where it is at rest: the texture must give
        // the same colours back at the same places.
        let paint =
            |r: Vec3| Vec3::new((r.y + 0.9) / 1.8, r.x + 0.5, (r.z + 0.3) / 0.6).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
        for (kind, angles, yaw) in views {
            let (rest, posed) = pose_body(&shapes, &preset, p, &l, &angles).unwrap();
            let mid = (rest.iter().map(|v| v.y).fold(f32::MIN, f32::max)
                + rest.iter().map(|v| v.y).fold(f32::MAX, f32::min))
                / 2.0;
            let dir = Quat::from_rotation_y((yaw as f32).to_radians()) * Vec3::Z;
            let cam = Camera::look(
                dir * 2.8 + Vec3::new(0.05, mid + 0.15, 0.0),
                Vec3::new(0.0, mid, 0.0),
                focal_px(26.0, w, h),
                Vec2::new(w as f32, h as f32) / 2.0,
            );
            photos.push(render_photo(&shapes, &preset, &posed, &cam, kind, w, h));
            let proj: Vec<Vec2> = posed.iter().map(|&q| cam.project(q)).collect();
            let depth: Vec<f32> = posed.iter().map(|&q| cam.depth(q)).collect();
            let (ids, _) = rasterize_depth(&proj, &depth, &tris, w, h);
            let mut img = vec![40u8; w * h * 4];
            for (i, &id) in ids.iter().enumerate() {
                if id < 0 {
                    continue;
                }
                let t = tris[id as usize];
                let q = Vec2::new((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
                let [a, b, c] = t.map(|k| proj[k as usize]);
                let area = (b - a).perp_dot(c - a);
                let (w0, w1) = ((c - b).perp_dot(q - b) / area, (a - c).perp_dot(q - c) / area);
                let r = rest[t[0] as usize] * w0 + rest[t[1] as usize] * w1 + rest[t[2] as usize] * (1.0 - w0 - w1);
                let col = paint(r);
                img[i * 4..i * 4 + 3].copy_from_slice(&[col.x as u8, col.y as u8, col.z as u8]);
            }
            images.push(img);
            truth = Some(rest);
        }
        let truth_rest = truth.unwrap();
        let truth = tape.measure(&truth_rest);

        let mut f = Fitter::new(shapes.clone(), preset.clone(), truth.height, None, photos).unwrap();
        let mut n = 0;
        while f.step() {
            n += 1;
        }
        let fit = f.result();
        eprintln!("{n} steps\ntruth {truth:?}\nfit   {:?}\n{:?}", fit.measures, fit.build);
        for v in &fit.views {
            eprintln!(
                "{:?}: iou {:.3}, edge {:.1} mm, f35 {:.1}, camera {:?} swapped {} angles {:?}",
                v.kind, v.iou, v.edge_mm, v.f35, v.camera, v.swapped, v.angles
            );
        }
        assert!((fit.measures.kg - truth.kg).abs() < 2.0, "kg");
        for ((name, a), (_, b)) in fit.measures.tape().iter().zip(truth.tape()) {
            assert!((a - b).abs() < 0.02, "{name}: {a} for {b}");
        }
        // The texture: each texel's colour against the paint at its place.
        let size = 512;
        let tex = f.texture(&images, size).unwrap();
        let (_, map) = shapes.anny();
        let uv: Vec<Vec2> = preset.vertices.iter().map(|v| Vec2::from(v.uv) * size as f32).collect();
        let uv_tris: Vec<[u32; 3]> = preset.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
        let (ids, _) = rasterize_depth(&uv, &vec![1.0; uv.len()], &uv_tris, size, size);
        let mut errs = Vec::new();
        for (i, &id) in ids.iter().enumerate() {
            if id < 0 {
                continue;
            }
            let t = uv_tris[id as usize];
            let q = Vec2::new((i % size) as f32 + 0.5, (i / size) as f32 + 0.5);
            let [a, b, c] = t.map(|k| uv[k as usize]);
            let area = (b - a).perp_dot(c - a);
            let (w0, w1) = ((c - b).perp_dot(q - b) / area, (a - c).perp_dot(q - c) / area);
            let r = truth_rest[map[t[0] as usize] as usize] * w0
                + truth_rest[map[t[1] as usize] as usize] * w1
                + truth_rest[map[t[2] as usize] as usize] * (1.0 - w0 - w1);
            let got = Vec3::new(tex[i * 4] as f32, tex[i * 4 + 1] as f32, tex[i * 4 + 2] as f32);
            errs.push((got - paint(r)).abs().max_element());
        }
        errs.sort_by(f32::total_cmp);
        let (median, p90) = (errs[errs.len() / 2], errs[errs.len() * 9 / 10]);
        eprintln!(
            "texture: median {median:.1}, 90th {p90:.1} of 255 over {} texels",
            errs.len()
        );
        assert!(median < 6.0 && p90 < 25.0);
    }
}
