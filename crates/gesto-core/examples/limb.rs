//! Where a limb's joints end up for some angles, in the upright body's frame
//! (x out to the side, y up, z forward), relative to the limb's root:
//!     cargo run -p gesto-core --example limb -- <glb> <side l|r> <arm|leg> <a1> <a2> <a3> <hinge> [<end flexion> [<forearm> [<end deviation>]]]
use gesto_core::{Body, joints::Rig};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let body = Body::from_glb(&std::fs::read(&a[1]).unwrap()).unwrap();
    let rig = Rig::new(&body).unwrap();
    let side = &a[2];
    let (root, hinge, end, bones): (&str, &str, &str, &[&str]) = if a[3] == "arm" {
        (
            "shoulder",
            "elbow",
            "wrist",
            &[
                "upperarm01",
                "lowerarm01",
                "wrist",
                "finger1-1",
                "finger3-1",
                "finger5-1",
                "finger3-3",
            ],
        )
    } else {
        ("hip", "knee", "ankle", &["upperleg01", "lowerleg01", "foot", "toe3-1"])
    };
    let f = |i: usize| a.get(i).map(|s| s.parse::<f32>().unwrap()).unwrap_or(0.0);
    let mut table = rig.zero();
    table[rig.joint_index(&format!("{root}_{side}")).unwrap()] = [f(4), f(5), f(6)];
    table[rig.joint_index(&format!("{hinge}_{side}")).unwrap()] = [f(7), 0.0, 0.0];
    table[rig.joint_index(&format!("{end}_{side}")).unwrap()] = [f(8), f(10), 0.0];
    if a[3] == "arm" {
        table[rig.joint_index(&format!("forearm_{side}")).unwrap()] = [f(9), 0.0, 0.0];
    }
    let pos = rig.pose_table(&body, &table).joint_positions(&body);
    let suffix = if side == "l" { ".L" } else { ".R" };
    let idx = |n: &str| {
        body.bones
            .iter()
            .position(|b| b.name == format!("{n}{suffix}"))
            .unwrap()
    };
    let base = pos[idx(bones[0])];
    let out = if (pos[idx(bones[0])].x - pos[0].x) > 0.0 {
        1.0
    } else {
        -1.0
    };
    for n in bones.iter().copied() {
        let p = (pos[idx(n)] - base) * 100.0;
        println!(
            "{n:>12}: out {:+6.1}  up {:+6.1}  forward {:+6.1} cm",
            p.x * out,
            p.y,
            p.z
        );
    }
}
