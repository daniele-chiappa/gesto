//! The editor's handles on a key pose: the hands, the feet, the pelvis and
//! the head. Dragging one gives the angles that take it where the pointer
//! is, each joint inside its ranges: a hand or a foot moves its limb (two-
//! bone IK, the hand keeping its turn at the wrist, the foot its own turn in
//! the world); the pelvis moves with the limbs that rest on the floor or
//! hang from a bar staying where they are (a squat is the pelvis pulled
//! down); the head bends the trunk.

use glam::Vec3;

use crate::joints::{Rig, Side, Table};
use crate::motion::{Limb, two_bone, world_rotations};
use crate::spec::{Exercise, JointValue};
use crate::{Body, Pose, catalog};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Hand(Side),
    Foot(Side),
    Pelvis,
    Head,
}

impl Handle {
    pub const ALL: [Handle; 6] = [
        Handle::Hand(Side::Left),
        Handle::Hand(Side::Right),
        Handle::Foot(Side::Left),
        Handle::Foot(Side::Right),
        Handle::Pelvis,
        Handle::Head,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Handle::Hand(Side::Left) => "hand_l",
            Handle::Hand(Side::Right) => "hand_r",
            Handle::Foot(Side::Left) => "foot_l",
            Handle::Foot(Side::Right) => "foot_r",
            Handle::Pelvis => "pelvis",
            Handle::Head => "head",
        }
    }

    pub fn parse(id: &str) -> Option<Handle> {
        Handle::ALL.into_iter().find(|h| h.id() == id)
    }
}

const fn sfx(side: Side) -> &'static str {
    match side {
        Side::Left => "L",
        Side::Right => "R",
    }
}

const fn sided(side: Side) -> &'static str {
    match side {
        Side::Left => "l",
        Side::Right => "r",
    }
}

/// How the contacts hold the limbs: `[left, right]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pins {
    /// A foot, the toes or a knee on the floor or a mat.
    pub legs: [bool; 2],
    /// A hand on the floor or a mat.
    pub arms: [bool; 2],
    /// A hand on the body or a bar: the IK finds the arm's angles.
    pub held: [bool; 2],
}

impl Pins {
    /// What holds the limbs in `pose`: its contacts, less those it lifts.
    pub fn of(ex: &Exercise, pose: &str) -> Pins {
        let mut pins = Pins::default();
        let bar = |s: &str| ex.equipment.iter().any(|e| e.id == s && e.kind == "pullup_bar") || s == "pullup_bar";
        let lifted: Vec<String> = match ex.poses.get(pose).and_then(|p| p.get("lift")) {
            Some(JointValue::List(l)) => l.clone(),
            Some(JointValue::Name(n)) => vec![n.clone()],
            _ => Vec::new(),
        };
        for (site, surface) in ex.contacts.iter().filter(|(s, _)| !lifted.contains(s)) {
            let k = match site.rsplit_once('_') {
                Some((_, "l")) => 0,
                Some((_, "r")) => 1,
                _ => continue,
            };
            let on_body = catalog::BODY_SURFACES.iter().any(|(n, _)| n == surface);
            if site.starts_with("hand") {
                if on_body || bar(surface) {
                    pins.held[k] = true;
                } else {
                    pins.arms[k] = true;
                }
            } else if site.starts_with("foot") || site.starts_with("toes") || site.starts_with("knee") {
                pins.legs[k] = true;
            }
        }
        pins
    }
}

/// Whether a handle can be dragged in a pose: `first` is the pose the
/// repetition starts in, where the contacts take their places; in the
/// others a limb resting on the floor stays there. None: it can; else why
/// not.
pub fn locked(h: Handle, pins: &Pins, first: bool) -> Option<&'static str> {
    let k = |s: Side| if s == Side::Left { 0 } else { 1 };
    match h {
        Handle::Hand(s) if pins.held[k(s)] => Some("held"),
        Handle::Hand(s) if pins.arms[k(s)] && !first => Some("pinned"),
        Handle::Foot(s) if pins.legs[k(s)] && !first => Some("pinned"),
        Handle::Pelvis if !pins.legs.iter().chain(&pins.arms).any(|p| *p) => Some("free"),
        _ => None,
    }
}

/// Where a handle sits on a posed body.
pub fn point(body: &Body, pose: &Pose, h: Handle) -> Option<Vec3> {
    let p = pose.joint_positions(body);
    let at = |n: &str| body.bone(n).map(|b| p[b]);
    Some(match h {
        Handle::Hand(s) => (at(&format!("wrist.{}", sfx(s)))? + at(&format!("finger3-1.{}", sfx(s)))?) * 0.5,
        Handle::Foot(s) => (at(&format!("foot.{}", sfx(s)))? + at(&format!("toe3-1.{}", sfx(s)))?) * 0.5,
        Handle::Pelvis => (at("upperleg01.L")? + at("upperleg01.R")?) * 0.5,
        Handle::Head => {
            let (neck, head) = (at("neck03")?, at("head")?);
            head + (head - neck).normalize_or_zero() * 0.09
        }
    })
}

fn limb(body: &Body, rig: &Rig, arm: bool, s: Side) -> Option<Limb> {
    let (upper, hinge, end) = if arm {
        ("shoulder", "elbow", "wrist")
    } else {
        ("hip", "knee", "foot")
    };
    Some(Limb {
        upper: rig.joint_index(&format!("{upper}_{}", sided(s)))?,
        hinge: rig.joint_index(&format!("{hinge}_{}", sided(s)))?,
        end: body.bone(&format!("{end}.{}", sfx(s)))?,
    })
}

/// A drag under way: the pose placed as the drag started, its table as
/// written, the handle and where it was.
#[derive(Clone, Debug)]
pub struct Grab {
    pub handle: Handle,
    pub pose: Pose,
    pub table: Table,
    pub start: Vec3,
    pub pins: Pins,
}

impl Grab {
    pub fn new(body: &Body, handle: Handle, pose: Pose, table: Table, pins: Pins) -> Option<Grab> {
        let start = point(body, &pose, handle)?;
        Some(Grab {
            handle,
            pose,
            table,
            start,
            pins,
        })
    }

    /// The angles that take the handle to `target`: each joint it moves,
    /// with its whole row, inside its ranges. Each round moves the limbs
    /// with the two-bone IK, then poses their joints from the angles read
    /// back, which brings the clavicle along and the wrist back to its
    /// written angles; the next round takes what that moved away.
    pub fn reach(&self, body: &Body, rig: &Rig, target: Vec3) -> Vec<(usize, [f32; 3])> {
        const ROUNDS: usize = 3;
        const CLOSE: f32 = 0.003;
        let mut pose = self.pose.clone();
        let mut rows = Vec::new();
        match self.handle {
            Handle::Hand(s) | Handle::Foot(s) => {
                let arm = matches!(self.handle, Handle::Hand(_));
                let Some(l) = limb(body, rig, arm, s) else {
                    return Vec::new();
                };
                let joint = |n: &str| rig.joint_index(&format!("{n}_{}", sided(s)));
                let (read, tail): (Vec<usize>, Vec<usize>) = if arm {
                    (
                        vec![l.upper, l.hinge],
                        ["forearm", "wrist"].iter().filter_map(|n| joint(n)).collect(),
                    )
                } else {
                    (
                        vec![l.upper, l.hinge].into_iter().chain(joint("ankle")).collect(),
                        Vec::new(),
                    )
                };
                for _ in 0..ROUNDS {
                    let now = point(body, &pose, self.handle).unwrap_or(self.start);
                    if (target - now).length() < CLOSE {
                        break;
                    }
                    two_bone(body, rig, &mut pose, &self.table, &l, target - now, None);
                    rows = self.settle(body, rig, &mut pose, &read, &tail);
                }
            }
            Handle::Pelvis => {
                let pinned: Vec<(Limb, Option<usize>)> = [(false, self.pins.legs), (true, self.pins.arms)]
                    .into_iter()
                    .flat_map(|(arm, pins)| {
                        [Side::Left, Side::Right]
                            .into_iter()
                            .enumerate()
                            .filter(move |(k, _)| pins[*k])
                            .filter_map(move |(_, s)| {
                                let ankle = if arm {
                                    None
                                } else {
                                    rig.joint_index(&format!("ankle_{}", sided(s)))
                                };
                                Some((limb(body, rig, arm, s)?, ankle))
                            })
                    })
                    .collect();
                let read: Vec<usize> = pinned
                    .iter()
                    .flat_map(|(l, ankle)| [l.upper, l.hinge].into_iter().chain(*ankle))
                    .collect();
                let before = pose.joint_positions(body);
                pose.root_offset += target - self.start;
                for _ in 0..ROUNDS {
                    let now = pose.joint_positions(body);
                    if pinned
                        .iter()
                        .all(|(l, _)| (before[l.end] - now[l.end]).length() < CLOSE)
                    {
                        break;
                    }
                    for (l, _) in &pinned {
                        let now = pose.joint_positions(body)[l.end];
                        two_bone(body, rig, &mut pose, &self.table, l, before[l.end] - now, None);
                    }
                    rows = self.settle(body, rig, &mut pose, &read, &[]);
                }
            }
            Handle::Head => return self.bend(body, rig, target),
        }
        rows
    }

    /// Reads the angles of `read` off the pose, brings them inside their
    /// ranges and poses them (the clavicle with the shoulder); the joints
    /// of `tail` go back to their written angles.
    fn settle(
        &self,
        body: &Body,
        rig: &Rig,
        pose: &mut Pose,
        read: &[usize],
        tail: &[usize],
    ) -> Vec<(usize, [f32; 3])> {
        let world = world_rotations(pose, body);
        let rows: Vec<(usize, [f32; 3])> = read
            .iter()
            .filter_map(|&j| {
                let mut row = rig.angles_of(body, &world, j, Some(&self.table[j]))?;
                inside(rig, j, &mut row);
                Some((j, row))
            })
            .collect();
        for (j, row) in &rows {
            rig.pose_joint(pose, *j, row);
        }
        for &j in tail {
            rig.pose_joint(pose, j, &self.table[j]);
        }
        rows
    }

    /// The trunk's flexion and side bend that take the head nearest
    /// `target` (damped least squares on a numerical Jacobian).
    fn bend(&self, body: &Body, rig: &Rig, target: Vec3) -> Vec<(usize, [f32; 3])> {
        let Some(j) = rig.joint_index("trunk") else {
            return Vec::new();
        };
        let at = |row: &[f32; 3]| {
            let mut p = self.pose.clone();
            rig.pose_joint(&mut p, j, row);
            point(body, &p, Handle::Head).unwrap_or(self.start)
        };
        let mut row = self.table[j];
        for _ in 0..5 {
            let p = at(&row);
            let e = target - p;
            if e.length() < 0.002 {
                break;
            }
            const H: f32 = 2.0;
            let d: [Vec3; 2] = std::array::from_fn(|k| {
                let mut r = row;
                r[k] += H;
                (at(&r) - p) / H
            });
            // (JᵀJ + λI) x = Jᵀe
            let lambda = 1e-6;
            let (a, b, c) = (d[0].dot(d[0]) + lambda, d[0].dot(d[1]), d[1].dot(d[1]) + lambda);
            let (g0, g1) = (d[0].dot(e), d[1].dot(e));
            let det = a * c - b * b;
            if det.abs() < 1e-12 {
                break;
            }
            let x = [(c * g0 - b * g1) / det, (a * g1 - b * g0) / det];
            for k in 0..2 {
                row[k] += x[k].clamp(-30.0, 30.0);
            }
            inside(rig, j, &mut row);
        }
        vec![(j, row)]
    }
}

/// A row brought inside its joint's ranges, the coupled ones included.
fn inside(rig: &Rig, j: usize, row: &mut [f32; 3]) {
    for (k, d) in rig.joints[j].dofs.iter().enumerate() {
        row[k] = row[k].clamp(d.min, d.max);
    }
    rig.clamp(j, row);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::Motion;
    use crate::spec;

    fn setup() -> (Body, Rig) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/anny-male.glb");
        let body = Body::from_glb(&std::fs::read(path).unwrap()).unwrap();
        let rig = Rig::new(&body).unwrap();
        (body, rig)
    }

    fn placed(body: &Body, rig: &Rig, yaml: &str, pose_name: &str) -> (Motion, Pose, Table, Pins) {
        let ex = spec::parse(yaml).unwrap();
        let (m, issues) = Motion::compile(&ex, body, rig);
        let m = m.unwrap_or_else(|| panic!("{issues:?}"));
        let i = m.pose_names.iter().position(|n| n == pose_name).unwrap();
        let table = m.tables[i].clone();
        let pose = m.place_pose(body, rig, i).pose.unwrap();
        (m, pose, table, Pins::of(&ex, pose_name))
    }

    fn posed(body: &Body, rig: &Rig, m: &Motion, table: &Table, rows: &[(usize, [f32; 3])]) -> Pose {
        let mut t = table.clone();
        for (j, r) in rows {
            t[*j] = *r;
        }
        m.place(body, rig, &t).pose.unwrap()
    }

    const STAND: &str = "poses: {a: {}, b: {hip: 30, knee: 40, ankle: 15}}\nphases: [{from: a, to: b}]\ntempo: 2\ncontacts: {foot_l: floor, foot_r: floor}\n";

    #[test]
    fn a_hand_goes_where_it_is_dragged() {
        let (body, rig) = setup();
        let (m, pose, table, pins) = placed(&body, &rig, STAND, "a");
        let g = Grab::new(&body, Handle::Hand(Side::Left), pose, table.clone(), pins).unwrap();
        // Forward and up, in reach.
        let target = g.start + Vec3::new(0.0, 0.35, 0.35);
        let rows = g.reach(&body, &rig, target);
        let names: Vec<&str> = rows.iter().map(|(j, _)| rig.joints[*j].name).collect();
        assert_eq!(names, ["shoulder_l", "elbow_l"]);
        let got = point(&body, &posed(&body, &rig, &m, &table, &rows), Handle::Hand(Side::Left)).unwrap();
        assert!((got - target).length() < 0.03, "{got} vs {target}");
        // Out of reach: as far as the arm goes, the joints in range.
        let rows = g.reach(&body, &rig, g.start + Vec3::new(0.0, 3.0, -2.0));
        for (j, r) in &rows {
            assert!(
                rig.strain(*j, r).unwrap_or(0.0) <= 1.0 + 1e-3,
                "{} {r:?}",
                rig.joints[*j].name
            );
        }
    }

    #[test]
    fn pulling_the_pelvis_down_squats_on_the_feet() {
        let (body, rig) = setup();
        let (m, pose, table, pins) = placed(&body, &rig, STAND, "a");
        assert_eq!(locked(Handle::Pelvis, &pins, true), None);
        assert_eq!(locked(Handle::Foot(Side::Left), &pins, false), Some("pinned"));
        let feet =
            |p: &Pose| [Handle::Foot(Side::Left), Handle::Foot(Side::Right)].map(|h| point(&body, p, h).unwrap());
        let before = feet(&pose);
        let g = Grab::new(&body, Handle::Pelvis, pose, table.clone(), pins).unwrap();
        let rows = g.reach(&body, &rig, g.start + Vec3::new(0.0, -0.25, -0.08));
        let knee = rows.iter().find(|(j, _)| rig.joints[*j].name == "knee_l").unwrap().1[0];
        assert!(knee > 40.0, "knee {knee}");
        let after = posed(&body, &rig, &m, &table, &rows);
        let pelvis = point(&body, &after, Handle::Pelvis).unwrap();
        assert!(pelvis.y < g.start.y - 0.15, "{pelvis} from {}", g.start);
        for (a, b) in feet(&after).iter().zip(before) {
            assert!((*a - b).length() < 0.04, "{a} vs {b}");
        }
    }

    #[test]
    fn the_head_bends_the_trunk() {
        let (body, rig) = setup();
        let (_, pose, table, pins) = placed(&body, &rig, STAND, "a");
        let g = Grab::new(&body, Handle::Head, pose, table, pins).unwrap();
        let rows = g.reach(&body, &rig, g.start + Vec3::new(0.0, -0.1, 0.3));
        let (j, row) = rows[0];
        assert_eq!(rig.joints[j].name, "trunk");
        assert!(row[0] > 20.0 && row[1].abs() < 5.0, "{row:?}");
    }

    #[test]
    fn held_hands_are_locked() {
        let ex =
            spec::parse("poses: {a: {}}\nphases: [{hold: a}]\ncontacts: {hand_l: hip_l, hand_r: floor}\n").unwrap();
        let pins = Pins::of(&ex, "a");
        assert_eq!(locked(Handle::Hand(Side::Left), &pins, true), Some("held"));
        assert_eq!(locked(Handle::Hand(Side::Right), &pins, true), None);
        assert_eq!(locked(Handle::Hand(Side::Right), &pins, false), Some("pinned"));
        assert_eq!(locked(Handle::Head, &pins, false), None);
        // A pose that lifts the hand lets it move.
        let ex = spec::parse(
            "poses: {a: {}, b: {lift: [hand_r]}}\nphases: [{from: a, to: b}]\ntempo: 1\ncontacts: {hand_r: floor}\n",
        )
        .unwrap();
        assert_eq!(locked(Handle::Hand(Side::Right), &Pins::of(&ex, "b"), false), None);
        assert_eq!(
            locked(Handle::Hand(Side::Right), &Pins::of(&ex, "a"), false),
            Some("pinned")
        );
    }
}
