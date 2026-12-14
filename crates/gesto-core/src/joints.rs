//! Anatomical joints on top of the rig: exercises speak in degrees of hip
//! flexion or shoulder abduction, from the anatomical position (standing,
//! arms along the body, elbows and knees straight), the same on both sides.
//!
//! Each joint has an alignment, which turns its bone from the rig's rest pose
//! (Anny's A-pose) to the anatomical position, and its degrees of freedom,
//! rotations about axes fixed in that position (X lateral, Y up, Z forward)
//! and carried along by the parent segment. The local rotation of the bone
//! follows as W⁻¹·J·W, with W its rest world rotation and J the joint's
//! rotation in its parent's rest frame.
//!
//! Two things follow a joint besides its bone. The shoulder's and the hip's
//! long-axis rotation spreads along the segment: the bone's own skin takes
//! part of it back ([`SKIN_TWIST`]), the next bone's skin shows all of it, so
//! the chest and the shoulder do not twist with the arm. And the clavicle
//! rises with the arm past 30° of elevation ([`GIRDLE`]), the arm keeping the
//! direction its angles give it.

use glam::{EulerRot, Mat3, Quat, Vec3};

use crate::{Body, Pose};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dof {
    Flexion,
    Abduction,
    Rotation,
    Lateral,
    Deviation,
    Pitch,
    Roll,
    Yaw,
}

impl Dof {
    pub fn name(self) -> &'static str {
        match self {
            Dof::Flexion => "flexion",
            Dof::Abduction => "abduction",
            Dof::Rotation => "rotation",
            Dof::Lateral => "lateral",
            Dof::Deviation => "deviation",
            Dof::Pitch => "pitch",
            Dof::Roll => "roll",
            Dof::Yaw => "yaw",
        }
    }

    pub fn parse(s: &str) -> Option<Dof> {
        [
            Dof::Flexion,
            Dof::Abduction,
            Dof::Rotation,
            Dof::Lateral,
            Dof::Deviation,
            Dof::Pitch,
            Dof::Roll,
            Dof::Yaw,
        ]
        .into_iter()
        .find(|d| d.name() == s)
    }
}

/// How a joint's bone is turned to the anatomical position.
#[derive(Clone, Copy, Debug)]
enum Align {
    /// Already there (spine, neck, ankle, the body).
    None,
    /// Pointing straight down (hip, shoulder).
    Down,
    /// In line with its parent segment (knee, elbow, wrist).
    Parent,
}

/// The share of a joint's long-axis rotation its bone's skin takes back: the
/// next bone of the segment (the arm's or the thigh's second) turns with the
/// joint and shows all of it, so the skin twists along the segment.
const SKIN_TWIST: &[(&str, f32)] = &[("shoulder_l", 0.6), ("shoulder_r", 0.6), ("hip_l", 0.5), ("hip_r", 0.5)];

/// The shoulder girdle: the clavicle a shoulder carries along.
const GIRDLE: &[(&str, &str)] = &[("shoulder_l", "clavicle.L"), ("shoulder_r", "clavicle.R")];

/// The clavicle's rise (degrees) for an arm raised `elevation` degrees from
/// hanging: none up to 30°, then a fifth of the rest, eased in over 20°
/// (about 10° with the arm level, 28° straight up).
pub fn girdle_rise(elevation: f32) -> f32 {
    const START: f32 = 30.0;
    const EASE: f32 = 20.0;
    const RATE: f32 = 0.2;
    let x = (elevation - START).max(0.0);
    RATE * if x < EASE { x * x / (2.0 * EASE) } else { x - EASE / 2.0 }
}

/// The clavicle's swing forward (degrees, protraction) for an arm whose
/// direction points `forward` (the forward part of its unit direction, in
/// the trunk's frame): the shoulder follows an arm reaching forward, up to
/// 12° with the arm straight ahead, none with the arm down, out to the side
/// or overhead. Without it a reaching arm left the shoulder pulled back and
/// looked turned outward (squat, 12/12).
pub fn girdle_protraction(forward: f32) -> f32 {
    const MAX: f32 = 12.0;
    let f = forward.clamp(0.0, 1.0);
    MAX * f * f
}

/// The shoulder's long-axis rotation range, degrees (external negative,
/// internal positive), for an arm raised `elevation` degrees from hanging:
/// external 70° with the arm down, 90° level, 70° overhead; internal 90°
/// (the hand behind the back), 70° level, 50° overhead. The joint's fixed
/// −90…90° is the widest of them.
pub fn shoulder_rotation_range(elevation: f32) -> (f32, f32) {
    let e = elevation.clamp(0.0, 180.0);
    let (ext, int) = if e <= 90.0 {
        (70.0 + 20.0 * e / 90.0, 90.0 - 20.0 * e / 90.0)
    } else {
        (90.0 - 20.0 * (e - 90.0) / 90.0, 70.0 - 20.0 * (e - 90.0) / 90.0)
    };
    (-ext, int)
}

/// How far into its range a degree of freedom is, from its middle (0) to
/// the end on its side (1): the share of `lo` below zero, of `hi` above.
fn reach(v: f32, (lo, hi): (f32, f32)) -> f32 {
    if v >= 0.0 {
        if hi > 0.0 { v / hi } else { f32::INFINITY }
    } else if lo < 0.0 {
        v / lo
    } else {
        f32::INFINITY
    }
}

/// How the range of a joint's degrees of freedom depends on its other angles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Coupling {
    /// The shoulder's rotation narrows with the arm's elevation.
    Shoulder,
    /// The wrist's flexion and deviation share an elliptic cone: bent, it
    /// deviates less, and the other way round.
    Wrist,
}

#[derive(Clone, Copy, Debug)]
struct Axis {
    dof: Dof,
    /// Unit axis in the anatomical position, before the side's mirroring.
    axis: Axis3,
    min: f32,
    max: f32,
}

/// Axes in body terms; `Out` is +x on the right side and −x on the left
/// (mirrored per side), `Right` is the body's right whatever the joint.
#[derive(Clone, Copy, Debug)]
enum Axis3 {
    /// The lateral axis, signed so that positive flexion moves the segment forward.
    FlexForward,
    /// The lateral axis, signed so that positive flexion moves a down-pointing segment backward (knee).
    FlexBackward,
    /// The lateral axis for a segment pointing up (trunk, neck): positive bends forward.
    FlexUpForward,
    /// Forward axis, signed so that positive moves a down-pointing segment outward (abduction).
    AbductOut,
    /// Forward axis, signed so that positive moves a down-pointing segment inward
    /// (the wrist's flexion: at rest the palm faces the thigh).
    FlexIn,
    /// Long axis of a down-pointing segment, signed for internal rotation.
    RotateIn,
    /// Forward axis, positive bends an upward segment to the body's right.
    LateralRight,
    /// Vertical axis, positive turns to the body's right.
    TurnRight,
}

struct JointDef {
    name: &'static str,
    side: Option<Side>,
    /// Bones that carry the joint and their share of each angle.
    bones: &'static [(&'static str, f32)],
    /// The distal joint that gives the segment's direction (for alignment).
    distal: &'static str,
    align: Align,
    axes: &'static [Axis],
}

const fn ax(dof: Dof, axis: Axis3, min: f32, max: f32) -> Axis {
    Axis { dof, axis, min, max }
}

const HIP: &[Axis] = &[
    ax(Dof::Flexion, Axis3::FlexForward, -30.0, 140.0),
    ax(Dof::Abduction, Axis3::AbductOut, -30.0, 50.0),
    ax(Dof::Rotation, Axis3::RotateIn, -45.0, 45.0),
];
const KNEE: &[Axis] = &[ax(Dof::Flexion, Axis3::FlexBackward, 0.0, 155.0)];
const ANKLE: &[Axis] = &[ax(Dof::Flexion, Axis3::FlexForward, -55.0, 30.0)];
const SHOULDER: &[Axis] = &[
    ax(Dof::Flexion, Axis3::FlexForward, -60.0, 180.0),
    ax(Dof::Abduction, Axis3::AbductOut, -40.0, 180.0),
    ax(Dof::Rotation, Axis3::RotateIn, -90.0, 90.0),
];
const ELBOW: &[Axis] = &[ax(Dof::Flexion, Axis3::FlexForward, 0.0, 150.0)];
/// Pronation from thumbs forward (the rest: palms facing the thighs).
const FOREARM: &[Axis] = &[ax(Dof::Rotation, Axis3::RotateIn, -85.0, 90.0)];
const WRIST: &[Axis] = &[
    ax(Dof::Flexion, Axis3::FlexIn, -90.0, 80.0),
    ax(Dof::Deviation, Axis3::FlexForward, -35.0, 25.0),
];
const TRUNK: &[Axis] = &[
    ax(Dof::Flexion, Axis3::FlexUpForward, -30.0, 100.0),
    ax(Dof::Lateral, Axis3::LateralRight, -40.0, 40.0),
    ax(Dof::Rotation, Axis3::TurnRight, -45.0, 45.0),
];
const NECK: &[Axis] = &[
    ax(Dof::Flexion, Axis3::FlexUpForward, -60.0, 70.0),
    ax(Dof::Lateral, Axis3::LateralRight, -45.0, 45.0),
    ax(Dof::Rotation, Axis3::TurnRight, -80.0, 80.0),
];
const BODY: &[Axis] = &[
    ax(Dof::Pitch, Axis3::FlexUpForward, -180.0, 180.0),
    ax(Dof::Roll, Axis3::LateralRight, -180.0, 180.0),
    ax(Dof::Yaw, Axis3::TurnRight, -180.0, 180.0),
];

macro_rules! sided {
    ($l:literal, $r:literal, $bl:literal, $br:literal, $dl:literal, $dr:literal, $align:expr, $axes:expr) => {
        [
            JointDef {
                name: $l,
                side: Some(Side::Left),
                bones: &[($bl, 1.0)],
                distal: $dl,
                align: $align,
                axes: $axes,
            },
            JointDef {
                name: $r,
                side: Some(Side::Right),
                bones: &[($br, 1.0)],
                distal: $dr,
                align: $align,
                axes: $axes,
            },
        ]
    };
}

fn defs() -> Vec<JointDef> {
    let mut v = vec![
        JointDef {
            name: "body",
            side: None,
            bones: &[("root", 1.0)],
            distal: "neck01",
            align: Align::None,
            axes: BODY,
        },
        JointDef {
            name: "trunk",
            side: None,
            bones: &[
                ("spine05", 0.15),
                ("spine04", 0.2),
                ("spine03", 0.25),
                ("spine02", 0.25),
                ("spine01", 0.15),
            ],
            distal: "neck01",
            align: Align::None,
            axes: TRUNK,
        },
        JointDef {
            name: "neck",
            side: None,
            bones: &[("neck01", 0.3), ("neck02", 0.3), ("neck03", 0.2), ("head", 0.2)],
            distal: "head",
            align: Align::None,
            axes: NECK,
        },
    ];
    v.extend(sided!(
        "hip_l",
        "hip_r",
        "upperleg01.L",
        "upperleg01.R",
        "lowerleg01.L",
        "lowerleg01.R",
        Align::Down,
        HIP
    ));
    v.extend(sided!(
        "knee_l",
        "knee_r",
        "lowerleg01.L",
        "lowerleg01.R",
        "foot.L",
        "foot.R",
        Align::Parent,
        KNEE
    ));
    v.extend(sided!(
        "ankle_l",
        "ankle_r",
        "foot.L",
        "foot.R",
        "toe3-1.L",
        "toe3-1.R",
        Align::None,
        ANKLE
    ));
    v.extend(sided!(
        "shoulder_l",
        "shoulder_r",
        "upperarm01.L",
        "upperarm01.R",
        "lowerarm01.L",
        "lowerarm01.R",
        Align::Down,
        SHOULDER
    ));
    v.extend(sided!(
        "elbow_l",
        "elbow_r",
        "lowerarm01.L",
        "lowerarm01.R",
        "wrist.L",
        "wrist.R",
        Align::Parent,
        ELBOW
    ));
    v.extend(sided!(
        "forearm_l",
        "forearm_r",
        "lowerarm02.L",
        "lowerarm02.R",
        "wrist.L",
        "wrist.R",
        Align::Parent,
        FOREARM
    ));
    v.extend(sided!(
        "wrist_l",
        "wrist_r",
        "wrist.L",
        "wrist.R",
        "finger3-1.L",
        "finger3-1.R",
        Align::Parent,
        WRIST
    ));
    v
}

/// A joint resolved on a body: its bones, alignment and axes.
#[derive(Clone, Debug)]
pub struct Joint {
    pub name: &'static str,
    pub side: Option<Side>,
    pub dofs: Vec<JointDof>,
    bones: Vec<(usize, f32)>,
    align: Quat,
    /// Cumulative alignment of the parent chain (anatomical position → rest).
    parent_align: Quat,
    /// The bone the angles are measured from: the parent, or the girdle's.
    frame: Option<usize>,
    /// The degree of freedom (its index) whose rotation the skin spreads, and
    /// the share the joint's bone takes back ([`SKIN_TWIST`]).
    skin_twist: Option<(usize, f32)>,
    girdle: Option<Girdle>,
    coupling: Option<Coupling>,
}

/// A clavicle that rises with its arm and swings forward with a reaching
/// arm: the bone, its parent's cumulative alignment, the axis it rises about
/// (the arm's abduction axis) and the one it swings forward about (vertical).
#[derive(Clone, Copy, Debug)]
struct Girdle {
    bone: usize,
    parent_align: Quat,
    axis: Vec3,
    forward_axis: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct JointDof {
    pub dof: Dof,
    pub min: f32,
    pub max: f32,
    axis: Vec3,
}

/// The joints of one body, ready to turn angles into a [`Pose`].
#[derive(Clone, Debug)]
pub struct Rig {
    pub joints: Vec<Joint>,
    /// Rest world rotation of each bone.
    rest_world: Vec<Quat>,
    /// World rotation of each bone in the anatomical position.
    anat_world: Vec<Quat>,
    /// The fingers of each hand, left then right.
    hands: Vec<HandRig>,
}

/// How a hand is held: the fingers' curl and the thumb's, a row of the
/// table after the joints' ([`Rig::hand_row`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandShape {
    /// Fingers straight and a little apart, the thumb out.
    Open,
    /// Fingers a little bent, as a hand hangs.
    Relaxed,
    Fist,
    /// Round a bar or a handle.
    Grip,
    /// On the hip: fingers together and forward, the thumb behind.
    Hip,
    /// The palm flat on the floor or on the body.
    Flat,
}

impl HandShape {
    pub const ALL: [HandShape; 6] = [
        HandShape::Open,
        HandShape::Relaxed,
        HandShape::Fist,
        HandShape::Grip,
        HandShape::Hip,
        HandShape::Flat,
    ];

    pub fn name(self) -> &'static str {
        match self {
            HandShape::Open => "open",
            HandShape::Relaxed => "relaxed",
            HandShape::Fist => "fist",
            HandShape::Grip => "grip",
            HandShape::Hip => "hip",
            HandShape::Flat => "flat",
        }
    }

    pub fn parse(s: &str) -> Option<HandShape> {
        HandShape::ALL.into_iter().find(|h| h.name() == s)
    }

    /// The row: the fingers' curl at the knuckles, the thumb's bend toward
    /// the palm and its spread away from the index, degrees.
    pub fn row(self) -> [f32; 3] {
        match self {
            HandShape::Open => [-5.0, 0.0, 25.0],
            HandShape::Relaxed => [10.0, 10.0, 0.0],
            HandShape::Fist => [85.0, 45.0, 0.0],
            HandShape::Grip => [65.0, 35.0, 0.0],
            HandShape::Hip => [10.0, 0.0, 45.0],
            HandShape::Flat => [0.0, 0.0, 0.0],
        }
    }
}

/// A hand's finger bones with their axes in the rest pose's world.
#[derive(Clone, Debug, Default)]
struct HandRig {
    /// Index to little finger: bone, bending axis, share of the curl
    /// (knuckle 1, middle 1.1, tip 0.7).
    fingers: Vec<(usize, Vec3, f32)>,
    /// Thumb: bone, bending axis, spreading axis, share of each.
    thumb: Vec<(usize, Vec3, Vec3, f32, f32)>,
}

/// A joint's angles in degrees, by degree of freedom.
pub type Angles = Vec<(Dof, f32)>;

/// Angles of every joint, degrees, in [`Rig::joints`] order and each
/// joint's degrees of freedom order; zero is the anatomical position.
pub type Table = Vec<[f32; 3]>;

impl Rig {
    pub fn new(body: &Body) -> Result<Rig, String> {
        let rest = Pose::rest(body).world(body);
        let rest_world: Vec<Quat> = rest.iter().map(|m| m.to_scale_rotation_translation().1).collect();
        let pos: Vec<Vec3> = rest.iter().map(|m| m.w_axis.truncate()).collect();
        let bone = |n: &str| body.bone(n).ok_or_else(|| format!("body without bone {n}"));
        let right_x = pos[bone("upperarm01.R")?].x.signum();
        let world_axis = |a: Axis3, side: Option<Side>| -> Vec3 {
            let out = match side {
                Some(Side::Right) => right_x,
                Some(Side::Left) => -right_x,
                None => right_x,
            };
            match a {
                Axis3::FlexForward => -Vec3::X,
                Axis3::FlexBackward | Axis3::FlexUpForward => Vec3::X,
                Axis3::AbductOut => Vec3::Z * out,
                Axis3::FlexIn => -Vec3::Z * out,
                Axis3::RotateIn => -Vec3::Y * out,
                Axis3::LateralRight => -Vec3::Z * right_x,
                Axis3::TurnRight => Vec3::Y * right_x,
            }
        };

        // Alignment of each bone (in its parent's rest frame), accumulated down the chain.
        let defs = defs();
        let mut align_of = vec![Quat::IDENTITY; body.bones.len()];
        let mut dir_of = vec![None; body.bones.len()];
        for d in &defs {
            let b = bone(d.bones[0].0)?;
            dir_of[b] = Some((pos[bone(d.distal)?] - pos[b]).normalize());
        }
        for d in &defs {
            let b = bone(d.bones[0].0)?;
            let dir = dir_of[b].unwrap();
            align_of[b] = match d.align {
                Align::None => Quat::IDENTITY,
                Align::Down => Quat::from_rotation_arc(dir, -Vec3::Y),
                Align::Parent => {
                    let mut p = body.bones[b].parent;
                    let mut parent_dir = None;
                    while let Some(i) = p {
                        if let Some(pd) = dir_of[i] {
                            parent_dir = Some(pd);
                            break;
                        }
                        p = body.bones[i].parent;
                    }
                    Quat::from_rotation_arc(dir, parent_dir.ok_or(format!("{}: no parent segment", d.name))?)
                }
            };
        }
        let mut cumulative = vec![Quat::IDENTITY; body.bones.len()];
        for (i, b) in body.bones.iter().enumerate() {
            let parent = b.parent.map(|p| cumulative[p]).unwrap_or(Quat::IDENTITY);
            cumulative[i] = parent * align_of[i];
        }

        let mut joints = Vec::new();
        for d in &defs {
            let bones: Vec<(usize, f32)> = d
                .bones
                .iter()
                .map(|(n, s)| Ok((bone(n)?, *s)))
                .collect::<Result<_, String>>()?;
            let b0 = bones[0].0;
            let parent_align = body.bones[b0].parent.map(|p| cumulative[p]).unwrap_or(Quat::IDENTITY);
            let skin_twist = SKIN_TWIST.iter().find(|(n, _)| *n == d.name).and_then(|&(_, share)| {
                let k = d.axes.iter().position(|a| a.dof == Dof::Rotation)?;
                Some((k, share))
            });
            let girdle = match GIRDLE.iter().find(|(n, _)| *n == d.name) {
                Some(&(_, clavicle)) => {
                    let c = bone(clavicle)?;
                    let mut p = body.bones[b0].parent;
                    while p != Some(c) {
                        p = p.and_then(|i| body.bones[i].parent);
                        if p.is_none() {
                            return Err(format!("{}: {clavicle} is not above {}", d.name, d.bones[0].0));
                        }
                    }
                    Some(Girdle {
                        bone: c,
                        parent_align: body.bones[c].parent.map(|p| cumulative[p]).unwrap_or(Quat::IDENTITY),
                        axis: world_axis(Axis3::AbductOut, d.side),
                        // The lateral end goes forward: the long axis's internal turn.
                        forward_axis: world_axis(Axis3::RotateIn, d.side),
                    })
                }
                None => None,
            };
            let frame = match &girdle {
                Some(g) => body.bones[g.bone].parent,
                None => body.bones[b0].parent,
            };
            joints.push(Joint {
                name: d.name,
                side: d.side,
                dofs: d
                    .axes
                    .iter()
                    .map(|a| JointDof {
                        dof: a.dof,
                        min: a.min,
                        max: a.max,
                        axis: world_axis(a.axis, d.side),
                    })
                    .collect(),
                bones,
                align: align_of[b0],
                parent_align,
                frame,
                skin_twist,
                girdle,
                coupling: match d.name.split('_').next() {
                    Some("shoulder") => Some(Coupling::Shoulder),
                    Some("wrist") if d.axes.len() == 2 => Some(Coupling::Wrist),
                    _ => None,
                },
            });
        }
        let hands = [".L", ".R"].iter().map(|s| hand_rig(body, &pos, s)).collect();
        let mut rig = Rig {
            joints,
            rest_world,
            anat_world: Vec::new(),
            hands,
        };
        let anat = rig.pose_table(body, &rig.zero());
        rig.anat_world = anat
            .world(body)
            .iter()
            .map(|m| m.to_scale_rotation_translation().1)
            .collect();
        Ok(rig)
    }

    pub fn joint(&self, name: &str) -> Option<&Joint> {
        self.joints.iter().find(|j| j.name == name)
    }

    pub fn joint_index(&self, name: &str) -> Option<usize> {
        self.joints.iter().position(|j| j.name == name)
    }

    /// The anatomical position: every angle zero.
    pub fn zero(&self) -> Table {
        vec![[0.0; 3]; self.joints.len()]
    }

    /// A shoulder's elevation for its angles: degrees between the arm and
    /// hanging straight down, in the trunk's frame.
    pub fn elevation(&self, joint: usize, row: &[f32; 3]) -> f32 {
        let mut anat = Quat::IDENTITY;
        for (k, d) in self.joints[joint].dofs.iter().enumerate() {
            anat *= Quat::from_axis_angle(d.axis, row[k].to_radians());
        }
        (anat * Vec3::NEG_Y).angle_between(Vec3::NEG_Y).to_degrees()
    }

    /// A degree of freedom's range given the joint's other angles, `row`:
    /// the shoulder's rotation for the arm's elevation
    /// ([`shoulder_rotation_range`]), the wrist's flexion for its deviation
    /// and back (the cone). The other ranges are fixed.
    pub fn range(&self, joint: usize, row: &[f32; 3], k: usize) -> (f32, f32) {
        let j = &self.joints[joint];
        let d = &j.dofs[k];
        match (j.coupling, d.dof) {
            (Some(Coupling::Shoulder), Dof::Rotation) => {
                let (lo, hi) = shoulder_rotation_range(self.elevation(joint, row));
                (lo.max(d.min), hi.min(d.max))
            }
            (Some(Coupling::Wrist), _) => {
                let o = &j.dofs[1 - k];
                let s = reach(row[1 - k], (o.min, o.max)).min(1.0);
                let f = (1.0 - s * s).sqrt();
                (d.min * f, d.max * f)
            }
            _ => (d.min, d.max),
        }
    }

    /// Brings a joint's angles inside its ranges, the coupled ones too: each
    /// to its fixed range, then a wrist past its cone back onto it along the
    /// same direction, a shoulder's rotation into its range for the arm's
    /// elevation.
    pub fn clamp(&self, joint: usize, row: &mut [f32; 3]) {
        let j = &self.joints[joint];
        for (k, d) in j.dofs.iter().enumerate() {
            row[k] = row[k].clamp(d.min, d.max);
        }
        match j.coupling {
            Some(Coupling::Wrist) => {
                if let Some(s) = self.strain(joint, row).filter(|s| *s > 1.0) {
                    row[0] /= s;
                    row[1] /= s;
                }
            }
            Some(Coupling::Shoulder) => {
                if let Some(k) = j.dofs.iter().position(|d| d.dof == Dof::Rotation) {
                    let (lo, hi) = self.range(joint, row, k);
                    row[k] = row[k].clamp(lo, hi);
                }
            }
            None => {}
        }
    }

    /// How close a joint's coupled angles are to the end of their range: 0
    /// in the middle, 1 at the end, past 1 beyond it. The shoulder's
    /// rotation for its elevation, the wrist's flexion and deviation
    /// together (the cone's ellipse). None for a joint without coupling.
    pub fn strain(&self, joint: usize, row: &[f32; 3]) -> Option<f32> {
        let j = &self.joints[joint];
        match j.coupling? {
            Coupling::Shoulder => {
                let k = j.dofs.iter().position(|d| d.dof == Dof::Rotation)?;
                let (lo, hi) = shoulder_rotation_range(self.elevation(joint, row));
                Some(reach(row[k], (lo, hi)))
            }
            Coupling::Wrist => {
                let a = reach(row[0], (j.dofs[0].min, j.dofs[0].max));
                let b = reach(row[1], (j.dofs[1].min, j.dofs[1].max));
                Some((a * a + b * b).sqrt())
            }
        }
    }

    /// A degree of freedom's axis in the anatomical position: a positive
    /// angle turns about it by the right hand.
    pub fn dof_axis(&self, joint: usize, dof: usize) -> Vec3 {
        self.joints[joint].dofs[dof].axis
    }

    /// The first bone of a joint: the one that turns at it.
    pub fn joint_bone(&self, joint: usize) -> usize {
        self.joints[joint].bones[0].0
    }

    /// A degree of freedom's axis in world space for a posed body: its
    /// anatomical axis carried by the turn of the segment it is measured from
    /// (the parent's, or the trunk's for a shoulder) from the anatomical
    /// position.
    pub fn world_axis(&self, _body: &Body, world: &[Quat], joint: usize, dof: usize) -> Vec3 {
        let j = &self.joints[joint];
        let turn = match j.frame {
            Some(p) => world[p] * self.anat_world[p].inverse(),
            None => Quat::IDENTITY,
        };
        turn * j.dofs[dof].axis
    }

    /// The angles (degrees) of a chain of one-bone joints, each the child of
    /// the one before, with three degrees of freedom at most between them
    /// (forearm and wrist): the inverse of [`Rig::pose_table`] for them, in
    /// the order of the joints and their degrees of freedom. A turn the chain
    /// cannot make is left out. None when the joints do not fit.
    ///
    /// Three angles have two solutions, and none near a lock (the wrist
    /// bent 90° lines the forearm's turn up with the wrist's deviation):
    /// `near`, the angles written, picks the solution inside the ranges and
    /// closest to them, keeping the first angle as written at a lock.
    pub fn angles_of_chain(
        &self,
        body: &Body,
        world: &[Quat],
        chain: &[usize],
        near: Option<&[f32]>,
    ) -> Option<Vec<f32>> {
        let mut axes = Vec::new();
        let mut ranges = Vec::new();
        for (k, &j) in chain.iter().enumerate() {
            let joint = &self.joints[j];
            if joint.bones.len() != 1 {
                return None;
            }
            if k > 0 && body.bones[joint.bones[0].0].parent != Some(self.joints[chain[k - 1]].bones[0].0) {
                return None;
            }
            axes.extend(joint.dofs.iter().map(|d| d.axis));
            ranges.extend(joint.dofs.iter().map(|d| (d.min, d.max)));
        }
        if axes.is_empty() || axes.len() > 3 {
            return None;
        }
        let last = self.joints[*chain.last()?].bones[0].0;
        let turn = |i: usize| world[i] * self.anat_world[i].inverse();
        let parent = self.joints[chain[0]].frame.map(turn).unwrap_or(Quat::IDENTITY);
        let mut q = (parent.inverse() * turn(last)).normalize();
        if q.w < 0.0 {
            q = -q;
        }
        if axes.len() == 1 {
            let a = axes[0];
            return Some(vec![(2.0 * Vec3::new(q.x, q.y, q.z).dot(a).atan2(q.w)).to_degrees()]);
        }
        let (a1, a2) = (axes[0], axes[1]);
        let mut a3 = axes.get(2).copied().unwrap_or_else(|| a1.cross(a2).normalize());
        let mut sign = 1.0;
        if a1.cross(a2).dot(a3) < 0.0 {
            a3 = -a3;
            sign = -1.0;
        }
        let basis = Mat3::from_cols(a1, a2, a3);
        let local = Quat::from_mat3(&(basis.transpose() * Mat3::from_quat(q) * basis));
        let (x, y, z) = local.to_euler(EulerRot::XYZ);
        let mut cands = vec![[x, y, z]];
        if axes.len() == 3 {
            use std::f32::consts::PI;
            cands.push([x + PI, PI - y, z + PI]);
            if let Some(n) = near {
                // At a lock only the sum (or difference) of the first and
                // last angles counts: keep the first as written.
                let fx = n[0].to_radians();
                let (x2, y2, z2) = (Quat::from_rotation_x(-fx) * local).to_euler(EulerRot::XYZ);
                cands.push([fx, y2, z2 + y2.signum() * x2]);
            }
        }
        let wrap = |a: f32| {
            let d = a.to_degrees() % 360.0;
            if d > 180.0 {
                d - 360.0
            } else if d <= -180.0 {
                d + 360.0
            } else {
                d
            }
        };
        let score = |c: &[f32; 3]| {
            let back = Quat::from_euler(EulerRot::XYZ, c[0], c[1], c[2]);
            let miss = back.angle_between(local).to_degrees();
            let deg = [wrap(c[0]), wrap(c[1]), sign * wrap(c[2])];
            let mut s = 2.0 * miss;
            for (k, (lo, hi)) in ranges.iter().enumerate() {
                s += 10.0 * ((lo - deg[k]).max(0.0) + (deg[k] - hi).max(0.0));
                if let Some(n) = near {
                    s += 0.1 * (deg[k] - n[k]).abs();
                }
            }
            (s, deg)
        };
        let best = cands.iter().map(score).min_by(|a, b| a.0.total_cmp(&b.0))?;
        let mut out = best.1.to_vec();
        out.truncate(axes.len());
        Some(out)
    }

    /// A bone's turn from the anatomical position, given the bones' world rotations.
    pub fn anat_turn(&self, world: &[Quat], bone: usize) -> Quat {
        world[bone] * self.anat_world[bone].inverse()
    }

    /// A one-bone joint's angles: [`Rig::angles_of_chain`] for that joint alone.
    pub fn angles_of(&self, body: &Body, world: &[Quat], joint: usize, near: Option<&[f32]>) -> Option<[f32; 3]> {
        let v = self.angles_of_chain(body, world, &[joint], near)?;
        let mut out = [0.0; 3];
        out[..v.len()].copy_from_slice(&v);
        Some(out)
    }

    /// The pose for these joint angles (degrees); joints not listed stay in
    /// the anatomical position, not in the rig's rest pose.
    pub fn pose(&self, body: &Body, angles: &[(&str, Angles)]) -> Pose {
        let mut table = self.zero();
        for (i, j) in self.joints.iter().enumerate() {
            let given = angles
                .iter()
                .find(|(n, _)| *n == j.name)
                .map(|(_, a)| a.as_slice())
                .unwrap_or(&[]);
            for (k, d) in j.dofs.iter().enumerate() {
                table[i][k] = given
                    .iter()
                    .find(|(dof, _)| *dof == d.dof)
                    .map(|(_, v)| *v)
                    .unwrap_or(0.0);
            }
        }
        self.pose_table(body, &table)
    }

    /// The pose for a full angle table.
    pub fn pose_table(&self, body: &Body, table: &[[f32; 3]]) -> Pose {
        let mut pose = Pose::rest(body);
        for (i, row) in table.iter().enumerate().take(self.joints.len()) {
            self.pose_joint(&mut pose, i, row);
        }
        for (k, hand) in self.hands.iter().enumerate() {
            if let Some(row) = table.get(self.joints.len() + k) {
                self.pose_hand(&mut pose, hand, row);
            }
        }
        pose
    }

    /// The table's row of a hand's shape, after the joints': a table without
    /// it leaves the fingers as Anny's rest has them.
    pub fn hand_row(&self, side: Side) -> usize {
        self.joints.len() + if side == Side::Left { 0 } else { 1 }
    }

    fn pose_hand(&self, pose: &mut Pose, hand: &HandRig, row: &[f32; 3]) {
        let turn = |pose: &mut Pose, b: usize, q: Quat| {
            let w = self.rest_world[b];
            pose.rotations[b] = w.inverse() * q * w;
        };
        for &(b, axis, share) in &hand.fingers {
            turn(pose, b, Quat::from_axis_angle(axis, (row[0] * share).to_radians()));
        }
        for &(b, bend, spread, bend_share, spread_share) in &hand.thumb {
            let q = Quat::from_axis_angle(bend, (row[1] * bend_share).to_radians())
                * Quat::from_axis_angle(spread, (row[2] * spread_share).to_radians());
            turn(pose, b, q);
        }
    }

    /// Poses one joint at its angles: the rotations of its bones (and of
    /// its girdle) and its skin's twist, the rest of the pose as it is.
    pub fn pose_joint(&self, pose: &mut Pose, i: usize, row: &[f32; 3]) {
        let j = &self.joints[i];
        // Anatomical rotation, flexion outermost: R = R_flex · R_abd/lat · R_rot.
        let mut anat = Quat::IDENTITY;
        for (k, d) in j.dofs.iter().enumerate() {
            anat *= Quat::from_axis_angle(d.axis, row[k].to_radians());
        }
        // The clavicle rises with the arm's elevation (the angle from
        // hanging down) and swings forward with a reaching arm; the arm
        // takes the turn back to keep its direction.
        let girdle = j.girdle.map(|g| {
            let dir = anat * Vec3::NEG_Y;
            let elevation = dir.angle_between(Vec3::NEG_Y).to_degrees();
            let rise = Quat::from_axis_angle(g.axis, girdle_rise(elevation).to_radians());
            let swing = Quat::from_axis_angle(g.forward_axis, girdle_protraction(dir.z).to_radians());
            let jq = g.parent_align.inverse() * swing * rise * g.parent_align;
            let w = self.rest_world[g.bone];
            pose.rotations[g.bone] = w.inverse() * jq * w;
            jq
        });
        for (k, &(b, share)) in j.bones.iter().enumerate() {
            let part = if j.bones.len() == 1 {
                anat
            } else {
                Quat::IDENTITY.slerp(anat, share)
            };
            // In the parent's rest frame; the alignment only on the joint's first bone.
            let mut jq = j.parent_align.inverse() * part * j.parent_align;
            if k == 0 {
                jq *= j.align;
                if let Some(g) = girdle {
                    jq = g.inverse() * jq;
                }
            }
            let w = self.rest_world[b];
            pose.rotations[b] = w.inverse() * jq * w;
        }
        // The bone's skin takes back part of the long-axis rotation, about
        // the same anatomical axis, in the bone's own frame.
        if let Some((k, share)) = j.skin_twist {
            let b = j.bones[0].0;
            let f = j.parent_align * j.align * self.rest_world[b];
            let back = Quat::from_axis_angle(j.dofs[k].axis, -share * row[k].to_radians());
            pose.skin[b] = (f.inverse() * back * f).normalize();
        }
    }
}

/// A hand's fingers from the rest pose: each bone bends about the axis
/// across its length and the palm's normal, the thumb also spreads about
/// the palm's normal.
fn hand_rig(body: &Body, pos: &[Vec3], side: &str) -> HandRig {
    let bone = |n: &str| body.bone(&format!("{n}{side}"));
    let (Some(wrist), Some(index), Some(little), Some(thumb)) =
        (bone("wrist"), bone("finger2-1"), bone("finger5-1"), bone("finger1-1"))
    else {
        return HandRig::default();
    };
    // The palm's normal, toward the thigh at rest (inward).
    let mut palm = (pos[index] - pos[wrist])
        .cross(pos[little] - pos[wrist])
        .normalize_or_zero();
    if palm.x * pos[wrist].x > 0.0 {
        palm = -palm;
    }
    let dir = |b: usize, next: Option<usize>| match next {
        Some(n) => (pos[n] - pos[b]).normalize_or_zero(),
        None => body.bones[b]
            .parent
            .map_or(Vec3::NEG_Y, |p| (pos[b] - pos[p]).normalize_or_zero()),
    };
    let bend_axis = |d: Vec3| d.cross(palm).normalize_or_zero();
    let mut fingers = Vec::new();
    for f in 2..=5 {
        let chain: Vec<Option<usize>> = (1..=3).map(|k| bone(&format!("finger{f}-{k}"))).collect();
        for (k, share) in [1.0, 1.1, 0.7].into_iter().enumerate() {
            if let Some(b) = chain[k] {
                let d = dir(b, chain.get(k + 1).copied().flatten());
                fingers.push((b, bend_axis(d), share));
            }
        }
    }
    let chain: Vec<Option<usize>> = (1..=3).map(|k| bone(&format!("finger1-{k}"))).collect();
    // Spreading takes the thumb away from the index.
    let d0 = dir(thumb, chain[1]);
    let to_index = (pos[index] - pos[thumb]).normalize_or_zero();
    let away = |axis: Vec3| (Quat::from_axis_angle(axis, 0.1) * d0).dot(to_index) < d0.dot(to_index);
    let spread = if away(palm) { palm } else { -palm };
    // Bending takes it across the palm, toward the middle finger's knuckle
    // (opposition), not straight down to the palm's side.
    let middle = bone("finger3-1").map_or(pos[index], |b| pos[b]);
    let across = |d: Vec3| {
        let t = middle - pos[thumb];
        let t = (t - d * t.dot(d)).normalize_or_zero() + palm * 0.5;
        d.cross(t.normalize_or_zero()).normalize_or_zero()
    };
    let mut thumb_bones = Vec::new();
    for (k, (bend_share, spread_share)) in [(0.6, 1.0), (1.0, 0.0), (0.8, 0.0)].into_iter().enumerate() {
        if let Some(b) = chain[k] {
            let d = dir(b, chain.get(k + 1).copied().flatten());
            thumb_bones.push((b, across(d), spread, bend_share, spread_share));
        }
    }
    HandRig {
        fingers,
        thumb: thumb_bones,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body() -> Body {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/anny-male.glb");
        Body::from_glb(&std::fs::read(path).expect("assets/anny/anny-male.glb")).unwrap()
    }

    fn at(body: &Body, rig: &Rig, angles: &[(&str, Angles)], bone: &str) -> Vec3 {
        rig.pose(body, angles).joint_positions(body)[body.bone(bone).unwrap()]
    }

    #[test]
    fn coupled_ranges_follow_the_other_angles() {
        let body = body();
        let rig = Rig::new(&body).unwrap();
        assert_eq!(shoulder_rotation_range(0.0), (-70.0, 90.0));
        assert_eq!(shoulder_rotation_range(90.0), (-90.0, 70.0));
        assert_eq!(shoulder_rotation_range(180.0), (-70.0, 50.0));
        let sh = rig.joint_index("shoulder_l").unwrap();
        let rot = rig.joints[sh].dofs.iter().position(|d| d.dof == Dof::Rotation).unwrap();
        // Level, forward or out to the side alike.
        for row in [[90.0, 0.0, 0.0], [0.0, 90.0, 0.0]] {
            assert!((rig.elevation(sh, &row) - 90.0).abs() < 0.5, "{row:?}");
            let (lo, hi) = rig.range(sh, &row, rot);
            assert!((lo + 90.0).abs() < 0.5 && (hi - 70.0).abs() < 0.5, "{row:?}: {lo}…{hi}");
        }
        // The lunge's hands on the hips: raised 45°, turned in 80°, at the end.
        let s = rig.strain(sh, &[0.0, 45.0, 80.0]).unwrap();
        assert!(s > 0.9 && s < 1.02, "{s}");
        assert!(rig.strain(sh, &[0.0, 0.0, -85.0]).unwrap() > 1.02);
        // The wrist: bent all the way, no deviation is left; half way, most of it.
        let wr = rig.joint_index("wrist_r").unwrap();
        let (fmin, fmax) = (rig.joints[wr].dofs[0].min, rig.joints[wr].dofs[0].max);
        assert_eq!(rig.range(wr, &[0.0, 0.0, 0.0], 0), (fmin, fmax));
        let (lo, hi) = rig.range(wr, &[fmax, 0.0, 0.0], 1);
        assert!(lo.abs() < 1e-3 && hi.abs() < 1e-3);
        let (lo, _) = rig.range(wr, &[fmax * 0.5, 0.0, 0.0], 1);
        assert!((lo / rig.joints[wr].dofs[1].min - 0.75f32.sqrt()).abs() < 1e-3);
        assert!(
            rig.strain(wr, &[fmax * 0.8, rig.joints[wr].dofs[1].max * 0.8, 0.0])
                .unwrap()
                > 1.02
        );
        // Joints without coupling have none.
        assert!(
            rig.strain(rig.joint_index("knee_l").unwrap(), &[150.0, 0.0, 0.0])
                .is_none()
        );
    }

    #[test]
    fn anatomical_position_is_upright_and_straight() {
        let (body, rig) = {
            let b = body();
            let r = Rig::new(&b).unwrap();
            (b, r)
        };
        for (top, bottom) in [
            ("upperarm01.L", "lowerarm01.L"),
            ("lowerarm01.R", "wrist.R"),
            ("upperleg01.L", "foot.L"),
        ] {
            let d = (at(&body, &rig, &[], bottom) - at(&body, &rig, &[], top)).normalize();
            assert!(d.y < -0.97, "{top}->{bottom} not pointing down: {d:?}");
        }
    }

    #[test]
    fn flexion_moves_forward_on_both_sides() {
        let body = body();
        let rig = Rig::new(&body).unwrap();
        let rest = Pose::rest(&body).joint_positions(&body);
        let _ = rest;
        for (joint, bone, distal) in [
            ("shoulder_l", "upperarm01.L", "lowerarm01.L"),
            ("shoulder_r", "upperarm01.R", "lowerarm01.R"),
            ("hip_l", "upperleg01.L", "lowerleg01.L"),
            ("hip_r", "upperleg01.R", "lowerleg01.R"),
        ] {
            let p = at(&body, &rig, &[(joint, vec![(Dof::Flexion, 90.0)])], distal)
                - at(&body, &rig, &[(joint, vec![(Dof::Flexion, 90.0)])], bone);
            assert!(p.normalize().z > 0.95, "{joint} 90° flexion: {p:?}");
        }
        // Knee flexion takes the foot backward, trunk flexion the neck forward.
        let foot =
            at(&body, &rig, &[("knee_l", vec![(Dof::Flexion, 90.0)])], "foot.L") - at(&body, &rig, &[], "lowerleg01.L");
        assert!(foot.normalize().z < -0.95, "knee: {foot:?}");
        let neck =
            at(&body, &rig, &[("trunk", vec![(Dof::Flexion, 90.0)])], "neck01") - at(&body, &rig, &[], "spine05");
        assert!(neck.z > 0.2 && neck.y < 0.25, "trunk: {neck:?}");
    }

    #[test]
    fn the_clavicle_rises_and_the_arm_keeps_its_direction() {
        assert_eq!(girdle_rise(30.0), 0.0);
        assert!((girdle_rise(90.0) - 10.0).abs() < 1e-4 && (girdle_rise(180.0) - 28.0).abs() < 1e-4);
        let body = body();
        let rig = Rig::new(&body).unwrap();
        for (joint, side) in [("shoulder_l", ".L"), ("shoulder_r", ".R")] {
            let raised = [(joint, vec![(Dof::Flexion, 170.0)])];
            let bone = |n: &str| format!("{n}{side}");
            // The tip of the shoulder goes up with the arm overhead.
            let lift = at(&body, &rig, &raised, &bone("upperarm01")).y - at(&body, &rig, &[], &bone("upperarm01")).y;
            assert!(lift > 0.02, "{joint}: the shoulder rises {lift} m");
            // The arm points where its angles say: 170° forward and up from hanging.
            let d = (at(&body, &rig, &raised, &bone("lowerarm01")) - at(&body, &rig, &raised, &bone("upperarm01")))
                .normalize();
            let want = Vec3::new(0.0, -(170f32.to_radians().cos()), 170f32.to_radians().sin());
            let rest =
                (at(&body, &rig, &[], &bone("lowerarm01")) - at(&body, &rig, &[], &bone("upperarm01"))).normalize();
            // The same rotation that takes the anatomical arm (nearly down) up.
            let off = rest.angle_between(Vec3::NEG_Y).to_degrees();
            let miss = d.angle_between(want).to_degrees();
            assert!(
                miss <= off + 0.5,
                "{joint}: arm {d:?}, wanted {want:?} ({miss}°, rest off {off}°)"
            );
        }
    }

    #[test]
    fn the_shoulder_comes_forward_with_a_reaching_arm() {
        assert_eq!(girdle_protraction(0.0), 0.0);
        assert!((girdle_protraction(1.0) - 12.0).abs() < 1e-4);
        let body = body();
        let rig = Rig::new(&body).unwrap();
        for (joint, side) in [("shoulder_l", ".L"), ("shoulder_r", ".R")] {
            let tip = format!("upperarm01{side}");
            let rest = at(&body, &rig, &[], &tip);
            let ahead = at(&body, &rig, &[(joint, vec![(Dof::Flexion, 90.0)])], &tip);
            let side_up = at(&body, &rig, &[(joint, vec![(Dof::Abduction, 90.0)])], &tip);
            assert!(ahead.z - rest.z > 0.02, "{joint}: forward {}", ahead.z - rest.z);
            // Out to the side the shoulder only rises.
            assert!(
                (side_up.z - rest.z).abs() < 0.01,
                "{joint}: side {}",
                side_up.z - rest.z
            );
            // Around the breastbone: the clavicle points a little back at
            // rest, so the tip barely moves sideways.
            assert!((ahead.x - rest.x).abs() < 0.01, "{joint}: {} from {}", ahead.x, rest.x);
        }
    }

    #[test]
    fn the_arms_skin_twists_along_the_arm() {
        let body = body();
        let rig = Rig::new(&body).unwrap();
        let ua = body.bone("upperarm01.L").unwrap();
        let elbow = body.bone("lowerarm01.L").unwrap();
        let pose = rig.pose(&body, &[("shoulder_l", vec![(Dof::Rotation, 80.0)])]);
        // The bone's skin keeps 40% of the rotation: 48° taken back.
        let back = pose.skin[ua].angle_between(Quat::IDENTITY).to_degrees();
        assert!((back - 48.0).abs() < 0.1, "skin turn {back}°");
        // About the arm's own axis: the elbow, on the axis, stays where the bone puts it.
        let mut mats = Vec::new();
        pose.joint_matrices(&body, &mut mats);
        let rest_elbow = Pose::rest(&body).joint_positions(&body)[elbow];
        let skinned = mats[ua].transform_point3(rest_elbow);
        let boned = pose.joint_positions(&body)[elbow];
        assert!(skinned.distance(boned) < 1e-3, "{skinned:?} vs {boned:?}");
        // Only the skin: the skeleton is the same with or without it.
        let mut plain = pose.clone();
        plain.skin.fill(Quat::IDENTITY);
        for (a, b) in pose.joint_positions(&body).iter().zip(plain.joint_positions(&body)) {
            assert!(a.distance(b) < 1e-6);
        }
    }

    #[test]
    fn internal_rotation_brings_the_hand_to_the_belly() {
        let body = body();
        let rig = Rig::new(&body).unwrap();
        let right_x = at(&body, &rig, &[], "upperarm01.R").x.signum();
        for (shoulder, elbow, wrist, out) in [
            ("shoulder_r", "elbow_r", "wrist.R", right_x),
            ("shoulder_l", "elbow_l", "wrist.L", -right_x),
        ] {
            let bent = |rot: f32| {
                at(
                    &body,
                    &rig,
                    &[
                        (elbow, vec![(Dof::Flexion, 90.0)]),
                        (shoulder, vec![(Dof::Rotation, rot)]),
                    ],
                    wrist,
                )
            };
            let (neutral, inward) = (bent(0.0), bent(60.0));
            assert!(
                neutral.z > inward.z - 0.5 && (inward.x - neutral.x) * out < -0.15,
                "{shoulder}: {neutral:?} -> {inward:?}"
            );
        }
    }

    #[test]
    fn angles_come_back_from_a_pose() {
        let body = body();
        let rig = Rig::new(&body).unwrap();
        let mut table = rig.zero();
        let set = |table: &mut Table, name: &str, v: [f32; 3]| table[rig.joint_index(name).unwrap()] = v;
        set(&mut table, "hip_l", [95.0, 20.0, -12.0]);
        set(&mut table, "hip_r", [30.0, -10.0, 25.0]);
        set(&mut table, "knee_l", [110.0, 0.0, 0.0]);
        set(&mut table, "shoulder_r", [-55.0, 45.0, 30.0]);
        // Overhead: the clavicle rises, the angles still come back.
        set(&mut table, "shoulder_l", [150.0, 20.0, -30.0]);
        set(&mut table, "elbow_r", [100.0, 0.0, 0.0]);
        set(&mut table, "ankle_l", [25.0, 0.0, 0.0]);
        set(&mut table, "forearm_r", [70.0, 0.0, 0.0]);
        set(&mut table, "wrist_r", [-60.0, 15.0, 0.0]);
        set(&mut table, "trunk", [30.0, 5.0, 0.0]);
        set(&mut table, "body", [40.0, 0.0, 0.0]);
        let world: Vec<Quat> = rig
            .pose_table(&body, &table)
            .world(&body)
            .iter()
            .map(|m| m.to_scale_rotation_translation().1)
            .collect();
        for name in [
            "hip_l",
            "hip_r",
            "knee_l",
            "shoulder_r",
            "elbow_r",
            "ankle_l",
            "shoulder_l",
            "forearm_r",
            "wrist_r",
        ] {
            let j = rig.joint_index(name).unwrap();
            let got = rig.angles_of(&body, &world, j, None).unwrap();
            for k in 0..rig.joints[j].dofs.len() {
                assert!(
                    (got[k] - table[j][k]).abs() < 0.05,
                    "{name}: {got:?} for {:?}",
                    table[j]
                );
            }
        }
        let chain = [
            rig.joint_index("forearm_r").unwrap(),
            rig.joint_index("wrist_r").unwrap(),
        ];
        let got = rig.angles_of_chain(&body, &world, &chain, None).unwrap();
        for (g, w) in got.iter().zip([70.0, -60.0, 15.0]) {
            assert!((g - w).abs() < 0.05, "forearm and wrist: {got:?}");
        }
        let mut locked = table.clone();
        locked[chain[0]] = [60.0, 0.0, 0.0];
        locked[chain[1]] = [-90.0, -10.0, 0.0];
        let world: Vec<Quat> = rig
            .pose_table(&body, &locked)
            .world(&body)
            .iter()
            .map(|m| m.to_scale_rotation_translation().1)
            .collect();
        // At the lock many splits give the same hand: the one found must be
        // inside the ranges, keep the forearm as written and give that hand.
        let got = rig
            .angles_of_chain(&body, &world, &chain, Some(&[55.0, -88.0, -5.0]))
            .unwrap();
        assert!(
            (got[0] - 55.0).abs() < 1.0 && (got[1] + 90.0).abs() < 1.0,
            "at the lock: {got:?}"
        );
        let mut again = locked.clone();
        again[chain[0]] = [got[0], 0.0, 0.0];
        again[chain[1]] = [got[1], got[2], 0.0];
        let hand = |t: &Table| {
            let w = rig.pose_table(&body, t).world(&body);
            w[body.bone("wrist.R").unwrap()].to_scale_rotation_translation().1
        };
        let miss = hand(&locked).angle_between(hand(&again)).to_degrees();
        assert!(miss < 1.0, "the hand turns by {miss}° with {got:?}");
        assert!((-35.0..=25.0).contains(&got[2]), "deviation out of range: {got:?}");
    }

    #[test]
    fn abduction_moves_outward_on_both_sides() {
        let body = body();
        let rig = Rig::new(&body).unwrap();
        for (joint, bone, distal, sign) in [
            ("shoulder_l", "upperarm01.L", "lowerarm01.L", -1.0),
            ("shoulder_r", "upperarm01.R", "lowerarm01.R", 1.0),
        ] {
            let right_x = at(&body, &rig, &[], "upperarm01.R").x.signum();
            let a = vec![(joint, vec![(Dof::Abduction, 90.0)])];
            let p = at(&body, &rig, &a, distal) - at(&body, &rig, &a, bone);
            assert!(
                (p.x * right_x * sign) / p.length() > 0.95,
                "{joint} 90° abduction: {p:?}"
            );
        }
    }
}
