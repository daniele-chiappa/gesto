//! From a written exercise to motion: the poses as angle tables, the phases
//! timed by the tempo, the body placed on its contacts (floor, mat, bench,
//! bar, straps), the equipment set where it stands,
//! two-bone IK where a translation is not enough, and the checks an author
//! needs (limits, contacts, balance, parts under the floor).

use std::collections::BTreeMap;

use glam::{Mat3, Mat4, Quat, Vec2, Vec3};
use serde::Serialize;

use crate::catalog;
use crate::collide::{Collider, Hit, PartKind, Skinned};
use crate::equipment::{self, Anchor, Gear, Piece, Prop};
use crate::joints::{Dof, HandShape, Rig, Side, Table};
use crate::load::{Estimate, External, Loads};
use crate::spec::{Exercise, JointValue, MuscleValue};
use crate::{Body, Pose};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warning,
}

#[derive(Clone, Debug, Serialize)]
pub struct Issue {
    pub level: Level,
    /// Where: `poses.bottom.hip_l`, `phases[2]`, `contacts.foot_l`…
    pub at: String,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Concentric,
    Eccentric,
    Isometric,
}

impl Kind {
    fn parse(s: &str) -> Option<Kind> {
        match s {
            "concentric" => Some(Kind::Concentric),
            "eccentric" => Some(Kind::Eccentric),
            "isometric" => Some(Kind::Isometric),
            _ => None,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PhaseRun {
    pub label: String,
    #[serde(skip)]
    pub from: usize,
    #[serde(skip)]
    pub to: usize,
    pub kind: Kind,
    pub start: f32,
    pub seconds: f32,
    /// The muscles that work hardest in the phase, with their peak (the
    /// report's; empty in a compiled motion).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub muscles: Vec<(String, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Surface {
    Floor(f32),
    Bar(f32),
    /// The straps of this piece: a hand in a handle, a foot in a cradle.
    Strap(usize),
}

#[derive(Clone, Debug)]
pub(crate) struct Limb {
    /// Joint indices of the rig: the ball joint (hip, shoulder) and the hinge (knee, elbow).
    pub(crate) upper: usize,
    pub(crate) hinge: usize,
    /// Bones: the hinge's distal end (foot, wrist).
    pub(crate) end: usize,
}

#[derive(Clone, Debug)]
struct Contact {
    site: String,
    surface: Surface,
    verts: Vec<u32>,
    /// For a sole: each vertex's height above the lowest one when standing,
    /// so that "flat" means as flat as in the anatomical position.
    rest_heights: Vec<f32>,
    /// Every vertex of the body part (not only the bearing ones).
    area: Vec<u32>,
    limb: Option<Limb>,
    /// For a palm on the floor: the side that bears, as a direction in the
    /// anatomical position; the IK lays it flat, facing down.
    flat: Option<Vec3>,
    /// Where the site sits in the horizontal plane, from the first pose
    /// (in the phases' order) that holds it.
    anchor: Vec2,
    /// Whether `anchor` is set yet.
    anchored: bool,
    /// The piece it is on (a mat, a bench, a bar, straps).
    piece: Option<usize>,
}

impl Contact {
    /// How near its surface a point of the site counts as touching: a
    /// broad site the IK does not move (the seat, the back, the knees, the
    /// forearms) gives a little under the weight.
    fn touch(&self) -> f32 {
        if self.limb.is_none() { 0.03 } else { 0.015 }
    }
}

/// A hand or a foot on a piece it holds or is held by: a weight, a band.
#[derive(Clone, Debug)]
struct Grasp {
    piece: usize,
    /// The palm and the fingers' base, or the sole.
    verts: Vec<u32>,
    /// The bone most of them follow.
    bone: usize,
    side: Side,
    hand: bool,
    /// A band under the feet: the sole of the foot on this side.
    sole: Vec<u32>,
}

/// Where a piece stands, from the first pose.
#[derive(Clone, Debug, Default)]
struct Placed {
    /// Mat, bench: the top's centre; bar: its middle; band, straps: the anchor.
    at: Vec3,
    along: Vec3,
    length: f32,
    /// A band's strands' rest lengths, by grasp.
    rest: BTreeMap<usize, f32>,
}

/// What the equipment does in a placed pose.
#[derive(Clone, Debug, Default)]
struct GearAt {
    props: Vec<Prop>,
    externals: Vec<External>,
    /// Each band's pull (kg, all strands) and its longest strand's stretch.
    bands: BTreeMap<String, (f32, f32)>,
    /// The hands on a weight further apart than they hold it: id and cm.
    apart: Vec<(String, f32)>,
}

/// A contact that bears the body's weight (the floor, a mat, a bar), as
/// [`crate::load`] needs it: the points that touch and the bone they
/// hang from.
#[derive(Clone, Debug)]
pub(crate) struct Support {
    /// The bone most of the site's vertices follow.
    pub(crate) bone: usize,
    /// The points that touch, world: on the floor those within 1.5 cm of
    /// it, on a bar the grip.
    pub(crate) points: Vec<Vec3>,
    pub(crate) bar: bool,
    /// A strap: the way it pulls (toward its anchor).
    pub(crate) along: Option<Vec3>,
    /// The piece it is on.
    pub(crate) piece: Option<usize>,
    /// A palm on the floor pushes under the wrist, inside the palm: there,
    /// in the horizontal plane (a sole's centre of pressure moves instead
    /// to balance the body).
    pub(crate) under: Option<Vec2>,
    /// Where its pressure starts from, horizontally, when not from the
    /// points that touch: the middle of a broad site (the seat, the back),
    /// whose touching points lean to the side a hair lower.
    pub(crate) middle: Option<Vec2>,
}

/// An arm that keeps out of the body: its limb and its parts.
#[derive(Clone, Debug)]
struct Arm {
    limb: Limb,
    /// [`Collider`] parts.
    hand: usize,
    forearm: usize,
    /// The hand is in a contact (floor, bar, the body): it swings, it does
    /// not move.
    held: bool,
    /// The regions the hand rests on, which it may touch.
    rests_on: Vec<usize>,
}

/// A hand resting on the body (`contacts: {hand_l: hip_l}`): the palm on a
/// place of the skin, facing it, the fingers the way the place wants them,
/// the elbow on the side it takes there.
#[derive(Clone, Debug)]
struct Hold {
    site: String,
    target: String,
    limb: Limb,
    /// The palm's side of the hand: its vertices.
    palm: Vec<u32>,
    /// Out of the palm, and from the wrist to the middle knuckle, in the
    /// wrist bone's frame.
    palm_normal: Vec3,
    fingers: Vec3,
    /// The place, carried by its bone: in that bone's frame, the point on
    /// the skin, the skin's normal there, the way the fingers lie and the
    /// side the elbow goes to.
    bone: usize,
    point: Vec3,
    normal: Vec3,
    lie: Vec3,
    elbow: Vec3,
    /// The collider's regions the place is on or by (the hip: the trunk
    /// and the thigh's crease): the hand rests on them, so does not
    /// collide with them.
    regions: Vec<usize>,
}

/// An exercise ready to play: [`Motion::frame`] gives the pose and the
/// muscle activations at any time of a repetition.
#[derive(Clone, Debug)]
pub struct Motion {
    pub pose_names: Vec<String>,
    pub tables: Vec<Table>,
    /// Scale of every activation in each pose (`effort:`), 0..1.
    pub efforts: Vec<f32>,
    pub phases: Vec<PhaseRun>,
    pub rep_seconds: f32,
    pub reps: u32,
    /// Activation of each muscle id, by phase kind.
    activation: [Vec<f32>; 3],
    /// Muscles the poses' effort does not scale.
    steady: Vec<bool>,
    /// Muscles written in the exercise: they take its values, the others
    /// the estimate from the joints' loads.
    written: Vec<bool>,
    loads: Loads,
    contacts: Vec<Contact>,
    /// For each pose, the contacts it lets go of (`lift:`).
    lifts: Vec<Vec<bool>>,
    /// The contacts' anchors are set: the pitch also keeps them in place.
    anchored: bool,
    collider: Collider,
    arms: Vec<Arm>,
    holds: Vec<Hold>,
    pieces: Vec<Piece>,
    placed: Vec<Placed>,
    grasps: Vec<Grasp>,
    /// The body's left, horizontal: the way it faces standing is left × up.
    left: Vec3,
    /// The body is the one the exercise was written for: the checks also
    /// tell its author where the angles are far from what the contacts
    /// need. On another body (another preset, a person's build) the IK
    /// adapting them is the point, and that is no news.
    pub own_body: bool,
}

/// Muscle keys with their peak activation, strongest first.
pub type Peaks = Vec<(String, f32)>;

/// The loads of the poses an exercise passes through: each key pose (by
/// index) and the middle of each movement (none for a hold).
#[derive(Clone, Debug, Default)]
pub struct Estimates {
    pub poses: BTreeMap<usize, Estimate>,
    pub mids: Vec<Option<Estimate>>,
}

pub struct Frame {
    pub pose: Pose,
    pub activations: Vec<f32>,
    pub phase: usize,
    /// The equipment as it stands and hangs.
    pub props: Vec<Prop>,
}

/// What came out of placing one pose on its contacts.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Placement {
    /// The body's pitch the contacts call for (feet flat, hanging plumb), degrees.
    pub body_pitch: f32,
    /// Distance of each contact from its surface before IK, centimetres.
    pub contacts_cm: BTreeMap<String, f32>,
    /// After IK, only the contacts it could not close.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub unresolved_cm: BTreeMap<String, f32>,
    /// Degrees the IK added, by joint (hinge flexion; ball joint turn).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ik_degrees: BTreeMap<String, f32>,
    /// The angles the IK found, to write in the pose instead: by joint and
    /// degree of freedom, those it changed by a degree or more.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub suggest: BTreeMap<String, BTreeMap<String, f32>>,
    /// How deep a hand or a forearm goes into another part with the angles
    /// as written, centimetres, by part and region ("hand_l in trunk"): the
    /// IK takes it out to the skin.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub inside_cm: BTreeMap<String, f32>,
    /// After the IK, only those it could not take out.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub still_inside_cm: BTreeMap<String, f32>,
    #[serde(skip)]
    pub pose: Option<Pose>,
}

/// The validation result an author (or an agent) reads.
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub ok: bool,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rep_seconds: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reps: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub phases: Vec<PhaseRun>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub poses: BTreeMap<String, PoseCheck>,
    /// Muscle keys that light up, strongest first, with their peak activation.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub muscles: Vec<(String, f32)>,
    /// The primary and secondary muscles, also as wger's and
    /// free-exercise-db's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targets: Option<catalog::Targets>,
    /// The body's mass, kg.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_kg: Option<f32>,
    /// The body's height, m.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_m: Option<f32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PoseCheck {
    #[serde(flatten)]
    pub placement: Placement,
    /// How far the centre of mass is inside (+) or outside (−) the support, cm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balance_cm: Option<f32>,
    /// Lowest point not in contact, cm above the floor, and the part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lowest: Option<(String, f32)>,
    /// How high the trunk, the pelvis and the head are off the floor, cm
    /// (those not pinned by a contact).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub clearance_cm: BTreeMap<String, f32>,
    /// The angle between each upper arm and the trunk in the body's frontal
    /// plane (seen from above in a push-up), degrees.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub arm_trunk_deg: BTreeMap<String, f32>,
    /// Floor contacts that do not touch, so they are not in the support.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_touching: Vec<String>,
    /// The joints' loads: each action's moment over the largest it makes
    /// (`knee_l extension: 0.42`), the strongest first, those over 5%.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub load: Vec<(String, f32)>,
    /// What each band and the straps do.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub equipment: BTreeMap<String, GearState>,
}

#[derive(Clone, Debug, Serialize)]
pub struct GearState {
    /// The pull, kg.
    pub kg: f32,
    /// A band: how much longer its longest strand is than at rest, %.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stretch_pct: Option<f32>,
}

const EXPLOSIVE_SECONDS: f32 = 0.6;
/// The estimate's scale by phase kind (concentric, eccentric, isometric):
/// lowering a load takes less activation than raising it (provisional).
pub const KIND_SCALE: [f32; 3] = [1.0, 0.75, 1.0];
/// Loads under this share of the largest moment stay out of a pose's report.
const LOAD_SHOWN: f32 = 0.05;
const CONTACT_TOLERANCE: f32 = 0.01;
/// How far from flat (degrees) a palm on the floor may be before the IK turns it.
const FLAT_TOLERANCE: f32 = 3.0;
/// Rounds of shift and IK when a limb cannot take its share of a miss.
const IK_ROUNDS: usize = 6;
/// What a degree of the body's pitch away from the written one costs in
/// [`Motion::orient`], m²: a square millimetre of miss.
const PITCH_COST: f32 = 1e-6;
/// A contact this firm holds (1: on its surface, 0: lifted).
const HELD: f32 = 0.999;
/// A hand or a forearm this far (metres) inside another part is a collision.
const INSIDE_TOLERANCE: f32 = 0.01;
/// How far out of the skin (metres) the IK puts a hand it takes out.
const APART_MARGIN: f32 = 0.003;
/// Rounds of taking an arm out of the body.
const APART_ROUNDS: usize = 4;
/// Rounds of turning a hand to its place on the body and moving it there.
const HOLD_ROUNDS: usize = 4;
/// How far off the skin (metres) a resting palm's surface stays.
const HOLD_GAP: f32 = 0.002;
/// Tilts (degrees) a resting hand tries, wrist off the skin, when its
/// forearm goes into the body.
const HOLD_TILTS: [f32; 4] = [0.0, 15.0, 30.0, 45.0];
/// Past this share of a coupled range ([`Rig::strain`]) a written angle
/// looks forced: a warning.
const STRAIN_WARN: f32 = 0.9;
/// Past this share it is beyond the range: an error (the tolerance of a
/// rounded angle).
const STRAIN_ERROR: f32 = 1.02;
pub(crate) fn err(issues: &mut Vec<Issue>, at: impl Into<String>, message: impl Into<String>) {
    issues.push(Issue {
        level: Level::Error,
        at: at.into(),
        message: message.into(),
    });
}

pub(crate) fn warn(issues: &mut Vec<Issue>, at: impl Into<String>, message: impl Into<String>) {
    issues.push(Issue {
        level: Level::Warning,
        at: at.into(),
        message: message.into(),
    });
}

/// Joint names a key of a pose sets: `hip` both sides, `hip_l` one.
fn joint_keys(rig: &Rig, key: &str) -> Vec<usize> {
    if let Some(i) = rig.joint_index(key) {
        return vec![i];
    }
    ["_l", "_r"]
        .iter()
        .filter_map(|s| rig.joint_index(&format!("{key}{s}")))
        .collect()
}

/// Reads the tempo: numbers of seconds, `X` for explosive.
fn parse_tempo(tempo: &str) -> Result<Vec<f32>, String> {
    tempo
        .split(['-', ' ', ':'])
        .filter(|t| !t.is_empty())
        .map(|t| match t {
            "X" | "x" => Ok(EXPLOSIVE_SECONDS),
            _ => t
                .parse::<f32>()
                .ok()
                .filter(|v| *v >= 0.0)
                .ok_or(format!("`{t}` is not a number of seconds or X")),
        })
        .collect()
}

impl Motion {
    /// Compiles an exercise for a body. Errors stop it; warnings ride along.
    pub fn compile(ex: &Exercise, body: &Body, rig: &Rig) -> (Option<Motion>, Vec<Issue>) {
        let mut issues = Vec::new();
        if ex.model != "anny" {
            err(
                &mut issues,
                "model",
                format!("unknown model `{}`: only `anny`", ex.model),
            );
        }
        if let Some(p) = &ex.preset {
            if p != "male" && p != "female" {
                err(
                    &mut issues,
                    "preset",
                    format!("unknown preset `{p}`: `male` or `female`"),
                );
            }
        }
        if ex.reps == 0 {
            err(&mut issues, "reps", "at least 1");
        }

        // Poses.
        let mut pose_names = Vec::new();
        let mut tables = Vec::new();
        let mut efforts = Vec::new();
        // The hand shapes each pose writes, left and right.
        let mut hands_written: Vec<[Option<HandShape>; 2]> = Vec::new();
        // The contacts each pose lets go of, as written.
        let mut lifts_written: Vec<Vec<String>> = Vec::new();
        for (name, joints) in &ex.poses {
            let mut table = rig.zero();
            let mut effort = 1.0;
            let mut hands = [None, None];
            let mut lift = Vec::new();
            for (key, value) in joints {
                let at = format!("poses.{name}.{key}");
                if key == "lift" {
                    match value {
                        JointValue::List(sites) => lift.clone_from(sites),
                        JointValue::Name(site) => lift = vec![site.clone()],
                        _ => err(
                            &mut issues,
                            &at,
                            "the sites that leave their surface in this pose: [hand_r, knee_l]",
                        ),
                    }
                    continue;
                }
                if key == "effort" {
                    match value {
                        JointValue::Primary(v) if (0.0..=1.0).contains(v) => effort = *v,
                        _ => err(&mut issues, &at, "a number from 0 to 1"),
                    }
                    continue;
                }
                if let Some(sides) = match key.as_str() {
                    "hand" => Some(&[0, 1][..]),
                    "hand_l" => Some(&[0][..]),
                    "hand_r" => Some(&[1][..]),
                    _ => None,
                } {
                    match value {
                        JointValue::Name(n) if HandShape::parse(n).is_some() => {
                            for &k in sides {
                                hands[k] = HandShape::parse(n);
                            }
                        }
                        _ => {
                            let names: Vec<&str> = HandShape::ALL.iter().map(|h| h.name()).collect();
                            err(&mut issues, &at, format!("a hand's shape: {}", names.join(", ")));
                        }
                    }
                    continue;
                }
                let targets = joint_keys(rig, key);
                if targets.is_empty() {
                    let known: Vec<&str> = rig.joints.iter().map(|j| j.name).collect();
                    err(
                        &mut issues,
                        &at,
                        format!(
                            "unknown joint; joints: {} (without _l/_r: both sides)",
                            known.join(", ")
                        ),
                    );
                    continue;
                }
                for &j in &targets {
                    let joint = &rig.joints[j];
                    let mut set = |k: usize, v: f32, issues: &mut Vec<Issue>| {
                        let d = &joint.dofs[k];
                        if v < d.min || v > d.max {
                            err(
                                issues,
                                format!("poses.{name}.{}.{}", joint.name, d.dof.name()),
                                format!("{v}° is outside {}…{}°", d.min, d.max),
                            );
                        }
                        table[j][k] = v;
                    };
                    match value {
                        JointValue::Primary(v) => set(0, *v, &mut issues),
                        JointValue::Name(_) | JointValue::List(_) => {
                            err(&mut issues, &at, "degrees: a number, or one for each degree of freedom");
                        }
                        JointValue::Dofs(m) => {
                            for (dof, v) in m {
                                match joint.dofs.iter().position(|d| d.dof.name() == dof) {
                                    Some(k) => set(k, *v, &mut issues),
                                    None => {
                                        let names: Vec<&str> = joint.dofs.iter().map(|d| d.dof.name()).collect();
                                        err(
                                            &mut issues,
                                            format!("{at}.{dof}"),
                                            format!("{} has {}", joint.name, names.join(", ")),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
            coupled_limits(rig, name, &table, &mut issues);
            pose_names.push(name.clone());
            tables.push(table);
            efforts.push(effort);
            hands_written.push(hands);
            lifts_written.push(lift);
        }
        let pose_index = |n: &str| pose_names.iter().position(|p| p == n);

        // Phases and tempo.
        let tempo = match ex.tempo.as_deref().map(parse_tempo) {
            Some(Ok(t)) => Some(t),
            Some(Err(e)) => {
                err(&mut issues, "tempo", e);
                None
            }
            None => None,
        };
        if let Some(t) = &tempo {
            if t.len() != ex.phases.len() {
                err(
                    &mut issues,
                    "tempo",
                    format!(
                        "{} numbers for {} phases: one a phase, in order",
                        t.len(),
                        ex.phases.len()
                    ),
                );
            }
        }
        if ex.phases.is_empty() {
            err(&mut issues, "phases", "no phases");
        }
        let mut phases = Vec::new();
        let mut clock = 0.0;
        for (i, ph) in ex.phases.iter().enumerate() {
            let at = format!("phases[{i}]");
            let (from, to) = match (&ph.hold, &ph.from, &ph.to) {
                (Some(h), None, None) => (h.clone(), h.clone()),
                (None, Some(f), Some(t)) => (f.clone(), t.clone()),
                _ => {
                    err(
                        &mut issues,
                        &at,
                        "either `hold: <pose>` or `from: <pose>` with `to: <pose>`",
                    );
                    continue;
                }
            };
            let (Some(fi), Some(ti)) = (pose_index(&from), pose_index(&to)) else {
                for p in [&from, &to] {
                    if pose_index(p).is_none() {
                        err(
                            &mut issues,
                            &at,
                            format!("no pose `{p}`; poses: {}", pose_names.join(", ")),
                        );
                    }
                }
                continue;
            };
            let seconds = match (ph.seconds, tempo.as_ref().and_then(|t| t.get(i))) {
                (Some(s), _) => s,
                (None, Some(s)) => *s,
                (None, None) => {
                    err(
                        &mut issues,
                        &at,
                        "no duration: add `seconds`, or a `tempo` with one number a phase",
                    );
                    continue;
                }
            };
            let moving = fi != ti;
            if moving && seconds <= 0.0 {
                err(
                    &mut issues,
                    &at,
                    "a movement needs time: more than 0 seconds (X = explosive)",
                );
            }
            let kind = match ph.kind.as_deref() {
                Some(k) => Kind::parse(k).unwrap_or_else(|| {
                    err(
                        &mut issues,
                        format!("{at}.kind"),
                        format!("`{k}`: {}", catalog::PHASE_KINDS.join(", ")),
                    );
                    Kind::Isometric
                }),
                None if moving => {
                    warn(&mut issues, format!("{at}.kind"), "missing: taken as concentric");
                    Kind::Concentric
                }
                None => Kind::Isometric,
            };
            if let Some(prev) = phases.last() {
                let prev: &PhaseRun = prev;
                if prev.to != fi {
                    err(
                        &mut issues,
                        &at,
                        format!(
                            "starts from `{from}` but the phase before ends at `{}`",
                            pose_names[prev.to]
                        ),
                    );
                }
            }
            let label = if moving {
                format!("{from} → {to}")
            } else {
                format!("hold {from}")
            };
            phases.push(PhaseRun {
                label,
                from: fi,
                to: ti,
                kind,
                start: clock,
                seconds,
                muscles: Vec::new(),
            });
            clock += seconds;
        }
        if let (Some(first), Some(last)) = (phases.first(), phases.last()) {
            if first.from != last.to && ex.reps > 1 {
                warn(
                    &mut issues,
                    "phases",
                    format!(
                        "the repetition ends at `{}` and starts at `{}`: the body jumps between repetitions",
                        pose_names[last.to], pose_names[first.from]
                    ),
                );
            }
        }

        // Muscles: groups first, then muscles, then single sides.
        let mut activation = [vec![0.0f32; 256], vec![0.0f32; 256], vec![0.0f32; 256]];
        let mut steady = vec![false; 256];
        let mut written = vec![false; 256];
        let mut keys: Vec<(&String, &MuscleValue)> = ex.muscles.iter().collect();
        let rank = |k: &str| {
            if catalog::GROUPS.iter().any(|(g, _)| *g == k) {
                0
            } else if k.ends_with("_l") || k.ends_with("_r") {
                2
            } else {
                1
            }
        };
        keys.sort_by_key(|(k, _)| rank(k));
        for (key, value) in keys {
            let at = format!("muscles.{key}");
            let Some(ids) = catalog::resolve_muscle(key) else {
                err(&mut issues, &at, "unknown muscle or group: see the catalogue");
                continue;
            };
            let (by_kind, is_steady) = match value {
                MuscleValue::All(v) => ([*v; 3], false),
                MuscleValue::ByKind(k) => {
                    let given: Vec<f32> = [k.concentric, k.eccentric, k.isometric]
                        .iter()
                        .filter_map(|v| *v)
                        .collect();
                    let rest = match k.all {
                        Some(v) => v,
                        None if given.is_empty() => {
                            err(&mut issues, &at, "no value");
                            continue;
                        }
                        None => given.iter().sum::<f32>() / given.len() as f32,
                    };
                    (
                        [
                            k.concentric.unwrap_or(rest),
                            k.eccentric.unwrap_or(rest),
                            k.isometric.unwrap_or(rest),
                        ],
                        k.steady,
                    )
                }
            };
            if by_kind.iter().any(|v| !(0.0..=1.0).contains(v)) {
                err(&mut issues, &at, "activations go from 0 to 1");
            }
            for id in ids {
                for (k, v) in by_kind.iter().enumerate() {
                    activation[k][id as usize] = v.clamp(0.0, 1.0);
                }
                steady[id as usize] = is_steady;
                written[id as usize] = true;
            }
        }

        // Equipment and contacts.
        let mut pieces = equipment::compile(&ex.equipment, &mut issues);
        // `mat` without a piece of that id: a standard one.
        if ex.contacts.values().any(|t| t == "mat") && !pieces.iter().any(|p| p.id == "mat") {
            pieces.push(Piece {
                id: "mat".into(),
                gear: Gear::Mat {
                    thickness: equipment::MAT_THICKNESS,
                    length: equipment::MAT_LENGTH,
                },
            });
        }
        let mut contacts = Vec::new();
        let mut holds_wanted: Vec<(String, String)> = Vec::new();
        let mut grasps_wanted: Vec<(String, usize)> = Vec::new();
        for (site, target) in &ex.contacts {
            let at = format!("contacts.{site}");
            if !catalog::SITES.iter().any(|(s, _)| s == site) {
                let sites: Vec<&str> = catalog::SITES.iter().map(|(s, _)| *s).collect();
                err(&mut issues, &at, format!("unknown site; sites: {}", sites.join(", ")));
                continue;
            }
            let is_hand = site.starts_with("hand_");
            let is_foot = site.starts_with("foot_");
            let piece = pieces.iter().position(|p| &p.id == target);
            if piece.is_none() && catalog::BODY_SURFACES.iter().any(|(s, _)| s == target) {
                if is_hand {
                    holds_wanted.push((site.clone(), target.clone()));
                } else {
                    err(&mut issues, &at, "only hands rest on the body");
                }
                continue;
            }
            let surface = match (target.as_str(), piece.map(|k| (k, &pieces[k].gear))) {
                ("floor", _) => Surface::Floor(0.0),
                (_, Some((_, Gear::Mat { thickness, .. }))) => Surface::Floor(*thickness),
                (_, Some((_, Gear::Bench { height, .. } | Gear::Box { height, .. }))) => Surface::Floor(*height),
                (_, Some((_, Gear::Chair { height, hands_on_seat }))) => Surface::Floor(if is_hand && !hands_on_seat {
                    height + equipment::CHAIR_BACK
                } else {
                    *height
                }),
                (_, Some((_, Gear::Bar { height }))) if is_hand => Surface::Bar(*height),
                (_, Some((_, Gear::Bar { .. }))) => {
                    err(&mut issues, &at, "only hands grip a bar");
                    continue;
                }
                (_, Some((k, Gear::Suspension { .. }))) if is_hand || is_foot => Surface::Strap(k),
                (_, Some((_, Gear::Suspension { .. }))) => {
                    err(
                        &mut issues,
                        &at,
                        "only hands (in the handles) and feet (in the cradles) go in the straps",
                    );
                    continue;
                }
                (_, Some((k, Gear::Dumbbell { .. } | Gear::Kettlebell { .. }))) if is_hand => {
                    grasps_wanted.push((site.clone(), k));
                    continue;
                }
                (_, Some((_, Gear::Dumbbell { .. } | Gear::Kettlebell { .. }))) => {
                    err(&mut issues, &at, "only hands hold a weight");
                    continue;
                }
                (_, Some((k, Gear::Band { anchor, .. })))
                    if is_hand || (is_foot && !matches!(anchor, Anchor::Feet | Anchor::Hands)) =>
                {
                    grasps_wanted.push((site.clone(), k));
                    continue;
                }
                (_, Some((_, Gear::Band { .. }))) => {
                    err(
                        &mut issues,
                        &at,
                        if is_foot {
                            "a band under the feet or between the hands pulls the hands, not a foot"
                        } else {
                            "a band takes a hand or a foot (an ankle strap)"
                        },
                    );
                    continue;
                }
                _ if ex.equipment.iter().any(|e| e.id == *target) => {
                    // Its own entry has the error.
                    continue;
                }
                _ => {
                    let places: Vec<&str> = catalog::BODY_SURFACES.iter().map(|(s, _)| *s).collect();
                    err(
                        &mut issues,
                        &at,
                        format!(
                            "`{target}` is not `floor`, `mat`, an equipment id or a place on the body ({})",
                            places.join(", ")
                        ),
                    );
                    continue;
                }
            };
            match site_contact(body, rig, site, surface) {
                Some(mut c) => {
                    c.piece = piece;
                    contacts.push(c);
                }
                None => err(&mut issues, &at, "this body has no such site"),
            }
        }
        let mut grasps = Vec::new();
        for (site, piece) in &grasps_wanted {
            let side = if site.ends_with("_l") { Side::Left } else { Side::Right };
            let hand = site.starts_with("hand_");
            let feet = matches!(
                pieces[*piece].gear,
                Gear::Band {
                    anchor: Anchor::Feet,
                    ..
                }
            );
            let sole = if feet {
                let foot = if side == Side::Left { "foot_l" } else { "foot_r" };
                site_contact(body, rig, foot, Surface::Floor(0.0)).map_or(Vec::new(), |c| c.verts)
            } else {
                Vec::new()
            };
            match site_contact(body, rig, site, Surface::Bar(0.0)) {
                Some(c) => grasps.push(Grasp {
                    piece: *piece,
                    bone: dominant_bone(body, &c.verts),
                    verts: c.verts,
                    side,
                    hand,
                    sole,
                }),
                None => err(&mut issues, format!("contacts.{site}"), "this body has no such site"),
            }
        }
        for (i, p) in pieces.iter().enumerate() {
            let held = grasps.iter().filter(|g| g.piece == i).count();
            if matches!(
                p.gear,
                Gear::Band {
                    anchor: Anchor::Hands,
                    ..
                }
            ) && held != 2
            {
                err(
                    &mut issues,
                    format!("equipment[{i}].anchor"),
                    format!(
                        "a band between the hands takes both hands: `hand_l: {0}, hand_r: {0}`",
                        p.id
                    ),
                );
            }
            let used = contacts.iter().any(|c: &Contact| c.piece == Some(i)) || grasps.iter().any(|g| g.piece == i);
            if !used {
                warn(
                    &mut issues,
                    format!("equipment[{i}]"),
                    format!("nothing in `contacts` is on `{}`, so it is not shown", p.id),
                );
            }
        }

        if issues.iter().any(|i| i.level == Level::Error) {
            return (None, issues);
        }
        let rep_seconds = clock;
        // The anatomical position with the hands relaxed, as they hang: what
        // a hand already touches there is not a collision.
        let mut anat = rig.zero();
        for side in [Side::Left, Side::Right] {
            let row = rig.hand_row(side);
            anat.resize(anat.len().max(row + 1), [0.0; 3]);
            anat[row] = HandShape::Relaxed.row();
        }
        let collider = Collider::new(body, &rig.pose_table(body, &anat));
        let mut holds = Vec::new();
        for (site, target) in &holds_wanted {
            match hold(body, rig, &collider, site, target) {
                Some(h) => holds.push(h),
                None => err(&mut issues, format!("contacts.{site}"), "this body has no such place"),
            }
        }
        // The contacts each pose lets go of. The repetition's first pose
        // holds them all: there they take their places.
        let start = phases.first().map(|p: &PhaseRun| p.from);
        let mut lifts: Vec<Vec<bool>> = Vec::new();
        for (i, written) in lifts_written.iter().enumerate() {
            let at = format!("poses.{}.lift", pose_names[i]);
            for site in written {
                if contacts.iter().any(|c| &c.site == site) {
                    continue;
                }
                err(
                    &mut issues,
                    &at,
                    if ex.contacts.contains_key(site) {
                        format!("{site} holds something (a weight, a band, the body): it does not let go")
                    } else {
                        format!("{site} is not in `contacts`")
                    },
                );
            }
            lifts.push(contacts.iter().map(|c| written.contains(&c.site)).collect());
        }
        // Each contact takes its place in the first pose that holds it.
        let used: Vec<usize> = phases.iter().flat_map(|p| [p.from, p.to]).collect();
        for (k, c) in contacts.iter().enumerate() {
            if !used.is_empty() && used.iter().all(|&i| lifts.get(i).is_some_and(|l| l[k])) {
                err(
                    &mut issues,
                    format!("contacts.{}", c.site),
                    "every pose lifts it: it never touches its surface; hold it in one pose at least",
                );
            }
        }
        let _ = start;
        if issues.iter().any(|i| i.level == Level::Error) {
            return (None, issues);
        }
        // Each hand's shape where a pose does not write it: what its contact
        // wants, else relaxed.
        let hand_default = |side: &str| {
            let site = format!("hand_{side}");
            if let Some(h) = holds.iter().find(|h: &&Hold| h.site == site) {
                return match h.target.split('_').next() {
                    Some("hip") => HandShape::Hip,
                    Some("chest" | "shoulder" | "thigh") => HandShape::Flat,
                    _ => HandShape::Relaxed,
                };
            }
            let piece = ex.contacts.get(&site).and_then(|t| pieces.iter().find(|p| &p.id == t));
            match (ex.contacts.get(&site), piece.map(|p| &p.gear)) {
                (_, Some(Gear::Mat { .. } | Gear::Bench { .. } | Gear::Box { .. })) => HandShape::Flat,
                (
                    _,
                    Some(Gear::Chair {
                        hands_on_seat: true, ..
                    }),
                ) => HandShape::Flat,
                (_, Some(_)) => HandShape::Grip,
                (Some(_), None) => HandShape::Flat,
                (None, None) => HandShape::Relaxed,
            }
        };
        let defaults = [hand_default("l"), hand_default("r")];
        for (table, written) in tables.iter_mut().zip(&hands_written) {
            for (k, side) in [Side::Left, Side::Right].into_iter().enumerate() {
                let row = rig.hand_row(side);
                table.resize(table.len().max(row + 1), [0.0; 3]);
                table[row] = written[k].unwrap_or(defaults[k]).row();
            }
        }
        let arms = [Side::Left, Side::Right]
            .into_iter()
            .filter_map(|side| {
                let (s, j) = if side == Side::Left { (".L", "_l") } else { (".R", "_r") };
                let upper = rig.joint_index(&format!("shoulder{j}"))?;
                Some(Arm {
                    limb: Limb {
                        upper,
                        hinge: rig.joint_index(&format!("elbow{j}"))?,
                        end: body.bone(&format!("wrist{s}"))?,
                    },
                    hand: collider.part(PartKind::Hand, side)?,
                    forearm: collider.part(PartKind::Forearm, side)?,
                    held: contacts
                        .iter()
                        .any(|c: &Contact| c.limb.as_ref().is_some_and(|l| l.upper == upper))
                        || holds.iter().any(|h: &Hold| h.limb.upper == upper),
                    rests_on: holds
                        .iter()
                        .find(|h| h.limb.upper == upper)
                        .map_or(Vec::new(), |h| h.regions.clone()),
                })
            })
            .collect();
        let mut motion = Motion {
            pose_names,
            tables,
            efforts,
            phases,
            rep_seconds,
            reps: ex.reps,
            activation,
            steady,
            written,
            loads: Loads::new(body, rig, ex.preset.as_deref() == Some("female")),
            contacts,
            lifts,
            anchored: false,
            collider,
            arms,
            holds,
            placed: vec![Placed::default(); pieces.len()],
            pieces,
            grasps,
            left: {
                let rest = rig.pose_table(body, &rig.zero()).joint_positions(body);
                match (body.bone("upperleg01.L"), body.bone("upperleg01.R")) {
                    (Some(l), Some(r)) => {
                        Vec3::new(rest[l].x - rest[r].x, 0.0, rest[l].z - rest[r].z).normalize_or(Vec3::X)
                    }
                    _ => Vec3::X,
                }
            },
            own_body: true,
        };
        motion.anchor(body, rig, &mut issues);
        if issues.iter().any(|i| i.level == Level::Error) {
            return (None, issues);
        }
        (Some(motion), issues)
    }

    /// Fixes where each contact sits in the horizontal plane, from the pose
    /// the repetition starts in.
    fn anchor(&mut self, body: &Body, rig: &Rig, issues: &mut Vec<Issue>) {
        // The poses in the order the repetition reaches them.
        let mut order: Vec<usize> = Vec::new();
        for p in &self.phases {
            for i in [p.from, p.to] {
                if !order.contains(&i) {
                    order.push(i);
                }
            }
        }
        let mut done = vec![false; self.pieces.len()];
        for (n, &i) in order.iter().enumerate() {
            let hold = self.hold_of(i);
            let new: Vec<usize> = (0..self.contacts.len())
                .filter(|&k| !self.contacts[k].anchored && hold[k] >= HELD)
                .collect();
            if new.is_empty() {
                continue;
            }
            // The first pose stands free; a later one on the places taken
            // before it, the new contacts where it puts them.
            let pose = if n == 0 {
                self.orient(body, rig, &self.tables[i], &hold).1
            } else {
                match self.place_pose(body, rig, i).pose {
                    Some(p) => p,
                    None => continue,
                }
            };
            let mats = joint_mats(&pose, body);
            for &k in &new {
                let c = &mut self.contacts[k];
                let m = centroid(&skin(body, &mats, &c.verts));
                c.anchor = Vec2::new(m.x, m.z);
                c.anchored = true;
            }
            // The equipment goes where the first contact on it takes its
            // place; what the hands hold, from the first pose.
            let which: Vec<bool> = (0..self.pieces.len())
                .map(|p| {
                    let mut on = self.contacts.iter().enumerate().filter(|(_, c)| c.piece == Some(p));
                    !done[p]
                        && if n == 0 {
                            on.clone().next().is_none() || on.any(|(k, _)| new.contains(&k))
                        } else {
                            on.any(|(k, _)| new.contains(&k))
                        }
                })
                .collect();
            for (d, w) in done.iter_mut().zip(&which) {
                *d |= *w;
            }
            self.place_gear(body, &pose, &self.pose_names[i].clone(), &which, issues);
            self.anchored = true;
        }
    }

    /// The way the body faces standing, and its left, horizontal.
    fn facing(&self) -> (Vec3, Vec3) {
        (self.left.cross(Vec3::Y), self.left)
    }

    /// Sets where each piece stands from the first pose (`first`, placed).
    fn place_gear(&mut self, body: &Body, pose: &Pose, first: &str, which: &[bool], issues: &mut Vec<Issue>) {
        let mats = joint_mats(pose, body);
        let joints = pose.joint_positions(body);
        let (front, left) = self.facing();
        let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
        let joint = |n: &str| body.bone(n).map(|b| joints[b]);
        for k in (0..self.pieces.len()).filter(|&k| which.get(k).copied().unwrap_or(true)) {
            let id = self.pieces[k].id.clone();
            let at_k = format!("equipment[{k}]");
            let on: Vec<&Contact> = self.contacts.iter().filter(|c| c.piece == Some(k)).collect();
            let grips: Vec<Vec3> = on.iter().map(|c| centroid(&skin(body, &mats, &c.verts))).collect();
            let mut placed = Placed::default();
            match self.pieces[k].gear.clone() {
                Gear::Mat { thickness: h, length }
                | Gear::Bench { height: h, length }
                | Gear::Box { height: h, length, .. } => {
                    let bench = !matches!(self.pieces[k].gear, Gear::Mat { .. });
                    let pts: Vec<Vec3> = on.iter().map(|c| Vec3::new(c.anchor.x, 0.0, c.anchor.y)).collect();
                    let mean = pts.iter().copied().sum::<Vec3>() / pts.len().max(1) as f32;
                    // The sites' main axis (two hands and two feet: from
                    // the hands to the feet, not corner to corner), and
                    // how far they spread along it.
                    let (mut sxx, mut sxz, mut szz) = (0.0f32, 0.0f32, 0.0f32);
                    for p in &pts {
                        let d = *p - mean;
                        sxx += d.x * d.x;
                        sxz += d.x * d.z;
                        szz += d.z * d.z;
                    }
                    let main = 0.5 * (2.0 * sxz).atan2(sxx - szz);
                    let axis = Vec3::new(main.cos(), 0.0, main.sin());
                    let (lo, hi) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                        let t = (*p - mean).dot(axis);
                        (lo.min(t), hi.max(t))
                    });
                    let spread = if pts.is_empty() { 0.0 } else { hi - lo };
                    let sites: Vec<&str> = on.iter().map(|c| c.site.as_str()).collect();
                    let pelvis = joint("upperleg01.L")
                        .zip(joint("upperleg01.R"))
                        .map(|(l, r)| (l + r) * 0.5);
                    let knees = joint("lowerleg01.L")
                        .zip(joint("lowerleg01.R"))
                        .map(|(l, r)| (l + r) * 0.5);
                    let way = |a: Option<Vec3>, b: Option<Vec3>| {
                        a.zip(b)
                            .map(|(a, b)| flat(b - a))
                            .filter(|v| v.length() > 0.1)
                            .map(|v| v.normalize())
                    };
                    let (centre, along) = if spread > 0.25 {
                        (mean + axis * ((lo + hi) * 0.5), axis)
                    } else if sites.contains(&"back") {
                        (mean, way(pelvis, joint("neck01")).unwrap_or(front))
                    } else if sites.contains(&"seat") {
                        (mean, way(pelvis, knees).unwrap_or(front))
                    } else {
                        (mean, if bench { left } else { front })
                    };
                    if spread > length - 0.05 {
                        let msg = format!(
                            "the sites on `{id}` are {spread:.2} m apart in pose {first}; it is {length} m long: give it a `length`"
                        );
                        if bench {
                            err(issues, &at_k, msg);
                        } else {
                            warn(issues, &at_k, msg);
                        }
                    }
                    placed.at = Vec3::new(centre.x, h, centre.z);
                    placed.along = along;
                    placed.length = length;
                }
                Gear::Bar { height } => {
                    let mid = grips.iter().copied().sum::<Vec3>() / grips.len().max(1) as f32;
                    let span = if grips.len() >= 2 {
                        grips[0].distance(grips[1])
                    } else {
                        0.0
                    };
                    placed.at = Vec3::new(mid.x, height, mid.z);
                    placed.along = if grips.len() >= 2 && span > 0.1 {
                        flat(grips[1] - grips[0]).normalize_or(left)
                    } else {
                        left
                    };
                    placed.length = equipment::BAR_LENGTH.max(span + 0.4);
                }
                Gear::Suspension { anchor, height, length } => {
                    let mid = grips.iter().copied().sum::<Vec3>() / grips.len().max(1) as f32;
                    let half = if grips.len() >= 2 {
                        flat(grips[1] - grips[0]).length() * 0.5
                    } else {
                        0.0
                    };
                    let up = height - mid.y;
                    let way = match anchor {
                        Anchor::Behind => -front,
                        Anchor::Above => Vec3::ZERO,
                        _ => front,
                    };
                    let d2 = length * length - up * up - half * half;
                    if up <= 0.0 || d2 < 0.0 {
                        let needed = (up.max(0.0).powi(2) + half * half).sqrt();
                        err(
                            issues,
                            &at_k,
                            format!(
                                "the straps do not reach the handles in pose {first}: from the anchor {height} m high they need {needed:.2} m; give a `length` or a `height`"
                            ),
                        );
                    }
                    let d = if anchor == Anchor::Above {
                        0.0
                    } else {
                        d2.max(0.0).sqrt()
                    };
                    placed.at = Vec3::new(mid.x, height, mid.z) + way * d;
                    placed.length = length;
                }
                Gear::Band {
                    anchor,
                    height,
                    distance,
                    rest,
                    ..
                } => {
                    let strands: Vec<(usize, Vec3)> = self
                        .grasps
                        .iter()
                        .enumerate()
                        .filter(|(_, g)| g.piece == k)
                        .map(|(i, g)| (i, self.grip_point(body, &mats, &joints, g)))
                        .collect();
                    let base = strands.iter().map(|s| s.1).sum::<Vec3>() / strands.len().max(1) as f32;
                    if anchor == Anchor::Hands {
                        // One strand between the hands.
                        if let [(i, a), (j, b)] = strands[..] {
                            let len = rest.unwrap_or_else(|| a.distance(b).max(0.05));
                            placed.rest.insert(i, len);
                            placed.rest.insert(j, len);
                        }
                        placed.at = base;
                        self.placed[k] = placed;
                        continue;
                    }
                    let way = match anchor {
                        Anchor::Front => front,
                        Anchor::Behind => -front,
                        Anchor::Left => left,
                        Anchor::Right => -left,
                        _ => Vec3::ZERO,
                    };
                    let h = height.unwrap_or(if anchor == Anchor::Above {
                        equipment::BAND_ABOVE
                    } else {
                        base.y
                    });
                    placed.at = Vec3::new(base.x, h, base.z) + way * distance;
                    for (i, g) in strands {
                        let from = self.band_anchor(body, &mats, &self.grasps[i], placed.at);
                        placed
                            .rest
                            .insert(i, rest.unwrap_or_else(|| from.distance(g).max(0.05)));
                    }
                }
                Gear::Chair { height, hands_on_seat } => {
                    let flat_at = |cs: &[&&Contact]| {
                        cs.iter().map(|c| Vec3::new(c.anchor.x, 0.0, c.anchor.y)).sum::<Vec3>() / cs.len().max(1) as f32
                    };
                    let (hands, rest): (Vec<&&Contact>, Vec<&&Contact>) =
                        on.iter().partition(|c| c.site.starts_with("hand_"));
                    let pelvis = joint("upperleg01.L")
                        .zip(joint("upperleg01.R"))
                        .map(|(l, r)| flat((l + r) * 0.5));
                    let half = equipment::CHAIR_SEAT * 0.5;
                    let (seat, faces) = if !rest.is_empty() {
                        // Sat on (or a foot or knee on it): the seat under
                        // those sites, facing the way the thighs point.
                        let knees = joint("lowerleg01.L")
                            .zip(joint("lowerleg01.R"))
                            .map(|(l, r)| flat((l + r) * 0.5));
                        let faces = pelvis
                            .zip(knees)
                            .map(|(p, k)| k - p)
                            .filter(|v| v.length() > 0.1)
                            .map_or(front, |v| v.normalize());
                        // Sat near its front edge, as to stand up.
                        (flat_at(&rest) - faces * (half - 0.15), faces)
                    } else {
                        let at = flat_at(&hands);
                        let away = pelvis
                            .map(|p| at - p)
                            .filter(|v| v.length() > 0.05)
                            .map_or(front, |v| v.normalize());
                        if hands_on_seat {
                            // Facing the body, the hands on its front edge.
                            (at + away * (half - 0.06), -away)
                        } else {
                            // Behind it, the hands on the backrest.
                            (at + away * half, away)
                        }
                    };
                    placed.at = Vec3::new(seat.x, height, seat.z);
                    placed.along = faces;
                }
                Gear::Dumbbell { .. } | Gear::Kettlebell { .. } => {}
            }
            self.placed[k] = placed;
        }
    }

    /// Where a hand holds (the palm's centre) or a foot is held (the ankle).
    fn grip_point(&self, body: &Body, mats: &[Mat4], joints: &[Vec3], g: &Grasp) -> Vec3 {
        if g.hand {
            centroid(&skin(body, mats, &g.verts))
        } else {
            let s = if g.side == Side::Left { ".L" } else { ".R" };
            body.bone(&format!("foot{s}"))
                .map_or_else(|| centroid(&skin(body, mats, &g.verts)), |b| joints[b])
        }
    }

    /// A hand's handle axis, across the palm from the little finger's
    /// knuckle to the index's, and the palm's way out.
    fn hand_axes(&self, body: &Body, joints: &[Vec3], g: &Grasp, palm: Vec3) -> (Vec3, Vec3) {
        let s = if g.side == Side::Left { ".L" } else { ".R" };
        let at = |n: &str| body.bone(&format!("{n}{s}")).map(|b| joints[b]);
        let axis = at("finger2-1")
            .zip(at("finger5-1"))
            .map(|(i, l)| (i - l).normalize_or(Vec3::Z))
            .unwrap_or(Vec3::Z);
        let fingers = at("wrist")
            .zip(at("finger3-1"))
            .map(|(w, f)| (f - w).normalize_or(Vec3::NEG_Y))
            .unwrap_or(Vec3::NEG_Y);
        let palm = (palm - axis * palm.dot(axis)).normalize_or(fingers.cross(axis));
        (axis, palm)
    }

    /// A strand's fixed end: the anchor, or under the feet the sole of
    /// the foot on the strand's side.
    fn band_anchor(&self, body: &Body, mats: &[Mat4], g: &Grasp, at: Vec3) -> Vec3 {
        if g.sole.is_empty() {
            at
        } else {
            centroid(&skin(body, mats, &g.sole))
        }
    }

    /// What the equipment does in a placed pose: how it stands and hangs,
    /// what it pulls on the body, the bands' pulls.
    fn gear_at(&self, body: &Body, pose: &Pose) -> GearAt {
        let mut out = GearAt::default();
        if self.pieces.is_empty() {
            return out;
        }
        let mats = joint_mats(pose, body);
        let joints = pose.joint_positions(body);
        let per_kg = 1.0 / self.loads.mass.max(1.0);
        let g = 9.81;
        for (k, piece) in self.pieces.iter().enumerate() {
            let pl = &self.placed[k];
            let grasps: Vec<(usize, &Grasp)> = self.grasps.iter().enumerate().filter(|(_, g)| g.piece == k).collect();
            let points: Vec<Vec3> = grasps
                .iter()
                .map(|(_, g)| self.grip_point(body, &mats, &joints, g))
                .collect();
            // A hand's palm, world: out of the palm in the anatomical
            // position the palm faces the thigh.
            let palm_of = |gr: &Grasp| {
                let s = if gr.side == Side::Left { ".L" } else { ".R" };
                let out_of_palm = if gr.side == Side::Left { -self.left } else { self.left };
                let palm = body
                    .bone(&format!("wrist{s}"))
                    .map_or(out_of_palm, |b| mats[b].transform_vector3(out_of_palm));
                self.hand_axes(body, &joints, gr, palm)
            };
            match &piece.gear {
                Gear::Mat { thickness, .. } => out.props.push(Prop::Mat {
                    top: pl.at,
                    along: pl.along,
                    length: pl.length,
                    width: equipment::MAT_WIDTH,
                    thickness: *thickness,
                }),
                Gear::Bench { .. } => out.props.push(Prop::Bench {
                    top: pl.at,
                    along: pl.along,
                    length: pl.length,
                    width: equipment::BENCH_WIDTH,
                }),
                Gear::Chair { .. } => out.props.push(Prop::Chair {
                    seat: pl.at,
                    front: pl.along,
                }),
                Gear::Box { width, .. } => out.props.push(Prop::Box {
                    top: pl.at,
                    along: pl.along,
                    length: pl.length,
                    width: *width,
                }),
                Gear::Bar { .. } => out.props.push(Prop::Bar {
                    centre: pl.at,
                    along: pl.along,
                    length: pl.length,
                }),
                Gear::Suspension { .. } => {
                    out.props.push(Prop::Anchor { at: pl.at });
                    for c in self.contacts.iter().filter(|c| c.piece == Some(k)) {
                        let to = centroid(&skin(body, &mats, &c.verts));
                        let handle = c.site.starts_with("hand_").then(|| {
                            let s = if c.site.ends_with("_l") { ".L" } else { ".R" };
                            let at = |n: &str| body.bone(&format!("{n}{s}")).map(|b| joints[b]);
                            at("finger2-1")
                                .zip(at("finger5-1"))
                                .map_or(Vec3::X, |(i, l)| (i - l).normalize_or(Vec3::X))
                        });
                        out.props.push(Prop::Strap {
                            from: pl.at,
                            to,
                            handle,
                        });
                    }
                }
                Gear::Dumbbell { mass } | Gear::Kettlebell { mass, .. } => {
                    if grasps.is_empty() {
                        continue;
                    }
                    let n = grasps.len() as f32;
                    let mid = points.iter().copied().sum::<Vec3>() / n;
                    if points.len() >= 2 {
                        let apart = points[0].distance(points[1]);
                        if apart > equipment::TWO_HANDS {
                            out.apart.push((piece.id.clone(), (apart * 100.0).round()));
                        }
                    }
                    let (centre_of_mass, prop) = match &piece.gear {
                        Gear::Dumbbell { .. } => {
                            if points.len() >= 2 {
                                // Goblet: upright, the hands round the top head.
                                let (_, w, handle) = equipment::dumbbell_size(*mass);
                                let c = mid - Vec3::Y * (0.02 + handle * 0.5 + w * 0.5);
                                (
                                    c,
                                    Prop::Dumbbell {
                                        centre: c,
                                        axis: Vec3::Y,
                                        mass: *mass,
                                    },
                                )
                            } else {
                                let (axis, _) = palm_of(grasps[0].1);
                                (
                                    mid,
                                    Prop::Dumbbell {
                                        centre: mid,
                                        axis,
                                        mass: *mass,
                                    },
                                )
                            }
                        }
                        _ => {
                            let rack = matches!(piece.gear, Gear::Kettlebell { rack: true, .. });
                            let (axis, up) = if points.len() >= 2 {
                                (flat_or(points[1] - points[0], Vec3::X), Vec3::Y)
                            } else {
                                let (axis, palm) = palm_of(grasps[0].1);
                                let up = if rack {
                                    let s = if grasps[0].1.side == Side::Left { ".L" } else { ".R" };
                                    let at = |n: &str| body.bone(&format!("{n}{s}")).map(|b| joints[b]);
                                    let fingers = at("wrist")
                                        .zip(at("finger3-1"))
                                        .map_or(Vec3::ZERO, |(w, f)| (f - w).normalize_or_zero());
                                    (palm + fingers * 0.5).normalize_or(Vec3::Y)
                                } else {
                                    Vec3::Y
                                };
                                ((axis - up * axis.dot(up)).normalize_or(Vec3::X), up)
                            };
                            let c = mid - up * equipment::kettlebell_drop(*mass);
                            (
                                c,
                                Prop::Kettlebell {
                                    handle: mid,
                                    axis,
                                    up,
                                    mass: *mass,
                                },
                            )
                        }
                    };
                    out.props.push(prop);
                    // One hand: the weight hangs from it; two: each bears
                    // half at its grip, squeezing the rest between them.
                    for ((_, gr), at) in grasps.iter().zip(&points) {
                        out.externals.push(External {
                            bone: gr.bone,
                            point: if grasps.len() == 1 { centre_of_mass } else { *at },
                            force: Vec3::new(0.0, -mass / n * g * per_kg, 0.0),
                            held: true,
                        });
                    }
                }
                Gear::Band { force, anchor, .. } => {
                    if grasps.is_empty() {
                        continue;
                    }
                    if *anchor == Anchor::Hands {
                        // Each hand pulled toward the other.
                        if let ([(i, ga), (_, gb)], [a, b]) = (&grasps[..], &points[..]) {
                            let len = a.distance(*b);
                            let rest = pl.rest.get(i).copied().unwrap_or(len).max(0.05);
                            let stretch = len / rest;
                            let pull = force * (stretch - 1.0).max(0.0);
                            out.props.push(Prop::Band {
                                from: *a,
                                to: *b,
                                handle: None,
                                stretch,
                            });
                            if pull > 0.0 {
                                let d = (*b - *a).normalize_or_zero() * pull * g * per_kg;
                                for (gr, at, f) in [(ga, a, d), (gb, b, -d)] {
                                    out.externals.push(External {
                                        bone: gr.bone,
                                        point: *at,
                                        force: f,
                                        held: true,
                                    });
                                }
                            }
                            out.bands.insert(piece.id.clone(), (pull, stretch));
                        }
                        continue;
                    }
                    if *anchor != Anchor::Feet {
                        out.props.push(Prop::Anchor { at: pl.at });
                    }
                    let (mut kg, mut longest) = (0.0f32, 0.0f32);
                    for ((i, gr), to) in grasps.iter().zip(&points) {
                        let from = self.band_anchor(body, &mats, gr, pl.at);
                        let len = from.distance(*to);
                        let rest = pl.rest.get(i).copied().unwrap_or(len).max(0.05);
                        let stretch = len / rest;
                        let pull = force * (stretch - 1.0).max(0.0);
                        kg += pull;
                        longest = longest.max(stretch);
                        let handle = gr.hand.then(|| palm_of(gr).0);
                        out.props.push(Prop::Band {
                            from,
                            to: *to,
                            handle,
                            stretch,
                        });
                        if pull > 0.0 {
                            out.externals.push(External {
                                bone: gr.bone,
                                point: *to,
                                force: (from - *to).normalize_or_zero() * pull * g * per_kg,
                                held: gr.hand,
                            });
                        }
                    }
                    out.bands.insert(piece.id.clone(), (kg, longest));
                }
            }
        }
        out
    }

    /// The angle table at time `t` of a repetition (wraps around).
    pub fn table_at(&self, t: f32) -> (Table, usize, f32) {
        let (i, u, e) = self.phase_at(t);
        let p = &self.phases[i];
        let (a, b) = (&self.tables[p.from], &self.tables[p.to]);
        let table = a
            .iter()
            .zip(b)
            .map(|(x, y)| std::array::from_fn(|k| x[k] + (y[k] - x[k]) * e))
            .collect();
        (table, i, u)
    }

    /// The phase at time `t`, how far into it (0..1) and that eased.
    fn phase_at(&self, t: f32) -> (usize, f32, f32) {
        let t = if self.rep_seconds > 0.0 {
            t.rem_euclid(self.rep_seconds)
        } else {
            0.0
        };
        let i = self.phases.iter().rposition(|p| p.start <= t).unwrap_or(0);
        let p = &self.phases[i];
        let u = if p.seconds > 0.0 {
            ((t - p.start) / p.seconds).clamp(0.0, 1.0)
        } else {
            1.0
        };
        (i, u, u * u * (3.0 - 2.0 * u))
    }

    /// How firmly each contact holds in a key pose: 1, or 0 where the pose
    /// lifts it.
    pub fn hold_of(&self, pose: usize) -> Vec<f32> {
        match self.lifts.get(pose) {
            Some(l) => l.iter().map(|&up| if up { 0.0 } else { 1.0 }).collect(),
            None => vec![1.0; self.contacts.len()],
        }
    }

    /// How firmly each contact holds at time `t`: between two poses it
    /// eases from the one's to the other's, so a limb leaves its surface
    /// and comes back without a jump.
    pub fn hold_at(&self, t: f32) -> Vec<f32> {
        let (i, _, e) = self.phase_at(t);
        let p = &self.phases[i];
        let (a, b) = (self.hold_of(p.from), self.hold_of(p.to));
        a.iter().zip(&b).map(|(x, y)| x + (y - x) * e).collect()
    }

    /// A key pose placed on the contacts it keeps.
    pub fn place_pose(&self, body: &Body, rig: &Rig, pose: usize) -> Placement {
        self.place_with(body, rig, &self.tables[pose], &self.hold_of(pose))
    }

    /// The loads of a placed pose, and the activations they call for.
    pub fn estimate(&self, body: &Body, rig: &Rig, pose: &Pose) -> Estimate {
        let gear = self.gear_at(body, pose);
        self.estimate_with(body, rig, pose, &gear)
    }

    fn estimate_with(&self, body: &Body, rig: &Rig, pose: &Pose, gear: &GearAt) -> Estimate {
        self.loads.estimate(
            body,
            rig,
            pose,
            &self.supports(body, pose),
            &gear.externals,
            &self.resting_hands(),
        )
    }

    /// The body's mass, kg.
    pub fn body_kg(&self) -> f32 {
        self.loads.mass
    }

    /// The equipment as it stands and hangs in a placed pose.
    pub fn props(&self, body: &Body, pose: &Pose) -> Vec<Prop> {
        self.gear_at(body, pose).props
    }

    /// Activations at time `t` for the pose there (its [`Motion::estimate`]):
    /// a written muscle takes its value for the phase's kind, scaled by the
    /// poses' effort; the others the estimate, scaled by the kind
    /// ([`KIND_SCALE`]). The kind's values blend from the previous phase's
    /// over the first quarter second.
    pub fn activations_at(&self, estimate: &Estimate, t: f32, out: &mut [f32]) -> usize {
        let t = if self.rep_seconds > 0.0 {
            t.rem_euclid(self.rep_seconds)
        } else {
            0.0
        };
        let i = self.phases.iter().rposition(|p| p.start <= t).unwrap_or(0);
        let p = &self.phases[i];
        let prev = &self.phases[(i + self.phases.len() - 1) % self.phases.len()];
        let blend = 0.25f32.min(p.seconds * 0.5);
        let w = if blend > 0.0 {
            ((t - p.start) / blend).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let u = if p.seconds > 0.0 {
            ((t - p.start) / p.seconds).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let e = u * u * (3.0 - 2.0 * u);
        let effort = self.efforts[p.from] + (self.efforts[p.to] - self.efforts[p.from]) * e;
        let (ka, kb) = (prev.kind.index(), p.kind.index());
        let scale = KIND_SCALE[ka] * (1.0 - w) + KIND_SCALE[kb] * w;
        let (a, b) = (&self.activation[ka], &self.activation[kb]);
        for (k, o) in out.iter_mut().enumerate() {
            *o = if self.written.get(k).copied().unwrap_or(false) {
                let v = a[k] * (1.0 - w) + b[k] * w;
                if self.steady[k] { v } else { v * effort }
            } else {
                (estimate.activations.get(k).copied().unwrap_or(0.0) * scale).min(1.0)
            };
        }
        i
    }

    /// The contacts that bear the body in a placed pose: those on the floor
    /// that touch it, and the bars.
    pub(crate) fn supports(&self, body: &Body, pose: &Pose) -> Vec<Support> {
        let mats = joint_mats(pose, body);
        let joints = pose.joint_positions(body);
        // The pelvis's left, horizontal: a broad site pushes from where it
        // touches, centred across the body.
        let lateral = match (body.bone("upperleg01.L"), body.bone("upperleg01.R")) {
            (Some(l), Some(r)) => {
                let d = joints[l] - joints[r];
                Vec2::new(d.x, d.z).normalize_or_zero()
            }
            _ => Vec2::ZERO,
        };
        let mut out = Vec::new();
        for c in &self.contacts {
            let pts = skin(body, &mats, &c.verts);
            let flat: Vec<Vec2> = pts.iter().map(|p| Vec2::new(p.x, p.z)).collect();
            let (points, bar, along) = match c.surface {
                Surface::Floor(h) => (
                    pts.into_iter().filter(|p| p.y <= h + c.touch()).collect::<Vec<_>>(),
                    false,
                    None,
                ),
                // A hand let go of the bar or the straps bears nothing.
                Surface::Bar(h) if (centroid(&pts).y - h).abs() > 0.03 => continue,
                Surface::Bar(_) => (vec![centroid(&pts)], true, None),
                Surface::Strap(k) => {
                    let g = centroid(&pts);
                    let slack = match self.strap_anchor(k, g) {
                        Some((a, len)) => len - g.distance(a),
                        None => 0.0,
                    };
                    if slack > 0.03 {
                        continue;
                    }
                    (vec![g], false, Some((self.placed[k].at - g).normalize_or(Vec3::Y)))
                }
            };
            if points.is_empty() {
                continue;
            }
            // The seat bears on the pelvis, not on whichever thigh has more
            // of its skin.
            let bone = match c.site.as_str() {
                "seat" => body.bone("root").unwrap_or_else(|| dominant_bone(body, &c.verts)),
                _ => dominant_bone(body, &c.verts),
            };
            let side = if c.site.ends_with("_l") { "L" } else { "R" };
            let under = (!bar && along.is_none() && c.site.starts_with("hand_"))
                .then(|| body.bone(&format!("wrist.{side}")))
                .flatten()
                .map(|w| crate::load::inside(&hull(flat), Vec2::new(joints[w].x, joints[w].z)));
            // A forearm leans on the elbow's end; the back, the seat, the
            // knees and the head on the part that touches, centred across.
            let middle = (c.limb.is_none() && !bar && along.is_none()).then(|| {
                let whole = centroid(&skin(body, &mats, &c.verts));
                let whole = Vec2::new(whole.x, whole.z);
                match c.site.as_str() {
                    "forearm_l" | "forearm_r" => body
                        .bone(&format!("lowerarm01.{side}"))
                        .map_or(whole, |b| Vec2::new(joints[b].x, joints[b].z)),
                    _ => {
                        let t = centroid(&points);
                        let t = Vec2::new(t.x, t.z);
                        t + lateral * (whole - t).dot(lateral)
                    }
                }
            });
            out.push(Support {
                bone,
                points,
                bar,
                along,
                piece: c.piece,
                under,
                middle,
            });
        }
        out
    }

    /// The hands resting on the body (`hand_l: hip_l`): their arms carry
    /// little of their own weight.
    pub(crate) fn resting_hands(&self) -> Vec<Side> {
        self.holds
            .iter()
            .filter_map(|h| match h.site.as_str() {
                "hand_l" => Some(Side::Left),
                "hand_r" => Some(Side::Right),
                _ => None,
            })
            .collect()
    }

    /// The placed pose and the activations at time `t` of a repetition.
    pub fn frame(&self, body: &Body, rig: &Rig, t: f32) -> Frame {
        let (table, phase, _) = self.table_at(t);
        let placement = self.place_with(body, rig, &table, &self.hold_at(t));
        let pose = placement.pose.unwrap();
        let gear = self.gear_at(body, &pose);
        let estimate = self.estimate_with(body, rig, &pose, &gear);
        let mut activations = vec![0.0; 256];
        self.activations_at(&estimate, t, &mut activations);
        Frame {
            pose,
            activations,
            phase,
            props: gear.props,
        }
    }

    /// Where a strap's anchor is for a grip: set from the first pose, or
    /// before that, for an anchor above, straight over the grip.
    fn strap_anchor(&self, k: usize, grip: Vec3) -> Option<(Vec3, f32)> {
        let Gear::Suspension { anchor, height, length } = self.pieces[k].gear else {
            return None;
        };
        if self.anchored {
            Some((self.placed[k].at, length))
        } else if anchor == Anchor::Above {
            Some((Vec3::new(grip.x, height, grip.z), length))
        } else {
            None
        }
    }

    /// Lifts or lowers the body so its contacts meet their surfaces: a bar
    /// sets the height when there is one, else no contact goes under the
    /// floor; hanging in the straps alone, their length.
    fn vertical(&self, body: &Body, pose: &mut Pose, hold: &[f32]) {
        let mats = joint_mats(pose, body);
        let shift = self.anchor_shift(body, &mats, hold);
        let w = |k: usize| hold.get(k).copied().unwrap_or(1.0);
        let bars: Vec<f32> = self
            .contacts
            .iter()
            .enumerate()
            .filter(|(k, _)| w(*k) >= HELD)
            .filter_map(|(_, c)| match c.surface {
                Surface::Bar(h) => Some(h - centroid(&skin(body, &mats, &c.verts)).y),
                _ => None,
            })
            .collect();
        // The contacts that hold set the height; one letting go only lifts
        // the body as far as it would go into its surface. Lying, sitting
        // or kneeling, the trunk's contacts set it; standing, the feet: the
        // IK brings the other hands and feet down or up to their surfaces.
        let by_ik = self.by_ik(hold);
        let (mut floors, mut leaving) = (f32::NAN, f32::NAN);
        for (k, c) in self.contacts.iter().enumerate() {
            let Surface::Floor(h) = c.surface else { continue };
            if by_ik[k] {
                continue;
            }
            let d = h - lowest(&skin(body, &mats, &c.verts));
            if w(k) >= HELD {
                floors = floors.max(d);
            } else if w(k) > 0.0 && d > 0.0 {
                leaving = leaving.max(d * w(k));
            }
        }
        let floors = if floors.is_finite() {
            floors.max(leaving)
        } else {
            leaving
        };
        let straps: Vec<f32> = self
            .contacts
            .iter()
            .enumerate()
            .filter(|(k, _)| w(*k) >= 0.5)
            .filter_map(|(_, c)| match c.surface {
                Surface::Strap(k) => {
                    let g = centroid(&skin(body, &mats, &c.verts)) + shift;
                    let (a, len) = self.strap_anchor(k, g)?;
                    let across = Vec2::new(a.x - g.x, a.z - g.z).length();
                    Some(a.y - (len * len - across * across).max(0.0).sqrt() - g.y)
                }
                _ => None,
            })
            .collect();
        let dy = if !bars.is_empty() {
            bars.iter().sum::<f32>() / bars.len() as f32
        } else if floors.is_finite() || straps.is_empty() {
            floors
        } else {
            straps.iter().sum::<f32>() / straps.len() as f32
        };
        if dy.is_finite() {
            pose.root_offset.y += dy;
        }
    }

    /// How badly a placed pose sits on its contacts, whatever its pitch:
    /// soles not flat, contacts above their surface, a hanging body not plumb.
    fn tilt_cost(&self, body: &Body, pose: &Pose, hold: &[f32]) -> f32 {
        let mats = joint_mats(pose, body);
        let shift = self.anchor_shift(body, &mats, hold);
        let mut cost = 0.0;
        let mut grips = Vec::new();
        // Horizontal misses from the anchors, less the shift a translation takes away.
        let mut misses = Vec::new();
        // Lying, sitting or kneeling, the ankles lay the soles flat: only
        // how high the feet are counts; standing, the soles set the tilt,
        // and the hands on a surface follow by the IK.
        let trunk_down = self.trunk_down(hold);
        let standing = self.standing(hold);
        for (k, c) in self.contacts.iter().enumerate() {
            let w = hold.get(k).copied().unwrap_or(1.0);
            if w <= 0.0 {
                continue;
            }
            let pts = skin(body, &mats, &c.verts);
            if c.anchored && !matches!(c.surface, Surface::Strap(_)) && w >= 0.5 {
                let m = centroid(&pts);
                misses.push(c.anchor - Vec2::new(m.x, m.z));
            }
            match c.surface {
                Surface::Floor(_) if standing && c.site.starts_with("hand_") => {}
                Surface::Floor(h) if !c.rest_heights.is_empty() && !trunk_down => {
                    let e = pts
                        .iter()
                        .zip(&c.rest_heights)
                        .map(|(p, r)| (p.y - h - r).powi(2))
                        .sum::<f32>();
                    cost += w * e / pts.len() as f32;
                }
                Surface::Floor(h) => cost += w * (lowest(&pts) - h).powi(2),
                Surface::Bar(_) if w >= 0.5 => grips.push(centroid(&pts)),
                Surface::Bar(_) => {}
                Surface::Strap(k) => {
                    // Taut: the grip at the straps' length from the anchor,
                    // where the body stands once on its other contacts.
                    let g = centroid(&pts) + shift;
                    if let Some((a, len)) = self.strap_anchor(k, g) {
                        cost += w * (g.distance(a) - len).powi(2);
                    }
                }
            }
        }
        if !misses.is_empty() {
            let mean = misses.iter().copied().sum::<Vec2>() / misses.len() as f32;
            cost += misses.iter().map(|m| (*m - mean).length_squared()).sum::<f32>();
        }
        // Hanging free, the body swings until its centre of mass is under
        // the grip; with feet on the floor (a row under a low bar) the
        // contacts alone set the tilt.
        let on_floor = self
            .contacts
            .iter()
            .enumerate()
            .any(|(k, c)| matches!(c.surface, Surface::Floor(_)) && hold.get(k).copied().unwrap_or(1.0) >= HELD);
        let joints = pose.joint_positions(body);
        if !grips.is_empty() && !on_floor {
            let grip = centroid(&grips);
            let com = centre_of_mass(body, &joints);
            cost += (com.z - grip.z).powi(2);
        }
        // The centre of mass above the floor: a sole facing up is as flat
        // as one facing down.
        let com = centre_of_mass(body, &joints);
        cost += 10.0 * (0.05 - com.y).max(0.0).powi(2);
        cost
    }

    /// Whether a contact the IK cannot move (knees, seat, back, head,
    /// forearms) rests on a surface: then it sets the body's height, and
    /// the IK takes hands and feet to theirs.
    fn trunk_down(&self, hold: &[f32]) -> bool {
        self.contacts.iter().enumerate().any(|(k, c)| {
            c.limb.is_none() && matches!(c.surface, Surface::Floor(_)) && hold.get(k).copied().unwrap_or(1.0) >= HELD
        })
    }

    /// The horizontal move that takes the held contacts (straps aside) to
    /// their places, on average: where the body will stand.
    fn anchor_shift(&self, body: &Body, mats: &[Mat4], hold: &[f32]) -> Vec3 {
        let (sum, n) = self
            .contacts
            .iter()
            .enumerate()
            .filter(|(k, c)| {
                c.anchored && !matches!(c.surface, Surface::Strap(_)) && hold.get(*k).copied().unwrap_or(1.0) >= HELD
            })
            .fold((Vec2::ZERO, 0.0f32), |(s, n), (_, c)| {
                let m = centroid(&skin(body, mats, &c.verts));
                (s + c.anchor - Vec2::new(m.x, m.z), n + 1.0)
            });
        if n > 0.0 {
            let v = sum / n;
            Vec3::new(v.x, 0.0, v.y)
        } else {
            Vec3::ZERO
        }
    }

    /// Whether the soles stand flat on a surface, the trunk resting on none.
    fn standing(&self, hold: &[f32]) -> bool {
        !self.trunk_down(hold)
            && self.contacts.iter().enumerate().any(|(k, c)| {
                !c.rest_heights.is_empty()
                    && matches!(c.surface, Surface::Floor(_))
                    && hold.get(k).copied().unwrap_or(1.0) >= HELD
            })
    }

    /// The floor contacts the IK takes to their surfaces, not the body's
    /// height: hands and feet when the trunk rests, hands when standing.
    fn by_ik(&self, hold: &[f32]) -> Vec<bool> {
        let (trunk_down, standing) = (self.trunk_down(hold), self.standing(hold));
        self.contacts
            .iter()
            .map(|c| {
                matches!(c.surface, Surface::Floor(_))
                    && ((trunk_down && c.limb.is_some()) || (standing && c.site.starts_with("hand_")))
            })
            .collect()
    }

    /// The pitch the contacts call for, and the pose turned and lifted to it.
    fn orient(&self, body: &Body, rig: &Rig, table: &Table, hold: &[f32]) -> (Table, Pose) {
        let mut table = table.clone();
        let Some(bj) = rig.joint_index("body").filter(|_| !self.contacts.is_empty()) else {
            let pose = rig.pose_table(body, &table);
            return (table, pose);
        };
        let eval = |pitch: f32, table: &mut Table| {
            table[bj][0] = pitch;
            let mut pose = rig.pose_table(body, table);
            self.vertical(body, &mut pose, hold);
            (self.tilt_cost(body, &pose, hold), pose)
        };
        let written = table[bj][0];
        // Every 5° within 90° of the written pitch, then each of the best
        // local minima refined by golden section: the lowest wins, a degree
        // away from the written pitch costing as much as a square millimetre
        // of miss, so that of those about as low (a strap's length is met at
        // two pitches, contacts that fix nothing at all) the nearest wins,
        // and a far one only when it fits much better (not a body turned
        // face down because an ankle changed).
        let score = |p: f32, cost: f32| cost + PITCH_COST * (p - written).powi(2);
        let coarse: Vec<(f32, f32)> = (-18..=18)
            .map(|k| {
                let p = written + k as f32 * 5.0;
                (p, eval(p, &mut table).0)
            })
            .collect();
        let n = coarse.len();
        let mut minima: Vec<usize> = (0..n)
            .filter(|&i| {
                (i == 0 || coarse[i].1 <= coarse[i - 1].1 + 1e-7)
                    && (i == n - 1 || coarse[i].1 <= coarse[i + 1].1 + 1e-7)
            })
            .collect();
        minima.sort_by(|&a, &b| score(coarse[a].0, coarse[a].1).total_cmp(&score(coarse[b].0, coarse[b].1)));
        minima.truncate(3);
        let g = 0.618_034;
        let mut found: Vec<(f32, f32)> = Vec::new();
        for &i in &minima {
            let (mut lo, mut hi) = (coarse[i].0 - 5.0, coarse[i].0 + 5.0);
            for _ in 0..16 {
                let (a, b) = (hi - (hi - lo) * g, lo + (hi - lo) * g);
                let (fa, fb) = (eval(a, &mut table).0, eval(b, &mut table).0);
                if fa < fb - 1e-7 {
                    hi = b;
                } else if fb < fa - 1e-7 {
                    lo = a;
                } else {
                    // Level: toward the middle.
                    (lo, hi) = (a, b);
                }
            }
            let p = (lo + hi) * 0.5;
            found.push((p, eval(p, &mut table).0));
        }
        let pitch = found
            .iter()
            .min_by(|a, b| score(a.0, a.1).total_cmp(&score(b.0, b.1)))
            .map_or(written, |f| f.0);
        let (_, pose) = eval(pitch, &mut table);
        (table, pose)
    }

    /// Debugging aid: the tilt cost and each contact's lowest height at a pitch.
    #[doc(hidden)]
    pub fn debug_pitch(&self, body: &Body, rig: &Rig, table: &Table, pitch: f32) -> (f32, Vec<(String, f32, f32)>) {
        let mut t = table.clone();
        if let Some(bj) = rig.joint_index("body") {
            t[bj][0] = pitch;
        }
        let mut pose = rig.pose_table(body, &t);
        let all = vec![1.0; self.contacts.len()];
        self.vertical(body, &mut pose, &all);
        let cost = self.tilt_cost(body, &pose, &all);
        let mats = joint_mats(&pose, body);
        let rows = self
            .contacts
            .iter()
            .map(|c| {
                let pts = skin(body, &mats, &c.verts);
                let m = centroid(&pts);
                (c.site.clone(), lowest(&pts), (c.anchor - Vec2::new(m.x, m.z)).length())
            })
            .collect();
        (cost, rows)
    }

    /// How far each contact is from where it must be.
    fn residuals(&self, body: &Body, pose: &Pose) -> Vec<Vec3> {
        let mats = joint_mats(pose, body);
        self.contacts
            .iter()
            .map(|c| {
                let pts = skin(body, &mats, &c.verts);
                let m = centroid(&pts);
                let y = match c.surface {
                    Surface::Floor(h) => h - lowest(&pts),
                    Surface::Bar(h) => h - m.y,
                    Surface::Strap(k) => {
                        // To the nearest point at the straps' length.
                        return match self.strap_anchor(k, m) {
                            Some((a, len)) => a + (m - a).normalize_or(Vec3::NEG_Y) * len - m,
                            None => Vec3::ZERO,
                        };
                    }
                };
                if c.anchored {
                    Vec3::new(c.anchor.x - m.x, y, c.anchor.y - m.z)
                } else {
                    Vec3::new(0.0, y, 0.0)
                }
            })
            .collect()
    }

    /// Places a pose on all its contacts: a translation, then two-bone IK
    /// on the limbs it leaves off their surface.
    pub fn place(&self, body: &Body, rig: &Rig, table: &Table) -> Placement {
        self.place_with(body, rig, table, &vec![1.0; self.contacts.len()])
    }

    /// Places a pose on its contacts, each as firmly as `hold` says: 1 on
    /// its surface, 0 free (lifted), between them part of the way.
    pub fn place_with(&self, body: &Body, rig: &Rig, table: &Table, hold: &[f32]) -> Placement {
        let w = |k: usize| hold.get(k).copied().unwrap_or(1.0);
        let trunk_down = self.trunk_down(hold);
        let (table, mut pose) = self.orient(body, rig, table, hold);
        let table = &table;
        let mut out = Placement {
            body_pitch: rig.joint_index("body").map(|b| round1(table[b][0])).unwrap_or(0.0),
            ..Default::default()
        };
        let mut touched = Vec::new();
        if !self.contacts.is_empty() {
            // The straps do not set where the body stands, unless it hangs
            // in them alone.
            let fixed: Vec<bool> = self
                .contacts
                .iter()
                .map(|c| !matches!(c.surface, Surface::Strap(_)))
                .collect();
            let all = !fixed.iter().enumerate().any(|(k, f)| *f && w(k) > 0.0);
            // The IK takes hands and feet to their places; knees, seat,
            // back and head only the body's shift can: theirs come first.
            let stiff: Vec<bool> = self
                .contacts
                .iter()
                .enumerate()
                .map(|(k, c)| c.limb.is_none() && fixed[k] && w(k) >= HELD && c.anchored)
                .collect();
            let only_stiff = stiff.iter().any(|s| *s) && self.contacts.iter().any(|c| c.limb.is_some());
            // Standing, a hand on a surface follows by the IK: the feet
            // place the body.
            let by_ik = self.by_ik(hold);
            let feet_lead = !only_stiff
                && by_ik.iter().any(|b| *b)
                && fixed.iter().enumerate().any(|(k, f)| *f && !by_ik[k] && w(k) >= HELD);
            // A contact not placed yet (it takes its place in this pose)
            // goes where the others put the body; when those that would
            // lead are all new, the placed ones lead.
            let normal = |k: usize| (!only_stiff || stiff[k]) && (!feet_lead || !by_ik[k]);
            let placed_lead = (0..self.contacts.len())
                .any(|k| (fixed[k] || all) && w(k) > 0.0 && normal(k) && self.contacts[k].anchored);
            let lead = |k: usize| self.contacts[k].anchored && (normal(k) || !placed_lead);
            let shift_by_mean = |pose: &mut Pose| {
                let r = self.residuals(body, pose);
                let (sum, n) = r
                    .iter()
                    .zip(&fixed)
                    .enumerate()
                    .filter(|(k, (_, f))| (**f || all) && w(*k) > 0.0 && lead(*k))
                    .fold((Vec2::ZERO, 0.0f32), |(s, n), (k, (v, _))| {
                        (s + Vec2::new(v.x, v.z) * w(k), n + w(k))
                    });
                if n > 0.0 {
                    let shift = sum / n;
                    pose.root_offset += Vec3::new(shift.x, 0.0, shift.y);
                }
            };
            shift_by_mean(&mut pose);
            for (k, (c, v)) in self.contacts.iter().zip(self.residuals(body, &pose)).enumerate() {
                if w(k) >= HELD {
                    out.contacts_cm.insert(c.site.clone(), round1(v.length() * 100.0));
                }
            }
            // A limb that cannot reach (a straight leg) leaves its share of the
            // miss; shifting again and bending the others takes it away.
            for round in 0..IK_ROUNDS {
                if round > 0 {
                    shift_by_mean(&mut pose);
                }
                // A contact letting go is pulled once, only part of the way,
                // and not laid flat.
                let r = self
                    .residuals(body, &pose)
                    .into_iter()
                    .enumerate()
                    .map(|(k, v)| v * w(k));
                let world = world_rotations(&pose, body);
                let todo: Vec<(&Contact, Vec3, Option<Vec3>)> = self
                    .contacts
                    .iter()
                    .zip(r)
                    .enumerate()
                    .filter(|(k, _)| w(*k) >= HELD || (round == 0 && w(*k) > 0.0))
                    .map(|(k, (c, v))| {
                        // Standing, the tilt lays the soles: the ankle
                        // would roll a foot it cannot be written to roll.
                        let lay = w(k) >= HELD && (c.rest_heights.is_empty() || trunk_down);
                        (c, v, c.flat.filter(|_| lay))
                    })
                    .filter(|(c, v, flat)| {
                        let tilted = match (&c.limb, flat) {
                            (Some(l), Some(n)) => flat_error(rig, &world, l.end, *n) > FLAT_TOLERANCE,
                            _ => false,
                        };
                        c.limb.is_some() && (v.length() > CONTACT_TOLERANCE * 0.5 || tilted)
                    })
                    .collect();
                if todo.is_empty() {
                    break;
                }
                for (c, v, flat) in todo {
                    let Some(limb) = &c.limb else { continue };
                    let (hinge_deg, turn_deg, end_deg) = two_bone(body, rig, &mut pose, table, limb, v, flat);
                    let end = (0..rig.joints.len()).find(|&j| rig.joint_bone(j) == limb.end);
                    for (j, d) in [
                        (Some(limb.hinge), hinge_deg),
                        (Some(limb.upper), turn_deg),
                        (end, end_deg),
                    ] {
                        if let Some(j) = j.filter(|_| d != 0.0) {
                            *out.ik_degrees.entry(rig.joints[j].name.to_string()).or_default() += d;
                        }
                    }
                    touched.push(limb.clone());
                }
            }
        }
        touched.extend(self.rest_hands(body, rig, table, &mut pose, &mut out));
        touched.extend(self.keep_apart(body, rig, table, &mut pose, &mut out));
        if !touched.is_empty() {
            let world = world_rotations(&pose, body);
            touched.sort_by_key(|l| l.upper);
            touched.dedup_by_key(|l| l.upper);
            for limb in &touched {
                let tail = tail_joints(body, rig, limb);
                let mut found: Vec<(usize, Vec<f32>)> = Vec::new();
                for j in [limb.upper, limb.hinge] {
                    if let Some(a) = rig.angles_of(body, &world, j, Some(&table[j])) {
                        found.push((j, a.to_vec()));
                    }
                }
                let near: Vec<f32> = tail
                    .iter()
                    .flat_map(|&j| table[j][..rig.joints[j].dofs.len()].to_vec())
                    .collect();
                if let Some(a) = rig.angles_of_chain(body, &world, &tail, Some(&near)) {
                    let mut it = a.into_iter();
                    for &j in &tail {
                        found.push((j, it.by_ref().take(rig.joints[j].dofs.len()).collect()));
                    }
                }
                for (j, angles) in found {
                    let joint = &rig.joints[j];
                    // What to write: inside the joint's ranges, coupled ones too.
                    let mut row = table[j];
                    for (k, a) in angles.iter().enumerate().take(joint.dofs.len()) {
                        row[k] = a.round();
                    }
                    rig.clamp(j, &mut row);
                    for a in row.iter_mut() {
                        *a = a.trunc();
                    }
                    let changed: BTreeMap<String, f32> = joint
                        .dofs
                        .iter()
                        .enumerate()
                        .filter(|(k, _)| (row[*k] - table[j][*k]).abs() >= 1.0)
                        .map(|(k, d)| (d.dof.name().to_string(), row[k]))
                        .collect();
                    if !changed.is_empty() {
                        out.suggest.insert(joint.name.to_string(), changed);
                    }
                }
            }
        }
        for d in out.ik_degrees.values_mut() {
            *d = round1(*d);
        }
        out.ik_degrees.retain(|_, d| d.abs() >= 0.1);
        for (k, (c, v)) in self.contacts.iter().zip(self.residuals(body, &pose)).enumerate() {
            if w(k) >= HELD && v.length() > CONTACT_TOLERANCE {
                out.unresolved_cm.insert(c.site.clone(), round1(v.length() * 100.0));
            }
        }
        out.pose = Some(pose);
        out
    }

    /// Rests the hands on their places of the body. Each round turns the
    /// hand so the palm faces the skin and the fingers lie the place's way,
    /// as far as the forearm's turn and the wrist's cone go, then moves the
    /// palm onto the skin (two-bone IK); last, the arm swings about its
    /// shoulder–wrist line to put the elbow on the side the place wants.
    /// Returns the limbs it moved.
    fn rest_hands(&self, body: &Body, rig: &Rig, table: &Table, pose: &mut Pose, out: &mut Placement) -> Vec<Limb> {
        let mut moved = Vec::new();
        let skinned = self.collider.skin(body, pose);
        for h in &self.holds {
            let key = format!("{} on {}", h.site, h.target);
            // A forearm that goes into the body lifts the wrist off the
            // skin, the hand resting more on the fingers: the least tilt that
            // takes it out with the palm on its place and the shoulder in its
            // range, or the one that comes nearest.
            let arm = self.arms.iter().find(|a| a.limb.upper == h.limb.upper);
            let start = pose.clone();
            let mut best: Option<(f32, Pose)> = None;
            for tilt in HOLD_TILTS {
                let mut p = start.clone();
                self.settle(body, rig, table, &mut p, h, tilt);
                let inside = arm.map_or(0.0, |a| {
                    self.collider
                        .depth(body, &joint_mats(&p, body), &skinned, a.forearm, &[])
                        .map_or(0.0, |hit| hit.depth)
                });
                let miss = self.hold_miss(body, &p, h, 0.0).length();
                let strain = arm.map_or(0.0, |a| self.shoulder_strain(body, rig, table, &p, a));
                let done = inside <= INSIDE_TOLERANCE && miss <= CONTACT_TOLERANCE && strain <= 1.0;
                let cost = 10.0 * (inside + miss) + 3.0 * (strain - STRAIN_WARN).max(0.0) + 0.002 * tilt;
                // More tilt that does no better will not: stop there.
                let worse = best.as_ref().is_some_and(|(c, _)| cost >= *c);
                if !worse {
                    best = Some((cost, p));
                }
                if done || worse {
                    break;
                }
            }
            if let Some((_, p)) = best {
                *pose = p;
            }
            // How far the palm stays from its place, as for the floor.
            let left = self.hold_miss(body, pose, h, 0.0).length();
            out.contacts_cm.insert(key.clone(), round1(left * 100.0));
            if left > CONTACT_TOLERANCE * 1.5 {
                out.unresolved_cm.insert(key, round1(left * 100.0));
            }
            moved.push(h.limb.clone());
        }
        moved
    }

    /// The place of a hold in the pose: the point, the skin's normal, the
    /// way the fingers lie and the elbow's side, world space.
    fn hold_place(&self, body: &Body, pose: &Pose, h: &Hold) -> (Vec3, Vec3, Vec3, Vec3) {
        let m = pose.world(body)[h.bone];
        (
            m.transform_point3(h.point),
            m.transform_vector3(h.normal).normalize_or_zero(),
            m.transform_vector3(h.lie).normalize_or_zero(),
            m.transform_vector3(h.elbow).normalize_or_zero(),
        )
    }

    /// How far the palm is from its place: its centre to the point, out of
    /// the skin by the gap and by `lift` (a tilted hand's centre stands off).
    fn hold_miss(&self, body: &Body, pose: &Pose, h: &Hold, lift: f32) -> Vec3 {
        let (p, n, _, _) = self.hold_place(body, pose, h);
        let c = centroid(&skin(body, &joint_mats(pose, body), &h.palm));
        p + n * (HOLD_GAP + lift) - c
    }

    /// One hold's rounds, the hand tilted `tilt` degrees with the wrist off
    /// the skin: turn the hand (within the forearm's turn and the wrist's
    /// cone), move the palm there (two-bone), turn it again (the two-bone
    /// keeps the hand's turn in the world by the wrist alone); the first
    /// round also swings the elbow to the place's side.
    fn settle(&self, body: &Body, rig: &Rig, table: &Table, pose: &mut Pose, h: &Hold, tilt: f32) {
        let frame = |n: Vec3, f: Vec3| {
            let f = (f - n * f.dot(n)).normalize_or_zero();
            Mat3::from_cols(n, f, n.cross(f))
        };
        let aim = |pose: &mut Pose| {
            let (_, n, lie, _) = self.hold_place(body, pose, h);
            let rw = world_rotations(pose, body)[h.limb.end];
            let (now_n, now_f) = (rw * h.palm_normal, rw * h.fingers);
            let lie = lie - n * lie.dot(n);
            let lie = if lie.length() < 1e-3 { now_f } else { lie.normalize() };
            let lift = Quat::from_axis_angle(n.cross(lie).normalize_or_zero(), tilt.to_radians());
            let turn = Quat::from_mat3(&(frame(lift * -n, lift * lie) * frame(now_n, now_f).transpose())).normalize();
            turn_end(body, rig, table, pose, &h.limb, turn * rw);
        };
        // How far the palm's lowest point is below its centre, along the
        // skin's normal: a tilted hand's centre stands off by that.
        let lift = |pose: &Pose| {
            if tilt == 0.0 {
                return 0.0;
            }
            let (_, n, _, _) = self.hold_place(body, pose, h);
            let pts = skin(body, &joint_mats(pose, body), &h.palm);
            let c = centroid(&pts);
            pts.iter().map(|v| (c - *v).dot(n)).fold(0.0, f32::max)
        };
        for round in 0..HOLD_ROUNDS {
            aim(pose);
            let r = self.hold_miss(body, pose, h, lift(pose));
            if round > 0 && r.length() < 0.002 {
                break;
            }
            two_bone(body, rig, pose, table, &h.limb, r, None);
            if round == 0 {
                // The elbow to its side: the turn about the shoulder–wrist
                // line that brings it nearest the place's pole.
                let (_, _, _, pole) = self.hold_place(body, pose, h);
                let p = pose.joint_positions(body);
                let (a, e, w) = (
                    p[rig.joint_bone(h.limb.upper)],
                    p[rig.joint_bone(h.limb.hinge)],
                    p[h.limb.end],
                );
                let axis = (w - a).normalize_or_zero();
                let flat = |v: Vec3| (v - axis * v.dot(axis)).normalize_or_zero();
                let (from, to) = (flat(e - a), flat(pole));
                if from != Vec3::ZERO && to != Vec3::ZERO {
                    let deg = from.cross(to).dot(axis).atan2(from.dot(to)).to_degrees();
                    swivel(body, rig, table, pose, &h.limb, deg);
                }
            }
            aim(pose);
        }
    }

    /// Keeps the hands and the forearms out of the trunk, the thighs and
    /// the head. A hand the angles put inside comes out along the skin's
    /// normal, to the skin (two-bone IK, its orientation kept); a forearm
    /// inside, or a shoulder the IK turned past its range, swings the arm
    /// about the line from the shoulder to the wrist, the wrist staying put,
    /// toward the middle of the shoulder's range. A hand held by the floor or
    /// a bar only swings. Returns the limbs it moved.
    fn keep_apart(&self, body: &Body, rig: &Rig, table: &Table, pose: &mut Pose, out: &mut Placement) -> Vec<Limb> {
        let mut moved = Vec::new();
        let skinned = self.collider.skin(body, pose);
        let name = |part: usize, hit: &Hit| {
            format!(
                "{} in {}",
                self.collider.parts[part].name, self.collider.regions[hit.region].name
            )
        };
        for arm in &self.arms {
            let depths = |pose: &Pose| {
                let mats = joint_mats(pose, body);
                (
                    self.collider.depth(body, &mats, &skinned, arm.hand, &arm.rests_on),
                    self.collider.depth(body, &mats, &skinned, arm.forearm, &[]),
                )
            };
            let (h, f) = depths(pose);
            for (part, hit) in [(arm.hand, h), (arm.forearm, f)] {
                if let Some(hit) = hit.filter(|x| x.depth > INSIDE_TOLERANCE) {
                    out.inside_cm.insert(name(part, &hit), round1(hit.depth * 100.0));
                }
            }
            let inside = |h: Option<Hit>| h.map_or(0.0, |x| x.depth);
            let strained = self.shoulder_strain(body, rig, table, pose, arm) > 1.0;
            if inside(h) <= INSIDE_TOLERANCE && inside(f) <= INSIDE_TOLERANCE && !strained {
                continue;
            }
            for _ in 0..APART_ROUNDS {
                let (h, f) = depths(pose);
                let (hd, fd) = (inside(h), inside(f));
                let strained = self.shoulder_strain(body, rig, table, pose, arm) > 1.0;
                if hd <= INSIDE_TOLERANCE * 0.5 && fd <= INSIDE_TOLERANCE * 0.5 && !strained {
                    break;
                }
                if fd > hd || arm.held || hd <= INSIDE_TOLERANCE * 0.5 {
                    if !self.swing(body, rig, table, pose, arm, &skinned) {
                        break;
                    }
                } else if let Some(hit) = h {
                    two_bone(
                        body,
                        rig,
                        pose,
                        table,
                        &arm.limb,
                        hit.out * (hit.depth + APART_MARGIN),
                        None,
                    );
                }
            }
            // Whatever the rounds left, the shoulder ends inside its range.
            for _ in 0..2 {
                if self.shoulder_strain(body, rig, table, pose, arm) <= 1.0
                    || !self.swing(body, rig, table, pose, arm, &skinned)
                {
                    break;
                }
            }
            moved.push(arm.limb.clone());
            let (h, f) = depths(pose);
            for (part, hit) in [(arm.hand, h), (arm.forearm, f)] {
                if let Some(hit) = hit.filter(|x| x.depth > INSIDE_TOLERANCE) {
                    out.still_inside_cm.insert(name(part, &hit), round1(hit.depth * 100.0));
                }
            }
        }
        moved
    }

    /// How far into its coupled range an arm's shoulder is ([`Rig::strain`]).
    fn shoulder_strain(&self, body: &Body, rig: &Rig, table: &Table, pose: &Pose, arm: &Arm) -> f32 {
        let world = world_rotations(pose, body);
        let j = arm.limb.upper;
        rig.angles_of(body, &world, j, Some(&table[j]))
            .and_then(|row| rig.strain(j, &row))
            .unwrap_or(0.0)
    }

    /// Swings an arm about its shoulder–wrist line to the turn that takes
    /// the hand and the forearm out of the body and keeps the shoulder in
    /// its range, nearest its middle and the turn the angles give. False
    /// when no turn does better.
    fn swing(&self, body: &Body, rig: &Rig, table: &Table, pose: &mut Pose, arm: &Arm, skinned: &Skinned) -> bool {
        let cost = |pose: &Pose, deg: f32| {
            let mats = joint_mats(pose, body);
            let d = |part, skip| {
                self.collider
                    .depth(body, &mats, skinned, part, skip)
                    .map_or(0.0, |h| h.depth)
            };
            let s = self.shoulder_strain(body, rig, table, pose, arm);
            10.0 * (d(arm.hand, &arm.rests_on) + d(arm.forearm, &[]))
                + 0.5 * (s - 1.0).max(0.0)
                + 0.01 * s * s
                + 0.0002 * deg.abs()
        };
        let now = cost(pose, 0.0);
        let mut best = (now, 0.0f32);
        let try_at = |deg: f32, best: &mut (f32, f32)| {
            let mut p = pose.clone();
            swivel(body, rig, table, &mut p, &arm.limb, deg);
            let c = cost(&p, deg);
            if c < best.0 - 1e-5 {
                *best = (c, deg);
            }
        };
        // Every 20° up to 90° each way, then nearer the best: 10°, 5°.
        for k in [20.0, 40.0, 60.0, 80.0] {
            for sign in [1.0, -1.0] {
                try_at(sign * k, &mut best);
            }
        }
        for step in [10.0, 5.0] {
            let mid = best.1;
            for k in [-step, step] {
                if (mid + k).abs() <= 90.0 {
                    try_at(mid + k, &mut best);
                }
            }
        }
        if best.1 == 0.0 {
            return false;
        }
        swivel(body, rig, table, pose, &arm.limb, best.1);
        true
    }

    /// Checks every pose and the moments between them; the report an author reads.
    pub fn check(&self, body: &Body, rig: &Rig) -> (BTreeMap<String, PoseCheck>, Vec<Issue>, Estimates) {
        let mut issues = Vec::new();
        let mut poses = BTreeMap::new();
        let mut estimates = Estimates {
            poses: BTreeMap::new(),
            mids: vec![None; self.phases.len()],
        };
        // Contacts already reported in a pose are not reported again half way.
        let mut reported = std::collections::BTreeSet::new();
        let used: Vec<usize> = {
            let mut u: Vec<usize> = self.phases.iter().flat_map(|p| [p.from, p.to]).collect();
            u.sort();
            u.dedup();
            u
        };
        for &i in &used {
            let name = &self.pose_names[i];
            let placement = self.place_pose(body, rig, i);
            let pose = placement.pose.as_ref().unwrap();
            let mut check = self.pose_check(body, rig, pose, placement.clone(), &self.hold_of(i));
            let gear = self.gear_at(body, pose);
            let estimate = self.estimate_with(body, rig, pose, &gear);
            check.equipment = self.gear_states(body, pose, &gear, &estimate);
            // On straps the body is not judged by the floor's outline: the
            // straps only pull, toward their anchor.
            let on_straps = self.contacts.iter().any(|c| matches!(c.surface, Surface::Strap(_)));
            let on_bar = self.contacts.iter().any(|c| matches!(c.surface, Surface::Bar(_)));
            if on_straps && !on_bar && check.balance_cm.is_none() && estimate.unbalanced > 0.02 {
                warn(
                    &mut issues,
                    format!("poses.{name}"),
                    format!(
                        "the centre of mass is {:.0} cm past what the supports hold: the straps only pull, the body would fall toward their anchor; shorter straps (`length`) or a lower anchor (`height`) keep it leaning back",
                        estimate.unbalanced * 100.0
                    ),
                );
            }
            for (id, (_, stretch)) in &gear.bands {
                if *stretch > equipment::BAND_STRETCH_WARN {
                    warn(
                        &mut issues,
                        format!("poses.{name}"),
                        format!(
                            "`{id}` is stretched {:.0}%: bands are made for about 200%; give it a longer `rest` or the anchor nearer",
                            (stretch - 1.0) * 100.0
                        ),
                    );
                }
            }
            for (id, cm) in &gear.apart {
                warn(
                    &mut issues,
                    format!("poses.{name}"),
                    format!(
                        "the hands on `{id}` are {cm} cm apart: two hands hold one weight at most {:.0} cm apart",
                        equipment::TWO_HANDS * 100.0
                    ),
                );
            }
            check.load = estimate
                .demands
                .iter()
                .filter(|(_, d)| *d >= LOAD_SHOWN)
                .cloned()
                .collect();
            estimates.poses.insert(i, estimate);
            for (site, cm) in &check.placement.unresolved_cm {
                reported.insert(site.clone());
                warn(
                    &mut issues,
                    format!("poses.{name}"),
                    if site.contains(" on ") {
                        format!("{site}: the palm stays {cm} cm from its place, the arm does not reach it from here")
                    } else {
                        format!("{site} stays {cm} cm from its surface: the angles do not fit the contacts")
                    },
                );
            }
            for (j, angles) in &check.placement.suggest {
                let Some(joint) = rig.joint(j) else { continue };
                for d in &joint.dofs {
                    if let Some(v) = angles
                        .get(d.dof.name())
                        .filter(|v| **v < d.min - 1.0 || **v > d.max + 1.0)
                    {
                        warn(
                            &mut issues,
                            format!("poses.{name}.{j}.{}", d.dof.name()),
                            format!(
                                "the contacts need {v}°, outside {}..{}: the limb cannot reach them this way; change the other angles",
                                d.min, d.max
                            ),
                        );
                    }
                }
            }
            for (j, deg) in &check.placement.ik_degrees {
                if self.own_body && deg.abs() >= 10.0 {
                    let hint = match check.placement.suggest.get(j) {
                        Some(s) => {
                            let parts: Vec<String> = s.iter().map(|(d, v)| format!("{d}: {v}")).collect();
                            format!("; the IK's angles: {{{}}}", parts.join(", "))
                        }
                        None => String::new(),
                    };
                    warn(
                        &mut issues,
                        format!("poses.{name}.{j}"),
                        format!("the contacts move it by {deg}°: write angles closer to it{hint}"),
                    );
                }
            }
            for (what, cm) in &check.placement.inside_cm {
                let (part, region) = what.split_once(" in ").unwrap_or((what, ""));
                let side = part.rsplit('_').next().unwrap_or("");
                // An arm whose hand rests on the body: the IK gives all its
                // angles, the written ones do not count.
                let hold = self.holds.iter().find(|h| h.site == format!("hand_{side}"));
                if let Some(still) = check.placement.still_inside_cm.get(what) {
                    let why = match hold {
                        Some(h) => format!("the arm does not reach {} without it; another place may", h.target),
                        None => "change the angles".to_string(),
                    };
                    warn(
                        &mut issues,
                        format!("poses.{name}"),
                        format!("{part} goes {cm} cm into the {region} and stays {still} cm inside: {why}"),
                    );
                    continue;
                }
                if hold.is_some() {
                    continue;
                }
                let angles: Vec<String> = ["shoulder", "elbow"]
                    .iter()
                    .filter_map(|j| {
                        let joint = format!("{j}_{side}");
                        let s = check.placement.suggest.get(&joint)?;
                        let parts: Vec<String> = s.iter().map(|(d, v)| format!("{d}: {v}")).collect();
                        Some(format!("{joint}: {{{}}}", parts.join(", ")))
                    })
                    .collect();
                let hint = if angles.is_empty() {
                    String::new()
                } else {
                    format!("; the IK's angles: {}", angles.join(", "))
                };
                warn(
                    &mut issues,
                    format!("poses.{name}"),
                    format!(
                        "{part} goes {cm} cm into the {region} as written: the IK keeps it on the skin{hint}{}",
                        if part.starts_with("hand_") {
                            format!("; to rest it on the body, a contact: {{{part}: hip_{side}}} (or another place)")
                        } else {
                            String::new()
                        }
                    ),
                );
            }
            if let Some(b) = check.balance_cm {
                if b < -2.0 {
                    warn(
                        &mut issues,
                        format!("poses.{name}"),
                        format!(
                            "the centre of mass is {:.0} cm outside the support: the body would fall{}",
                            -b,
                            off_floor_note(&check.not_touching)
                        ),
                    );
                }
            }
            if let Some((part, cm)) = &check.lowest {
                if *cm < -1.0 {
                    warn(
                        &mut issues,
                        format!("poses.{name}"),
                        format!("{part} goes {:.0} cm under the floor", -cm),
                    );
                }
            }
            poses.insert(name.clone(), check);
        }
        // Between poses: the middle of every movement.
        for (k, p) in self.phases.iter().enumerate() {
            if p.from == p.to {
                continue;
            }
            let mid = p.start + p.seconds * 0.5;
            let (table, _, _) = self.table_at(mid);
            let hold = self.hold_at(mid);
            let placement = self.place_with(body, rig, &table, &hold);
            let pose = placement.pose.clone().unwrap();
            estimates.mids[k] = Some(self.estimate(body, rig, &pose));
            let check = self.pose_check(body, rig, &pose, placement, &hold);
            let at = format!("phases[{k}]");
            for (site, cm) in &check.placement.unresolved_cm {
                if !reported.contains(site) {
                    warn(
                        &mut issues,
                        &at,
                        format!("half way {site} stays {cm} cm from its surface"),
                    );
                }
            }
            if let Some(b) = check.balance_cm.filter(|b| *b < -2.0) {
                warn(
                    &mut issues,
                    &at,
                    format!(
                        "half way the centre of mass is {:.0} cm outside the support{}",
                        -b,
                        off_floor_note(&check.not_touching)
                    ),
                );
            }
            if let Some((part, cm)) = check.lowest.as_ref().filter(|(_, cm)| *cm < -1.0) {
                warn(
                    &mut issues,
                    &at,
                    format!("half way {part} goes {:.0} cm under the floor", -cm),
                );
            }
        }
        (poses, issues, estimates)
    }

    fn pose_check(&self, body: &Body, rig: &Rig, pose: &Pose, placement: Placement, hold: &[f32]) -> PoseCheck {
        let mats = joint_mats(pose, body);
        let world = pose.joint_positions(body);
        // The contacts the pose keeps (a lifted one is not a support). Half
        // way between a pose that holds a contact and one that lifts it the
        // weight is shifting: no balance to judge.
        let kept: Vec<&Contact> = self
            .contacts
            .iter()
            .enumerate()
            .filter(|(k, _)| hold.get(*k).copied().unwrap_or(1.0) >= HELD)
            .map(|(_, c)| c)
            .collect();
        let shifting = hold.iter().any(|w| *w > 0.0 && *w < HELD);
        let floors: Vec<&Contact> = kept
            .iter()
            .copied()
            .filter(|c| matches!(c.surface, Surface::Floor(_)))
            .collect();
        let hanging = kept
            .iter()
            .any(|c| matches!(c.surface, Surface::Bar(_) | Surface::Strap(_)));

        let mut not_touching = Vec::new();
        let balance_cm = (!floors.is_empty() && !hanging && !shifting).then(|| {
            let mut support = Vec::new();
            for c in &floors {
                let Surface::Floor(h) = c.surface else { continue };
                let before = support.len();
                // A trunk resting on a surface settles onto it: its points
                // a little above it bear too, a small roll away (a back on
                // a bench, its shoulders lifted as the feet reach the floor).
                let near = if c.limb.is_none() { 2.0 * c.touch() } else { c.touch() };
                for p in skin(body, &mats, &c.verts) {
                    if p.y <= h + near {
                        support.push(Vec2::new(p.x, p.z));
                    }
                }
                if support.len() == before {
                    not_touching.push(c.site.clone());
                }
            }
            // The centre of mass, moved by the weights held and the bands.
            let com = centre_of_mass(body, &world);
            let mut loads = vec![(com, Vec3::new(0.0, -9.81, 0.0))];
            loads.extend(self.gear_at(body, pose).externals.iter().map(|e| (e.point, e.force)));
            let c = crate::load::load_centre(&loads, 0.0);
            round1(signed_distance(&hull(support), c) * 100.0)
        });

        // The lowest point of the body outside the contact sites.
        let floor = floors
            .iter()
            .map(|c| if let Surface::Floor(h) = c.surface { h } else { 0.0 })
            .fold(0.0, f32::min);
        let mut in_contact = vec![false; body.vertices.len()];
        for c in &self.contacts {
            for &v in &c.area {
                in_contact[v as usize] = true;
            }
        }
        let (mut low, mut low_v) = (f32::MAX, 0usize);
        for (i, v) in body.vertices.iter().enumerate() {
            if in_contact[i] || i % 3 != 0 {
                continue;
            }
            let p = v.skinned(&mats);
            if p.y < low {
                (low, low_v) = (p.y, i);
            }
        }
        let lowest = (!floors.is_empty() || !hanging).then(|| {
            let bone = body.vertices[low_v].dominant_bone();
            (part_name(&body.bones[bone].name), round1((low - floor) * 100.0))
        });

        // Clearances of the big parts, when there is a floor.
        let mut clearance_cm = BTreeMap::new();
        if !floors.is_empty() {
            let region = |name: &str| -> Option<&'static str> {
                if name.starts_with("spine") || name.starts_with("clavicle") || name.starts_with("breast") {
                    Some("trunk")
                } else if name.starts_with("pelvis") || name == "root" {
                    Some("pelvis")
                } else if name == "head"
                    || name.starts_with("neck")
                    || name.starts_with("eye")
                    || name.starts_with("jaw")
                {
                    Some("head")
                } else {
                    None
                }
            };
            let pinned: Vec<&str> = self
                .contacts
                .iter()
                .map(|c| match c.site.as_str() {
                    "back" => "trunk",
                    "seat" => "pelvis",
                    s => s,
                })
                .collect();
            let mut low: BTreeMap<&str, f32> = BTreeMap::new();
            for (i, v) in body.vertices.iter().enumerate() {
                if i % 3 != 0 {
                    continue;
                }
                let Some(r) = region(&body.bones[v.dominant_bone()].name) else {
                    continue;
                };
                if pinned.contains(&r) {
                    continue;
                }
                let y = v.skinned(&mats).y;
                let e = low.entry(r).or_insert(f32::MAX);
                *e = e.min(y);
            }
            for (r, y) in low {
                clearance_cm.insert(r.to_string(), round1((y - floor) * 100.0));
            }
        }

        // Upper arms against the trunk in the frontal plane.
        let mut arm_trunk_deg = BTreeMap::new();
        let j = |n: &str| body.bone(n).map(|b| world[b]);
        if let (Some(neck), Some(hl), Some(hr)) = (j("neck01"), j("upperleg01.L"), j("upperleg01.R")) {
            let down = ((hl + hr) * 0.5 - neck).normalize();
            let across = (hr - hl).normalize();
            let normal = down.cross(across).normalize();
            for (side, s) in [("l", ".L"), ("r", ".R")] {
                if let (Some(a), Some(b)) = (j(&format!("upperarm01{s}")), j(&format!("lowerarm01{s}"))) {
                    let arm = b - a;
                    let flat = arm - normal * arm.dot(normal);
                    // An arm pointing mostly forward or back has no such angle.
                    if flat.length() >= 0.5 * arm.length() {
                        let deg = flat.normalize().dot(down).clamp(-1.0, 1.0).acos().to_degrees();
                        arm_trunk_deg.insert(side.to_string(), deg.round());
                    }
                }
            }
        }
        let _ = rig;
        PoseCheck {
            placement,
            balance_cm,
            lowest,
            clearance_cm,
            arm_trunk_deg,
            not_touching,
            load: Vec::new(),
            equipment: BTreeMap::new(),
        }
    }

    /// What each band and the straps do in a pose: their pull, a band's
    /// stretch.
    fn gear_states(&self, body: &Body, pose: &Pose, gear: &GearAt, est: &Estimate) -> BTreeMap<String, GearState> {
        let mut out = BTreeMap::new();
        for (id, (kg, stretch)) in &gear.bands {
            out.insert(
                id.clone(),
                GearState {
                    kg: round1(*kg),
                    stretch_pct: Some(((stretch - 1.0) * 100.0).round()),
                },
            );
        }
        let kg_per = self.loads.mass / 9.81;
        for (s, f) in self.supports(body, pose).iter().zip(&est.pushes) {
            if let (Some(k), Some(_)) = (s.piece, s.along) {
                let e = out.entry(self.pieces[k].id.clone()).or_insert(GearState {
                    kg: 0.0,
                    stretch_pct: None,
                });
                e.kg = round1(e.kg + f.length() * kg_per);
            }
        }
        out
    }

    /// Peak activation of each muscle key over the repetition and in each
    /// phase, strongest first, those over 5% (a phase keeps its first
    /// eight): from the estimates of the poses and of the middle of each
    /// movement, or the written values.
    pub fn muscle_peaks(&self, estimates: &Estimates) -> (Peaks, Vec<Peaks>) {
        let mut overall: BTreeMap<String, f32> = BTreeMap::new();
        let mut by_phase = Vec::new();
        for (k, p) in self.phases.iter().enumerate() {
            let kind = p.kind.index();
            let samples: Vec<&Estimate> = [
                estimates.poses.get(&p.from),
                estimates.mids.get(k).and_then(|m| m.as_ref()),
                estimates.poses.get(&p.to),
            ]
            .into_iter()
            .flatten()
            .collect();
            let mut peaks: BTreeMap<String, f32> = BTreeMap::new();
            for m in catalog::muscles() {
                let id = m.id as usize;
                let v = if self.written[id] {
                    let effort = if self.steady[id] {
                        1.0
                    } else {
                        self.efforts[p.from].max(self.efforts[p.to])
                    };
                    self.activation[kind][id] * effort
                } else {
                    samples
                        .iter()
                        .map(|e| e.activations.get(id).copied().unwrap_or(0.0))
                        .fold(0.0, f32::max)
                        * KIND_SCALE[kind]
                };
                let v = (v.min(1.0) * 100.0).round() / 100.0;
                if v >= LOAD_SHOWN {
                    let e = peaks.entry(m.key.clone()).or_default();
                    *e = e.max(v);
                }
            }
            for (key, v) in &peaks {
                let e = overall.entry(key.clone()).or_default();
                *e = e.max(*v);
            }
            let mut list: Vec<(String, f32)> = peaks.into_iter().collect();
            list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            list.truncate(8);
            by_phase.push(list);
        }
        let mut v: Vec<(String, f32)> = overall.into_iter().collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        (v, by_phase)
    }
}

/// Validates an exercise end to end: parse problems, then compile, then checks.
pub fn validate(ex: &Exercise, body: &Body, rig: &Rig) -> (Report, Option<Motion>) {
    validate_on(ex, body, rig, true)
}

/// [`validate`] on a body that may not be the exercise's own (`own_body`
/// false: another preset or a person's build), which leaves out the notes
/// for the author on angles the IK moves.
pub fn validate_on(ex: &Exercise, body: &Body, rig: &Rig, own_body: bool) -> (Report, Option<Motion>) {
    let (mut motion, mut issues) = Motion::compile(ex, body, rig);
    if let Some(m) = &mut motion {
        m.own_body = own_body;
    }
    let mut report = Report {
        ok: false,
        errors: Vec::new(),
        warnings: Vec::new(),
        rep_seconds: None,
        reps: None,
        phases: Vec::new(),
        poses: BTreeMap::new(),
        muscles: Vec::new(),
        targets: None,
        body_kg: None,
        body_m: None,
    };
    if let Some(m) = &motion {
        report.body_kg = Some(round1(m.body_kg()));
        report.body_m = Some(((body.max.y - body.min.y) * 100.0).round() / 100.0);
        let (poses, more, estimates) = m.check(body, rig);
        issues.extend(more);
        report.rep_seconds = Some(m.rep_seconds);
        report.reps = Some(m.reps);
        report.phases = m.phases.clone();
        report.poses = poses;
        let (peaks, by_phase) = m.muscle_peaks(&estimates);
        report.targets = Some(catalog::targets(&peaks));
        report.muscles = peaks;
        for (p, muscles) in report.phases.iter_mut().zip(by_phase) {
            p.muscles = muscles;
        }
        if report.muscles.is_empty() {
            warn(
                &mut issues,
                "muscles",
                "no muscle reaches 5%: the poses load no joint (contacts missing?) and none is written",
            );
        }
    }
    for i in issues {
        match i.level {
            Level::Error => report.errors.push(i),
            Level::Warning => report.warnings.push(i),
        }
    }
    report.ok = report.errors.is_empty();
    (report, motion)
}

/// The coupled ranges of a pose's angles (the shoulder's rotation for the
/// arm's elevation, the wrist's cone): an error past the end, a warning in
/// the range's last tenth, where the pose looks forced; for the wrist only
/// when it both bends and deviates. A joint already outside its fixed
/// range has its error.
fn coupled_limits(rig: &Rig, pose: &str, table: &Table, issues: &mut Vec<Issue>) {
    for (j, joint) in rig.joints.iter().enumerate() {
        let row = &table[j];
        let Some(strain) = rig.strain(j, row) else { continue };
        if strain <= STRAIN_WARN
            || joint
                .dofs
                .iter()
                .enumerate()
                .any(|(k, d)| row[k] < d.min || row[k] > d.max)
        {
            continue;
        }
        let past = strain > STRAIN_ERROR;
        // A wrist bent one way only is at its fixed range's end on purpose
        // (palms flat in a push-up): the cone speaks when both bend.
        let rotation = joint.dofs.iter().position(|d| d.dof == Dof::Rotation);
        if !past && rotation.is_none() && row.iter().take(joint.dofs.len()).any(|v| v.abs() < 5.0) {
            continue;
        }
        let at = format!("poses.{pose}.{}", joint.name);
        let message = match rotation {
            Some(k) => {
                let (lo, hi) = rig.range(j, row, k);
                format!(
                    "rotation {}° with the arm raised {:.0}° is {} its range there ({lo:.0}…{hi:.0}°){}",
                    row[k],
                    rig.elevation(j, row),
                    if past { "past" } else { "near the end of" },
                    if past { "" } else { ": it looks forced" }
                )
            }
            None => {
                let parts: Vec<String> = joint
                    .dofs
                    .iter()
                    .enumerate()
                    .map(|(k, d)| format!("{} {}°", d.dof.name(), row[k]))
                    .collect();
                format!(
                    "{} together are {} the wrist's range (each reaches less while the other bends){}",
                    parts.join(" and "),
                    if past { "past" } else { "near the end of" },
                    if past { "" } else { ": it looks forced" }
                )
            }
        };
        if past {
            err(issues, at, message);
        } else {
            warn(issues, at, message);
        }
    }
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

fn joint_mats(pose: &Pose, body: &Body) -> Vec<Mat4> {
    let mut m = Vec::new();
    pose.joint_matrices(body, &mut m);
    m
}

fn skin(body: &Body, mats: &[Mat4], verts: &[u32]) -> Vec<Vec3> {
    verts.iter().map(|&i| body.vertices[i as usize].skinned(mats)).collect()
}

/// `v` flattened onto the floor's plane and made unit, or `or`.
fn flat_or(v: Vec3, or: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z).normalize_or(or)
}

fn centroid(pts: &[Vec3]) -> Vec3 {
    pts.iter().copied().sum::<Vec3>() / pts.len().max(1) as f32
}

fn lowest(pts: &[Vec3]) -> f32 {
    pts.iter().map(|p| p.y).fold(f32::MAX, f32::min)
}

/// The body part a bone belongs to, in words.
fn part_name(bone: &str) -> String {
    let side = if bone.ends_with(".L") {
        "left "
    } else if bone.ends_with(".R") {
        "right "
    } else {
        ""
    };
    let part = match bone.trim_end_matches(".L").trim_end_matches(".R") {
        b if b.starts_with("finger") || b.starts_with("metacarpal") || b == "wrist" => "hand",
        b if b.starts_with("lowerarm") => "forearm",
        b if b.starts_with("upperarm") || b.starts_with("shoulder") || b == "clavicle" => "upper arm",
        b if b.starts_with("toe") || b == "foot" => "foot",
        b if b.starts_with("lowerleg") => "lower leg",
        b if b.starts_with("upperleg") => "thigh",
        b if b.starts_with("pelvis") || b == "root" => "pelvis",
        b if b.starts_with("spine") => "trunk",
        b if b.starts_with("neck") => "neck",
        _ => "head",
    };
    format!("{side}{part}")
}

/// The vertices that make a contact site, chosen in the anatomical position.
fn site_contact(body: &Body, rig: &Rig, site: &str, surface: Surface) -> Option<Contact> {
    let anat = rig.pose_table(body, &rig.zero());
    let mats = joint_mats(&anat, body);
    let joints = anat.joint_positions(body);
    let (side_s, side_j) = match site.rsplit_once('_') {
        Some((_, "l")) => (".L", "_l"),
        Some((_, "r")) => (".R", "_r"),
        _ => ("", ""),
    };
    let base = site.trim_end_matches("_l").trim_end_matches("_r");
    let bone_pos = |n: &str| body.bone(n).map(|b| joints[b]);
    let mut pick: Vec<(u32, Vec3)> = Vec::new();
    for (i, v) in body.vertices.iter().enumerate() {
        let name = body.bones[v.dominant_bone()].name.as_str();
        let ok = match base {
            "foot" => name.ends_with(side_s) && (name.starts_with("foot") || name.starts_with("toe")),
            "heel" => name.ends_with(side_s) && name.starts_with("foot"),
            "toes" => name.ends_with(side_s) && name.starts_with("toe"),
            "hand" => {
                name.ends_with(side_s)
                    && (name.starts_with("finger") || name.starts_with("metacarpal") || name.starts_with("wrist"))
            }
            "knee" => name.ends_with(side_s) && (name.starts_with("lowerleg01") || name.starts_with("upperleg02")),
            "forearm" => name.ends_with(side_s) && name.starts_with("lowerarm"),
            "seat" => name.starts_with("pelvis") || name.starts_with("upperleg01") || name == "root",
            "back" => name.starts_with("spine"),
            "head" => name == "head",
            _ => false,
        };
        if ok {
            pick.push((i as u32, v.skinned(&mats)));
        }
    }
    let area: Vec<u32> = pick.iter().map(|p| p.0).collect();
    // Keep the part of the site that bears: the sole, the palm, the kneecap…
    match base {
        "foot" => {
            let low = pick.iter().map(|p| p.1.y).fold(f32::MAX, f32::min);
            pick.retain(|p| p.1.y < low + 0.02);
        }
        "heel" => {
            // The back of the sole, behind the ankle.
            let ankle = bone_pos(&format!("foot{side_s}"))?;
            let low = pick.iter().map(|p| p.1.y).fold(f32::MAX, f32::min);
            pick.retain(|p| p.1.y < low + 0.02 && p.1.z < ankle.z);
        }
        "knee" => {
            let k = bone_pos(&format!("lowerleg01{side_s}"))?;
            pick.retain(|p| (p.1.y - k.y).abs() < 0.05 && p.1.z > k.z);
        }
        "forearm" => {
            // From just past the elbow to just short of the wrist, all
            // round: the side that bears is the lowest.
            let (e, w) = (
                bone_pos(&format!("lowerarm01{side_s}"))?,
                bone_pos(&format!("wrist{side_s}"))?,
            );
            let (axis, len) = ((w - e).normalize(), (w - e).length());
            pick.retain(|p| {
                let t = (p.1 - e).dot(axis) / len;
                (0.15..0.85).contains(&t)
            });
        }
        "seat" => {
            let hip = bone_pos("upperleg01.L")?;
            pick.retain(|p| p.1.y < hip.y + 0.03 && p.1.y > hip.y - 0.12 && p.1.z < hip.z - 0.04);
        }
        "back" => {
            let s = bone_pos("spine03")?;
            pick.retain(|p| p.1.z < s.z - 0.02);
        }
        "hand" => {
            // The palm and the fingers' base: between the wrist and the middle knuckle.
            let (w, f) = (
                bone_pos(&format!("wrist{side_s}"))?,
                bone_pos(&format!("finger3-1{side_s}"))?,
            );
            let axis = (f - w).normalize();
            pick.retain(|p| (p.1 - w).dot(axis) > 0.02 && (p.1 - w).dot(axis) < (f - w).length() + 0.03);
        }
        _ => {}
    }
    if pick.is_empty() {
        return None;
    }
    // At most 64 vertices, spread over the site.
    let step = pick.len().div_ceil(64);
    let kept: Vec<&(u32, Vec3)> = pick.iter().step_by(step).collect();
    let verts = kept.iter().map(|p| p.0).collect();
    let rest_heights = if base == "foot" {
        let low = kept.iter().map(|p| p.1.y).fold(f32::MAX, f32::min);
        kept.iter().map(|p| p.1.y - low).collect()
    } else {
        Vec::new()
    };
    // The palm faces the thigh in the anatomical position, the sole down.
    let flat = match (base, surface) {
        ("hand", Surface::Floor(_)) => {
            let w = bone_pos(&format!("wrist{side_s}"))?;
            let mid = bone_pos("root").map(|r| r.x).unwrap_or(0.0);
            Some(Vec3::new(-(w.x - mid).signum(), 0.0, 0.0))
        }
        ("foot", Surface::Floor(_)) => Some(Vec3::NEG_Y),
        _ => None,
    };
    let limb = match base {
        "foot" | "toes" | "heel" => Some(("hip", "knee", "foot")),
        "hand" => Some(("shoulder", "elbow", "wrist")),
        "knee" => None,
        _ => None,
    }
    .and_then(|(u, h, e)| {
        Some(Limb {
            upper: rig.joint_index(&format!("{u}{side_j}"))?,
            hinge: rig.joint_index(&format!("{h}{side_j}"))?,
            end: body.bone(&format!("{e}{side_s}"))?,
        })
    });
    Some(Contact {
        site: site.to_string(),
        surface,
        verts,
        rest_heights,
        area,
        limb,
        flat,
        anchor: Vec2::ZERO,
        anchored: false,
        piece: None,
    })
}

/// The bone most of these vertices follow.
fn dominant_bone(body: &Body, verts: &[u32]) -> usize {
    let mut count: BTreeMap<usize, usize> = BTreeMap::new();
    for &v in verts {
        *count.entry(body.vertices[v as usize].dominant_bone()).or_default() += 1;
    }
    count
        .into_iter()
        .max_by_key(|(b, n)| (*n, std::cmp::Reverse(*b)))
        .map(|(b, _)| b)
        .unwrap_or(0)
}

/// The joints between a limb's hinge and its end, from the hinge down:
/// the forearm's turn, then the wrist.
fn tail_joints(body: &Body, rig: &Rig, limb: &Limb) -> Vec<usize> {
    let hinge_bone = rig.joint_bone(limb.hinge);
    let mut tail = Vec::new();
    let mut b = Some(limb.end);
    while let Some(bone) = b.filter(|&bone| bone != hinge_bone) {
        if let Some(j) = (0..rig.joints.len()).find(|&j| rig.joint_bone(j) == bone) {
            tail.push(j);
        }
        b = body.bones[bone].parent;
    }
    tail.reverse();
    tail
}

/// Turns a limb's end to a world rotation as far as the joints between the
/// hinge and the end go: their angles for it, brought inside their ranges
/// (the forearm's turn, the wrist's cone), posed.
fn turn_end(body: &Body, rig: &Rig, table: &Table, pose: &mut Pose, limb: &Limb, want: Quat) {
    let world = world_rotations(pose, body);
    turn_bone(pose, &world, limb.end, want * world[limb.end].inverse());
    let tail = tail_joints(body, rig, limb);
    let near: Vec<f32> = tail
        .iter()
        .flat_map(|&j| table[j][..rig.joints[j].dofs.len()].to_vec())
        .collect();
    let world = world_rotations(pose, body);
    let Some(angles) = rig.angles_of_chain(body, &world, &tail, Some(&near)) else {
        return;
    };
    let mut it = angles.into_iter();
    for &j in &tail {
        let mut row = table[j];
        for a in row.iter_mut().take(rig.joints[j].dofs.len()) {
            *a = it.next().unwrap_or(0.0);
        }
        rig.clamp(j, &mut row);
        rig.pose_joint(pose, j, &row);
    }
}

/// A hand's place on the body (`catalog::BODY_SURFACES`), found on the skin
/// in the anatomical position: a band of the region, the part of it that
/// stands out the place's way (the hip's side, the thigh's front, the back
/// of the head…), its centre and mean normal.
fn hold(body: &Body, rig: &Rig, collider: &Collider, site: &str, target: &str) -> Option<Hold> {
    let anat = rig.pose_table(body, &rig.zero());
    let world = anat.world(body);
    let mats = joint_mats(&anat, body);
    let jp = |n: &str| body.bone(n).map(|b| world[b].w_axis.truncate());
    let suffix = |name: &str| match name.rsplit_once('_') {
        Some((base, "l")) => (base.to_string(), ".L"),
        Some((base, "r")) => (base.to_string(), ".R"),
        _ => (name.to_string(), ""),
    };
    let (hand_base, hand_side) = suffix(site);
    if hand_base != "hand" {
        return None;
    }
    let (place, side) = suffix(target);
    // The hand's side and the place's side, as signs of x.
    let hx = jp(&format!("wrist{hand_side}"))?.x.signum();
    let sx = if side.is_empty() {
        0.0
    } else {
        jp(&format!("upperleg01{side}"))?.x.signum()
    };
    let iliac = jp("spine04")?;
    let (hip, knee) = (jp(&format!("upperleg01{side}")), jp(&format!("lowerleg01{side}")));
    let (spine01, head) = (jp("spine01")?, jp("head")?);
    // Which vertices may make the place, which way it stands out, how the
    // fingers lie, where the elbow goes, and the region it is on.
    type Band = Box<dyn Fn(&str, Vec3) -> bool>;
    type Key = Box<dyn Fn(Vec3) -> f32>;
    let side_s = side.to_string();
    let thigh = if side == ".L" { "thigh_l" } else { "thigh_r" };
    let (band, key, lie, elbow, regions): (Band, Key, Vec3, Vec3, Vec<&str>) = match place.as_str() {
        "hip" => (
            Box::new(move |b, p| {
                (b.starts_with("spine0") || b.starts_with("pelvis") || b == "root")
                    && p.x * sx > 0.0
                    && (p.y - iliac.y).abs() < 0.04
            }),
            Box::new(move |p| p.x * sx),
            Vec3::new(0.0, -0.35, 1.0),
            Vec3::new(hx, 0.0, -0.35),
            vec!["trunk", thigh],
        ),
        "thigh" => {
            let (hip, knee) = (hip?, knee?);
            let mid = hip.y + (knee.y - hip.y) * 0.45;
            (
                Box::new(move |b, p| b == format!("upperleg02{side_s}") && (p.y - mid).abs() < 0.05),
                Box::new(|p| p.z),
                Vec3::new(0.0, -1.0, 0.15),
                Vec3::new(hx, 0.0, 0.0),
                vec![thigh],
            )
        }
        "knee" => {
            let knee = knee?;
            (
                Box::new(move |b, p| {
                    (b == format!("upperleg02{side_s}") || b == format!("lowerleg01{side_s}"))
                        && (p.y - knee.y - 0.02).abs() < 0.04
                }),
                Box::new(|p| p.z),
                Vec3::new(0.0, -1.0, 0.15),
                Vec3::new(hx, 0.0, 0.0),
                vec![thigh],
            )
        }
        "chest" => (
            Box::new(move |b, p| {
                b.starts_with("spine0") && p.x.abs() < 0.05 && p.y > spine01.y - 0.02 && p.y < spine01.y + 0.09
            }),
            Box::new(|p| p.z),
            Vec3::new(-hx * 0.6, 0.8, 0.0),
            Vec3::new(hx, -1.0, 0.3),
            vec!["trunk"],
        ),
        "head" => (
            Box::new(move |b, p| b == "head" && p.y > head.y + 0.04 && p.y < head.y + 0.13),
            Box::new(|p| -p.z),
            Vec3::new(-hx, 0.25, 0.0),
            Vec3::new(hx, 0.0, 0.5),
            vec!["head"],
        ),
        "shoulder" => {
            // The front of the shoulder, where a hand rests with the arms
            // crossed: the fingers up over it, the elbow in front.
            let joint = jp(&format!("upperarm01{side}"))?;
            (
                Box::new(move |b, p| {
                    (b == format!("clavicle{side_s}")
                        || b == format!("shoulder01{side_s}")
                        || b == format!("upperarm01{side_s}"))
                        && (p.y - joint.y + 0.01).abs() < 0.035
                        && (p.x - joint.x).abs() < 0.05
                }),
                Box::new(|p| p.z),
                Vec3::new(sx * 0.3, 1.0, 0.0),
                Vec3::new(-hx * 0.5, -0.2, 1.0),
                vec!["trunk"],
            )
        }
        _ => return None,
    };
    let mut pick: Vec<(usize, Vec3, Vec3)> = Vec::new();
    for v in &body.vertices {
        let p = v.skinned(&mats);
        if band(&body.bones[v.dominant_bone()].name, p) {
            let n = v
                .influences()
                .map(|(j, w)| mats[j].transform_vector3(Vec3::from(v.normal)) * w)
                .sum::<Vec3>()
                .normalize_or_zero();
            pick.push((v.dominant_bone(), p, n));
        }
    }
    let top = pick.iter().map(|x| key(x.1)).fold(f32::MIN, f32::max);
    pick.retain(|x| key(x.1) >= top - 0.015);
    if pick.is_empty() {
        return None;
    }
    let point = pick.iter().map(|x| x.1).sum::<Vec3>() / pick.len() as f32;
    let normal = pick.iter().map(|x| x.2).sum::<Vec3>().normalize_or_zero();
    let mut count: BTreeMap<usize, usize> = BTreeMap::new();
    for x in &pick {
        *count.entry(x.0).or_default() += 1;
    }
    let bone = *count.iter().max_by_key(|(_, n)| **n)?.0;
    let inv = world[bone].inverse();

    // The hand: the palm's side of the contact site, and its directions.
    let site_c = site_contact(body, rig, site, Surface::Floor(0.0))?;
    let wrist = body.bone(&format!("wrist{hand_side}"))?;
    let winv = world[wrist].inverse();
    let normals: Vec<Vec3> = site_c
        .area
        .iter()
        .map(|&i| {
            let v = &body.vertices[i as usize];
            v.influences()
                .map(|(j, w)| mats[j].transform_vector3(Vec3::from(v.normal)) * w)
                .sum::<Vec3>()
                .normalize_or_zero()
        })
        .collect();
    // In the anatomical position the palm faces the thigh.
    let palm_dir = Vec3::new(-hx, 0.0, 0.0);
    let palm: Vec<u32> = site_c
        .verts
        .iter()
        .copied()
        .filter(|i| {
            let k = site_c.area.iter().position(|a| a == i).unwrap_or(0);
            normals.get(k).is_some_and(|n| n.dot(palm_dir) > 0.5)
        })
        .collect();
    let palm = if palm.is_empty() { site_c.verts.clone() } else { palm };
    let fingers = jp(&format!("finger3-1{hand_side}"))? - jp(&format!("wrist{hand_side}"))?;
    Some(Hold {
        site: site.to_string(),
        target: target.to_string(),
        limb: site_c.limb?,
        palm,
        palm_normal: winv.transform_vector3(palm_dir).normalize(),
        fingers: winv.transform_vector3(fingers).normalize(),
        bone,
        point: inv.transform_point3(point),
        normal: inv.transform_vector3(normal).normalize(),
        lie: inv.transform_vector3(lie.normalize()).normalize(),
        elbow: inv.transform_vector3(elbow.normalize()).normalize(),
        regions: regions
            .iter()
            .filter_map(|n| collider.regions.iter().position(|r| r.name == *n))
            .collect(),
    })
}

pub fn world_rotations(pose: &Pose, body: &Body) -> Vec<Quat> {
    pose.world(body)
        .iter()
        .map(|m| m.to_scale_rotation_translation().1)
        .collect()
}

/// Turns a bone by a world-space rotation about its own joint.
fn turn_bone(pose: &mut Pose, world: &[Quat], bone: usize, delta: Quat) {
    let w = world[bone];
    pose.rotations[bone] = (pose.rotations[bone] * (w.inverse() * delta * w)).normalize();
}

/// Turns a limb about the line from its ball joint to its end: the end
/// stays where it is, facing the same way, and the hinge swings around.
fn swivel(body: &Body, rig: &Rig, table: &Table, pose: &mut Pose, limb: &Limb, deg: f32) {
    let a_bone = rig.joint_bone(limb.upper);
    let p = pose.joint_positions(body);
    let axis = (p[limb.end] - p[a_bone]).normalize_or_zero();
    if axis == Vec3::ZERO {
        return;
    }
    let world = world_rotations(pose, body);
    let end_world = world[limb.end];
    turn_bone(pose, &world, a_bone, Quat::from_axis_angle(axis, deg.to_radians()));
    // The hand keeps its turn in the world as far as the forearm's turn and
    // the wrist's cone go.
    turn_end(body, rig, table, pose, limb, end_world);
}

/// Moves a limb's end by `r`: bends the hinge to the needed reach, turns
/// the ball joint toward the target, keeps the end's orientation. Returns
/// the hinge's added flexion and the ball joint's turn, degrees.
pub(crate) fn two_bone(
    body: &Body,
    rig: &Rig,
    pose: &mut Pose,
    table: &Table,
    limb: &Limb,
    r: Vec3,
    flat: Option<Vec3>,
) -> (f32, f32, f32) {
    let (a_bone, b_bone, c_bone) = (rig.joint_bone(limb.upper), rig.joint_bone(limb.hinge), limb.end);
    let start = pose.joint_positions(body);
    let target = start[c_bone] + r;
    let world0 = world_rotations(pose, body);
    let mut end_world = world0[c_bone];
    let mut end_deg = 0.0;
    if let Some(n) = flat {
        // Lay the bearing side flat with the least turn, keeping its heading.
        let now = rig.anat_turn(&world0, c_bone) * n;
        let lay = Quat::from_rotation_arc(now.normalize(), -Vec3::Y);
        end_deg = lay.angle_between(Quat::IDENTITY).to_degrees();
        end_world = lay * end_world;
    }
    let hinge_dof = &rig.joints[limb.hinge].dofs[0];
    // The hinge's flexion as posed, which an earlier IK may have changed.
    let flex0 = rig
        .angles_of(body, &world0, limb.hinge, Some(&table[limb.hinge]))
        .map_or(table[limb.hinge][0], |a| a[0]);
    let (mut flex_added, mut turned) = (0.0f32, 0.0f32);
    for _ in 0..3 {
        let p = pose.joint_positions(body);
        let world = world_rotations(pose, body);
        let (a, b, c) = (p[a_bone], p[b_bone], p[c_bone]);
        let (la, lb) = ((b - a).length(), (c - b).length());
        let d = (target - a).length().clamp((la - lb).abs() + 1e-4, la + lb - 1e-4);
        let want = ((la * la + lb * lb - d * d) / (2.0 * la * lb)).clamp(-1.0, 1.0).acos();
        let now = (a - b).normalize().dot((c - b).normalize()).clamp(-1.0, 1.0).acos();
        // Less interior angle is more flexion; stay inside the hinge's range.
        let mut delta = (now - want).to_degrees();
        let flex = flex0 + flex_added;
        delta = delta.clamp(hinge_dof.min - flex, hinge_dof.max - flex);
        if delta.abs() > 0.01 {
            let axis = rig.world_axis(body, &world, limb.hinge, 0);
            turn_bone(pose, &world, b_bone, Quat::from_axis_angle(axis, delta.to_radians()));
            flex_added += delta;
        }
        let p = pose.joint_positions(body);
        let world = world_rotations(pose, body);
        let (from, to) = ((p[c_bone] - a).normalize(), (target - a).normalize());
        let q = Quat::from_rotation_arc(from, to);
        turned += q.angle_between(Quat::IDENTITY).to_degrees();
        turn_bone(pose, &world, a_bone, q);
        let world = world_rotations(pose, body);
        turn_bone(pose, &world, c_bone, end_world * world[c_bone].inverse());
    }
    (flex_added, turned, end_deg)
}

/// The end of a balance warning when some floor contacts do not touch.
fn off_floor_note(sites: &[String]) -> String {
    if sites.is_empty() {
        String::new()
    } else {
        format!(
            " ({} not touching the floor, so not in the support: see unresolved_cm)",
            sites.join(", ")
        )
    }
}

/// How far (degrees) a palm's bearing side is from facing straight down.
fn flat_error(rig: &Rig, world: &[Quat], bone: usize, n: Vec3) -> f32 {
    (rig.anat_turn(world, bone) * n)
        .normalize()
        .dot(-Vec3::Y)
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

/// Segment masses (de Leva 1996, fractions of body mass) at points between joints.
fn centre_of_mass(body: &Body, p: &[Vec3]) -> Vec3 {
    let j = |n: &str| body.bone(n).map(|b| p[b]);
    let mut sum = Vec3::ZERO;
    let mut mass = 0.0;
    let mut add = |a: Option<Vec3>, b: Option<Vec3>, at: f32, m: f32| {
        if let (Some(a), Some(b)) = (a, b) {
            sum += a.lerp(b, at) * m;
            mass += m;
        }
    };
    let hips = j("upperleg01.L").zip(j("upperleg01.R")).map(|(l, r)| (l + r) * 0.5);
    let eyes = j("eye.L").zip(j("eye.R")).map(|(l, r)| (l + r) * 0.5);
    add(j("neck01"), eyes, 0.6, 0.0694);
    add(j("neck01"), hips, 0.45, 0.4346);
    for s in [".L", ".R"] {
        let n = |b: &str| j(&format!("{b}{s}"));
        add(n("upperarm01"), n("lowerarm01"), 0.577, 0.0271);
        add(n("lowerarm01"), n("wrist"), 0.457, 0.0162);
        add(n("wrist"), n("finger3-1"), 0.79, 0.0061);
        add(n("upperleg01"), n("lowerleg01"), 0.41, 0.1416);
        add(n("lowerleg01"), n("foot"), 0.446, 0.0433);
        add(n("foot"), n("toe3-1"), 0.44, 0.0137);
    }
    sum / mass
}

/// Convex hull, counter-clockwise (monotone chain).
pub(crate) fn hull(mut pts: Vec<Vec2>) -> Vec<Vec2> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    pts.dedup();
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    let mut h: Vec<Vec2> = Vec::new();
    for pass in 0..2 {
        let start = h.len();
        let iter: Box<dyn Iterator<Item = &Vec2>> = if pass == 0 {
            Box::new(pts.iter())
        } else {
            Box::new(pts.iter().rev())
        };
        for &p in iter {
            while h.len() >= start + 2 && cross(h[h.len() - 2], h[h.len() - 1], p) <= 0.0 {
                h.pop();
            }
            h.push(p);
        }
        h.pop();
    }
    h
}

/// Distance of `p` from the polygon's edge: positive inside, negative outside.
pub(crate) fn signed_distance(poly: &[Vec2], p: Vec2) -> f32 {
    if poly.is_empty() {
        return f32::NEG_INFINITY;
    }
    if poly.len() == 1 {
        return -(p - poly[0]).length();
    }
    let mut d = f32::MAX;
    let mut inside = poly.len() >= 3;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        d = d.min((a + ab * t - p).length());
        if ab.perp_dot(p - a) < 0.0 {
            inside = false;
        }
    }
    if inside { d } else { -d }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec;

    fn setup() -> (Body, Rig) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/anny-male.glb");
        let body = Body::from_glb(&std::fs::read(path).unwrap()).unwrap();
        let rig = Rig::new(&body).unwrap();
        (body, rig)
    }

    const SQUAT: &str = "
poses:
  top: {}
  bottom: {hip: 95, knee: 105, ankle: 25, trunk: 25, shoulder: 85}
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 3-1-1-0
reps: 8
contacts: {foot_l: floor, foot_r: floor}
muscles:
  quadriceps_femoris: {concentric: 0.9, eccentric: 0.7}
  gluteus_maximus: 0.8
";

    #[test]
    fn a_squat_validates_with_feet_on_the_floor() {
        let (body, rig) = setup();
        let ex = spec::parse(SQUAT).unwrap();
        let (report, motion) = validate(&ex, &body, &rig);
        assert!(report.ok, "{:#?}", report.errors);
        assert_eq!(report.rep_seconds, Some(5.0));
        let bottom = &report.poses["bottom"];
        assert!(bottom.placement.unresolved_cm.is_empty(), "{bottom:?}");
        assert!(bottom.balance_cm.unwrap() > -2.0, "{bottom:?}");
        // The feet stay where they are while the body goes down.
        let m = motion.unwrap();
        let foot = body.bone("foot.L").unwrap();
        let top = m.frame(&body, &rig, 0.0).pose.joint_positions(&body)[foot];
        let low = m.frame(&body, &rig, 3.5).pose.joint_positions(&body)[foot];
        assert!((top - low).length() < 0.02, "{top:?} {low:?}");
        let hips = |t| m.frame(&body, &rig, t).pose.joint_positions(&body)[body.bone("upperleg01.L").unwrap()];
        assert!(hips(3.5).y < hips(0.0).y - 0.25);
        assert_eq!(report.muscles[0].0, "rectus_femoris");
    }

    #[test]
    fn mistakes_are_reported_where_they_are() {
        let (body, rig) = setup();
        let ex = spec::parse(
            "poses: {a: {hip: 170, elbo: 10, knee: {abduction: 5}}}\nphases: [{from: a, to: b}, {hold: a}]\ntempo: 2-1-1\nmuscles: {quads: 1}\n",
        )
        .unwrap();
        let (report, _) = validate(&ex, &body, &rig);
        let at: Vec<&str> = report.errors.iter().map(|e| e.at.as_str()).collect();
        for want in [
            "poses.a.hip_l.flexion",
            "poses.a.elbo",
            "poses.a.knee.abduction",
            "phases[0]",
            "tempo",
            "muscles.quads",
        ] {
            assert!(at.contains(&want), "{want} missing in {at:?}");
        }
    }

    #[test]
    fn hands_in_the_body_come_out_to_the_skin() {
        let (body, rig) = setup();
        // The lunge's first hands on the hips: written angles that put them in the pelvis.
        let ex = spec::parse(
            "poses:\n  a: {shoulder: {abduction: 45, rotation: 80}, elbow: 95}\n  b: {shoulder: {abduction: 45, rotation: 80}, elbow: 95, hip: 20}\nphases: [{from: a, to: b}, {from: b, to: a}]\ntempo: 2-2\ncontacts: {foot_l: floor, foot_r: floor}\nmuscles: {deltoid_anterior: 0.3}\n",
        )
        .unwrap();
        let (report, _) = validate(&ex, &body, &rig);
        let inside: Vec<&String> = report
            .warnings
            .iter()
            .filter(|w| w.message.contains("into the trunk"))
            .map(|w| &w.message)
            .collect();
        assert!(inside.len() >= 2, "{:?}", report.warnings);
        for (name, pc) in &report.poses {
            assert!(
                pc.placement.inside_cm.keys().any(|k| k == "hand_l in trunk"),
                "{name}: {:?}",
                pc.placement.inside_cm
            );
            assert!(
                pc.placement.still_inside_cm.is_empty(),
                "{name}: {:?}",
                pc.placement.still_inside_cm
            );
        }
    }

    #[test]
    fn hands_rest_on_the_hips() {
        let (body, rig) = setup();
        let ex = spec::parse(
            "poses:\n  a: {hip: 10, knee: 20}\n  b: {hip: 70, knee: 90, ankle: 20, trunk: 25}\nphases: [{from: a, to: b}, {from: b, to: a}]\ntempo: 2-2\ncontacts: {foot_l: floor, foot_r: floor, hand_l: hip_l, hand_r: hip_r}\nmuscles: {quadriceps_femoris: 0.8}\n",
        )
        .unwrap();
        let (report, motion) = validate(&ex, &body, &rig);
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let motion = motion.unwrap();
        for (name, pc) in &report.poses {
            assert!(
                pc.placement.unresolved_cm.is_empty(),
                "{name}: {:?}",
                pc.placement.unresolved_cm
            );
            assert!(
                pc.placement.still_inside_cm.is_empty(),
                "{name}: {:?}",
                pc.placement.still_inside_cm
            );
            for side in ["l", "r"] {
                let wrist = rig.joint_index(&format!("wrist_{side}")).unwrap();
                let mut row = [0.0; 3];
                if let Some(w) = pc.placement.suggest.get(&format!("wrist_{side}")) {
                    row[0] = w.get("flexion").copied().unwrap_or(0.0);
                    row[1] = w.get("deviation").copied().unwrap_or(0.0);
                }
                assert!(rig.strain(wrist, &row).unwrap() <= 1.02, "{name} wrist_{side}: {row:?}");
            }
        }
        for (i, table) in motion.tables.iter().enumerate() {
            let pose = motion.place(&body, &rig, table).pose.unwrap();
            let p = pose.joint_positions(&body);
            let at = |n: &str| p[body.bone(n).unwrap()];
            for s in [".L", ".R"] {
                let out = at(&format!("upperarm01{s}")).x.signum();
                let mid = at("root").x;
                // The elbow out past the wrist; the wrist by the hip, not in front of the belly.
                assert!(
                    (at(&format!("lowerarm01{s}")).x - mid) * out > (at(&format!("wrist{s}")).x - mid) * out,
                    "pose {i}{s}: the elbow is not out"
                );
                assert!(
                    (at(&format!("wrist{s}")).x - mid) * out > 0.1,
                    "pose {i}{s}: the wrist is not at the side"
                );
            }
        }
    }

    #[test]
    fn resting_hands_keep_wrists_and_shoulders_in_range() {
        let (body, rig) = setup();
        for contacts in [
            "hand_l: head, hand_r: head",
            "hand_r: shoulder_l, hand_l: shoulder_r",
            "hand_l: knee_l, hand_r: knee_r",
        ] {
            let ex = spec::parse(&format!(
                "poses:\n  a: {{hip: 60, knee: 40, ankle: 10, trunk: 35}}\nphases: [{{hold: a}}]\ntempo: 2\ncontacts: {{foot_l: floor, foot_r: floor, {contacts}}}\nmuscles: {{quadriceps_femoris: 0.3}}\n"
            ))
            .unwrap();
            let (report, motion) = validate(&ex, &body, &rig);
            assert!(report.errors.is_empty(), "{contacts}: {:?}", report.errors);
            let motion = motion.unwrap();
            let pose = motion.place(&body, &rig, &motion.tables[0]).pose.unwrap();
            let world = world_rotations(&pose, &body);
            for j in ["shoulder_l", "shoulder_r", "wrist_l", "wrist_r"] {
                let ji = rig.joint_index(j).unwrap();
                let row = rig.angles_of(&body, &world, ji, Some(&motion.tables[0][ji])).unwrap();
                let strain = rig.strain(ji, &row).unwrap();
                assert!(strain <= 1.05, "{contacts}: {j} {row:?} strain {strain}");
            }
            // Across the adult chest the forearm meets the trunk: the palm
            // stops 3 cm short of the other shoulder (a gap of F7).
            for (k, cm) in &report.poses["a"].placement.unresolved_cm {
                assert!(*cm <= 3.5, "{contacts}: {k} {cm} cm");
            }
        }
    }

    #[test]
    fn hands_take_their_shapes() {
        let (body, rig) = setup();
        // Every shape in the catalogue is one the rig knows, and back.
        for (name, _) in catalog::HAND_SHAPES {
            assert_eq!(HandShape::parse(name).map(|h| h.name()), Some(*name));
        }
        let tip_to_palm = |shape: &str| {
            let ex = spec::parse(&format!(
                "poses: {{a: {{hand_l: {shape}}}}}\nphases: [{{hold: a}}]\ntempo: 1\nmuscles: {{quadriceps_femoris: 0.3}}\n"
            ))
            .unwrap();
            let (report, motion) = validate(&ex, &body, &rig);
            assert!(report.errors.is_empty(), "{shape}: {:?}", report.errors);
            let pose = rig.pose_table(&body, &motion.unwrap().tables[0]);
            let p = pose.joint_positions(&body);
            let at = |n: &str| p[body.bone(n).unwrap()];
            (at("finger3-3.L") - at("metacarpal2.L")).length()
        };
        let (open, relaxed, fist) = (tip_to_palm("open"), tip_to_palm("relaxed"), tip_to_palm("fist"));
        assert!(
            open > relaxed && relaxed > fist + 0.02,
            "open {open} relaxed {relaxed} fist {fist}"
        );
        // A free hand is relaxed, a hand on the floor flat, one on a hip hip.
        let ex = spec::parse(
            "poses: {a: {hip: 10}}\nphases: [{hold: a}]\ntempo: 1\ncontacts: {foot_l: floor, foot_r: floor, hand_l: hip_l}\nmuscles: {quadriceps_femoris: 0.3}\n",
        )
        .unwrap();
        let motion = validate(&ex, &body, &rig).1.unwrap();
        assert_eq!(motion.tables[0][rig.hand_row(Side::Left)], HandShape::Hip.row());
        assert_eq!(motion.tables[0][rig.hand_row(Side::Right)], HandShape::Relaxed.row());
        let ex = spec::parse(
            "poses: {a: {hand: claw}}\nphases: [{hold: a}]\ntempo: 1\nmuscles: {quadriceps_femoris: 0.3}\n",
        )
        .unwrap();
        let (report, _) = validate(&ex, &body, &rig);
        assert!(
            report.errors.iter().any(|e| e.at == "poses.a.hand"),
            "{:?}",
            report.errors
        );
    }

    #[test]
    fn only_hands_rest_on_the_body_and_on_its_places() {
        let (body, rig) = setup();
        let base = "poses: {a: {hip: 10}}\nphases: [{hold: a}]\ntempo: 1\nmuscles: {quadriceps_femoris: 0.3}\n";
        for (contacts, at) in [
            ("{foot_l: hip_r}", "contacts.foot_l"),
            ("{hand_l: belly}", "contacts.hand_l"),
        ] {
            let ex = spec::parse(&format!("{base}contacts: {contacts}\n")).unwrap();
            let (report, _) = validate(&ex, &body, &rig);
            assert!(
                report.errors.iter().any(|e| e.at == at),
                "{contacts}: {:?}",
                report.errors
            );
        }
    }

    #[test]
    fn forced_shoulders_and_wrists_are_reported() {
        let (body, rig) = setup();
        let ex = spec::parse(
            "poses:\n  a: {shoulder: {abduction: 45, rotation: 80}}\n  b: {shoulder_l: {rotation: -85}, wrist_r: {flexion: 70, deviation: 20}}\n  c: {shoulder: {flexion: 90, rotation: -60}, wrist: {flexion: -88}}\nphases: [{from: a, to: b}, {from: b, to: c}]\ntempo: 2-2\nmuscles: {deltoid_anterior: 0.3}\n",
        )
        .unwrap();
        let (report, _) = validate(&ex, &body, &rig);
        let errors: Vec<&str> = report.errors.iter().map(|e| e.at.as_str()).collect();
        let warnings: Vec<&str> = report.warnings.iter().map(|e| e.at.as_str()).collect();
        assert!(errors.contains(&"poses.b.shoulder_l"), "{errors:?}");
        assert!(errors.contains(&"poses.b.wrist_r"), "{errors:?}");
        assert!(
            warnings.contains(&"poses.a.shoulder_l") && warnings.contains(&"poses.a.shoulder_r"),
            "{warnings:?}"
        );
        // Comfortable angles say nothing, nor a wrist bent one way only to its end.
        assert!(
            !errors.iter().chain(&warnings).any(|a| a.starts_with("poses.c.")),
            "{errors:?} {warnings:?}"
        );
    }

    #[test]
    fn an_unbalanced_pose_is_flagged() {
        let (body, rig) = setup();
        // Deep knee bend with the trunk upright and no ankle: the body sits behind the heels.
        let ex = spec::parse(
            "poses: {up: {}, down: {hip: 100, knee: 120, trunk: -10}}\nphases: [{from: up, to: down, kind: eccentric, seconds: 2}, {from: down, to: up, kind: concentric, seconds: 1}]\ncontacts: {foot_l: floor, foot_r: floor}\nmuscles: {glutes: 0.5}\n",
        )
        .unwrap();
        let (report, _) = validate(&ex, &body, &rig);
        assert!(report.ok);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.at == "poses.down" && w.message.contains("centre of mass")),
            "{:#?}",
            report.warnings
        );
    }

    #[test]
    fn ik_closes_a_lunge() {
        let (body, rig) = setup();
        // Feet locked where they stand; one leg written slightly off: IK closes it.
        let ex = spec::parse(
            "poses: {a: {}, b: {hip_l: 40, knee_l: 60, hip_r: 30, knee_r: 70, ankle: 10}}\nphases: [{from: a, to: b, kind: eccentric, seconds: 2}, {from: b, to: a, kind: concentric, seconds: 2}]\ncontacts: {foot_l: floor, foot_r: floor}\nmuscles: {glutes: 0.5}\n",
        )
        .unwrap();
        let (report, _) = validate(&ex, &body, &rig);
        let b = &report.poses["b"];
        assert!(b.placement.unresolved_cm.is_empty(), "{b:?}");
        assert!(!b.placement.ik_degrees.is_empty(), "{b:?}");
    }

    /// A block's muscle at work, from validate's report.
    fn muscle(report: &Report, key: &str) -> f32 {
        report.muscles.iter().find(|(k, _)| k == key).map_or(0.0, |m| m.1)
    }

    const CURL: &str = "
poses:
  down: {forearm: -80}
  up: {elbow: 125, forearm: -80, shoulder: 10}
phases:
  - {from: down, to: up, kind: concentric}
  - {from: up, to: down, kind: eccentric}
tempo: 2-2
contacts: {foot_l: floor, foot_r: floor, hand_l: W, hand_r: W}
";

    #[test]
    fn a_dumbbell_loads_the_elbow_flexors() {
        let (body, rig) = setup();
        let bare = spec::parse(&CURL.replace("hand_l: W, hand_r: W", "")).unwrap();
        let (bare, _) = validate(&bare, &body, &rig);
        let held = format!(
            "equipment:\n  - {{id: l, kind: dumbbell, mass: 8}}\n  - {{id: r, kind: dumbbell, mass: 8}}\n{}",
            CURL.replace("hand_l: W, hand_r: W", "hand_l: l, hand_r: r")
        );
        let (held, motion) = validate(&spec::parse(&held).unwrap(), &body, &rig);
        assert!(held.ok && held.warnings.is_empty(), "{:#?}", held.warnings);
        assert!(
            held.body_kg.is_some_and(|kg| (40.0..90.0).contains(&kg)),
            "{:?}",
            held.body_kg
        );
        for m in ["biceps_brachii", "brachialis"] {
            assert!(
                muscle(&held, m) > muscle(&bare, m) + 0.3,
                "{m}: {} vs {}",
                muscle(&held, m),
                muscle(&bare, m)
            );
        }
        // The dumbbells are drawn in the hands.
        let m = motion.unwrap();
        let f = m.frame(&body, &rig, 0.0);
        let bells = f.props.iter().filter(|p| matches!(p, Prop::Dumbbell { .. })).count();
        assert_eq!(bells, 2, "{:?}", f.props);
    }

    #[test]
    fn a_band_pulls_more_the_more_it_stretches() {
        let (body, rig) = setup();
        let ex = format!(
            "equipment:\n  - {{id: e, kind: band, anchor: feet, force: 6, rest: 0.6}}\n{}",
            CURL.replace("hand_l: W, hand_r: W", "hand_l: e, hand_r: e")
        );
        let (report, motion) = validate(&spec::parse(&ex).unwrap(), &body, &rig);
        assert!(report.ok, "{:#?}", report.errors);
        let (down, up) = (&report.poses["down"].equipment["e"], &report.poses["up"].equipment["e"]);
        assert!(up.kg > down.kg + 5.0, "{down:?} {up:?}");
        assert!(
            up.stretch_pct.unwrap() > down.stretch_pct.unwrap() + 50.0,
            "{down:?} {up:?}"
        );
        // Two strands, thinner the more they stretch.
        let m = motion.unwrap();
        let strands = |t: f32| -> Vec<f32> {
            m.frame(&body, &rig, t)
                .props
                .iter()
                .filter_map(|p| match p {
                    Prop::Band { stretch, .. } => Some(*stretch),
                    _ => None,
                })
                .collect()
        };
        let (a, b) = (strands(0.0), strands(m.rep_seconds * 0.5));
        assert_eq!(a.len(), 2);
        assert!(b[0] > a[0] + 0.5, "{a:?} {b:?}");
    }

    #[test]
    fn suspension_straps_set_the_lean() {
        let (body, rig) = setup();
        let ex = "
equipment:
  - {id: trx, kind: suspension, anchor: front, height: 2.4, length: 1.5}
poses:
  low: {body: {pitch: -30}, shoulder: 95, forearm: 0, ankle: -10}
  high: {body: {pitch: -10}, shoulder: 18, elbow: 85, forearm: 20, ankle: -10}
phases:
  - {from: low, to: high, kind: concentric}
  - {from: high, to: low, kind: eccentric}
tempo: 2-2
contacts: {heel_l: floor, heel_r: floor, hand_l: trx, hand_r: trx}
";
        let (report, _) = validate(&spec::parse(ex).unwrap(), &body, &rig);
        assert!(report.ok && report.warnings.is_empty(), "{:#?}", report.warnings);
        let (low, high) = (&report.poses["low"], &report.poses["high"]);
        assert!((low.placement.body_pitch + 30.0).abs() < 1.0, "{low:?}");
        // The adult body comes up from -30° to about -15°.
        assert!(high.placement.body_pitch > low.placement.body_pitch + 12.0, "{high:?}");
        // The straps bear less as the body comes up.
        assert!(
            low.equipment["trx"].kg > high.equipment["trx"].kg + 2.0,
            "{low:?} {high:?}"
        );
    }

    #[test]
    fn a_bench_holds_the_back_at_its_height() {
        let (body, rig) = setup();
        let ex = "
equipment:
  - {id: panca, kind: bench}
poses:
  a: {body: {pitch: -90}, hip: -5, knee: 92, ankle: 7, shoulder: 90, forearm: 85}
phases: [{hold: a, seconds: 1}]
contacts: {back: panca, foot_l: floor, foot_r: floor}
";
        let (report, motion) = validate(&spec::parse(ex).unwrap(), &body, &rig);
        assert!(report.ok && report.warnings.is_empty(), "{:#?}", report.warnings);
        let a = &report.poses["a"];
        assert!(a.balance_cm.is_some_and(|b| b > 0.0), "{a:?}");
        let m = motion.unwrap();
        let bench = m.frame(&body, &rig, 0.0).props.into_iter().find_map(|p| match p {
            Prop::Bench { top, .. } => Some(top),
            _ => None,
        });
        assert!(
            bench.is_some_and(|t| (t.y - equipment::BENCH_HEIGHT).abs() < 1e-4),
            "{bench:?}"
        );
    }

    /// The lowest point of a contact site in a pose, metres.
    fn site_low(m: &Motion, body: &Body, pose: &Pose, site: &str) -> f32 {
        let c = m.contacts.iter().find(|c| c.site == site).unwrap();
        lowest(&skin(body, &joint_mats(pose, body), &c.verts))
    }

    #[test]
    fn a_lifted_contact_leaves_its_surface_and_eases_back() {
        let (body, rig) = setup();
        let ex = "
poses:
  quad: {body: {pitch: 90}, hip: 90, knee: 90, ankle: -30, shoulder: 80, elbow: 25, wrist: -80}
  reach: {lift: [hand_r, knee_l], body: {pitch: 90}, hip_l: 0, knee_l: 0, hip_r: 90, knee_r: 90, shoulder_l: 80, elbow_l: 25, wrist_l: -80, shoulder_r: 170}
phases:
  - {from: quad, to: reach, kind: concentric}
  - {from: reach, to: quad, kind: eccentric}
tempo: 2-2
contacts: {hand_l: floor, hand_r: floor, knee_l: floor, knee_r: floor}
";
        let (report, motion) = validate(&spec::parse(ex).unwrap(), &body, &rig);
        assert!(report.ok, "{:#?}", report.errors);
        let m = motion.unwrap();
        let reach = m.pose_names.iter().position(|n| n == "reach").unwrap();
        let lifted: Vec<&str> = m
            .contacts
            .iter()
            .zip(m.hold_of(reach))
            .filter(|(_, w)| *w == 0.0)
            .map(|(c, _)| c.site.as_str())
            .collect();
        assert_eq!(lifted, ["hand_r", "knee_l"]);
        assert!(m.hold_of(0).iter().all(|w| *w == 1.0));
        let pose = m.place_pose(&body, &rig, reach).pose.unwrap();
        for (site, off) in [("hand_r", true), ("knee_l", true), ("hand_l", false), ("knee_r", false)] {
            let low = site_low(&m, &body, &pose, site);
            assert_eq!(low > 0.1, off, "{site} {low}");
            assert!(off || low.abs() < 0.02, "{site} {low}");
        }
        let placed = &report.poses["reach"].placement;
        assert!(!placed.contacts_cm.contains_key("hand_r"), "{placed:?}");
        // Half way the lifted contacts are half held, the others whole.
        let half: Vec<f32> = m.hold_at(1.0);
        assert!(half.iter().all(|w| *w == 1.0 || (*w - 0.5).abs() < 1e-3), "{half:?}");
        let up = m.frame(&body, &rig, 1.0).pose;
        assert!(site_low(&m, &body, &up, "hand_r") > 0.02);
    }

    #[test]
    fn only_free_contacts_lift_and_each_holds_somewhere() {
        let (body, rig) = setup();
        for (poses, contacts, at) in [
            (
                "{a: {lift: [foot_l]}, b: {lift: [foot_l]}}",
                "{foot_l: floor, foot_r: floor}",
                "contacts.foot_l",
            ),
            (
                "{a: {}, b: {lift: [hand_r]}}",
                "{foot_l: floor, foot_r: floor, hand_r: db}",
                "poses.b.lift",
            ),
            (
                "{a: {}, b: {lift: [knee_l]}}",
                "{foot_l: floor, foot_r: floor}",
                "poses.b.lift",
            ),
            (
                "{a: {}, b: {lift: 3}}",
                "{foot_l: floor, foot_r: floor}",
                "poses.b.lift",
            ),
        ] {
            let ex = format!(
                "equipment:\n  - {{id: db, kind: dumbbell, mass: 5}}\nposes: {poses}\nphases: [{{from: a, to: b}}, {{from: b, to: a}}]\ntempo: 1-1\ncontacts: {contacts}\n"
            );
            let (report, _) = validate(&spec::parse(&ex).unwrap(), &body, &rig);
            assert!(
                !report.ok && report.errors.iter().any(|e| e.at == at),
                "{poses} {contacts}: {:#?}",
                report.errors
            );
        }
    }

    #[test]
    fn forearms_bear_a_plank() {
        let (body, rig) = setup();
        let ex = "
poses:
  hold: {body: {pitch: 75}, shoulder: 90, elbow: 90, hip: 0, knee: 0, ankle: 20}
phases: [{hold: hold, seconds: 20}]
contacts: {forearm_l: floor, forearm_r: floor, toes_l: floor, toes_r: floor}
";
        let (report, motion) = validate(&spec::parse(ex).unwrap(), &body, &rig);
        assert!(report.ok && report.warnings.is_empty(), "{:#?}", report.warnings);
        let m = motion.unwrap();
        let pose = m.place_pose(&body, &rig, 0).pose.unwrap();
        for site in ["forearm_l", "forearm_r", "toes_l", "toes_r"] {
            assert!(site_low(&m, &body, &pose, site).abs() < 0.015, "{site}");
        }
        assert!(report.poses["hold"].balance_cm.is_some_and(|b| b > 0.0));
    }

    #[test]
    fn a_contact_takes_its_place_in_the_first_pose_that_holds_it() {
        let (body, rig) = setup();
        // Standing first, then sitting: the chair goes where the seat lands.
        let ex = "
equipment:
  - {id: sedia, kind: chair}
poses:
  stand: {lift: [seat], shoulder: 90}
  sit: {body: {pitch: 15}, hip: 95, knee: 95, ankle: 5, shoulder: 90}
phases:
  - {from: stand, to: sit, kind: eccentric}
  - {from: sit, to: stand, kind: concentric}
tempo: 3-2
contacts: {seat: sedia, foot_l: floor, foot_r: floor}
";
        let (report, motion) = validate(&spec::parse(ex).unwrap(), &body, &rig);
        assert!(
            report.ok && report.warnings.is_empty(),
            "{:#?} {:#?}",
            report.errors,
            report.warnings
        );
        let m = motion.unwrap();
        let sit = m.pose_names.iter().position(|n| n == "sit").unwrap();
        let pose = m.place_pose(&body, &rig, sit).pose.unwrap();
        assert!((site_low(&m, &body, &pose, "seat") - equipment::CHAIR_HEIGHT).abs() < 0.015);
        let placed = &report.poses["sit"].placement;
        assert!(placed.ik_degrees.values().all(|d| d.abs() < 10.0), "{placed:?}");
        // The feet stay where standing put them.
        let stand = m.place_pose(&body, &rig, 0).pose.unwrap();
        for f in ["foot_l", "foot_r"] {
            let c = m.contacts.iter().find(|c| c.site == f).unwrap();
            let at = |p: &Pose| centroid(&skin(&body, &joint_mats(p, &body), &c.verts));
            assert!((at(&pose) - at(&stand)).with_y(0.0).length() < 0.015, "{f}");
        }
    }

    #[test]
    fn a_chair_takes_the_seat_and_lets_it_go() {
        let (body, rig) = setup();
        let ex = "
equipment:
  - {id: sedia, kind: chair}
poses:
  sit: {body: {pitch: 15}, hip: 95, knee: 95, ankle: 5, shoulder: 90}
  stand: {lift: [seat], shoulder: 90}
phases:
  - {from: sit, to: stand, kind: concentric}
  - {from: stand, to: sit, kind: eccentric}
tempo: 2-3
contacts: {seat: sedia, foot_l: floor, foot_r: floor}
";
        let (report, motion) = validate(&spec::parse(ex).unwrap(), &body, &rig);
        assert!(report.ok && report.warnings.is_empty(), "{:#?}", report.warnings);
        let m = motion.unwrap();
        let sit = m.place_pose(&body, &rig, 0).pose.unwrap();
        assert!((site_low(&m, &body, &sit, "seat") - equipment::CHAIR_HEIGHT).abs() < 0.015);
        let stand = m.place_pose(&body, &rig, 1).pose.unwrap();
        assert!(site_low(&m, &body, &stand, "seat") > equipment::CHAIR_HEIGHT + 0.2);
        let chair = m.frame(&body, &rig, 0.0).props.into_iter().find_map(|p| match p {
            Prop::Chair { seat, front } => Some((seat, front)),
            _ => None,
        });
        // Under the seat, facing the way the thighs point (forward, +Z).
        let (seat, front) = chair.unwrap();
        assert!(
            (seat.y - equipment::CHAIR_HEIGHT).abs() < 1e-4 && front.z > 0.9,
            "{seat} {front}"
        );
    }

    #[test]
    fn a_box_lifts_the_foot_on_it() {
        let (body, rig) = setup();
        let ex = "
equipment:
  - {id: step, kind: box, height: 0.3}
poses:
  down: {hip_r: 70, knee_r: 85, ankle_r: 15}
  up: {lift: [foot_l], hip_l: 30, knee_l: 70}
phases:
  - {from: down, to: up, kind: concentric}
  - {from: up, to: down, kind: eccentric}
tempo: 2-2
contacts: {foot_r: step, foot_l: floor}
";
        let (report, motion) = validate(&spec::parse(ex).unwrap(), &body, &rig);
        assert!(report.ok, "{:#?}", report.errors);
        let m = motion.unwrap();
        for (i, l, r) in [(0, 0.0, 0.3), (1, f32::NAN, 0.3)] {
            let pose = m.place_pose(&body, &rig, i).pose.unwrap();
            assert!((site_low(&m, &body, &pose, "foot_r") - r).abs() < 0.015, "{i}");
            let left = site_low(&m, &body, &pose, "foot_l");
            assert!(if l.is_nan() { left > 0.3 } else { left.abs() < 0.015 }, "{i} {left}");
        }
        let top = m.frame(&body, &rig, 0.0).props.into_iter().find_map(|p| match p {
            Prop::Box { top, .. } => Some(top),
            _ => None,
        });
        assert!(top.is_some_and(|t| (t.y - 0.3).abs() < 1e-4), "{top:?}");
    }

    #[test]
    fn a_band_between_the_hands_pulls_them_together() {
        let (body, rig) = setup();
        let ex = "
equipment:
  - {id: el, kind: band, anchor: hands, force: 3, rest: 0.4}
poses:
  close: {shoulder: 90, forearm: 0}
  open: {shoulder: {flexion: 90, abduction: 60}, forearm: 0}
phases:
  - {from: close, to: open, kind: concentric}
  - {from: open, to: close, kind: eccentric}
tempo: 2-2
contacts: {hand_l: el, hand_r: el, foot_l: floor, foot_r: floor}
";
        let (report, motion) = validate(&spec::parse(ex).unwrap(), &body, &rig);
        assert!(report.ok, "{:#?}", report.errors);
        let kg = |p: &str| report.poses[p].equipment["el"].kg;
        assert!(kg("open") > kg("close") + 1.0, "{} {}", kg("close"), kg("open"));
        let load = &report.poses["open"].load;
        assert!(
            load.iter().any(|(a, _)| a == "shoulder_l horizontal_abduction"),
            "{load:?}"
        );
        let m = motion.unwrap();
        let bands = m
            .frame(&body, &rig, 2.0)
            .props
            .into_iter()
            .filter(|p| matches!(p, Prop::Band { .. }))
            .count();
        assert_eq!(bands, 1);
        // One hand alone does not hold it.
        let one = ex.replace("hand_l: el, ", "");
        let (report, _) = validate(&spec::parse(&one).unwrap(), &body, &rig);
        assert!(
            report.errors.iter().any(|e| e.at == "equipment[0].anchor"),
            "{:#?}",
            report.errors
        );
    }

    #[test]
    fn the_library_validates_cleanly() {
        let (body, rig) = setup();
        for (name, text) in crate::exercises::NOTES {
            let ex = spec::parse(&spec::block_of_note(text).unwrap()).unwrap();
            let (report, _) = validate(&ex, &body, &rig);
            assert!(
                report.ok && report.warnings.is_empty(),
                "{name}: {:#?} {:#?}",
                report.errors,
                report.warnings
            );
        }
    }

    #[test]
    fn the_library_validates_cleanly_on_the_woman() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/anny-female.glb");
        let body = Body::from_glb(&std::fs::read(path).unwrap()).unwrap();
        let rig = Rig::new(&body).unwrap();
        for (name, text) in crate::exercises::NOTES {
            let ex = spec::parse(&spec::block_of_note(text).unwrap()).unwrap();
            let (report, _) = validate_on(&ex, &body, &rig, false);
            assert!(
                report.ok && report.warnings.is_empty(),
                "{name}: {:#?} {:#?}",
                report.errors,
                report.warnings
            );
        }
    }

    #[test]
    fn equipment_goes_only_where_it_can() {
        let (body, rig) = setup();
        for (contacts, at) in [
            ("{foot_l: db, foot_r: floor}", "contacts.foot_l"),
            ("{back: bar, foot_l: floor, foot_r: floor}", "contacts.back"),
            ("{seat: trx, foot_l: floor, foot_r: floor}", "contacts.seat"),
            ("{foot_l: band, foot_r: floor, hand_l: band}", "contacts.foot_l"),
        ] {
            let ex = format!(
                "equipment:\n  - {{id: db, kind: dumbbell, mass: 5}}\n  - {{id: bar, kind: pullup_bar}}\n  - {{id: trx, kind: suspension}}\n  - {{id: band, kind: band, anchor: feet}}\nposes: {{a: {{}}}}\nphases: [{{hold: a, seconds: 1}}]\ncontacts: {contacts}\n"
            );
            let (report, _) = validate(&spec::parse(&ex).unwrap(), &body, &rig);
            assert!(
                !report.ok && report.errors.iter().any(|e| e.at == at),
                "{contacts}: {:#?}",
                report.errors
            );
        }
    }
}
