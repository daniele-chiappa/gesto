//! The pose library: starting points for the editor (a new pose, or the
//! chosen one replaced) and for agents (`catalog`), from `poses.yaml`.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::edit::Ordered;
use crate::spec::JointValue;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryPose {
    pub id: String,
    /// Name and description in Italian (the editor) and English (agents).
    pub it: String,
    pub en: String,
    pub about: String,
    pub about_it: String,
    /// The contacts the pose is made for.
    pub contacts: Ordered<String>,
    pub pose: Ordered<JointValue>,
}

/// Every pose of the library, in its order.
pub fn poses() -> &'static [LibraryPose] {
    static POSES: OnceLock<Vec<LibraryPose>> = OnceLock::new();
    POSES.get_or_init(|| serde_saphyr::from_str(include_str!("poses.yaml")).expect("poses.yaml reads"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::joints::Rig;
    use crate::{Body, motion, spec};

    #[test]
    fn every_pose_stands_on_its_contacts() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/anny-male.glb");
        let body = Body::from_glb(&std::fs::read(path).unwrap()).unwrap();
        let rig = Rig::new(&body).unwrap();
        assert!(poses().len() >= 10);
        let mut ids: Vec<&str> = poses().iter().map(|p| p.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), poses().len(), "ids are unique");
        for p in poses() {
            // A block holding just this pose, as JSON (YAML reads it).
            let block = serde_json::json!({
                "poses": {"p": p.pose},
                "phases": [{"hold": "p", "seconds": 1}],
                "contacts": p.contacts,
                "muscles": {"quadriceps_femoris": 0.3},
            })
            .to_string();
            let ex = spec::parse(&block).unwrap_or_else(|e| panic!("{}: {e}", p.id));
            let (report, _) = motion::validate(&ex, &body, &rig);
            assert!(report.ok, "{}: {:?}", p.id, report.errors);
            assert!(report.warnings.is_empty(), "{}: {:?}", p.id, report.warnings);
            let check = &report.poses["p"];
            assert!(
                check.placement.unresolved_cm.values().all(|cm| *cm < 2.0),
                "{}: {:?}",
                p.id,
                check.placement.unresolved_cm
            );
        }
    }
}
