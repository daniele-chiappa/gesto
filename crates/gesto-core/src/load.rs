//! The loads on the joints and the muscles they call for: a quasi-static
//! estimate of a placed pose.
//!
//! The body's segments weigh as in de Leva's tables; weights held and
//! bands pull from outside; the contacts that bear it (the floor, a mat, a
//! bench, a bar, the straps) share all that so that it balances. Each
//! joint carries the moment of the part of the body beyond it, away from
//! the pelvis: the weight of its segments, what pulls on them and the push
//! of its contacts. The muscles answer it: an action's demand is the moment over
//! the largest the action makes (both per kilogram of body mass, so the
//! body's mass cancels out), and a muscle's activation is the demand of
//! each action it takes part in, by how much it takes part, added up.
//!
//! What it leaves out: speed and acceleration (a slow movement), the
//! muscles that only steady a joint, the strength's change with the joint's
//! angle. A written `muscles:` corrects it muscle by muscle.

use glam::{Mat4, Vec2, Vec3};

use crate::catalog;
use crate::joints::{Rig, Side};
use crate::motion::{Support, world_rotations};
use crate::{Body, Pose};

const G: f32 = 9.81;
/// A body with air in its lungs, a little denser than water, kg/m³.
pub(crate) const BODY_DENSITY: f64 = 1010.0;
/// How much of its load an arm keeps when its hand rests on the body
/// (`hand_l: hip_l`): the body takes the rest.
const RESTING_ARM: f32 = 0.25;
/// Demands under this (share of the largest moment) are left out of the
/// list an author reads.
const SHOWN: f32 = 0.02;
/// How far a push may lean, sideways over upward: the grip of a bare foot
/// or hand on a floor, kept short of slipping.
const FRICTION: f32 = 0.5;
/// Keeps the sideways pushes small where they change little.
const SIDEWAYS_DAMPING: f32 = 1e-3;
/// A knee or an elbow within this many degrees of straight bears a push
/// toward bending backward on its ligaments, not on the flexors: their
/// share grows from nothing straight to all of it here.
const LOCK_DEGREES: f32 = 15.0;
/// Two-joint muscles work less for one joint when the other needs the
/// opposite (Lombard's paradox): the hamstrings extend the hip less when
/// the knee needs extending, the rectus femoris extends the knee less when
/// the hip needs extending. Their share falls by twice the other demand,
/// by [`TWO_JOINT_CUT`] at most.
const TWO_JOINT_CUT: f32 = 0.7;
/// The two-joint muscles: whose share in which action falls with which
/// other action of the same side.
const TWO_JOINT: &[(&str, &str, &str, &str, &str)] = &[
    ("biceps_femoris", "hip", "extension", "knee", "extension"),
    ("medial_hamstrings", "hip", "extension", "knee", "extension"),
    ("rectus_femoris", "knee", "extension", "hip", "extension"),
];

/// de Leva (1996), Table 4: segment mass (share of the body's) and centre
/// of mass (share of the length from the first end), men then women.
/// The hand ends at the third metacarpal's head (`finger3-1`); the foot
/// here runs from the ankle to the toes' base, not from the heel.
const LIMBS: &[(&str, &str, [f32; 2], [f32; 2])] = &[
    ("upperarm01", "lowerarm01", [0.5772, 0.5754], [0.0271, 0.0255]),
    ("lowerarm01", "wrist", [0.4574, 0.4559], [0.0162, 0.0138]),
    ("wrist", "finger3-1", [0.79, 0.7474], [0.0061, 0.0056]),
    ("upperleg01", "lowerleg01", [0.4095, 0.3612], [0.1416, 0.1478]),
    ("lowerleg01", "foot", [0.4395, 0.4352], [0.0433, 0.0481]),
    ("foot", "toe3-1", [0.4415, 0.4014], [0.0137, 0.0129]),
];
/// The head with the neck, its centre 60% of the way from the neck's base
/// to the eyes.
const HEAD: [f32; 2] = [0.0694, 0.0668];
/// The trunk in three (de Leva's upper, middle and lower trunk) along the
/// line from the neck's base (suprasternale) to the hips' centre: where
/// each part starts and ends on it (the xiphoid a third of the way, the
/// navel three quarters, by proportion), its centre and its mass.
const TRUNK: &[(f32, f32, [f32; 2], [f32; 2])] = &[
    (0.0, 1.0 / 3.0, [0.2999, 0.2077], [0.1596, 0.1545]),
    (1.0 / 3.0, 0.75, [0.4502, 0.4512], [0.1633, 0.1465]),
    (0.75, 1.0, [0.6115, 0.492], [0.1117, 0.1247]),
];

/// Where a muscle sits, from the action's side.
#[derive(Clone, Copy, Debug, PartialEq)]
enum On {
    /// The joint's side, or for the trunk and the neck the side of the
    /// action (bending to the right: the right); both when it has none.
    Same,
    /// The other side (the trunk turned to the right by the left oblique).
    Other,
}
use On::{Other, Same};

/// The muscles of each action and how much each takes part (1: a prime
/// mover). Kinesiology of the muscles the map has; a deep muscle it lacks
/// (iliopsoas, supraspinatus, subscapularis…) leaves its share out.
/// An action's muscles: joint, action, and each muscle with its part and side.
type Role = (&'static str, &'static str, &'static [(&'static str, f32, On)]);

const ROLES: &[Role] = &[
    (
        "trunk",
        "flexion",
        &[("rectus_abdominis", 1.0, Same), ("external_oblique", 0.7, Same)],
    ),
    ("trunk", "extension", &[("erector_spinae", 1.0, Same)]),
    (
        "trunk",
        "lateral",
        &[
            ("external_oblique", 0.8, Same),
            ("erector_spinae", 0.5, Same),
            ("rectus_abdominis", 0.3, Same),
        ],
    ),
    (
        "trunk",
        "rotation",
        &[("external_oblique", 0.8, Other), ("erector_spinae", 0.3, Same)],
    ),
    ("neck", "flexion", &[("sternocleidomastoid", 1.0, Same)]),
    ("neck", "extension", &[("trapezius_upper", 0.8, Same)]),
    (
        "neck",
        "lateral",
        &[("sternocleidomastoid", 0.7, Same), ("trapezius_upper", 0.6, Same)],
    ),
    ("neck", "rotation", &[("sternocleidomastoid", 0.9, Other)]),
    (
        "hip",
        "flexion",
        &[
            ("rectus_femoris", 0.7, Same),
            ("tensor_fasciae_latae", 0.6, Same),
            ("sartorius", 0.5, Same),
            ("adductors", 0.3, Same),
        ],
    ),
    (
        "hip",
        "extension",
        &[
            ("gluteus_maximus", 1.0, Same),
            ("biceps_femoris", 0.7, Same),
            ("medial_hamstrings", 0.7, Same),
            ("adductors", 0.5, Same),
        ],
    ),
    (
        "hip",
        "abduction",
        &[
            ("gluteus_medius", 1.0, Same),
            ("tensor_fasciae_latae", 0.7, Same),
            ("gluteus_maximus", 0.3, Same),
        ],
    ),
    ("hip", "adduction", &[("adductors", 1.0, Same)]),
    (
        "hip",
        "horizontal_abduction",
        &[("gluteus_medius", 0.7, Same), ("gluteus_maximus", 0.7, Same)],
    ),
    ("hip", "horizontal_adduction", &[("adductors", 0.8, Same)]),
    (
        "hip",
        "internal_rotation",
        &[
            ("tensor_fasciae_latae", 0.6, Same),
            ("gluteus_medius", 0.5, Same),
            ("medial_hamstrings", 0.3, Same),
        ],
    ),
    (
        "hip",
        "external_rotation",
        &[
            ("gluteus_maximus", 0.7, Same),
            ("sartorius", 0.3, Same),
            ("biceps_femoris", 0.3, Same),
        ],
    ),
    (
        "knee",
        "extension",
        &[
            ("vastus_lateralis", 1.0, Same),
            ("vastus_medialis", 1.0, Same),
            ("rectus_femoris", 0.8, Same),
        ],
    ),
    (
        "knee",
        "flexion",
        &[
            ("biceps_femoris", 1.0, Same),
            ("medial_hamstrings", 1.0, Same),
            ("gastrocnemius", 0.4, Same),
            ("sartorius", 0.2, Same),
        ],
    ),
    (
        "ankle",
        "plantarflexion",
        &[
            ("soleus", 1.0, Same),
            ("gastrocnemius", 0.9, Same),
            ("fibularis", 0.4, Same),
        ],
    ),
    ("ankle", "dorsiflexion", &[("tibialis_anterior", 1.0, Same)]),
    (
        "shoulder",
        "flexion",
        &[
            ("deltoid_anterior", 1.0, Same),
            ("pectoralis_major_clavicular", 0.7, Same),
            ("serratus_anterior", 0.5, Same),
            ("trapezius_upper", 0.3, Same),
            ("biceps_brachii", 0.3, Same),
        ],
    ),
    (
        "shoulder",
        "extension",
        &[
            ("latissimus_dorsi", 1.0, Same),
            ("teres_major", 0.8, Same),
            ("deltoid_posterior", 0.7, Same),
            ("pectoralis_major_sternal", 0.4, Same),
            ("rhomboids", 0.3, Same),
            ("triceps_brachii", 0.3, Same),
        ],
    ),
    (
        "shoulder",
        "abduction",
        &[
            ("deltoid_lateral", 1.0, Same),
            ("deltoid_anterior", 0.5, Same),
            ("trapezius_upper", 0.5, Same),
            ("serratus_anterior", 0.5, Same),
            ("infraspinatus", 0.3, Same),
        ],
    ),
    (
        "shoulder",
        "adduction",
        &[
            ("latissimus_dorsi", 1.0, Same),
            ("pectoralis_major_sternal", 0.9, Same),
            ("teres_major", 0.8, Same),
            ("rhomboids", 0.4, Same),
            ("trapezius_lower", 0.3, Same),
            ("triceps_brachii", 0.2, Same),
        ],
    ),
    (
        "shoulder",
        "horizontal_adduction",
        &[
            ("pectoralis_major_sternal", 1.0, Same),
            ("pectoralis_major_clavicular", 1.0, Same),
            ("deltoid_anterior", 0.8, Same),
            ("serratus_anterior", 0.6, Same),
            ("biceps_brachii", 0.2, Same),
        ],
    ),
    (
        "shoulder",
        "horizontal_abduction",
        &[
            ("deltoid_posterior", 1.0, Same),
            ("infraspinatus", 0.7, Same),
            ("trapezius_middle", 0.7, Same),
            ("rhomboids", 0.7, Same),
            ("teres_major", 0.3, Same),
            ("latissimus_dorsi", 0.3, Same),
        ],
    ),
    (
        "shoulder",
        "internal_rotation",
        &[
            ("teres_major", 0.6, Same),
            ("pectoralis_major_sternal", 0.5, Same),
            ("latissimus_dorsi", 0.5, Same),
            ("deltoid_anterior", 0.4, Same),
        ],
    ),
    (
        "shoulder",
        "external_rotation",
        &[("infraspinatus", 1.0, Same), ("deltoid_posterior", 0.5, Same)],
    ),
    (
        "elbow",
        "flexion",
        &[
            ("biceps_brachii", 1.0, Same),
            ("brachialis", 1.0, Same),
            ("brachioradialis", 0.8, Same),
        ],
    ),
    ("elbow", "extension", &[("triceps_brachii", 1.0, Same)]),
    ("wrist", "flexion", &[("forearm_flexors", 1.0, Same)]),
    ("wrist", "extension", &[("forearm_extensors", 1.0, Same)]),
    (
        "wrist",
        "radial_deviation",
        &[("forearm_extensors", 0.6, Same), ("forearm_flexors", 0.4, Same)],
    ),
    (
        "wrist",
        "ulnar_deviation",
        &[("forearm_flexors", 0.6, Same), ("forearm_extensors", 0.4, Same)],
    ),
    (
        "wrist",
        "grip",
        &[("forearm_flexors", 1.0, Same), ("forearm_extensors", 0.3, Same)],
    ),
];

/// The largest moment of each action, Nm per kg of body mass, men then
/// women, and where it comes from ([`SOURCES`]). `grip` is a force, N/kg.
pub const STRENGTH: &[(&str, &str, [f32; 2], &str)] = &[
    ("hip", "flexion", [1.94, 2.00], "anderson2007"),
    ("hip", "extension", [2.76, 2.85], "anderson2007"),
    ("hip", "abduction", [1.67, 1.67], "goncalves2021"),
    ("hip", "adduction", [1.29, 1.29], "goncalves2021"),
    ("hip", "horizontal_abduction", [1.6, 1.4], "provisional"),
    ("hip", "horizontal_adduction", [1.6, 1.3], "provisional"),
    ("hip", "internal_rotation", [0.6, 0.5], "provisional"),
    ("hip", "external_rotation", [0.7, 0.55], "provisional"),
    ("knee", "extension", [2.80, 2.51], "anderson2007"),
    ("knee", "flexion", [1.49, 1.26], "anderson2007"),
    ("ankle", "plantarflexion", [1.69, 1.64], "moraux2013"),
    ("ankle", "dorsiflexion", [0.54, 0.44], "harbo2012"),
    ("shoulder", "flexion", [0.94, 0.74], "mayer1994"),
    ("shoulder", "extension", [1.29, 0.89], "mayer1994"),
    ("shoulder", "abduction", [0.76, 0.61], "harbo2012"),
    ("shoulder", "adduction", [1.15, 0.74], "holzbaur2007"),
    ("shoulder", "horizontal_adduction", [1.0, 0.7], "provisional"),
    ("shoulder", "horizontal_abduction", [0.7, 0.5], "provisional"),
    ("shoulder", "internal_rotation", [0.60, 0.35], "mayer1994"),
    ("shoulder", "external_rotation", [0.42, 0.25], "mayer1994"),
    ("elbow", "flexion", [0.64, 0.43], "harbo2012"),
    ("elbow", "extension", [0.74, 0.44], "holzbaur2007"),
    ("wrist", "flexion", [0.31, 0.23], "harbo2012"),
    ("wrist", "extension", [0.14, 0.10], "harbo2012"),
    ("wrist", "radial_deviation", [0.2, 0.15], "provisional"),
    ("wrist", "ulnar_deviation", [0.2, 0.15], "provisional"),
    ("wrist", "grip", [5.5, 4.4], "provisional"),
    ("trunk", "flexion", [1.91, 1.42], "mcneill1980"),
    ("trunk", "extension", [2.69, 1.91], "mcneill1980"),
    ("trunk", "lateral", [1.88, 1.29], "mcneill1980"),
    ("trunk", "rotation", [0.8, 0.6], "provisional"),
    ("neck", "flexion", [0.52, 0.24], "lomartire2017"),
    ("neck", "extension", [0.91, 0.52], "lomartire2017"),
    ("neck", "lateral", [0.35, 0.25], "provisional"),
    ("neck", "rotation", [0.25, 0.18], "provisional"),
];

/// A joint, an action, [C2, C3] for men and for women, and the range of θ.
pub type AngleCurve = (&'static str, &'static str, [[f32; 2]; 2], [f32; 2]);

/// How the strength of the hip's and the knee's actions changes with the
/// joint's angle θ (radians, flexion positive, 0 standing): Anderson,
/// Madigan & Nussbaum (2007), Table 3, 18-25 years, men then women, the
/// isometric torque C1·cos(C2·(θ − C3)), [C2, C3] here; C1 is the peak, in
/// [`STRENGTH`]. Only flexed past the peak's angle C3 does the strength
/// follow the curve, as far as the range they measured (no curve past it);
/// toward straight it keeps the peak: there the cosine leaves the
/// quadriceps a sixth of it, and a plank on the toes, which needs about a
/// fifth of the rectus femoris (Escamilla 2016, 20% MVIC), would read at
/// two thirds. The ankle keeps one strength: the curve, measured with the
/// knee bent, leaves too little at the end of plantar flexion for a heel
/// raise on one leg.
pub const BY_ANGLE: &[AngleCurve] = &[
    ("hip", "extension", [[0.958, 0.932], [0.697, 1.242]], [-0.5, 1.3]),
    ("hip", "flexion", [[0.738, -0.214], [0.650, -0.350]], [-0.5, 1.3]),
    ("knee", "extension", [[1.258, 1.133], [1.187, 1.274]], [0.0, 1.8]),
    ("knee", "flexion", [[0.869, 0.522], [0.873, 0.635]], [0.0, 1.8]),
];

/// The sources [`STRENGTH`] and the segments cite.
pub const SOURCES: &[(&str, &str)] = &[
    (
        "deleva1996",
        "de Leva P. (1996) Adjustments to Zatsiorsky-Seluyanov's segment inertia parameters. J Biomech 29(9):1223-1230",
    ),
    (
        "harbo2012",
        "Harbo T., Brincks J., Andersen H. (2012) Maximal isokinetic and isometric muscle strength of major muscle groups related to age, body mass, height, and sex in 178 healthy subjects. Eur J Appl Physiol 112:267-275 (means over body mass, 80 kg men, 62 kg women; isometric where measured, else concentric at 60-90°/s)",
    ),
    (
        "anderson2007",
        "Anderson D.E., Madigan M.L., Nussbaum M.A. (2007) Maximum voluntary joint torque as a function of joint angle and angular velocity: model development and application to the lower limb. J Biomech 40(14):3105-3113 (isometric peak C1 over body weight × height, 18-25 years, at the groups' mean height, 1.75 m men, 1.61 m women; the change with the angle in BY_ANGLE)",
    ),
    (
        "mcneill1980",
        "McNeill T., Warwick D., Andersson G., Schultz A. (1980) Trunk strengths in attempted flexion, extension, and lateral bending in healthy subjects and patients with low-back disorders. Spine 5(6):529-538 (isometric, standing, about L5; means over the groups' mean mass, 78 kg men, 61 kg women; lateral: the mean of the two sides)",
    ),
    (
        "goncalves2021",
        "Goncalves B.A.M., Saxby D.J., Kositsky A., Barrett R.S., Diamond L.E. (2021) Reliability of hip muscle strength measured in principal and intermediate planes of movement. PeerJ 9:e11521 (isometric, dynamometer; 10 women and 10 men pooled, over their mean mass, 70 kg)",
    ),
    (
        "moraux2013",
        "Moraux A. et al. (2013) Ankle dorsi- and plantar-flexion torques measured by dynamometry in healthy subjects from 5 to 80 years. BMC Musculoskelet Disord 14:104 (isometric, knee at 90°; 20-29 years, the mean of the two sides over the group's mean mass)",
    ),
    (
        "holzbaur2007",
        "Holzbaur K.R.S., Delp S.L., Gold G.E., Murray W.M. (2007) Moment-generating capacity of upper limb muscles in healthy adults. J Biomech 40(11):2442-2449 (isometric; over the groups' mean mass, 82 kg men, 57 kg women)",
    ),
    (
        "mayer1994",
        "Mayer F. et al. (1994) Int J Sports Med 15(S1):S19-S25, as tabulated by Kritzer T.D. et al. (2024) Sex differences in strength at the shoulder: a systematic review. PeerJ 12:e16968 (isometric; over the groups' mean mass, 72 kg men, 61 kg women)",
    ),
    (
        "lomartire2017",
        "Lo Martire R., Gladh K., Westman A., Äng B.O. (2017) Neck muscle EMG-force relationship and its reliability during isometric contractions. Sports Med Open 3:16 (isometric, seated, about C7-T1; over the pooled mean mass, 66 kg)",
    ),
    ("provisional", "our estimate, to be replaced by a measured source"),
];

/// How a joint's moment splits into actions.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Hip, shoulder: flexion, abduction and the horizontal plane in the
    /// proximal segment's frame, rotation about the limb's own axis.
    Ball,
    /// Knee, elbow, ankle: one axis.
    Hinge,
    /// Trunk, neck: flexion, bending to the side, turning.
    Spine,
    /// Flexion and deviation.
    Wrist,
}

/// The two actions of each component, positive then negative.
fn actions_of(kind: Kind, base: &str) -> &'static [(&'static str, &'static str)] {
    match (kind, base) {
        (Kind::Ball, _) => &[
            ("flexion", "extension"),
            ("abduction", "adduction"),
            ("horizontal_adduction", "horizontal_abduction"),
            ("internal_rotation", "external_rotation"),
        ],
        (Kind::Hinge, "ankle") => &[("dorsiflexion", "plantarflexion")],
        (Kind::Hinge, _) => &[("flexion", "extension")],
        (Kind::Spine, _) => &[
            ("flexion", "extension"),
            ("lateral_right", "lateral_left"),
            ("rotation_right", "rotation_left"),
        ],
        (Kind::Wrist, _) => &[("flexion", "extension"), ("radial_deviation", "ulnar_deviation")],
    }
}

/// A segment's mass, carried by a bone.
#[derive(Clone, Debug)]
struct Mass {
    bone: usize,
    /// Its centre in the bone's frame.
    local: Vec3,
    share: f32,
}

#[derive(Clone, Debug)]
struct Action {
    /// "knee_l extension", "trunk lateral_right".
    name: String,
    /// Nm/kg (N/kg for the grip): the peak, for an action that changes
    /// with the angle.
    strength: f32,
    /// [C2, C3] and the range of [`BY_ANGLE`], for the hip's and the knee's.
    by_angle: Option<([f32; 2], [f32; 2])>,
    /// Muscle ids and how much each takes part.
    muscles: Vec<(u8, f32)>,
}

#[derive(Clone, Debug)]
struct LoadJoint {
    joint: usize,
    kind: Kind,
    side: Option<Side>,
    /// The bone at the joint.
    pivot: usize,
    /// The bone at the segment's far end (hip: the knee): its long axis.
    distal: Option<usize>,
    /// Bones beyond the joint, away from the pelvis.
    beyond: Vec<bool>,
    /// The internal rotation's axis is this sign times the limb's axis
    /// from the joint outward.
    rotate_in: f32,
    /// A knee's or an elbow's ends (hip and ankle, shoulder and wrist):
    /// how straight it is.
    ends: Option<(usize, usize)>,
    /// Two actions a component, positive then negative.
    actions: Vec<Action>,
    /// The hand's grip on a bar (wrists only).
    grip: Option<Action>,
}

/// A force on the body from outside other than a support's push: a weight
/// held, a band's pull.
#[derive(Clone, Debug)]
pub(crate) struct External {
    pub(crate) bone: usize,
    pub(crate) point: Vec3,
    /// Newtons per kg of body mass.
    pub(crate) force: Vec3,
    /// A hand holds it: the grip works.
    pub(crate) held: bool,
}

/// The body's mass, kg: its mesh's volume at [`BODY_DENSITY`].
pub fn body_mass(body: &Body) -> f32 {
    let p = |i: u32| Vec3::from(body.vertices[i as usize].position).as_dvec3();
    let v: f64 = body
        .indices
        .chunks_exact(3)
        .map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))))
        .sum::<f64>()
        / 6.0;
    (v.abs() * BODY_DENSITY) as f32
}

/// Each body's segments and joints, ready to estimate the loads of a pose.
#[derive(Clone, Debug)]
pub struct Loads {
    /// The body's mass, kg.
    pub mass: f32,
    masses: Vec<Mass>,
    joints: Vec<LoadJoint>,
    /// [`TWO_JOINT`] resolved: the muscle id, the action its share falls
    /// in and the action that cuts it ("hip_l extension", "knee_l extension").
    two_joint: Vec<(u8, String, String)>,
}

/// The loads of one pose.
#[derive(Clone, Debug, Default)]
pub struct Estimate {
    /// Each muscle id's activation, 0..1, before the phase's kind.
    pub activations: Vec<f32>,
    /// Each action's demand (its moment over the largest it makes), the
    /// strongest first, those over 2%.
    pub demands: Vec<(String, f32)>,
    /// Each support's push, N per kg of body mass, in their order.
    pub pushes: Vec<Vec3>,
    /// How far (m) the load's centre stays from where the supports can
    /// balance it: a strap only pulls, a sole pushes inside its edge.
    pub unbalanced: f32,
}

fn side_key(side: Side) -> &'static str {
    match side {
        Side::Left => "l",
        Side::Right => "r",
    }
}

fn other(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

/// The ids of a muscle on one side, or on both.
fn muscle_ids(key: &str, side: Option<Side>) -> Vec<u8> {
    let key = match side {
        Some(s) => format!("{key}_{}", side_key(s)),
        None => key.to_string(),
    };
    catalog::resolve_muscle(&key).unwrap_or_default()
}

/// The strength of an action, for the trunk's and the neck's sided
/// actions their base (`lateral_right`: `lateral`).
fn strength(base: &str, action: &str, female: bool) -> f32 {
    let plain = action.trim_end_matches("_right").trim_end_matches("_left");
    STRENGTH
        .iter()
        .find(|(b, a, _, _)| *b == base && *a == plain)
        .map(|(_, _, v, _)| v[female as usize])
        .unwrap_or(1.0)
}

/// The muscles of an action at a joint on `side` (none: the trunk, the neck).
fn action_muscles(base: &str, action: &str, side: Option<Side>) -> Vec<(u8, f32)> {
    let (plain, action_side) = match action.rsplit_once('_') {
        Some((p, "right")) => (p, Some(Side::Right)),
        Some((p, "left")) => (p, Some(Side::Left)),
        _ => (action, None),
    };
    let side = side.or(action_side);
    let Some((_, _, muscles)) = ROLES.iter().find(|(b, a, _)| *b == base && *a == plain) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for &(key, part, on) in muscles.iter() {
        let s = match (on, side) {
            (Same, s) => s,
            (Other, s) => s.map(other),
        };
        for id in muscle_ids(key, s) {
            out.push((id, part));
        }
    }
    out
}

/// The spine's bone a point of the trunk falls along, in the rest pose
/// (the root below the lowest).
fn trunk_bone(body: &Body, rest: &[Mat4], p: Vec3) -> Option<usize> {
    let mut best = body.bone("root")?;
    for name in ["spine05", "spine04", "spine03", "spine02", "spine01"] {
        let b = body.bone(name)?;
        if rest[b].w_axis.y <= p.y {
            best = b;
        }
    }
    Some(best)
}

impl Loads {
    pub fn new(body: &Body, rig: &Rig, female: bool) -> Loads {
        let k = female as usize;
        let rest = Pose::rest(body).world(body);
        let at = |n: &str| body.bone(n).map(|b| rest[b].w_axis.truncate());
        let mut masses = Vec::new();
        let mut put = |bone: Option<usize>, p: Option<Vec3>, share: f32| {
            if let (Some(b), Some(p)) = (bone, p) {
                masses.push(Mass {
                    bone: b,
                    local: rest[b].inverse().transform_point3(p),
                    share,
                });
            }
        };
        for s in [".L", ".R"] {
            for (from, to, cm, m) in LIMBS {
                let (a, b) = (at(&format!("{from}{s}")), at(&format!("{to}{s}")));
                put(
                    body.bone(&format!("{from}{s}")),
                    a.zip(b).map(|(a, b)| a.lerp(b, cm[k])),
                    m[k],
                );
            }
        }
        let eyes = at("eye.L").zip(at("eye.R")).map(|(l, r)| (l + r) * 0.5);
        put(
            body.bone("head"),
            at("neck01").zip(eyes).map(|(n, e)| n.lerp(e, 0.6)),
            HEAD[k],
        );
        let hips = at("upperleg01.L").zip(at("upperleg01.R")).map(|(l, r)| (l + r) * 0.5);
        if let (Some(top), Some(bottom)) = (at("neck01"), hips) {
            for (from, to, cm, m) in TRUNK {
                let p = top.lerp(bottom, from + (to - from) * cm[k]);
                put(trunk_bone(body, &rest, p), Some(p), m[k]);
            }
        }

        // Bones beyond each bone (itself and its descendants).
        let n = body.bones.len();
        let beyond_of = |root: usize| {
            let mut inside = vec![false; n];
            inside[root] = true;
            // Parents come before their children.
            for (i, b) in body.bones.iter().enumerate() {
                if let Some(p) = b.parent {
                    if inside[p] {
                        inside[i] = true;
                    }
                }
            }
            inside
        };

        let mut joints = Vec::new();
        for (j, joint) in rig.joints.iter().enumerate() {
            let base = joint.name.trim_end_matches("_l").trim_end_matches("_r");
            let (kind, distal) = match base {
                "hip" => (Kind::Ball, "lowerleg01"),
                "shoulder" => (Kind::Ball, "lowerarm01"),
                "knee" | "elbow" | "ankle" => (Kind::Hinge, ""),
                "trunk" | "neck" => (Kind::Spine, ""),
                "wrist" => (Kind::Wrist, ""),
                _ => continue,
            };
            let sfx = match joint.side {
                Some(Side::Left) => ".L",
                Some(Side::Right) => ".R",
                None => "",
            };
            let pivot = rig.joint_bone(j);
            let distal = (!distal.is_empty())
                .then(|| body.bone(&format!("{distal}{sfx}")))
                .flatten();
            let ends = match base {
                "knee" => body
                    .bone(&format!("upperleg01{sfx}"))
                    .zip(body.bone(&format!("foot{sfx}"))),
                "elbow" => body
                    .bone(&format!("upperarm01{sfx}"))
                    .zip(body.bone(&format!("wrist{sfx}"))),
                _ => None,
            };
            let rotate_in = if kind == Kind::Ball {
                rig.dof_axis(j, 2).dot(Vec3::NEG_Y).signum()
            } else {
                1.0
            };
            let mut actions = Vec::new();
            for &(pos, neg) in actions_of(kind, base) {
                for a in [pos, neg] {
                    actions.push(Action {
                        name: format!("{} {a}", joint.name),
                        strength: strength(base, a, female),
                        by_angle: BY_ANGLE
                            .iter()
                            .find(|(b, x, _, _)| *b == base && *x == a)
                            .map(|(_, _, c, range)| (c[female as usize], *range)),
                        muscles: action_muscles(base, a, joint.side),
                    });
                }
            }
            let grip = (kind == Kind::Wrist).then(|| Action {
                name: format!("{} grip", joint.name),
                strength: strength(base, "grip", female),
                by_angle: None,
                muscles: action_muscles(base, "grip", joint.side),
            });
            joints.push(LoadJoint {
                joint: j,
                kind,
                side: joint.side,
                pivot,
                distal,
                beyond: beyond_of(pivot),
                rotate_in,
                ends,
                actions,
                grip,
            });
        }
        let mut two_joint = Vec::new();
        for side in [Side::Left, Side::Right] {
            let k = side_key(side);
            for (muscle, joint, action, other_joint, other_action) in TWO_JOINT {
                for id in muscle_ids(muscle, Some(side)) {
                    two_joint.push((
                        id,
                        format!("{joint}_{k} {action}"),
                        format!("{other_joint}_{k} {other_action}"),
                    ));
                }
            }
        }
        Loads {
            mass: body_mass(body),
            masses,
            joints,
            two_joint,
        }
    }

    /// The sideways parts of the floor's pushes (N/kg, x and z), which
    /// statics leaves open when more than one support bears: those that
    /// make the joints' work least (the sum of each action's demand
    /// squared, a demand read with the mean of its two strengths), adding
    /// up to `target` (what holds the body against the sideways pulls),
    /// each within [`FRICTION`] of its upward push; none at a bar or a
    /// strap.
    fn sideways(
        &self,
        supports: &[Support],
        pushes: &[(Vec3, Vec3)],
        frames: &[(Vec3, Vec<Vec3>, f32)],
        upright: &[Vec3],
        target: Vec2,
    ) -> Vec<Vec2> {
        let n = supports.len();
        let free: Vec<bool> = supports
            .iter()
            .zip(pushes)
            .map(|(s, (_, f))| !s.bar && s.along.is_none() && f.y > 1e-3)
            .collect();
        match free.iter().filter(|f| **f).count() {
            0 => return vec![Vec2::ZERO; n],
            1 => {
                let mut out = vec![Vec2::ZERO; n];
                out[free.iter().position(|f| *f).unwrap()] = target;
                return out;
            }
            _ => {}
        }
        // Rows: one a joint's component, demand = row · x + b.
        let vars = 2 * n;
        let mut rows: Vec<(Vec<f32>, f32)> = Vec::new();
        for (ji, j) in self.joints.iter().enumerate() {
            let (p, dirs, keep) = &frames[ji];
            for (k, d) in dirs.iter().enumerate() {
                let scale = 2.0 / (j.actions[2 * k].strength + j.actions[2 * k + 1].strength);
                let mut r = vec![0.0; vars];
                for (i, (s, (at, _))) in supports.iter().zip(pushes).enumerate() {
                    if !j.beyond[s.bone] || !free[i] {
                        continue;
                    }
                    for (e, unit) in [Vec3::X, Vec3::Z].into_iter().enumerate() {
                        r[2 * i + e] = -(*at - *p).cross(unit).dot(*d) * *keep * scale;
                    }
                }
                if r.iter().any(|v| *v != 0.0) {
                    rows.push((r, upright[ji].dot(*d) * scale));
                }
            }
        }
        // Bounds, and the variables held at one.
        let bound: Vec<f32> = (0..vars)
            .map(|v| if free[v / 2] { FRICTION * pushes[v / 2].1.y } else { 0.0 })
            .collect();
        let mut held: Vec<Option<f32>> = (0..vars).map(|v| (!free[v / 2]).then_some(0.0)).collect();
        loop {
            let open: Vec<usize> = (0..vars).filter(|&v| held[v].is_none()).collect();
            let m = open.len();
            if m == 0 {
                break;
            }
            // Normal equations of the open variables, with the two sums as
            // equalities (Lagrange multipliers): (m + 2) unknowns.
            let size = m + 2;
            let mut a = vec![vec![0.0f64; size + 1]; size];
            for (r, b) in &rows {
                let fixed: f32 = (0..vars).filter_map(|v| held[v].map(|x| r[v] * x)).sum::<f32>() + b;
                for (ii, &vi) in open.iter().enumerate() {
                    for (jj, &vj) in open.iter().enumerate() {
                        a[ii][jj] += (r[vi] * r[vj]) as f64;
                    }
                    a[ii][size] -= (r[vi] * fixed) as f64;
                }
            }
            for (ii, row) in a.iter_mut().enumerate().take(m) {
                row[ii] += SIDEWAYS_DAMPING as f64;
            }
            for e in 0..2 {
                let held_sum: f32 = (0..n).filter_map(|i| held[2 * i + e]).sum();
                for (ii, &vi) in open.iter().enumerate() {
                    if vi % 2 == e {
                        a[ii][m + e] = 1.0;
                        a[m + e][ii] = 1.0;
                    }
                }
                a[m + e][size] = (target[e] - held_sum) as f64;
                if !open.iter().any(|v| v % 2 == e) {
                    // Nothing open on this axis: a dummy equation.
                    a[m + e][m + e] = 1.0;
                    a[m + e][size] = 0.0;
                }
            }
            let x = solve(a);
            // Hold the variable furthest past its bound there, and again.
            let worst = open
                .iter()
                .enumerate()
                .map(|(ii, &v)| (v, x[ii], x[ii].abs() - bound[v]))
                .filter(|t| t.2 > 1e-6)
                .max_by(|a, b| a.2.total_cmp(&b.2));
            match worst {
                Some((v, xv, _)) => held[v] = Some(bound[v].copysign(xv)),
                None => {
                    for (ii, &v) in open.iter().enumerate() {
                        held[v] = Some(x[ii]);
                    }
                    break;
                }
            }
        }
        (0..n)
            .map(|i| Vec2::new(held[2 * i].unwrap_or(0.0), held[2 * i + 1].unwrap_or(0.0)))
            .collect()
    }

    /// The loads of a placed pose borne by `supports`, with `externals`
    /// pulling; `resting`: the sides whose hand rests on the body.
    pub(crate) fn estimate(
        &self,
        body: &Body,
        rig: &Rig,
        pose: &Pose,
        supports: &[Support],
        externals: &[External],
        resting: &[Side],
    ) -> Estimate {
        let world = pose.world(body);
        let quats = world_rotations(pose, body);
        let pos = |b: usize| world[b].w_axis.truncate();
        let centres: Vec<(usize, Vec3, f32)> = self
            .masses
            .iter()
            .map(|m| (m.bone, world[m.bone].transform_point3(m.local), m.share))
            .collect();
        let total: f32 = centres.iter().map(|c| c.2).sum();
        let com = centres.iter().map(|c| c.1 * c.2).sum::<Vec3>() / total.max(1e-6);
        let mut loads = vec![(com, Vec3::new(0.0, -total * G, 0.0))];
        loads.extend(externals.iter().map(|e| (e.point, e.force)));
        let parts: Vec<(usize, f32)> = centres.iter().map(|c| (c.0, c.2)).collect();
        let prior = chain_prior(body, supports, &parts);
        let (pushes, unbalanced) = share_weight(supports, &loads, &prior);

        // Each joint: where it is, the directions its muscle moment is read
        // along (one an action pair, in the order of its actions) and how
        // much of its load an arm resting on the body keeps.
        let frames: Vec<(Vec3, Vec<Vec3>, f32)> = self
            .joints
            .iter()
            .map(|j| {
                let p = pos(j.pivot);
                let axis = |k: usize| rig.world_axis(body, &quats, j.joint, k);
                let dirs = match j.kind {
                    Kind::Ball => {
                        let long = j
                            .distal
                            .map(|d| (pos(d) - p).normalize_or_zero())
                            .unwrap_or(Vec3::NEG_Y);
                        let mut d: Vec<Vec3> = (0..3)
                            .map(|k| {
                                let a = axis(k);
                                a - long * long.dot(a)
                            })
                            .collect();
                        d.push(long * j.rotate_in);
                        d
                    }
                    Kind::Hinge => vec![axis(0)],
                    Kind::Spine => (0..3).map(axis).collect(),
                    Kind::Wrist => (0..2).map(axis).collect(),
                };
                let base = rig.joints[j.joint].name.trim_end_matches("_l").trim_end_matches("_r");
                let rests =
                    matches!(base, "shoulder" | "elbow" | "wrist") && j.side.is_some_and(|s| resting.contains(&s));
                (p, dirs, if rests { RESTING_ARM } else { 1.0 })
            })
            .collect();
        // The muscle moment of each joint with the pushes upright: the
        // opposite of the weight's and the pushes' beyond it, per kg.
        let upright: Vec<Vec3> = self
            .joints
            .iter()
            .zip(&frames)
            .map(|(j, (p, _, keep))| {
                let mut m = Vec3::ZERO;
                for &(bone, c, share) in &centres {
                    if j.beyond[bone] {
                        m += (c - *p).cross(Vec3::new(0.0, -share * G, 0.0));
                    }
                }
                for e in externals {
                    if j.beyond[e.bone] {
                        m += (e.point - *p).cross(e.force);
                    }
                }
                for (s, (at, f)) in supports.iter().zip(&pushes) {
                    if j.beyond[s.bone] {
                        m += (*at - *p).cross(*f);
                    }
                }
                -m * *keep
            })
            .collect();
        // The floor holds the body against the sideways pulls: the bands'
        // and the straps'.
        let pulled = externals.iter().map(|e| e.force).sum::<Vec3>()
            + supports
                .iter()
                .zip(&pushes)
                .filter(|(s, _)| s.along.is_some())
                .map(|(_, (_, f))| *f)
                .sum::<Vec3>();
        let sideways = self.sideways(supports, &pushes, &frames, &upright, -Vec2::new(pulled.x, pulled.z));

        // Each action's demand, by joint and action index.
        let mut found: Vec<(usize, usize, f32)> = Vec::new();
        for (ji, j) in self.joints.iter().enumerate() {
            let (p, dirs, keep) = &frames[ji];
            let mut tau = upright[ji];
            for ((s, (at, _)), h) in supports.iter().zip(&pushes).zip(&sideways) {
                if j.beyond[s.bone] {
                    tau -= (*at - *p).cross(Vec3::new(h.x, 0.0, h.y)) * *keep;
                }
            }
            // Nearly straight, the ligaments hold a push toward bending
            // backward (the flexors' action, the first).
            let flexors = j.ends.map_or(1.0, |(a, b)| {
                let bend = (pos(j.pivot) - pos(a))
                    .angle_between(pos(b) - pos(j.pivot))
                    .to_degrees();
                (bend / LOCK_DEGREES).clamp(0.0, 1.0)
            });
            // The hip's and the knee's strength at their flexion now.
            let flexion = || {
                rig.angles_of(body, &quats, j.joint, None)
                    .map_or(0.0, |a| a[0].to_radians())
            };
            let mut angle = None;
            for (k, d) in dirs.iter().enumerate() {
                let v = tau.dot(*d);
                let a = 2 * k + usize::from(v < 0.0);
                let share = if j.kind == Kind::Hinge && a == 0 { flexors } else { 1.0 };
                let act = &j.actions[a];
                let strength = match act.by_angle {
                    Some(([c2, c3], [lo, hi])) => {
                        let theta = *angle.get_or_insert_with(flexion);
                        act.strength * (c2 * (theta.clamp(c3.max(lo), hi) - c3)).cos().max(0.1)
                    }
                    None => act.strength,
                };
                found.push((ji, a, share * v.abs() / strength));
            }
            // A hand on a bar or a strap holds its share of the body by the
            // grip, a hand on a weight or a band what it pulls.
            if let Some(g) = &j.grip {
                let pull: f32 = supports
                    .iter()
                    .zip(&pushes)
                    .filter(|(s, _)| (s.bar || s.along.is_some()) && j.beyond[s.bone])
                    .map(|(_, (_, f))| f.length())
                    .sum::<f32>()
                    + externals
                        .iter()
                        .filter(|e| e.held && j.beyond[e.bone])
                        .map(|e| e.force.length())
                        .sum::<f32>();
                if pull > 0.0 {
                    found.push((ji, j.actions.len(), pull / g.strength));
                }
            }
        }
        let action = |ji: usize, a: usize| -> &Action {
            let j = &self.joints[ji];
            j.actions.get(a).or(j.grip.as_ref()).unwrap()
        };
        let demand_of = |name: &str| {
            found
                .iter()
                .find(|(ji, a, _)| action(*ji, *a).name == name)
                .map(|f| f.2)
                .unwrap_or(0.0)
        };
        let mut activations = vec![0.0f32; 256];
        let mut demands = Vec::new();
        for &(ji, a, demand) in &found {
            let act = action(ji, a);
            if demand >= SHOWN {
                demands.push((act.name.clone(), round2(demand)));
            }
            for &(id, part) in &act.muscles {
                let cut = self
                    .two_joint
                    .iter()
                    .find(|t| t.0 == id && t.1 == act.name)
                    .map(|t| (2.0 * demand_of(&t.2)).min(TWO_JOINT_CUT))
                    .unwrap_or(0.0);
                activations[id as usize] += demand * part * (1.0 - cut);
            }
        }
        for a in &mut activations {
            *a = a.clamp(0.0, 1.0);
        }
        demands.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        Estimate {
            activations,
            demands,
            pushes: pushes.iter().map(|(_, f)| *f).collect(),
            unbalanced,
        }
    }
}

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

/// Where each support pushes and how (N per kg of body mass): the pushes
/// balance the loads (the weight at the centre of mass, the pulls from
/// outside) as nearly as they can, with no support pulling the body down;
/// a support pushes up, a strap pulls along itself. The centres of pressure
/// of the soles, knees and seat move inside them to take up what is left,
/// as far as their edge (a palm pushes under the wrist, a bar and a strap
/// at the grip). The sideways parts are [`Loads::sideways`]. With them, how
/// far (m) the loads' centre stays from where the pushes balance it.
fn share_weight(supports: &[Support], loads: &[(Vec3, Vec3)], prior: &[f32]) -> (Vec<(Vec3, Vec3)>, f32) {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    let centres: Vec<Vec3> = supports
        .iter()
        .map(|s| {
            let n = s.points.len().max(1) as f32;
            let mean = s.points.iter().copied().sum::<Vec3>() / n;
            let c = s.under.or(s.middle).unwrap_or(flat(mean));
            Vec3::new(c.x, mean.y, c.y)
        })
        .collect();
    let down = -loads.iter().map(|l| l.1.y).sum::<f32>();
    if supports.is_empty() || down <= 1e-6 {
        return (centres.into_iter().map(|c| (c, Vec3::ZERO)).collect(), 0.0);
    }
    // The level of the pushing supports, and the point on it where one
    // push straight up would balance the loads' moment.
    let level: Vec<f32> = supports
        .iter()
        .zip(&centres)
        .filter(|(s, _)| s.along.is_none())
        .map(|(_, c)| c.y)
        .collect();
    let y0 = if level.is_empty() {
        0.0
    } else {
        level.iter().sum::<f32>() / level.len() as f32
    };
    let c = load_centre(loads, y0);
    let c = Vec3::new(c.x, y0, c.y);
    let dirs: Vec<Vec3> = supports.iter().map(|s| s.along.unwrap_or(Vec3::Y)).collect();
    // A unit of each support: what it holds up and its moment about c.
    let rows: Vec<[f32; 3]> = centres
        .iter()
        .zip(&dirs)
        .map(|(p, d)| {
            let mm = (*p - c).cross(*d);
            [d.y, mm.x, mm.z]
        })
        .collect();
    let shares = balance_rows(&rows, prior);
    // Where the moment is not balanced, the centres of pressure move: by
    // (sx, sz) each adds (−sz, sx) times its share.
    let left = rows
        .iter()
        .zip(&shares)
        .fold(Vec2::ZERO, |a, (r, x)| a + Vec2::new(r[1], r[2]) * *x);
    let movable: f32 = supports
        .iter()
        .zip(&shares)
        .filter(|(s, _)| !s.bar && s.along.is_none() && s.under.is_none())
        .map(|(_, x)| *x)
        .sum();
    let shift = if movable > 1e-6 {
        Vec2::new(-left.y, left.x) / movable
    } else {
        Vec2::ZERO
    };
    let mut rest = left;
    let pushes = supports
        .iter()
        .zip(&centres)
        .zip(shares.iter().zip(&dirs))
        .map(|((s, p), (x, d))| {
            let at = if s.bar || s.along.is_some() || s.under.is_some() {
                *p
            } else {
                let hull = crate::motion::hull(s.points.iter().map(|q| flat(*q)).collect());
                let q = inside(&hull, flat(*p) + shift);
                let moved = q - flat(*p);
                rest += Vec2::new(-moved.y, moved.x) * *x;
                Vec3::new(q.x, p.y, q.y)
            };
            (at, *d * (*x * down))
        })
        .collect();
    (pushes, rest.length())
}

/// What each support would bear of the body's weight where more than one
/// way balances: each part's weight goes down the skeleton to the supports
/// nearest along it (an arm lying beside the body, to its hand; the pelvis,
/// to the back and the feet), even between two as near.
fn chain_prior(body: &Body, supports: &[Support], parts: &[(usize, f32)]) -> Vec<f32> {
    // Bones apart along the skeleton.
    let hops = |a: usize, b: usize| -> f32 {
        let mut up = std::collections::HashMap::new();
        let (mut x, mut d) = (Some(a), 0u32);
        while let Some(i) = x {
            up.insert(i, d);
            x = body.bones[i].parent;
            d += 1;
        }
        let (mut y, mut e) = (Some(b), 0u32);
        while let Some(i) = y {
            if let Some(da) = up.get(&i) {
                return (da + e) as f32;
            }
            y = body.bones[i].parent;
            e += 1;
        }
        f32::INFINITY
    };
    let mut prior = vec![0.0f32; supports.len()];
    for &(bone, m) in parts {
        let h: Vec<f32> = supports.iter().map(|s| hops(bone, s.bone)).collect();
        let near = h.iter().copied().fold(f32::INFINITY, f32::min);
        if !near.is_finite() {
            continue;
        }
        let w: Vec<f32> = h.iter().map(|x| (-(x - near) / 1.5).exp()).collect();
        let sum: f32 = w.iter().sum();
        for (k, wk) in w.iter().enumerate() {
            prior[k] += m * wk / sum;
        }
    }
    prior
}

/// Where on the level `y0` one push straight up would balance the loads
/// (points and forces): the centre of mass alone, shifted by what pulls
/// from outside.
pub(crate) fn load_centre(loads: &[(Vec3, Vec3)], y0: f32) -> Vec2 {
    let down = -loads.iter().map(|l| l.1.y).sum::<f32>();
    let o = Vec3::new(0.0, y0, 0.0);
    let m: Vec3 = loads.iter().map(|(p, f)| (*p - o).cross(*f)).sum();
    if down.abs() < 1e-6 {
        return Vec2::ZERO;
    }
    Vec2::new(-m.z / down, m.x / down)
}

/// Shares (adding up to 1, none negative) whose weighted centre is as near
/// `c` as it can be, the smallest when more than one does.
#[cfg(test)]
fn balance(points: &[Vec2], c: Vec2) -> Vec<f32> {
    let rows: Vec<[f32; 3]> = points.iter().map(|p| [1.0, p.y - c.y, p.x - c.x]).collect();
    balance_rows(&rows, &vec![1.0; points.len()])
}

/// Shares of the supports, none negative, each a row of what one unit of
/// it holds up and its moment about the two horizontal axes: the units hold
/// up one and their moments add up to nothing as nearly as they can, the
/// shares as even as they can be when more than one way does.
fn balance_rows(rows: &[[f32; 3]], prior: &[f32]) -> Vec<f32> {
    let n = rows.len();
    // Least squares: the sum (weighted hard), the moments, and a light
    // pull of every share toward its prior (equal when there is none).
    const SUM: f32 = 30.0;
    const EVEN: f32 = 0.02;
    let mut active: Vec<bool> = vec![true; n];
    loop {
        let idx: Vec<usize> = (0..n).filter(|&i| active[i]).collect();
        let m = idx.len();
        if m == 0 {
            return vec![0.0; n];
        }
        let mut eq: Vec<(Vec<f32>, f32)> = vec![
            (idx.iter().map(|&i| SUM * rows[i][0]).collect(), SUM),
            (idx.iter().map(|&i| rows[i][1]).collect(), 0.0),
            (idx.iter().map(|&i| rows[i][2]).collect(), 0.0),
        ];
        let total: f32 = idx.iter().map(|&i| prior.get(i).copied().unwrap_or(0.0)).sum();
        for (k, &i) in idx.iter().enumerate() {
            let mut r = vec![0.0; m];
            r[k] = EVEN;
            let p = if total > 1e-6 {
                prior.get(i).copied().unwrap_or(0.0) / total
            } else {
                1.0 / m as f32
            };
            eq.push((r, EVEN * p));
        }
        let x = least_squares(&eq, m);
        match (0..m).filter(|&k| x[k] < 0.0).min_by(|&a, &b| x[a].total_cmp(&x[b])) {
            Some(k) => active[idx[k]] = false,
            None => {
                let mut out = vec![0.0; n];
                for (k, &i) in idx.iter().enumerate() {
                    out[i] = x[k];
                }
                let s: f32 = out.iter().zip(rows).map(|(v, r)| v * r[0]).sum();
                return out.iter().map(|v| v / s.max(1e-6)).collect();
            }
        }
    }
}

/// Solves the normal equations of `rows` (coefficients, right-hand side).
fn least_squares(rows: &[(Vec<f32>, f32)], m: usize) -> Vec<f32> {
    let mut a = vec![vec![0.0f64; m + 1]; m];
    for (r, b) in rows {
        for i in 0..m {
            for j in 0..m {
                a[i][j] += (r[i] * r[j]) as f64;
            }
            a[i][m] += (r[i] * b) as f64;
        }
    }
    solve(a)
}

/// Solves a linear system given as rows of coefficients and the right-hand
/// side (an augmented matrix); a singular column gives 0.
fn solve(mut a: Vec<Vec<f64>>) -> Vec<f32> {
    let m = a.len();
    // Gauss-Jordan with partial pivoting.
    for col in 0..m {
        let piv = (col..m)
            .max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))
            .unwrap();
        a.swap(col, piv);
        let d = a[col][col];
        if d.abs() < 1e-12 {
            continue;
        }
        for v in a[col].iter_mut() {
            *v /= d;
        }
        let pivot = a[col].clone();
        for (row, r) in a.iter_mut().enumerate() {
            let f = r[col];
            if row != col && f != 0.0 {
                for (v, p) in r.iter_mut().zip(&pivot) {
                    *v -= f * p;
                }
            }
        }
    }
    a.iter().map(|r| r[m] as f32).collect()
}

/// `p`, or the nearest point of the convex polygon when it is outside.
pub(crate) fn inside(poly: &[Vec2], p: Vec2) -> Vec2 {
    match poly.len() {
        0 => p,
        1 => poly[0],
        _ => {
            if poly.len() >= 3 && crate::motion::signed_distance(poly, p) >= 0.0 {
                return p;
            }
            let mut best = poly[0];
            let mut d = f32::MAX;
            for i in 0..poly.len() {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                let ab = b - a;
                let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                let q = a + ab * t;
                if q.distance_squared(p) < d {
                    d = q.distance_squared(p);
                    best = q;
                }
            }
            best
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::Motion;
    use crate::{library, spec};
    use std::collections::BTreeMap;

    /// Each library pose's estimate: its muscles' peak by key (both sides),
    /// and each muscle's left and right.
    /// A pose's peaks by muscle key, and each muscle's left and right.
    type PoseMuscles = (BTreeMap<String, f32>, Vec<(String, f32, f32)>);

    fn library_estimates() -> BTreeMap<String, PoseMuscles> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/anny-male.glb");
        let body = Body::from_glb(&std::fs::read(path).unwrap()).unwrap();
        let rig = Rig::new(&body).unwrap();
        let mut out = BTreeMap::new();
        for p in library::poses() {
            let block = serde_json::json!({
                "poses": {"p": p.pose},
                "phases": [{"hold": "p", "seconds": 1}],
                "contacts": p.contacts,
            })
            .to_string();
            let ex = spec::parse(&block).unwrap();
            let m = Motion::compile(&ex, &body, &rig).0.unwrap();
            let pose = m.place(&body, &rig, &m.tables[0]).pose.unwrap();
            let est = m.estimate(&body, &rig, &pose);
            let mut peak: BTreeMap<String, f32> = BTreeMap::new();
            let mut sides: BTreeMap<String, (f32, f32)> = BTreeMap::new();
            for mu in catalog::muscles() {
                let v = est.activations[mu.id as usize];
                let e = peak.entry(mu.key.clone()).or_default();
                *e = e.max(v);
                let s = sides.entry(mu.key.clone()).or_default();
                if mu.side == "L" {
                    s.0 = v;
                } else {
                    s.1 = v;
                }
            }
            let sides = sides.into_iter().map(|(k, (l, r))| (k, l, r)).collect();
            out.insert(p.id.clone(), (peak, sides));
        }
        out
    }

    #[test]
    fn library_poses_load_the_muscles_they_should() {
        let e = library_estimates();
        let at = |p: &str, m: &str| e[p].0.get(m).copied().unwrap_or(0.0);
        // Standing still, arms resting or overhead: nothing past 15%.
        for p in ["standing", "hands_on_hips", "arms_overhead"] {
            assert!(e[p].0.values().all(|v| *v < 0.15), "{p}: {:?}", e[p].0);
        }
        // A squat: thighs, buttocks and back; the two-joint hamstrings stay
        // under the vasti there, and work over them in a hip hinge.
        for m in ["vastus_lateralis", "gluteus_maximus", "erector_spinae"] {
            assert!(at("squat_bottom", m) >= 0.15, "squat {m}: {:?}", e["squat_bottom"].0);
        }
        assert!(at("squat_bottom", "biceps_femoris") < at("squat_bottom", "vastus_lateralis"));
        assert!(at("hip_hinge", "biceps_femoris") > at("hip_hinge", "vastus_lateralis"));
        assert!(at("hip_hinge", "erector_spinae") >= 0.2);
        // Push-up: triceps, front deltoid, chest; a plank: the abdominals.
        for m in ["triceps_brachii", "deltoid_anterior", "pectoralis_major_sternal"] {
            assert!(at("pushup_bottom", m) >= 0.3, "push-up {m}: {:?}", e["pushup_bottom"].0);
        }
        assert!(at("plank_high", "rectus_abdominis") >= 0.2);
        // On the toes: the calves; straight knees: no hamstrings.
        assert!(at("calf_raise_top", "soleus") >= 0.3);
        assert!(at("calf_raise_top", "biceps_femoris") < 0.05);
        // Arms held out: the deltoid of their direction.
        assert!(at("arms_forward", "deltoid_anterior") > at("arms_forward", "deltoid_lateral"));
        assert!(at("arms_out", "deltoid_lateral") > at("arms_out", "deltoid_anterior"));
        // Symmetric poses load both sides alike (the palms, not quite
        // symmetric on the mesh, push a little apart: a share of the value).
        for p in [
            "standing",
            "squat_bottom",
            "hip_hinge",
            "plank_high",
            "pushup_bottom",
            "arms_out",
        ] {
            for (m, l, r) in &e[p].1 {
                assert!((l - r).abs() < 0.05 + 0.4 * l.max(*r), "{p} {m}: {l} left, {r} right");
            }
        }
    }

    #[test]
    fn every_role_names_known_muscles_and_every_action_a_strength() {
        for (base, action, muscles) in ROLES {
            for (m, part, _) in muscles.iter() {
                assert!(catalog::resolve_muscle(m).is_some(), "{base} {action}: {m}");
                assert!((0.0..=1.0).contains(part));
            }
            assert!(
                STRENGTH.iter().any(|(b, a, _, _)| b == base && a == action),
                "{base} {action}: no strength"
            );
        }
        for (_, _, _, src) in STRENGTH {
            assert!(SOURCES.iter().any(|(k, _)| k == src), "{src}");
        }
    }

    #[test]
    fn shares_balance_the_centre_of_mass() {
        // Two feet 20 cm apart, the centre of mass a third of the way.
        let s = balance(&[Vec2::new(-0.1, 0.0), Vec2::new(0.1, 0.0)], Vec2::new(-0.1 / 3.0, 0.0));
        assert!((s[0] + s[1] - 1.0).abs() < 1e-3, "{s:?}");
        assert!((s[0] - 2.0 / 3.0).abs() < 0.02, "{s:?}");
        // Hands and toes in a plank: the hands take more, nobody pulls.
        let s = balance(
            &[
                Vec2::new(-0.2, 0.6),
                Vec2::new(0.2, 0.6),
                Vec2::new(-0.1, -0.9),
                Vec2::new(0.1, -0.9),
            ],
            Vec2::new(0.0, 0.0),
        );
        assert!(s.iter().all(|v| *v >= 0.0), "{s:?}");
        assert!((s.iter().sum::<f32>() - 1.0).abs() < 1e-3);
        assert!(s[0] > s[2] && (s[0] - s[1]).abs() < 1e-3, "{s:?}");
        let z: f32 = [0.6, 0.6, -0.9, -0.9].iter().zip(&s).map(|(z, f)| z * f).sum();
        assert!(z.abs() < 0.01, "{z}");
        // The centre of mass outside: everything on the nearest.
        let s = balance(&[Vec2::new(0.0, 0.0), Vec2::new(0.3, 0.0)], Vec2::new(-0.2, 0.0));
        assert!(s[0] > 0.99, "{s:?}");
    }
}
