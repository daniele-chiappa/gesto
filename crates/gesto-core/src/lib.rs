//! Gesto's body model without the GPU: a skinned body read from glTF, its
//! skeleton, and the bone matrices of a pose.

use glam::{Mat4, Quat, Vec3};

pub mod catalog;
pub mod collide;
pub mod edit;
pub mod editor;
pub mod equipment;
pub mod exercises;
pub mod handles;
pub mod joints;
pub mod library;
pub mod load;
pub mod measure;
pub mod motion;
pub mod photo;
pub mod shape;
pub mod spec;

/// Bone influences a vertex keeps: Anny gives nine, four left a fifth of the
/// weight out at the clavicles and shoulders, eight leave a thousandth.
pub const INFLUENCES: usize = 8;

/// One vertex as the renderer takes it: 56 bytes, eight bone influences
/// (bones as bytes, weights as 16-bit fractions summing to one), strongest first.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub joints: [u8; INFLUENCES],
    pub weights: [u16; INFLUENCES],
}

impl Vertex {
    /// The bones that move the vertex, with their weights (summing to one).
    pub fn influences(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.joints
            .iter()
            .zip(&self.weights)
            .filter(|&(_, &w)| w > 0)
            .map(|(&j, &w)| (j as usize, w as f32 / u16::MAX as f32))
    }

    /// The bone with the most weight.
    pub fn dominant_bone(&self) -> usize {
        self.joints[0] as usize
    }

    /// The vertex's position for these bone matrices (linear blend skinning).
    pub fn skinned(&self, joints: &[Mat4]) -> Vec3 {
        let p = Vec3::from(self.position);
        self.influences().map(|(j, w)| joints[j].transform_point3(p) * w).sum()
    }
}

/// A bone of the skeleton, in rest pose relative to its parent.
#[derive(Clone, Debug)]
pub struct Bone {
    pub name: String,
    /// Always before this bone in [`Body::bones`].
    pub parent: Option<usize>,
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
    pub inverse_bind: Mat4,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub bones: Vec<Bone>,
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Debug)]
pub enum Error {
    Gltf(gltf::Error),
    Missing(&'static str),
    Skeleton(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Gltf(e) => write!(f, "glTF: {e}"),
            Error::Missing(what) => write!(f, "glTF without {what}"),
            Error::Skeleton(why) => write!(f, "skeleton: {why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<gltf::Error> for Error {
    fn from(e: gltf::Error) -> Self {
        Error::Gltf(e)
    }
}

impl Body {
    /// Reads the first skinned mesh of a binary glTF (.glb).
    pub fn from_glb(bytes: &[u8]) -> Result<Body, Error> {
        let gltf = gltf::Gltf::from_slice(bytes)?;
        let blob = gltf.blob.as_deref().ok_or(Error::Missing("a binary chunk"))?;
        let doc = &gltf.document;

        let node = doc
            .nodes()
            .find(|n| n.mesh().is_some() && n.skin().is_some())
            .ok_or(Error::Missing("a skinned mesh"))?;
        let (mesh, skin) = (node.mesh().unwrap(), node.skin().unwrap());
        let prim = mesh.primitives().next().ok_or(Error::Missing("a primitive"))?;
        let get = |b: gltf::Buffer| (b.index() == 0).then_some(blob);
        let reader = prim.reader(get);

        let positions: Vec<[f32; 3]> = reader.read_positions().ok_or(Error::Missing("POSITION"))?.collect();
        let normals: Vec<[f32; 3]> = reader.read_normals().ok_or(Error::Missing("NORMAL"))?.collect();
        let uvs: Vec<[f32; 2]> = reader
            .read_tex_coords(0)
            .ok_or(Error::Missing("TEXCOORD_0"))?
            .into_f32()
            .collect();
        // Two sets of four influences, the strongest first.
        let mut joints = vec![[0u8; INFLUENCES]; positions.len()];
        let mut weights = vec![[0u16; INFLUENCES]; positions.len()];
        for set in 0..INFLUENCES / 4 {
            let (missing_j, missing_w) = [("JOINTS_0", "WEIGHTS_0"), ("JOINTS_1", "WEIGHTS_1")][set];
            let js = reader
                .read_joints(set as u32)
                .ok_or(Error::Missing(missing_j))?
                .into_u16();
            for (i, j) in js.enumerate().take(positions.len()) {
                for k in 0..4 {
                    joints[i][4 * set + k] =
                        u8::try_from(j[k]).map_err(|_| Error::Skeleton(format!("bone {} past 255", j[k])))?;
                }
            }
            let ws = reader
                .read_weights(set as u32)
                .ok_or(Error::Missing(missing_w))?
                .into_u16();
            for (i, w) in ws.enumerate().take(positions.len()) {
                weights[i][4 * set..4 * set + 4].copy_from_slice(&w);
            }
        }
        let indices: Vec<u32> = match reader.read_indices() {
            Some(i) => i.into_u32().collect(),
            None => (0..positions.len() as u32).collect(),
        };

        let vertices: Vec<Vertex> = (0..positions.len())
            .map(|i| Vertex {
                position: positions[i],
                normal: normals[i],
                uv: uvs[i],
                joints: joints[i],
                weights: weights[i],
            })
            .collect();

        // Joint order is the skin's; parents come from the node hierarchy.
        let joint_nodes: Vec<usize> = skin.joints().map(|j| j.index()).collect();
        let mut joint_of_node = vec![None; doc.nodes().len()];
        for (j, &n) in joint_nodes.iter().enumerate() {
            joint_of_node[n] = Some(j);
        }
        let mut parent_node = vec![None; doc.nodes().len()];
        for n in doc.nodes() {
            for c in n.children() {
                parent_node[c.index()] = Some(n.index());
            }
        }
        let ibm: Vec<Mat4> = match skin.reader(get).read_inverse_bind_matrices() {
            Some(m) => m.map(|c| Mat4::from_cols_array_2d(&c)).collect(),
            None => vec![Mat4::IDENTITY; joint_nodes.len()],
        };

        let mut bones = Vec::with_capacity(joint_nodes.len());
        for (j, &n) in joint_nodes.iter().enumerate() {
            let node = doc.nodes().nth(n).unwrap();
            let parent = parent_node[n].and_then(|p| joint_of_node[p]);
            if let Some(p) = parent {
                if p >= j {
                    return Err(Error::Skeleton(format!("joint {j} comes before its parent {p}")));
                }
            }
            let (t, r, s) = node.transform().decomposed();
            bones.push(Bone {
                name: node.name().unwrap_or("").to_string(),
                parent,
                translation: Vec3::from(t),
                rotation: Quat::from_array(r),
                scale: Vec3::from(s),
                inverse_bind: ibm[j],
            });
        }

        let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in &positions {
            min = min.min(Vec3::from(*p));
            max = max.max(Vec3::from(*p));
        }
        Ok(Body {
            vertices,
            indices,
            bones,
            min,
            max,
        })
    }

    pub fn bone(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }
}

/// A pose: a rotation of each bone on top of its rest rotation, in the bone's
/// own frame, and a shift of the whole body in the model frame.
#[derive(Clone, Debug)]
pub struct Pose {
    pub rotations: Vec<Quat>,
    pub root_offset: Vec3,
    /// A turn of each bone's skin on top of the bone, in its own frame, for
    /// skinning only: the bones after it do not follow. The arm's and the
    /// thigh's long-axis rotation spreads along the segment this way, instead
    /// of twisting the shoulder and the chest, or the hip, all at once.
    pub skin: Vec<Quat>,
}

impl Pose {
    pub fn rest(body: &Body) -> Pose {
        Pose {
            rotations: vec![Quat::IDENTITY; body.bones.len()],
            root_offset: Vec3::ZERO,
            skin: vec![Quat::IDENTITY; body.bones.len()],
        }
    }

    /// Each bone's world transform in this pose.
    pub fn world(&self, body: &Body) -> Vec<Mat4> {
        let mut world: Vec<Mat4> = Vec::with_capacity(body.bones.len());
        for (i, b) in body.bones.iter().enumerate() {
            let local = Mat4::from_scale_rotation_translation(b.scale, b.rotation * self.rotations[i], b.translation);
            let w = match b.parent {
                Some(p) => world[p] * local,
                None => Mat4::from_translation(self.root_offset) * local,
            };
            world.push(w);
        }
        world
    }

    /// The skinning matrices (bone world transform × the skin's own turn ×
    /// inverse bind), one a bone.
    pub fn joint_matrices(&self, body: &Body, out: &mut Vec<Mat4>) {
        out.clear();
        out.extend(
            self.world(body)
                .iter()
                .zip(&body.bones)
                .zip(&self.skin)
                .map(|((w, b), s)| *w * Mat4::from_quat(*s) * b.inverse_bind),
        );
    }

    /// Where each bone starts (its joint) in this pose.
    pub fn joint_positions(&self, body: &Body) -> Vec<Vec3> {
        self.world(body).iter().map(|w| w.w_axis.truncate()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_keep_eight_influences_summing_to_one() {
        for preset in ["male", "female"] {
            let path = format!("{}/../../assets/anny/anny-{preset}.glb", env!("CARGO_MANIFEST_DIR"));
            let body = Body::from_glb(&std::fs::read(path).unwrap()).unwrap();
            let mut more_than_four = 0;
            for v in &body.vertices {
                let w: u32 = v.weights.iter().map(|&w| w as u32).sum();
                assert_eq!(w, u16::MAX as u32, "{preset}: weights {:?}", v.weights);
                assert!(
                    v.weights.windows(2).all(|p| p[0] >= p[1]),
                    "strongest first: {:?}",
                    v.weights
                );
                assert!(v.joints.iter().all(|&j| (j as usize) < body.bones.len()));
                if v.weights[4] > 0 {
                    more_than_four += 1;
                }
            }
            // The clavicles, shoulders and neck: about a tenth of the body.
            assert!(
                more_than_four > 1000,
                "{preset}: {more_than_four} vertices past four influences"
            );
        }
    }

    #[test]
    fn rest_pose_is_identity_skinning() {
        // Two bones in a chain, rest transforms baked into the inverse binds.
        let root = Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0));
        let child = root * Mat4::from_rotation_z(0.5) * Mat4::from_translation(Vec3::Y);
        let mk = |name: &str, parent, local: Mat4, world: Mat4| {
            let (s, r, t) = local.to_scale_rotation_translation();
            Bone {
                name: name.into(),
                parent,
                translation: t,
                rotation: r,
                scale: s,
                inverse_bind: world.inverse(),
            }
        };
        let body = Body {
            vertices: vec![],
            indices: vec![],
            bones: vec![
                mk("root", None, root, root),
                mk(
                    "child",
                    Some(0),
                    Mat4::from_rotation_z(0.5) * Mat4::from_translation(Vec3::Y),
                    child,
                ),
            ],
            min: Vec3::ZERO,
            max: Vec3::ONE,
        };
        let mut m = Vec::new();
        Pose::rest(&body).joint_matrices(&body, &mut m);
        for j in m {
            assert!(j.abs_diff_eq(Mat4::IDENTITY, 1e-5), "{j:?}");
        }
    }
}

/// A procedural squat, which the viewer plays before it has an exercise. Signs
/// and axes follow Anny's local bone frames; `phase` in [0, 1] is the depth.
pub mod demo {
    use super::{Body, Pose};
    use glam::{Quat, Vec3};

    pub struct Squat {
        bones: [Option<usize>; 10],
        thigh: f32,
        shin: f32,
    }

    /// Activation at the bottom of the squat, by muscle key of tools/assets/muscles.yaml:
    /// a teaching estimate, not a measurement (an exercise's effort comes from `load`).
    pub const SQUAT_PEAK: &[(&str, f32)] = &[
        ("rectus_femoris", 0.8),
        ("vastus_lateralis", 1.0),
        ("vastus_medialis", 1.0),
        ("gluteus_maximus", 0.85),
        ("adductors", 0.55),
        ("biceps_femoris", 0.3),
        ("medial_hamstrings", 0.3),
        ("erector_spinae", 0.5),
        ("gluteus_medius", 0.35),
        ("gastrocnemius", 0.25),
        ("soleus", 0.3),
        ("tibialis_anterior", 0.2),
        ("external_oblique", 0.2),
        ("rectus_abdominis", 0.2),
        ("deltoid_anterior", 0.25),
    ];

    /// Placeholder region ids of tools/assets/export_anny.py's region map.
    pub const REGION_THIGH: [usize; 2] = [1, 17];
    pub const REGION_SHIN: [usize; 2] = [2, 18];
    pub const REGION_HIP: [usize; 2] = [4, 20];
    pub const REGION_TRUNK: [usize; 2] = [5, 6];
    pub const REGION_ARM: [usize; 2] = [8, 24];

    impl Squat {
        pub fn new(body: &Body) -> Squat {
            let names = [
                "upperleg01.L",
                "upperleg01.R",
                "lowerleg01.L",
                "lowerleg01.R",
                "foot.L",
                "foot.R",
                "spine03",
                "upperarm01.L",
                "upperarm01.R",
                "root",
            ];
            let bones = names.map(|n| body.bone(n));
            let len = |n: &str| body.bone(n).map(|i| body.bones[i].translation.length()).unwrap_or(0.4);
            let thigh = len("lowerleg01.L") + len("upperleg02.L");
            let shin = len("foot.L") + len("lowerleg02.L");
            Squat { bones, thigh, shin }
        }

        pub fn pose(&self, body: &Body, phase: f32, pose: &mut Pose) {
            let s = phase.clamp(0.0, 1.0);
            let (hip, knee, ankle) = (1.35 * s, 2.0 * s, 0.55 * s);
            let set = |pose: &mut Pose, k: usize, q: Quat| {
                if let Some(i) = self.bones[k] {
                    pose.rotations[i] = q;
                }
            };
            *pose = Pose::rest(body);
            for side in 0..2 {
                set(pose, side, Quat::from_rotation_x(-hip));
                set(pose, 2 + side, Quat::from_rotation_x(knee));
                set(pose, 4 + side, Quat::from_rotation_x(-ankle));
                set(pose, 7 + side, Quat::from_rotation_x(1.2 * s));
            }
            set(pose, 6, Quat::from_rotation_x(0.45 * s));
            let drop = self.thigh * (1.0 - hip.cos()) + self.shin * (1.0 - (knee - hip).cos());
            pose.root_offset = Vec3::new(0.0, -drop, 0.0);
        }

        pub fn activations(phase: f32, out: &mut [f32]) {
            let s = phase.clamp(0.0, 1.0);
            out.fill(0.0);
            for (ids, a) in [
                (REGION_THIGH, s),
                (REGION_HIP, 0.8 * s),
                (REGION_SHIN, 0.35 * s),
                (REGION_TRUNK, 0.3 * s),
                (REGION_ARM, 0.15 * s),
            ] {
                for id in ids {
                    out[id] = a;
                }
            }
        }
    }
}
