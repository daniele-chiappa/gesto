//! The editor's changes, written back into an exercise's block.
//!
//! An [`Op`] changes the exercise (an angle of a pose, the phases, the
//! contacts…); [`apply`] writes the change into the block's text. Only the
//! entry that changed is rewritten (one pose, the phases, the tempo), so
//! the rest of the text, comments included, stays as the author wrote it.
//! The result is read back and must give the exercise the change calls
//! for; when it does not, the whole section is rewritten, and failing that
//! the whole block, in a fixed layout.
//!
//! In a pose, `hip` sets both sides and `hip_l` / `hip_r` one: a change to
//! one side of a joint written for both splits it only when the sides come
//! to differ, and a joint written for one side stays that way.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::joints::{Dof, HandShape, Rig};
use crate::spec::{self, Equipment, Exercise, JointValue, MuscleValue, Phase};

/// A map that keeps its keys in the order written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ordered<V>(pub Vec<(String, V)>);

impl<'de, V: Deserialize<'de>> Deserialize<'de> for Ordered<V> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visit<V>(std::marker::PhantomData<V>);
        impl<'de, V: Deserialize<'de>> Visitor<'de> for Visit<V> {
            type Value = Ordered<V>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a map")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Ordered<V>, A::Error> {
                let mut v: Vec<(String, V)> = Vec::new();
                while let Some((k, x)) = m.next_entry::<String, V>()? {
                    // A key written twice keeps its first place and its last value.
                    match v.iter_mut().find(|(n, _)| *n == k) {
                        Some(e) => e.1 = x,
                        None => v.push((k, x)),
                    }
                }
                Ok(Ordered(v))
            }
        }
        d.deserialize_map(Visit(std::marker::PhantomData))
    }
}

impl<V: Serialize> Serialize for Ordered<V> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.0.iter().map(|(k, v)| (k, v)))
    }
}

/// One change of the editor.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    /// Degrees of freedom of joints of a pose, by joint (`hip_l` one side,
    /// `hip` both) and degree of freedom; the others keep their values.
    /// Each joint's new angles are brought inside its ranges, the coupled
    /// ones included, and rounded to the degree.
    Angles {
        pose: String,
        joints: BTreeMap<String, BTreeMap<String, f32>>,
    },
    /// Writes both sides of a joint as one key (`hip`), with the values of
    /// side `from` ("l" or "r").
    Link {
        pose: String,
        joint: String,
        from: String,
    },
    /// Writes a joint written for both sides as its two sides.
    Unlink {
        pose: String,
        joint: String,
    },
    /// A hand's shape (`side` "l" or "r", none for both); no shape: the
    /// one its contact wants.
    Hand {
        pose: String,
        #[serde(default)]
        side: Option<String>,
        #[serde(default)]
        shape: Option<String>,
    },
    /// The pose's effort, 0..1; none: the default (1).
    /// The contacts a pose lets go of; empty: all of them hold.
    Lift {
        pose: String,
        sites: Vec<String>,
    },
    Effort {
        pose: String,
        #[serde(default)]
        value: Option<f32>,
    },
    /// A new pose after `after` (else last): a copy of pose `copy`, or
    /// `values` (a pose of the library), or empty.
    AddPose {
        name: String,
        #[serde(default)]
        after: Option<String>,
        #[serde(default)]
        copy: Option<String>,
        #[serde(default)]
        values: Option<Ordered<JointValue>>,
    },
    /// Replaces a pose's values (a pose of the library on the chosen one).
    SetPose {
        name: String,
        values: Ordered<JointValue>,
    },
    /// Renames a pose, in the phases too.
    RenamePose {
        from: String,
        to: String,
    },
    /// Removes a pose no phase uses.
    RemovePose {
        name: String,
    },
    Phases {
        phases: Vec<Phase>,
    },
    Tempo {
        #[serde(default)]
        value: Option<String>,
    },
    Reps {
        value: u32,
    },
    Contacts {
        contacts: Ordered<String>,
    },
    Preset {
        #[serde(default)]
        value: Option<String>,
    },
    /// A person's build on the preset; none takes it away.
    Build {
        #[serde(default)]
        value: Option<crate::spec::Build>,
    },
    /// The equipment list, whole.
    Equipment {
        equipment: Vec<Equipment>,
    },
}

/// Applies a change to a block's YAML and gives the new text.
pub fn apply(block: &str, op: &Op, rig: &Rig) -> Result<String, String> {
    let mut model = Model::read(block)?;
    let changes = model.apply(op, rig)?;
    if changes.is_empty() {
        return Ok(block.to_string());
    }
    let want = model.exercise();
    let reads_as = |text: &str| spec::parse(text).is_ok_and(|ex| ex == want);
    for whole_sections in [false, true] {
        if let Some(text) = rewrite(block, &model, &changes, whole_sections)
            && reads_as(&text)
        {
            return Ok(text);
        }
    }
    let text = full(&model);
    if reads_as(&text) {
        Ok(text)
    } else {
        Err("the change could not be written in the block".into())
    }
}

/// The block as the editor lists it: the poses in the order written, the
/// phases, tempo, reps, the contacts in their order, preset and equipment.
pub fn outline(block: &str) -> Result<serde_json::Value, String> {
    let m = Model::read(block)?;
    Ok(serde_json::json!({
        "poses": m.poses.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        "phases": m.ex.phases,
        "tempo": m.ex.tempo,
        "reps": m.ex.reps,
        "contacts": m.contacts,
        "preset": m.ex.preset,
        "build": m.ex.build,
        "equipment": m.ex.equipment,
    }))
}

/// The exercise with the order of its keys as written.
#[derive(Clone, Debug)]
struct Model {
    ex: Exercise,
    poses: Vec<(String, Vec<(String, JointValue)>)>,
    contacts: Vec<(String, String)>,
    /// Top-level keys the block writes.
    written: Vec<String>,
}

/// What changed, for the text.
#[derive(Clone, Debug, PartialEq)]
enum Change {
    Pose(String),
    PoseAdded {
        name: String,
        after: Option<String>,
    },
    PoseRemoved(String),
    PoseRenamed {
        from: String,
        to: String,
    },
    /// A top-level key: its value is new, or gone.
    Top(&'static str),
}

#[derive(Deserialize)]
struct Orders {
    #[serde(default)]
    poses: Ordered<Ordered<IgnoredAny>>,
    #[serde(default)]
    contacts: Ordered<IgnoredAny>,
}

impl Model {
    fn read(block: &str) -> Result<Model, String> {
        let ex = spec::parse(block).map_err(|e| format!("the block does not read: {e}"))?;
        let orders: Orders = serde_saphyr::from_str(block).map_err(|e| e.to_string())?;
        let written: Ordered<IgnoredAny> = serde_saphyr::from_str(block).map_err(|e| e.to_string())?;
        let poses = orders
            .poses
            .0
            .iter()
            .filter_map(|(name, keys)| {
                let pose = ex.poses.get(name)?;
                Some((
                    name.clone(),
                    keys.0
                        .iter()
                        .filter_map(|(k, _)| Some((k.clone(), pose.get(k)?.clone())))
                        .collect(),
                ))
            })
            .collect();
        let contacts = orders
            .contacts
            .0
            .iter()
            .filter_map(|(k, _)| Some((k.clone(), ex.contacts.get(k)?.clone())))
            .collect();
        Ok(Model {
            poses,
            contacts,
            written: written.0.into_iter().map(|(k, _)| k).collect(),
            ex,
        })
    }

    fn exercise(&self) -> Exercise {
        let mut ex = self.ex.clone();
        ex.poses = self
            .poses
            .iter()
            .map(|(n, keys)| (n.clone(), keys.iter().cloned().collect()))
            .collect();
        ex.contacts = self.contacts.iter().cloned().collect();
        ex
    }

    fn pose_mut(&mut self, name: &str) -> Result<&mut Vec<(String, JointValue)>, String> {
        self.poses
            .iter_mut()
            .find(|(n, _)| n == name)
            .map(|(_, k)| k)
            .ok_or_else(|| format!("no pose `{name}`"))
    }

    fn apply(&mut self, op: &Op, rig: &Rig) -> Result<Vec<Change>, String> {
        let mut changes = Vec::new();
        match op {
            Op::Angles { pose, joints } => {
                let keys = self.pose_mut(pose)?;
                let before = keys.clone();
                set_angles(rig, keys, joints)?;
                if *keys != before {
                    changes.push(Change::Pose(pose.clone()));
                }
            }
            Op::Link { pose, joint, from } => {
                let keys = self.pose_mut(pose)?;
                let before = keys.clone();
                let (l, r) = pair(rig, joint)?;
                let rows = (row_of(rig, keys, joint, l), row_of(rig, keys, joint, r));
                let row = match from.as_str() {
                    "l" => rows.0,
                    "r" => rows.1,
                    _ => return Err("`from`: l or r".into()),
                };
                write_pair(rig, keys, joint, (l, r), (row, row), Sides::Link);
                if *keys != before {
                    changes.push(Change::Pose(pose.clone()));
                }
            }
            Op::Unlink { pose, joint } => {
                let keys = self.pose_mut(pose)?;
                let before = keys.clone();
                let (l, r) = pair(rig, joint)?;
                let rows = (row_of(rig, keys, joint, l), row_of(rig, keys, joint, r));
                write_pair(rig, keys, joint, (l, r), rows, Sides::Split);
                if *keys != before {
                    changes.push(Change::Pose(pose.clone()));
                }
            }
            Op::Hand { pose, side, shape } => {
                if let Some(s) = shape
                    && HandShape::parse(s).is_none()
                {
                    let names: Vec<&str> = HandShape::ALL.iter().map(|h| h.name()).collect();
                    return Err(format!("a hand's shape: {}", names.join(", ")));
                }
                let keys = self.pose_mut(pose)?;
                let before = keys.clone();
                set_hand(keys, side.as_deref(), shape.as_deref())?;
                if *keys != before {
                    changes.push(Change::Pose(pose.clone()));
                }
            }
            Op::Lift { pose, sites } => {
                for s in sites {
                    check_name(s)?;
                }
                let keys = self.pose_mut(pose)?;
                let before = keys.clone();
                let at = keys.iter().position(|(k, _)| k == "lift");
                let value = JointValue::List(sites.clone());
                match (sites.is_empty(), at) {
                    (false, Some(i)) => keys[i].1 = value,
                    (false, None) => insert_ranked(keys, "lift", value),
                    (true, Some(i)) => {
                        keys.remove(i);
                    }
                    (true, None) => {}
                }
                if *keys != before {
                    changes.push(Change::Pose(pose.clone()));
                }
            }
            Op::Effort { pose, value } => {
                if value.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
                    return Err("effort: a number from 0 to 1".into());
                }
                let keys = self.pose_mut(pose)?;
                let before = keys.clone();
                let at = keys.iter().position(|(k, _)| k == "effort");
                match (value, at) {
                    (Some(v), Some(i)) => keys[i].1 = JointValue::Primary(round2(*v)),
                    (Some(v), None) => insert_ranked(keys, "effort", JointValue::Primary(round2(*v))),
                    (None, Some(i)) => {
                        keys.remove(i);
                    }
                    (None, None) => {}
                }
                if *keys != before {
                    changes.push(Change::Pose(pose.clone()));
                }
            }
            Op::AddPose {
                name,
                after,
                copy,
                values,
            } => {
                check_name(name)?;
                if self.poses.iter().any(|(n, _)| n == name) {
                    return Err(format!("there is a pose `{name}` already"));
                }
                let keys = match (copy, values) {
                    (Some(c), _) => self
                        .poses
                        .iter()
                        .find(|(n, _)| n == c)
                        .map(|(_, k)| k.clone())
                        .ok_or_else(|| format!("no pose `{c}`"))?,
                    (None, Some(v)) => v.0.clone(),
                    (None, None) => Vec::new(),
                };
                let at = match after {
                    Some(a) => {
                        self.poses
                            .iter()
                            .position(|(n, _)| n == a)
                            .ok_or_else(|| format!("no pose `{a}`"))?
                            + 1
                    }
                    None => self.poses.len(),
                };
                self.poses.insert(at, (name.clone(), keys));
                let after = at.checked_sub(1).map(|i| self.poses[i].0.clone());
                changes.push(Change::PoseAdded {
                    name: name.clone(),
                    after,
                });
            }
            Op::SetPose { name, values } => {
                let keys = self.pose_mut(name)?;
                if *keys != values.0 {
                    *keys = values.0.clone();
                    changes.push(Change::Pose(name.clone()));
                }
            }
            Op::RenamePose { from, to } => {
                check_name(to)?;
                if from == to {
                    return Ok(changes);
                }
                if self.poses.iter().any(|(n, _)| n == to) {
                    return Err(format!("there is a pose `{to}` already"));
                }
                let entry = self
                    .poses
                    .iter_mut()
                    .find(|(n, _)| n == from)
                    .ok_or_else(|| format!("no pose `{from}`"))?;
                entry.0 = to.clone();
                changes.push(Change::PoseRenamed {
                    from: from.clone(),
                    to: to.clone(),
                });
                let mut renamed = false;
                for p in &mut self.ex.phases {
                    for n in [&mut p.from, &mut p.to, &mut p.hold].into_iter().flatten() {
                        if n == from {
                            *n = to.clone();
                            renamed = true;
                        }
                    }
                }
                if renamed {
                    changes.push(Change::Top("phases"));
                }
            }
            Op::RemovePose { name } => {
                let used = self.ex.phases.iter().any(|p| {
                    [&p.from, &p.to, &p.hold]
                        .into_iter()
                        .any(|n| n.as_deref() == Some(name.as_str()))
                });
                if used {
                    return Err(format!("the phases use `{name}`: change them first"));
                }
                let at = self
                    .poses
                    .iter()
                    .position(|(n, _)| n == name)
                    .ok_or_else(|| format!("no pose `{name}`"))?;
                self.poses.remove(at);
                changes.push(Change::PoseRemoved(name.clone()));
            }
            Op::Phases { phases } => {
                for p in phases {
                    for n in [&p.from, &p.to, &p.hold].into_iter().flatten() {
                        check_name(n)?;
                    }
                    if let Some(k) = &p.kind {
                        check_name(k)?;
                    }
                }
                if self.ex.phases != *phases {
                    self.ex.phases = phases.clone();
                    changes.push(Change::Top("phases"));
                }
            }
            Op::Tempo { value } => {
                let value = value.as_ref().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
                if let Some(v) = &value {
                    let plain = v
                        .chars()
                        .all(|c| c.is_ascii_digit() || matches!(c, 'x' | 'X' | '.' | '-' | ' '));
                    if !plain || v.starts_with('-') {
                        return Err("tempo: seconds a phase, as 3-1-1-0 (X: explosive)".into());
                    }
                }
                if self.ex.tempo != value {
                    self.ex.tempo = value;
                    changes.push(Change::Top("tempo"));
                }
            }
            Op::Reps { value } => {
                if *value == 0 {
                    return Err("reps: at least 1".into());
                }
                if self.ex.reps != *value {
                    self.ex.reps = *value;
                    changes.push(Change::Top("reps"));
                }
            }
            Op::Contacts { contacts } => {
                for (k, v) in &contacts.0 {
                    check_name(k)?;
                    check_name(v)?;
                }
                if self.contacts != contacts.0 {
                    self.contacts = contacts.0.clone();
                    changes.push(Change::Top("contacts"));
                }
            }
            Op::Build { value } => {
                let mut value = value.clone().filter(|b| !b.is_empty());
                if let Some(b) = &mut value {
                    b.check()?;
                    b.shape.retain(|_, v| *v != 0.0);
                }
                if self.ex.build != value {
                    self.ex.build = value;
                    changes.push(Change::Top("build"));
                }
            }
            Op::Preset { value } => {
                if let Some(v) = value {
                    check_name(v)?;
                }
                if self.ex.preset != *value {
                    self.ex.preset = value.clone();
                    changes.push(Change::Top("preset"));
                }
            }
            Op::Equipment { equipment } => {
                for e in equipment {
                    check_name(&e.id)?;
                    check_name(&e.kind)?;
                    for w in [&e.hold, &e.anchor].into_iter().flatten() {
                        check_name(w)?;
                    }
                    let numbers = [e.height, e.thickness, e.length, e.mass, e.distance, e.force, e.rest];
                    if numbers.iter().flatten().any(|v| !v.is_finite()) {
                        return Err(format!("`{}`: numbers only", e.id));
                    }
                }
                if self.ex.equipment != *equipment {
                    self.ex.equipment = equipment.clone();
                    changes.push(Change::Top("equipment"));
                }
            }
        }
        Ok(changes)
    }
}

/// Pose, site and surface names: a letter or `_` first, then letters,
/// digits, `_` and `-`; plain in YAML.
fn check_name(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let ok = chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '-')
        && !matches!(
            name,
            "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "y" | "n"
        );
    if ok {
        Ok(())
    } else {
        Err(format!(
            "`{name}`: a name of letters, digits, _ and -, starting with a letter"
        ))
    }
}

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

/// The two sides' joints of a joint written without side (`hip`).
fn pair(rig: &Rig, base: &str) -> Result<(usize, usize), String> {
    match (
        rig.joint_index(&format!("{base}_l")),
        rig.joint_index(&format!("{base}_r")),
    ) {
        (Some(l), Some(r)) => Ok((l, r)),
        _ => Err(format!("`{base}` is not a joint with two sides")),
    }
}

/// A joint's angles as a pose writes them: the key for both sides first,
/// then the side's own, degree of freedom by degree of freedom (as
/// `Motion::compile` reads them).
pub(crate) fn row_of(rig: &Rig, keys: &[(String, JointValue)], base: &str, j: usize) -> [f32; 3] {
    let joint = &rig.joints[j];
    let mut row = [0.0; 3];
    let mut put = |v: &JointValue| match v {
        JointValue::Primary(x) => row[0] = *x,
        JointValue::Dofs(m) => {
            for (d, x) in m {
                if let Some(k) = joint.dofs.iter().position(|o| o.dof.name() == d) {
                    row[k] = *x;
                }
            }
        }
        JointValue::Name(_) | JointValue::List(_) => {}
    };
    let get = |k: &str| keys.iter().find(|(n, _)| n == k).map(|(_, v)| v);
    if base != joint.name
        && let Some(v) = get(base)
    {
        put(v);
    }
    if let Some(v) = get(joint.name) {
        put(v);
    }
    row
}

/// A joint's angles as a value: a number for the first degree of freedom
/// alone, else a map of those not zero.
fn value_of(rig: &Rig, j: usize, row: &[f32; 3]) -> JointValue {
    let dofs = &rig.joints[j].dofs;
    if row.iter().skip(1).take(dofs.len().saturating_sub(1)).all(|v| *v == 0.0) {
        JointValue::Primary(row[0])
    } else {
        JointValue::Dofs(
            dofs.iter()
                .enumerate()
                .filter(|(k, _)| row[*k] != 0.0)
                .map(|(k, d)| (d.dof.name().to_string(), row[k]))
                .collect(),
        )
    }
}

/// Where a key goes among a pose's: after the last one that comes before
/// it (effort, the body, trunk, neck, legs, arms, hands).
fn rank(key: &str) -> usize {
    const ORDER: &[&str] = &[
        "effort", "lift", "body", "trunk", "neck", "hip", "knee", "ankle", "shoulder", "elbow", "forearm", "wrist",
        "hand",
    ];
    let (base, side) = match key.rsplit_once('_') {
        Some((b, "l")) => (b, 1),
        Some((b, "r")) => (b, 2),
        _ => (key, 0),
    };
    ORDER.iter().position(|o| *o == base).unwrap_or(ORDER.len()) * 3 + side
}

fn insert_ranked(keys: &mut Vec<(String, JointValue)>, key: &str, v: JointValue) {
    let r = rank(key);
    let at = keys.iter().rposition(|(k, _)| rank(k) <= r).map_or(0, |i| i + 1);
    keys.insert(at, (key.to_string(), v));
}

#[derive(Clone, Copy, PartialEq)]
enum Sides {
    /// As the pose has it: one key while the sides agree and none is
    /// written on its own.
    Keep,
    /// One key for both.
    Link,
    /// A key for each side, even at zero.
    Split,
}

/// Writes the two sides of a joint into a pose.
fn write_pair(
    rig: &Rig,
    keys: &mut Vec<(String, JointValue)>,
    base: &str,
    (l, r): (usize, usize),
    (row_l, row_r): ([f32; 3], [f32; 3]),
    sides: Sides,
) {
    let (kl, kr) = (format!("{base}_l"), format!("{base}_r"));
    let had = |k: &str| keys.iter().any(|(n, _)| n == k);
    let (had_both, had_l, had_r) = (had(base), had(&kl), had(&kr));
    let at = keys.iter().position(|(n, _)| *n == base || *n == kl || *n == kr);
    keys.retain(|(n, _)| *n != base && *n != kl && *n != kr);
    let zero = |row: &[f32; 3]| row.iter().all(|v| *v == 0.0);
    let mut new = Vec::new();
    let one = match sides {
        Sides::Link => true,
        Sides::Split => false,
        Sides::Keep => !had_l && !had_r && row_l == row_r,
    };
    if one {
        if !zero(&row_l) || had_both || had_l || had_r {
            new.push((base.to_string(), value_of(rig, l, &row_l)));
        }
    } else {
        let split = sides == Sides::Split;
        if !zero(&row_l) || had_l || had_both || split {
            new.push((kl, value_of(rig, l, &row_l)));
        }
        if !zero(&row_r) || had_r || had_both || split {
            new.push((kr, value_of(rig, r, &row_r)));
        }
    }
    match at {
        Some(i) => {
            for (k, e) in new.into_iter().enumerate() {
                keys.insert(i + k, e);
            }
        }
        None => {
            for (k, v) in new {
                insert_ranked(keys, &k, v);
            }
        }
    }
}

fn set_angles(
    rig: &Rig,
    keys: &mut Vec<(String, JointValue)>,
    joints: &BTreeMap<String, BTreeMap<String, f32>>,
) -> Result<(), String> {
    // By joint: a joint of one side or of none, or both sides.
    let mut bases: Vec<String> = Vec::new();
    for key in joints.keys() {
        let base = match rig.joint_index(key) {
            Some(j) if rig.joints[j].side.is_some() => key[..key.len() - 2].to_string(),
            Some(_) => key.clone(),
            None if pair(rig, key).is_ok() => key.clone(),
            None => return Err(format!("unknown joint `{key}`")),
        };
        if !bases.contains(&base) {
            bases.push(base);
        }
    }
    let set = |j: usize, row: &mut [f32; 3], values: &BTreeMap<String, f32>| -> Result<(), String> {
        let joint = &rig.joints[j];
        for (dof, v) in values {
            let k = joint.dofs.iter().position(|d| d.dof.name() == dof).ok_or_else(|| {
                let names: Vec<&str> = joint.dofs.iter().map(|d| d.dof.name()).collect();
                format!("{} has {}", joint.name, names.join(", "))
            })?;
            if !v.is_finite() {
                return Err(format!("{}.{dof}: not a number", joint.name));
            }
            row[k] = *v;
        }
        Ok(())
    };
    let finish = |j: usize, row: &mut [f32; 3]| {
        let joint = &rig.joints[j];
        for (k, d) in joint.dofs.iter().enumerate() {
            row[k] = row[k].clamp(d.min, d.max);
        }
        rig.clamp(j, row);
        for v in row.iter_mut() {
            *v = v.round() + 0.0;
        }
    };
    for base in bases {
        match pair(rig, &base) {
            Ok((l, r)) => {
                let (mut row_l, mut row_r) = (row_of(rig, keys, &base, l), row_of(rig, keys, &base, r));
                let (old_l, old_r) = (row_l, row_r);
                if let Some(v) = joints.get(&base) {
                    set(l, &mut row_l, v)?;
                    set(r, &mut row_r, v)?;
                }
                if let Some(v) = joints.get(&format!("{base}_l")) {
                    set(l, &mut row_l, v)?;
                }
                if let Some(v) = joints.get(&format!("{base}_r")) {
                    set(r, &mut row_r, v)?;
                }
                if row_l != old_l {
                    finish(l, &mut row_l);
                }
                if row_r != old_r {
                    finish(r, &mut row_r);
                }
                if (row_l, row_r) != (old_l, old_r) {
                    write_pair(rig, keys, &base, (l, r), (row_l, row_r), Sides::Keep);
                }
            }
            Err(_) => {
                let j = rig
                    .joint_index(&base)
                    .ok_or_else(|| format!("unknown joint `{base}`"))?;
                let mut row = row_of(rig, keys, &base, j);
                let old = row;
                if let Some(v) = joints.get(&base) {
                    set(j, &mut row, v)?;
                }
                if row != old {
                    finish(j, &mut row);
                }
                if row != old {
                    let value = value_of(rig, j, &row);
                    match keys.iter_mut().find(|(n, _)| *n == base) {
                        Some(e) => e.1 = value,
                        None if row.iter().any(|v| *v != 0.0) => insert_ranked(keys, &base, value),
                        None => {}
                    }
                }
            }
        }
    }
    Ok(())
}

fn set_hand(keys: &mut Vec<(String, JointValue)>, side: Option<&str>, shape: Option<&str>) -> Result<(), String> {
    let get = |k: &str| {
        keys.iter().find(|(n, _)| n == k).and_then(|(_, v)| match v {
            JointValue::Name(s) => Some(s.clone()),
            _ => None,
        })
    };
    let had_l = keys.iter().any(|(n, _)| n == "hand_l");
    let had_r = keys.iter().any(|(n, _)| n == "hand_r");
    let both = get("hand");
    let mut l = get("hand_l").or(both.clone());
    let mut r = get("hand_r").or(both);
    let shape = shape.map(str::to_string);
    match side {
        None => (l, r) = (shape.clone(), shape),
        Some("l") => l = shape,
        Some("r") => r = shape,
        Some(_) => return Err("`side`: l, r or none".into()),
    }
    let at = keys
        .iter()
        .position(|(n, _)| matches!(n.as_str(), "hand" | "hand_l" | "hand_r"));
    keys.retain(|(n, _)| !matches!(n.as_str(), "hand" | "hand_l" | "hand_r"));
    let mut new = Vec::new();
    if l == r && (side.is_none() || (!had_l && !had_r)) {
        if let Some(s) = l {
            new.push(("hand".to_string(), JointValue::Name(s)));
        }
    } else {
        if let Some(s) = l {
            new.push(("hand_l".to_string(), JointValue::Name(s)));
        }
        if let Some(s) = r {
            new.push(("hand_r".to_string(), JointValue::Name(s)));
        }
    }
    match at {
        Some(i) => {
            for (k, e) in new.into_iter().enumerate() {
                keys.insert(i + k, e);
            }
        }
        None => {
            for (k, v) in new {
                insert_ranked(keys, &k, v);
            }
        }
    }
    Ok(())
}

// ---- Writing YAML ----

/// A number as the block writes it: whole numbers without a point.
fn num(v: f32) -> String {
    if v == v.trunc() && v.abs() < 1e7 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

fn dof_rank(name: &str) -> usize {
    const ORDER: [Dof; 8] = [
        Dof::Flexion,
        Dof::Abduction,
        Dof::Rotation,
        Dof::Lateral,
        Dof::Deviation,
        Dof::Pitch,
        Dof::Roll,
        Dof::Yaw,
    ];
    Dof::parse(name)
        .and_then(|d| ORDER.iter().position(|o| *o == d))
        .unwrap_or(ORDER.len())
}

fn joint_value(v: &JointValue) -> String {
    match v {
        JointValue::Primary(x) => num(*x),
        JointValue::Name(s) => s.clone(),
        JointValue::List(l) => format!("[{}]", l.join(", ")),
        JointValue::Dofs(m) => {
            let mut dofs: Vec<(&String, &f32)> = m.iter().collect();
            dofs.sort_by_key(|(d, _)| dof_rank(d));
            let parts: Vec<String> = dofs.iter().map(|(d, x)| format!("{d}: {}", num(**x))).collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

fn flow_pose(keys: &[(String, JointValue)]) -> String {
    let parts: Vec<String> = keys.iter().map(|(k, v)| format!("{k}: {}", joint_value(v))).collect();
    format!("{{{}}}", parts.join(", "))
}

/// The longest line a pose is written on; longer, one key a line.
const FLOW_WIDTH: usize = 120;

/// A pose's entry: on one line (`top: {hip: 10}`), or one key a line.
fn pose_entry(name: &str, keys: &[(String, JointValue)], indent: usize, block: Option<usize>) -> String {
    let pad = " ".repeat(indent);
    let line = format!("{pad}{name}: {}\n", flow_pose(keys));
    let block = match block {
        Some(c) => Some(c),
        None if line.len() > FLOW_WIDTH + 1 => Some(indent + 2),
        None => None,
    };
    match block {
        Some(child) if !keys.is_empty() => {
            let mut s = format!("{pad}{name}:\n");
            for (k, v) in keys {
                let _ = writeln!(s, "{}{k}: {}", " ".repeat(child), joint_value(v));
            }
            s
        }
        _ => line,
    }
}

fn phase_flow(p: &Phase) -> String {
    let mut parts = Vec::new();
    for (k, v) in [("from", &p.from), ("to", &p.to), ("hold", &p.hold)] {
        if let Some(v) = v {
            parts.push(format!("{k}: {v}"));
        }
    }
    if let Some(s) = p.seconds {
        parts.push(format!("seconds: {}", num(s)));
    }
    if let Some(k) = &p.kind {
        parts.push(format!("kind: {k}"));
    }
    format!("{{{}}}", parts.join(", "))
}

fn flow_map(pairs: &[(String, String)]) -> String {
    let parts: Vec<String> = pairs.iter().map(|(k, v)| format!("{k}: {v}")).collect();
    format!("{{{}}}", parts.join(", "))
}

fn muscle_value(v: &MuscleValue) -> String {
    match v {
        MuscleValue::All(x) => num(*x),
        MuscleValue::ByKind(m) => {
            let mut parts = Vec::new();
            for (k, v) in [
                ("all", m.all),
                ("concentric", m.concentric),
                ("eccentric", m.eccentric),
                ("isometric", m.isometric),
            ] {
                if let Some(v) = v {
                    parts.push(format!("{k}: {}", num(v)));
                }
            }
            if m.steady {
                parts.push("steady: true".into());
            }
            format!("{{{}}}", parts.join(", "))
        }
    }
}

fn equipment_flow(e: &Equipment) -> String {
    let mut parts = vec![format!("id: {}", e.id), format!("kind: {}", e.kind)];
    if let Some(h) = e.height {
        parts.push(format!("height: {}", num(h)));
    }
    for (k, v) in [
        ("thickness", e.thickness),
        ("length", e.length),
        ("width", e.width),
        ("mass", e.mass),
    ] {
        if let Some(v) = v {
            parts.push(format!("{k}: {}", num(v)));
        }
    }
    if let Some(h) = &e.hold {
        parts.push(format!("hold: {h}"));
    }
    if let Some(a) = &e.anchor {
        parts.push(format!("anchor: {a}"));
    }
    for (k, v) in [("distance", e.distance), ("force", e.force), ("rest", e.rest)] {
        if let Some(v) = v {
            parts.push(format!("{k}: {}", num(v)));
        }
    }
    format!("{{{}}}", parts.join(", "))
}

/// A top-level key and its value, as the fixed layout writes it; none when
/// the exercise leaves it out. `inline`: maps and lists on the key's line.
fn top_entry(model: &Model, key: &str, inline: bool, child: usize) -> Option<String> {
    let ex = &model.ex;
    let pad = " ".repeat(child);
    let mut s = String::new();
    match key {
        "model" => {
            let _ = writeln!(s, "model: {}", ex.model);
        }
        "preset" => {
            let _ = writeln!(s, "preset: {}", ex.preset.as_ref()?);
        }
        "build" => {
            let b = ex.build.as_ref()?;
            let mut parts: Vec<String> = [("height", b.height), ("weight", b.weight), ("muscle", b.muscle)]
                .iter()
                .filter_map(|(k, v)| v.map(|v| format!("{k}: {}", num(v))))
                .collect();
            if !b.shape.is_empty() {
                // In the measures' own order, head to feet.
                let shape: Vec<String> = crate::shape::LOCALS
                    .iter()
                    .filter_map(|k| b.shape.get(*k).map(|v| format!("{k}: {}", num(*v))))
                    .collect();
                parts.push(format!("shape: {{{}}}", shape.join(", ")));
            }
            let _ = writeln!(s, "build: {{{}}}", parts.join(", "));
        }
        "equipment" => {
            if ex.equipment.is_empty() {
                return None;
            }
            if inline {
                let items: Vec<String> = ex.equipment.iter().map(equipment_flow).collect();
                let _ = writeln!(s, "equipment: [{}]", items.join(", "));
            } else {
                s.push_str("equipment:\n");
                for e in &ex.equipment {
                    let _ = writeln!(s, "{pad}- {}", equipment_flow(e));
                }
            }
        }
        "poses" => {
            if inline || model.poses.is_empty() {
                let items: Vec<String> = model
                    .poses
                    .iter()
                    .map(|(n, k)| format!("{n}: {}", flow_pose(k)))
                    .collect();
                let _ = writeln!(s, "poses: {{{}}}", items.join(", "));
            } else {
                s.push_str("poses:\n");
                for (n, k) in &model.poses {
                    s.push_str(&pose_entry(n, k, child, None));
                }
            }
        }
        "phases" => {
            if inline || ex.phases.is_empty() {
                let items: Vec<String> = ex.phases.iter().map(phase_flow).collect();
                let _ = writeln!(s, "phases: [{}]", items.join(", "));
            } else {
                s.push_str("phases:\n");
                for p in &ex.phases {
                    let _ = writeln!(s, "{pad}- {}", phase_flow(p));
                }
            }
        }
        "tempo" => {
            let _ = writeln!(s, "tempo: {}", ex.tempo.as_ref()?);
        }
        "reps" => {
            let _ = writeln!(s, "reps: {}", ex.reps);
        }
        "contacts" => {
            if model.contacts.is_empty() {
                return None;
            }
            if inline {
                let _ = writeln!(s, "contacts: {}", flow_map(&model.contacts));
            } else {
                s.push_str("contacts:\n");
                for (k, v) in &model.contacts {
                    let _ = writeln!(s, "{pad}{k}: {v}");
                }
            }
        }
        "muscles" => {
            if ex.muscles.is_empty() {
                return None;
            }
            s.push_str("muscles:\n");
            for (k, v) in &ex.muscles {
                let _ = writeln!(s, "{pad}{k}: {}", muscle_value(v));
            }
        }
        _ => return None,
    }
    Some(s)
}

/// Top-level keys in the fixed layout's order.
const TOP: &[&str] = &[
    "model",
    "preset",
    "build",
    "equipment",
    "poses",
    "phases",
    "tempo",
    "reps",
    "contacts",
    "muscles",
];

/// The whole block in the fixed layout.
fn full(model: &Model) -> String {
    let mut s = String::new();
    for key in TOP {
        let inline = matches!(*key, "contacts");
        // The default model only when the block wrote it.
        if *key == "model" && model.ex.model == "anny" && !model.written.iter().any(|k| k == "model") {
            continue;
        }
        if *key == "reps" && model.ex.reps == 1 && !model.written.iter().any(|k| k == "reps") {
            continue;
        }
        if let Some(e) = top_entry(model, key, inline, 2) {
            s.push_str(&e);
        }
    }
    s
}

// ---- Reading the text's layout ----

#[derive(Clone, Copy, Debug, PartialEq)]
enum LineKind {
    Blank,
    Comment,
    Content,
}

#[derive(Clone, Copy, Debug)]
struct Line {
    start: usize,
    /// After the newline.
    end: usize,
    indent: usize,
    kind: LineKind,
}

fn scan(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut start = 0;
    for l in text.split_inclusive('\n') {
        let body = l.trim_end_matches(['\n', '\r']);
        let indent = body.len() - body.trim_start_matches(' ').len();
        let rest = &body[indent..];
        let kind = if rest.trim().is_empty() {
            LineKind::Blank
        } else if rest.starts_with('#') {
            LineKind::Comment
        } else {
            LineKind::Content
        };
        lines.push(Line {
            start,
            end: start + l.len(),
            indent,
            kind,
        });
        start += l.len();
    }
    lines
}

/// A key and its value in the text: lines `first..last`, trailing blank
/// and comment lines left out.
#[derive(Clone, Debug)]
struct Entry {
    key: String,
    /// The key's bytes in the text.
    key_at: (usize, usize),
    first: usize,
    last: usize,
    /// The value starts on the key's line.
    inline: bool,
}

/// A line's key, when the line is `key: …`: the key, its bytes from the
/// line's start, and whether a value follows on the line.
fn line_key(line: &str) -> Option<(String, (usize, usize), bool)> {
    let body = line.trim_end_matches(['\n', '\r']);
    let indent = body.len() - body.trim_start_matches(' ').len();
    let rest = &body[indent..];
    let (key, after) = match rest.chars().next()? {
        q @ ('"' | '\'') => {
            let close = rest[1..].find(q)? + 1;
            (rest[1..close].to_string(), close + 1)
        }
        '-' if rest.len() == 1 || rest[1..].starts_with(' ') => return None,
        '{' | '[' | '?' | '&' | '*' | '!' | '|' | '>' | '%' | '@' | '`' => return None,
        _ => {
            let colon = rest
                .char_indices()
                .find(|&(i, c)| c == ':' && rest[i + 1..].chars().next().is_none_or(|n| n == ' '))?
                .0;
            (rest[..colon].trim_end().to_string(), colon)
        }
    };
    let tail = rest[after..].strip_prefix(':')?;
    if !(tail.is_empty() || tail.starts_with(' ')) || key.is_empty() {
        return None;
    }
    let value = tail.trim();
    let inline = !value.is_empty() && !value.starts_with('#');
    Some((key.clone(), (indent, indent + after), inline))
}

/// The entries of a mapping whose keys sit at `indent`, in lines `from..to`.
fn entries(text: &str, lines: &[Line], from: usize, to: usize, indent: usize) -> Option<Vec<Entry>> {
    let mut out: Vec<Entry> = Vec::new();
    for (i, l) in lines.iter().enumerate().take(to).skip(from) {
        if l.kind != LineKind::Content {
            continue;
        }
        if l.indent == indent {
            let (key, (a, b), inline) = line_key(&text[l.start..l.end])?;
            out.push(Entry {
                key,
                key_at: (l.start + a, l.start + b),
                first: i,
                last: i + 1,
                inline,
            });
        } else if l.indent > indent {
            out.last_mut()?.last = i + 1;
        } else {
            return None;
        }
    }
    Some(out)
}

/// The indent of an entry's first content line after its key.
fn child_indent(lines: &[Line], e: &Entry) -> Option<usize> {
    lines[e.first + 1..e.last]
        .iter()
        .find(|l| l.kind == LineKind::Content)
        .map(|l| l.indent)
}

fn splice(text: &str, from: usize, to: usize, with: &str) -> String {
    let mut s = String::with_capacity(text.len() + with.len());
    s.push_str(&text[..from]);
    s.push_str(with);
    s.push_str(&text[to..]);
    s
}

fn ends_line(text: &str) -> String {
    if text.is_empty() || text.ends_with('\n') {
        text.to_string()
    } else {
        format!("{text}\n")
    }
}

/// The text with the changes written: the entries they touch, or the whole
/// sections. None when the layout is not one this can follow.
fn rewrite(block: &str, model: &Model, changes: &[Change], whole_sections: bool) -> Option<String> {
    let mut text = ends_line(block);
    let mut sections: Vec<&'static str> = Vec::new();
    let mut add = |s: &'static str| {
        if !sections.contains(&s) {
            sections.push(s);
        }
    };
    for c in changes {
        match c {
            Change::Top(k) => add(k),
            _ if whole_sections => add("poses"),
            _ => text = rewrite_pose(&text, model, c)?,
        }
    }
    for key in sections {
        text = rewrite_top(&text, model, key)?;
    }
    Some(text)
}

/// Rewrites a top-level entry, adds it where the layout puts it, or takes
/// it out.
fn rewrite_top(text: &str, model: &Model, key: &str) -> Option<String> {
    let lines = scan(text);
    let top = entries(text, &lines, 0, lines.len(), 0)?;
    match top.iter().find(|e| e.key == key) {
        Some(e) => {
            let child = child_indent(&lines, e).unwrap_or(2);
            let value = top_entry(model, key, e.inline, child).unwrap_or_default();
            // A comment after a one-line value stays.
            let value = match (e.inline, e.last - e.first) {
                (true, 1) if !value.is_empty() => keep_comment(&text[lines[e.first].start..lines[e.first].end], value),
                _ => value,
            };
            Some(splice(text, lines[e.first].start, lines[e.last - 1].end, &value))
        }
        None => {
            let value = top_entry(model, key, matches!(key, "contacts"), 2)?;
            let rank = |k: &str| TOP.iter().position(|t| *t == k).unwrap_or(TOP.len());
            let at = match top.iter().rev().find(|e| rank(&e.key) < rank(key)) {
                Some(e) => lines[e.last - 1].end,
                None => top.first().map_or(text.len(), |e| lines[e.first].start),
            };
            Some(splice(text, at, at, &value))
        }
    }
}

/// `value` with the comment that ended `old`'s line, at the end of its
/// first line.
fn keep_comment(old: &str, value: String) -> String {
    let old = old.trim_end_matches(['\n', '\r']);
    match old.find(" #") {
        Some(i) if !old[..i].contains(['\'', '"']) => {
            let comment = &old[old[..i].trim_end().len()..];
            let (first, rest) = value.split_once('\n').unwrap_or((&value, ""));
            format!("{first}{comment}\n{rest}")
        }
        _ => value,
    }
}

/// The entries of `poses:` written one a line or more (not `poses: {…}`).
fn pose_entries(text: &str, lines: &[Line]) -> Option<(Entry, usize, Vec<Entry>)> {
    let top = entries(text, lines, 0, lines.len(), 0)?;
    let poses = top.into_iter().find(|e| e.key == "poses")?;
    if poses.inline {
        return None;
    }
    let child = child_indent(lines, &poses)?;
    let list = entries(text, lines, poses.first + 1, poses.last, child)?;
    Some((poses, child, list))
}

fn rewrite_pose(text: &str, model: &Model, change: &Change) -> Option<String> {
    let lines = scan(text);
    let (_, indent, list) = pose_entries(text, &lines)?;
    let keys_of = |name: &str| model.poses.iter().find(|(n, _)| n == name).map(|(_, k)| k);
    match change {
        Change::Pose(name) => {
            let e = list.iter().find(|e| e.key == *name)?;
            if !e.inline {
                return rewrite_keys(text, &lines, e, keys_of(name)?);
            }
            let value = pose_entry(name, keys_of(name)?, indent, None);
            let value = if e.last - e.first == 1 {
                keep_comment(&text[lines[e.first].start..lines[e.first].end], value)
            } else {
                value
            };
            Some(splice(text, lines[e.first].start, lines[e.last - 1].end, &value))
        }
        Change::PoseAdded { name, after } => {
            // One key a line when the pose before is written so.
            let near = after
                .as_ref()
                .and_then(|a| list.iter().find(|e| e.key == *a))
                .or(list.last());
            let block = near
                .filter(|e| !e.inline)
                .map(|e| child_indent(&lines, e).unwrap_or(indent + 2));
            let value = pose_entry(name, keys_of(name)?, indent, block);
            let at = match after {
                Some(a) => lines[list.iter().find(|e| e.key == *a)?.last - 1].end,
                None => lines[list.first()?.first].start,
            };
            Some(splice(text, at, at, &value))
        }
        Change::PoseRemoved(name) => {
            let e = list.iter().find(|e| e.key == *name)?;
            Some(splice(text, lines[e.first].start, lines[e.last - 1].end, ""))
        }
        Change::PoseRenamed { from, to } => {
            let e = list.iter().find(|e| e.key == *from)?;
            Some(splice(text, e.key_at.0, e.key_at.1, to))
        }
        Change::Top(_) => Some(text.to_string()),
    }
}

/// A pose written one key a line: the keys that changed rewritten, those
/// gone taken out, the new ones put after the key before them; comments
/// and the keys that stay as they were.
fn rewrite_keys(text: &str, lines: &[Line], pose: &Entry, new: &[(String, JointValue)]) -> Option<String> {
    let old = Model::read(text).ok()?;
    let old = &old.poses.iter().find(|(n, _)| *n == pose.key)?.1;
    let child = child_indent(lines, pose)?;
    let list = entries(text, lines, pose.first + 1, pose.last, child)?;
    let pad = " ".repeat(child);
    let line_of = |k: &str, v: &JointValue| format!("{pad}{k}: {}\n", joint_value(v));
    // (from, to, text), applied from the end.
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for (k, v) in old {
        let e = list.iter().find(|e| e.key == *k)?;
        let (from, to) = (lines[e.first].start, lines[e.last - 1].end);
        match new.iter().find(|(n, _)| n == k) {
            Some((_, w)) if w == v => {}
            Some((_, w)) => {
                let one = line_of(k, w);
                let one = if e.last - e.first == 1 {
                    keep_comment(&text[from..to], one)
                } else {
                    one
                };
                edits.push((from, to, one));
            }
            None => edits.push((from, to, String::new())),
        }
    }
    let mut at = lines[pose.first].end;
    let mut adding = String::new();
    for (k, v) in new {
        match old.iter().any(|(n, _)| n == k) {
            true => {
                if !adding.is_empty() {
                    edits.push((at, at, std::mem::take(&mut adding)));
                }
                at = lines[list.iter().find(|e| e.key == *k)?.last - 1].end;
            }
            false => adding.push_str(&line_of(k, v)),
        }
    }
    if !adding.is_empty() {
        edits.push((at, at, adding));
    }
    // From the end; at one place an insertion goes before a replacement.
    edits.sort_by(|a, b| b.0.cmp(&a.0).then((b.1 - b.0).cmp(&(a.1 - a.0))));
    let mut out = text.to_string();
    for (from, to, with) in edits {
        out = splice(&out, from, to, &with);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;

    fn rig() -> Rig {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/anny-male.glb");
        let body = Body::from_glb(&std::fs::read(path).unwrap()).unwrap();
        Rig::new(&body).unwrap()
    }

    fn op(json: &str) -> Op {
        serde_json::from_str(json).unwrap()
    }

    const SQUAT: &str = "\
preset: male
# Feet shoulder-width apart.
poses:
  top: {effort: 0.3}
  bottom: {hip: 100, knee: 110, ankle: 28, trunk: 22, shoulder: 110, forearm: 85}  # thighs level
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {hold: bottom}
  - {from: bottom, to: top, kind: concentric}
  - {hold: top}
tempo: 3-1-1-0  # slow down
reps: 10
contacts: {foot_l: floor, foot_r: floor}
muscles:
  quadriceps_femoris: {concentric: 0.9, eccentric: 0.7}
  gluteus_maximus: 0.8
";

    const LUNGE: &str = "\
poses:
  top:
    effort: 0.35
    trunk: -6
    hip_l: 33
    hip_r: {flexion: -22, abduction: 2}
  bottom:
    hip_l: 85
    knee_l: 90
    # the back knee near the floor
    knee_r: 98
phases:
  - {from: top, to: bottom, kind: eccentric}
  - {from: bottom, to: top, kind: concentric}
tempo: 2-1
contacts: {foot_l: floor, toes_r: floor}
";

    #[test]
    fn one_angle_changes_one_line() {
        let rig = rig();
        let out = apply(
            SQUAT,
            &op(r#"{"op": "angles", "pose": "bottom", "joints": {"knee": {"flexion": 95.4}}}"#),
            &rig,
        )
        .unwrap();
        let want = SQUAT.replace("knee: 110", "knee: 95");
        assert_eq!(out, want);
    }

    #[test]
    fn one_side_splits_a_joint_written_for_both() {
        let rig = rig();
        let out = apply(
            SQUAT,
            &op(r#"{"op": "angles", "pose": "bottom", "joints": {"hip_l": {"flexion": 90, "abduction": 10}}}"#),
            &rig,
        )
        .unwrap();
        assert!(
            out.contains(
                "  bottom: {hip_l: {flexion: 90, abduction: 10}, hip_r: 100, knee: 110, ankle: 28, trunk: 22, shoulder: 110, forearm: 85}  # thighs level\n"
            ),
            "{out}"
        );
        // Linking puts it back as one key, with the side asked for.
        let back = apply(
            &out,
            &op(r#"{"op": "link", "pose": "bottom", "joint": "hip", "from": "r"}"#),
            &rig,
        )
        .unwrap();
        assert_eq!(back, SQUAT);
    }

    #[test]
    fn a_side_written_alone_stays_alone_and_new_joints_go_in_order() {
        let rig = rig();
        let out = apply(
            LUNGE,
            &op(r#"{"op": "angles", "pose": "bottom", "joints": {"knee_l": {"flexion": 80}, "ankle_l": {"flexion": 10}, "shoulder": {"flexion": 20}}}"#),
            &rig,
        )
        .unwrap();
        // The comment inside the pose stays.
        assert!(
            out.contains("  bottom:\n    hip_l: 85\n    knee_l: 80\n    # the back knee near the floor\n    knee_r: 98\n    ankle_l: 10\n    shoulder: 20\nphases:"),
            "{out}"
        );
        // The other pose, the phases and the rest stay as written.
        assert!(out.starts_with("poses:\n  top:\n    effort: 0.35\n    trunk: -6\n"));
        assert!(out.ends_with("tempo: 2-1\ncontacts: {foot_l: floor, toes_r: floor}\n"));
    }

    #[test]
    fn angles_stay_inside_the_coupled_ranges() {
        let rig = rig();
        // With the arm level, external rotation stops at 90°; the fixed range at 90°.
        let out = apply(
            SQUAT,
            &op(r#"{"op": "angles", "pose": "bottom", "joints": {"shoulder_l": {"flexion": 170, "rotation": -90}}}"#),
            &rig,
        )
        .unwrap();
        let ex = spec::parse(&out).unwrap();
        let JointValue::Dofs(m) = &ex.poses["bottom"]["shoulder_l"] else {
            panic!("{out}")
        };
        assert_eq!(m["flexion"], 170.0);
        assert!(m["rotation"] > -90.0 && m["rotation"] <= -69.0, "{m:?}");
    }

    #[test]
    fn hands_effort_and_scalars() {
        let rig = rig();
        let mut text = SQUAT.to_string();
        for (o, has) in [
            (
                r#"{"op": "hand", "pose": "bottom", "shape": "fist"}"#,
                "forearm: 85, hand: fist}",
            ),
            (
                r#"{"op": "hand", "pose": "bottom", "side": "r", "shape": "open"}"#,
                "hand_l: fist, hand_r: open}  # thighs level\n",
            ),
            (
                r#"{"op": "effort", "pose": "top", "value": 0.456}"#,
                "  top: {effort: 0.46}\n",
            ),
            (
                r#"{"op": "tempo", "value": "2-0-X-1"}"#,
                "tempo: 2-0-X-1  # slow down\n",
            ),
            (r#"{"op": "reps", "value": 12}"#, "reps: 12\n"),
            (r#"{"op": "preset", "value": "female"}"#, "preset: female\n"),
            (
                r#"{"op": "build", "value": {"height": 1.8, "weight": 82, "muscle": 0.6}}"#,
                "build: {height: 1.8, weight: 82, muscle: 0.6}\n",
            ),
            (
                r#"{"op": "build", "value": {"height": 1.8, "weight": 82, "shape": {"waist": 0.25, "neck": -0.1, "calf": 0}}}"#,
                "build: {height: 1.8, weight: 82, shape: {neck: -0.1, waist: 0.25}}\n",
            ),
            (
                r#"{"op": "contacts", "contacts": {"foot_l": "floor", "foot_r": "floor", "hand_l": "hip_l"}}"#,
                "contacts: {foot_l: floor, foot_r: floor, hand_l: hip_l}\n",
            ),
        ] {
            text = apply(&text, &op(o), &rig).unwrap();
            assert!(text.contains(has), "{o}\n{text}");
        }
        assert!(text.contains("# Feet shoulder-width apart.\n"));
        let text = apply(&text, &op(r#"{"op": "tempo"}"#), &rig).unwrap();
        assert!(!text.contains("tempo"));
        assert!(apply(&text, &op(r#"{"op": "tempo", "value": "1: 2"}"#), &rig).is_err());
    }

    #[test]
    fn a_pose_lifts_contacts_and_puts_them_back() {
        let rig = rig();
        let text = apply(
            LUNGE,
            &op(r#"{"op": "lift", "pose": "bottom", "sites": ["toes_r"]}"#),
            &rig,
        )
        .unwrap();
        assert!(text.contains("    lift: [toes_r]\n"), "{text}");
        assert!(
            apply(
                &text,
                &op(r#"{"op": "lift", "pose": "bottom", "sites": ["toe r"]}"#),
                &rig
            )
            .is_err()
        );
        let text = apply(&text, &op(r#"{"op": "lift", "pose": "bottom", "sites": []}"#), &rig).unwrap();
        assert_eq!(text, LUNGE);
    }

    #[test]
    fn poses_are_added_renamed_and_removed() {
        let rig = rig();
        let text = apply(
            SQUAT,
            &op(r#"{"op": "add_pose", "name": "half", "after": "top", "copy": "bottom"}"#),
            &rig,
        )
        .unwrap();
        assert!(text.contains("  top: {effort: 0.3}\n  half: {hip: 100, knee: 110, ankle: 28, trunk: 22, shoulder: 110, forearm: 85}\n  bottom:"));
        let text = apply(
            &text,
            &op(r#"{"op": "rename_pose", "from": "bottom", "to": "in_basso"}"#),
            &rig,
        )
        .unwrap();
        assert!(text.contains("  in_basso: {hip: 100"));
        assert!(text.contains("  - {hold: in_basso}\n"));
        assert!(apply(&text, &op(r#"{"op": "remove_pose", "name": "in_basso"}"#), &rig).is_err());
        let text = apply(&text, &op(r#"{"op": "remove_pose", "name": "half"}"#), &rig).unwrap();
        assert_eq!(text, SQUAT.replace("bottom", "in_basso"));
        // One key a line after a pose written so.
        let lib = r#"{"op": "add_pose", "name": "deep", "values": {"hip": 120, "knee": 130, "ankle": 30, "trunk": 30, "shoulder": {"flexion": 90, "abduction": 10}, "elbow": 10, "forearm": 85}}"#;
        let text = apply(LUNGE, &op(lib), &rig).unwrap();
        assert!(text.contains("    knee_r: 98\n  deep:\n    hip: 120\n"), "{text}");
    }

    #[test]
    fn phases_change_as_a_whole() {
        let rig = rig();
        let text = apply(
            LUNGE,
            &op(r#"{"op": "phases", "phases": [{"from": "top", "to": "bottom", "kind": "eccentric", "seconds": 2.5}, {"hold": "bottom"}, {"from": "bottom", "to": "top"}]}"#),
            &rig,
        )
        .unwrap();
        assert!(text.contains(
            "phases:\n  - {from: top, to: bottom, seconds: 2.5, kind: eccentric}\n  - {hold: bottom}\n  - {from: bottom, to: top}\ntempo:"
        ));
        assert!(text.contains("    # the back knee near the floor\n"));
    }

    #[test]
    fn layouts_it_cannot_follow_are_written_whole() {
        let rig = rig();
        let flow = "poses: {a: {hip: 10}, b: {}}\nphases: [{from: a, to: b}]\n";
        let text = apply(
            flow,
            &op(r#"{"op": "angles", "pose": "b", "joints": {"knee": {"flexion": 20}}}"#),
            &rig,
        )
        .unwrap();
        assert_eq!(
            text,
            "poses: {a: {hip: 10}, b: {knee: 20}}\nphases: [{from: a, to: b}]\n"
        );
        let added = apply(flow, &op(r#"{"op": "tempo", "value": "2-2"}"#), &rig).unwrap();
        assert_eq!(
            added,
            "poses: {a: {hip: 10}, b: {}}\nphases: [{from: a, to: b}]\ntempo: 2-2\n"
        );
        // A missing key goes where the layout puts it.
        let text = apply(LUNGE, &op(r#"{"op": "reps", "value": 8}"#), &rig).unwrap();
        assert!(
            text.ends_with("tempo: 2-1\nreps: 8\ncontacts: {foot_l: floor, toes_r: floor}\n"),
            "{text}"
        );
    }

    #[test]
    fn equipment_is_written_in_its_order() {
        let rig = rig();
        let o = r#"{"op": "equipment", "equipment": [{"id": "db", "kind": "dumbbell", "mass": 8}, {"id": "band", "kind": "band", "anchor": "feet", "force": 6}]}"#;
        let text = apply(LUNGE, &op(o), &rig).unwrap();
        assert!(
            text.starts_with(
                "equipment:\n  - {id: db, kind: dumbbell, mass: 8}\n  - {id: band, kind: band, anchor: feet, force: 6}\n"
            ),
            "{text}"
        );
        let gone = apply(&text, &op(r#"{"op": "equipment", "equipment": []}"#), &rig).unwrap();
        assert!(!gone.contains("equipment"), "{gone}");
        assert!(
            apply(
                LUNGE,
                &op(r#"{"op": "equipment", "equipment": [{"id": "a b", "kind": "mat"}]}"#),
                &rig
            )
            .is_err()
        );
    }

    #[test]
    fn mistakes_are_refused() {
        let rig = rig();
        for o in [
            r#"{"op": "angles", "pose": "nope", "joints": {"knee": {"flexion": 20}}}"#,
            r#"{"op": "angles", "pose": "top", "joints": {"knees": {"flexion": 20}}}"#,
            r#"{"op": "angles", "pose": "top", "joints": {"knee": {"abduction": 20}}}"#,
            r#"{"op": "add_pose", "name": "top"}"#,
            r#"{"op": "add_pose", "name": "a b"}"#,
            r#"{"op": "hand", "pose": "top", "shape": "claw"}"#,
            r#"{"op": "reps", "value": 0}"#,
        ] {
            assert!(apply(SQUAT, &op(o), &rig).is_err(), "{o}");
        }
        assert!(apply("poses: [\n", &op(r#"{"op": "reps", "value": 2}"#), &rig).is_err());
    }
}
