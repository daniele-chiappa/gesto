//! The exercise as written in a note: a ```gesto block in YAML.
//!
//! ```yaml
//! preset: male
//! poses:
//!   top: {}
//!   bottom: {hip: 100, knee: 110, ankle: 25, trunk: 30, shoulder: {flexion: 80}}
//! phases:
//!   - {from: top, to: bottom, kind: eccentric}
//!   - {hold: bottom}
//!   - {from: bottom, to: top, kind: concentric}
//!   - {hold: top}
//! tempo: 3-1-1-0
//! reps: 10
//! contacts: {foot_l: floor, foot_r: floor}
//! muscles:
//!   quadriceps_femoris: {concentric: 0.9, eccentric: 0.7}
//!   gluteus_maximus: 0.8
//! ```
//!
//! Angles are degrees from the anatomical position. A joint written without
//! a side (`hip`) sets both; a number sets its first degree of freedom.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Exercise {
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default)]
    pub preset: Option<String>,
    /// A person's build on the preset: height, weight, muscle.
    #[serde(default)]
    pub build: Option<Build>,
    #[serde(default)]
    pub equipment: Vec<Equipment>,
    pub poses: BTreeMap<String, BTreeMap<String, JointValue>>,
    pub phases: Vec<Phase>,
    #[serde(default)]
    pub tempo: Option<String>,
    #[serde(default = "one")]
    pub reps: u32,
    #[serde(default)]
    pub contacts: BTreeMap<String, String>,
    #[serde(default)]
    pub muscles: BTreeMap<String, MuscleValue>,
}

/// A body's build: its height (m), its weight (kg) and how muscular it is
/// (0..1, 0.5 average); what is left out stays the preset's. `shape` moves
/// single measures from the build's own, each -1..1 (see
/// [`crate::shape::LOCALS`]): the photo wizard writes it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
    #[serde(default)]
    pub height: Option<f32>,
    #[serde(default)]
    pub weight: Option<f32>,
    #[serde(default)]
    pub muscle: Option<f32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shape: BTreeMap<String, f32>,
}

impl Build {
    /// Whether it changes anything.
    pub fn is_empty(&self) -> bool {
        self.height.is_none() && self.weight.is_none() && self.muscle.is_none() && self.shape.is_empty()
    }

    /// What is wrong with it: a value out of range or an unknown measure.
    pub fn check(&self) -> Result<(), String> {
        for (what, v, lo, hi) in [
            ("height", self.height, 0.5, 2.5),
            ("weight", self.weight, 10.0, 300.0),
            ("muscle", self.muscle, 0.0, 1.0),
        ] {
            if let Some(v) = v {
                if !(lo..=hi).contains(&v) {
                    return Err(format!("build.{what} {v} is not between {lo} and {hi}"));
                }
            }
        }
        for (k, v) in &self.shape {
            if !crate::shape::LOCALS.contains(&k.as_str()) {
                return Err(format!(
                    "build.shape.{k}: not a measure; they are {}",
                    crate::shape::LOCALS.join(", ")
                ));
            }
            if !(-1.0..=1.0).contains(v) {
                return Err(format!("build.shape.{k} {v} is not between -1 and 1"));
            }
        }
        Ok(())
    }
}

fn default_model() -> String {
    "anny".into()
}

fn one() -> u32 {
    1
}

/// A piece of equipment; which fields each kind takes is in
/// [`crate::equipment::KINDS`].
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Equipment {
    pub id: String,
    pub kind: String,
    /// Bar, bench top, anchor: metres above the floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
    /// Mat thickness in metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness: Option<f32>,
    /// Mat, bench, straps: metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f32>,
    /// A box's width in metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    /// A weight's kg.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass: Option<f32>,
    /// A kettlebell's: hang or rack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<String>,
    /// A band's or the straps' anchor: front, behind, left, right, above, feet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
    /// A band's anchor from the hands, metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance: Option<f32>,
    /// kg a band pulls at twice its length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub force: Option<f32>,
    /// A band's length unstretched, metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum JointValue {
    Primary(f32),
    Dofs(BTreeMap<String, f32>),
    /// A hand's shape (`hand: grip`).
    Name(String),
    /// The contacts a pose lets go of (`lift: [hand_r, knee_l]`).
    List(Vec<String>),
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub hold: Option<String>,
    #[serde(default)]
    pub seconds: Option<f32>,
    /// concentric, eccentric, isometric; a hold is isometric unless told.
    #[serde(default)]
    pub kind: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum MuscleValue {
    All(f32),
    ByKind(MuscleKinds),
}

/// A muscle's activation by phase kind; `all` is the value for the kinds not given.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MuscleKinds {
    #[serde(default)]
    pub all: Option<f32>,
    #[serde(default)]
    pub concentric: Option<f32>,
    #[serde(default)]
    pub eccentric: Option<f32>,
    #[serde(default)]
    pub isometric: Option<f32>,
    /// Not scaled by the poses' `effort` (a muscle that holds a steady load).
    #[serde(default)]
    pub steady: bool,
}

/// Reads the YAML of a ```gesto block (or a whole file with just that YAML).
pub fn parse(yaml: &str) -> Result<Exercise, String> {
    serde_saphyr::from_str(yaml).map_err(|e| e.to_string())
}

/// The ```gesto block of a note, if it has one (the first), as gosidian's
/// bridge block/1 finds it: fences as CommonMark reads them (three or more
/// backticks or tildes, indented at most three spaces), the info string's
/// first word `gesto`, closed by a fence of the same character at least as
/// long (or the end of the note); another block's lines are its content,
/// not fences. The lines come as they are.
pub fn block_of_note(markdown: &str) -> Option<String> {
    let mut lines = markdown.lines();
    while let Some(line) = lines.next() {
        let Some((ch, len, info)) = opening(line) else {
            continue;
        };
        let ours = info.split_whitespace().next() == Some("gesto");
        let mut body = String::new();
        for l in lines.by_ref() {
            if closes(l, ch, len) {
                break;
            }
            if ours {
                body.push_str(l);
                body.push('\n');
            }
        }
        if ours {
            return Some(body);
        }
    }
    None
}

/// A fence's run: its character and length, after at most three spaces.
fn fence_run(line: &str) -> Option<(char, usize, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let t = &line[indent..];
    let ch = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let len = t.len() - t.trim_start_matches(ch).len();
    (len >= 3).then(|| (ch, len, &t[len..]))
}

/// An opening fence: its character, length and info string.
fn opening(line: &str) -> Option<(char, usize, &str)> {
    let (ch, len, rest) = fence_run(line)?;
    // A backtick fence's info string has no backticks.
    (ch == '~' || !rest.contains('`')).then(|| (ch, len, rest.trim()))
}

/// Whether a line closes a fence of that character and length.
fn closes(line: &str, ch: char, len: usize) -> bool {
    matches!(fence_run(line), Some((c, n, rest)) if c == ch && n >= len && rest.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_documented_example() {
        let doc = include_str!("spec.rs");
        let yaml: String = doc
            .lines()
            .skip_while(|l| !l.starts_with("//! ```yaml"))
            .skip(1)
            .take_while(|l| !l.starts_with("//! ```"))
            .map(|l| l.trim_start_matches("//!").strip_prefix(' ').unwrap_or("").to_string() + "\n")
            .collect();
        let ex = parse(&yaml).unwrap();
        assert_eq!(ex.reps, 10);
        assert_eq!(ex.phases.len(), 4);
        assert!(matches!(ex.poses["bottom"]["hip"], JointValue::Primary(v) if v == 100.0));
        assert!(matches!(&ex.poses["bottom"]["shoulder"], JointValue::Dofs(m) if m["flexion"] == 80.0));
        assert!(matches!(ex.muscles["gluteus_maximus"], MuscleValue::All(v) if v == 0.8));
    }

    #[test]
    fn finds_the_block_in_a_note() {
        let note = "---\ntype: gesto\n---\n# Squat\n\nProse.\n\n```gesto\nposes: {a: {}}\nphases: [{hold: a, seconds: 1}]\n```\n";
        let ex = parse(&block_of_note(note).unwrap()).unwrap();
        assert_eq!(ex.phases[0].hold.as_deref(), Some("a"));
    }

    #[test]
    fn finds_the_block_as_gosidian_does() {
        // Longer fences and tildes; the info string by its first word.
        assert_eq!(
            block_of_note("````gesto\n```\nstill in\n````\n").as_deref(),
            Some("```\nstill in\n")
        );
        assert_eq!(
            block_of_note("~~~ gesto title=x\na: 1\n~~~\n").as_deref(),
            Some("a: 1\n")
        );
        assert_eq!(block_of_note("```gestox\na: 1\n```\n"), None);
        // A fence inside another block is its content; a shorter or another
        // character's fence does not close.
        assert_eq!(block_of_note("```md\n```gesto\nno\n```\n"), None);
        assert_eq!(
            block_of_note("````gesto\na: 1\n```\n~~~~\n````\n").as_deref(),
            Some("a: 1\n```\n~~~~\n")
        );
        assert_eq!(
            block_of_note("```gesto\na: 1\n```yaml\nb: 2\n```\n").as_deref(),
            Some("a: 1\n```yaml\nb: 2\n")
        );
        // Without a close it runs to the end; four spaces are no fence.
        assert_eq!(block_of_note("```gesto\na: 1\n").as_deref(), Some("a: 1\n"));
        assert_eq!(block_of_note("    ```gesto\na: 1\n```\n"), None);
        assert_eq!(block_of_note("   ```gesto\na: 1\n   ```\n").as_deref(), Some("a: 1\n"));
        assert_eq!(block_of_note("no block\n"), None);
    }

    #[test]
    fn rejects_unknown_keys() {
        assert!(parse("poses: {}\nphases: []\nrepetitions: 3\n").is_err());
    }
}
