//! What the pose editor shows of a key pose and how a drag becomes a
//! change of the block: each joint's angles as written and as placed, its
//! ranges for the angles it has, whether its two sides are written as one;
//! the handles that can move; a handle's new angles as an [`Op`].

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::edit::{Op, row_of};
use crate::handles::{Handle, Pins, locked};
use crate::joints::{Rig, Side, Table};
use crate::motion::world_rotations;
use crate::spec::{Exercise, JointValue};
use crate::{Body, Pose};

/// The pose the repetition starts in: there the contacts take their places.
pub fn first_pose(ex: &Exercise) -> Option<&str> {
    let p = ex.phases.first()?;
    p.from.as_deref().or(p.hold.as_deref())
}

fn keys(ex: &Exercise, pose: &str) -> Vec<(String, JointValue)> {
    ex.poses
        .get(pose)
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default()
}

fn base(name: &str) -> &str {
    name.strip_suffix("_l")
        .or_else(|| name.strip_suffix("_r"))
        .unwrap_or(name)
}

/// The angle table a pose writes (no hand rows).
pub fn written_table(rig: &Rig, ex: &Exercise, pose: &str) -> Table {
    let keys = keys(ex, pose);
    rig.joints
        .iter()
        .enumerate()
        .map(|(j, joint)| row_of(rig, &keys, base(joint.name), j))
        .collect()
}

/// A key pose for the editor: by joint (the body's own turn left out, the
/// contacts decide it), the angles written and placed, each degree of
/// freedom's range for the joint's other angles, how near the end of its
/// coupled range it is; the hands' shapes and the effort as written; the
/// handles and why some cannot move.
pub fn info(body: &Body, rig: &Rig, ex: &Exercise, pose: &str, placed: Option<&Pose>) -> Value {
    let keys = keys(ex, pose);
    let table = written_table(rig, ex, pose);
    let world = placed.map(|p| world_rotations(p, body));
    let pins = Pins::of(ex, pose);
    let first = first_pose(ex) == Some(pose);
    let has = |k: &str| keys.iter().any(|(n, _)| n == k);
    let joints: Vec<Value> = rig
        .joints
        .iter()
        .enumerate()
        .filter(|(_, j)| j.name != "body")
        .map(|(j, joint)| {
            let row = table[j];
            let b = base(joint.name);
            let side = joint.side.map(|s| if s == Side::Left { "l" } else { "r" });
            let placed_row = world
                .as_ref()
                .and_then(|w| rig.angles_of(body, w, j, Some(&row)))
                .unwrap_or(row);
            let held = joint.side.is_some_and(|s| {
                let k = if s == Side::Left { 0 } else { 1 };
                pins.held[k] && matches!(b, "shoulder" | "elbow" | "forearm" | "wrist")
            });
            let dofs: Vec<Value> = joint
                .dofs
                .iter()
                .enumerate()
                .map(|(k, d)| {
                    let (lo, hi) = rig.range(j, &row, k);
                    json!({
                        "dof": d.dof.name(),
                        "value": row[k],
                        "placed": (placed_row[k] * 10.0).round() / 10.0,
                        "lo": lo, "hi": hi, "min": d.min, "max": d.max,
                    })
                })
                .collect();
            json!({
                "name": joint.name,
                "base": b,
                "side": side,
                "linked": side.is_none() || !(has(&format!("{b}_l")) || has(&format!("{b}_r"))),
                "written": has(b) || has(joint.name),
                "held": held,
                "strain": rig.strain(j, &row),
                "dofs": dofs,
            })
        })
        .collect();
    let shape = |k: &str| {
        keys.iter().find(|(n, _)| n == k).and_then(|(_, v)| match v {
            JointValue::Name(s) => Some(s.clone()),
            _ => None,
        })
    };
    let effort = keys.iter().find(|(n, _)| n == "effort").and_then(|(_, v)| match v {
        JointValue::Primary(x) => Some(*x),
        _ => None,
    });
    let lift: Vec<String> = match keys.iter().find(|(n, _)| n == "lift").map(|(_, v)| v) {
        Some(JointValue::List(l)) => l.clone(),
        Some(JointValue::Name(n)) => vec![n.clone()],
        _ => Vec::new(),
    };
    let handles: BTreeMap<&str, Option<&str>> =
        Handle::ALL.iter().map(|h| (h.id(), locked(*h, &pins, first))).collect();
    json!({
        "name": pose,
        "first": first,
        "effort": effort,
        "lift": lift,
        "hands": {
            "both": shape("hand"),
            "l": shape("hand_l").or(shape("hand")),
            "r": shape("hand_r").or(shape("hand")),
            "split": has("hand_l") || has("hand_r"),
        },
        "joints": joints,
        "handles": handles,
    })
}

/// Below this change (degrees) a degree of freedom the drag moved keeps
/// its written angle: the IK's jitter.
const JITTER: f32 = 1.5;
/// A degree of freedom written as zero stays zero below this (degrees): a
/// hand raised straight forward writes no abduction of 2°.
const NEAR_ZERO: f32 = 3.0;

/// A handle's new angles as a change of the pose: a joint written for
/// both sides (or not written) moves on both, mirrored, unless `alone` or
/// the other side's hand is held by its contact; the pelvis writes each
/// side, which stay one key while they agree. The IK's small jitter is
/// left out ([`JITTER`], [`NEAR_ZERO`]).
pub fn drag_op(rig: &Rig, ex: &Exercise, pose: &str, handle: Handle, rows: &[(usize, [f32; 3])], alone: bool) -> Op {
    let keys = keys(ex, pose);
    let pins = Pins::of(ex, pose);
    let written = written_table(rig, ex, pose);
    let has = |k: &str| keys.iter().any(|(n, _)| n == k);
    let mut joints = BTreeMap::new();
    for (j, row) in rows {
        let joint = &rig.joints[*j];
        let dofs: BTreeMap<String, f32> = joint
            .dofs
            .iter()
            .enumerate()
            .map(|(k, d)| {
                let (old, new) = (written[*j][k], row[k]);
                let v = if (new - old).abs() < JITTER {
                    old
                } else if old == 0.0 && new.abs() < NEAR_ZERO {
                    0.0
                } else {
                    new
                };
                (d.dof.name().to_string(), v)
            })
            .collect();
        let key = match joint.side {
            None => joint.name.to_string(),
            Some(s) => {
                let b = base(joint.name);
                let other = if s == Side::Left { 1 } else { 0 };
                let split = has(&format!("{b}_l")) || has(&format!("{b}_r"));
                let other_held = matches!(handle, Handle::Hand(_)) && pins.held[other];
                if alone || split || other_held || handle == Handle::Pelvis {
                    joint.name.to_string()
                } else {
                    b.to_string()
                }
            }
        };
        joints.insert(key, dofs);
    }
    Op::Angles {
        pose: pose.to_string(),
        joints,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit;
    use crate::handles::Grab;
    use crate::motion::Motion;
    use crate::spec;

    fn setup() -> (Body, Rig) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/anny-male.glb");
        let body = Body::from_glb(&std::fs::read(path).unwrap()).unwrap();
        let rig = Rig::new(&body).unwrap();
        (body, rig)
    }

    const SQUAT: &str = "poses:\n  top: {effort: 0.3}\n  bottom: {hip: 100, knee: 110, ankle: 28, trunk: 22, shoulder: 110, forearm: 85}\nphases:\n  - {from: top, to: bottom, kind: eccentric}\n  - {from: bottom, to: top, kind: concentric}\ntempo: 3-1\ncontacts: {foot_l: floor, foot_r: floor, hand_r: hip_r}\n";

    #[test]
    fn a_pose_as_the_editor_sees_it() {
        let (body, rig) = setup();
        let ex = spec::parse(SQUAT).unwrap();
        let v = info(&body, &rig, &ex, "bottom", None);
        let joint = |n: &str| {
            v["joints"]
                .as_array()
                .unwrap()
                .iter()
                .find(|j| j["name"] == n)
                .unwrap()
                .clone()
        };
        assert_eq!(v["first"], false);
        assert_eq!(joint("hip_l")["dofs"][0]["value"], 100.0);
        assert_eq!(joint("hip_l")["linked"], true);
        assert_eq!(joint("knee_r")["written"], true);
        assert_eq!(joint("elbow_l")["written"], false);
        assert_eq!(joint("shoulder_r")["held"], true);
        assert_eq!(joint("shoulder_l")["held"], false);
        // The shoulder's rotation range for an arm raised 110°.
        let rot = &joint("shoulder_l")["dofs"][2];
        assert!(
            rot["lo"].as_f64().unwrap() > -90.0 && rot["hi"].as_f64().unwrap() < 70.0,
            "{rot}"
        );
        assert_eq!(v["handles"]["foot_l"], "pinned");
        assert_eq!(v["handles"]["hand_r"], "held");
        assert_eq!(v["effort"], Value::Null);
        assert!(v["joints"].as_array().unwrap().iter().all(|j| j["name"] != "body"));
    }

    #[test]
    fn a_dragged_hand_writes_both_arms_unless_alone() {
        let (body, rig) = setup();
        let yaml = SQUAT.replace(", hand_r: hip_r", "");
        let ex = spec::parse(&yaml).unwrap();
        let (m, _) = Motion::compile(&ex, &body, &rig);
        let m = m.unwrap();
        let i = m.pose_names.iter().position(|n| n == "bottom").unwrap();
        let pose = m.place_pose(&body, &rig, i).pose.unwrap();
        let g = Grab::new(
            &body,
            Handle::Hand(Side::Left),
            pose,
            m.tables[i].clone(),
            Pins::of(&ex, "bottom"),
        )
        .unwrap();
        // Out to the side and up: the shoulder and the elbow move.
        let rows = g.reach(&body, &rig, g.start + glam::Vec3::new(0.25, 0.25, -0.1));
        let both = drag_op(&rig, &ex, "bottom", Handle::Hand(Side::Left), &rows, false);
        let text = edit::apply(&yaml, &both, &rig).unwrap();
        let after = spec::parse(&text).unwrap();
        assert!(
            matches!(after.poses["bottom"]["shoulder"], JointValue::Dofs(_)),
            "{text}"
        );
        assert!(after.poses["bottom"].contains_key("elbow"), "{text}");
        assert!(!after.poses["bottom"].contains_key("shoulder_l"));
        let alone = drag_op(&rig, &ex, "bottom", Handle::Hand(Side::Left), &rows, true);
        let text = edit::apply(&yaml, &alone, &rig).unwrap();
        let after = spec::parse(&text).unwrap();
        assert!(after.poses["bottom"].contains_key("shoulder_l"), "{text}");
        assert_eq!(after.poses["bottom"]["shoulder_r"], JointValue::Primary(110.0));
    }
}
