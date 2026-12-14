//! Which local axis of each bone does what: rotates the bone +30° about its
//! local X, Y and Z and prints where the distal joint moves, in the body's
//! terms (outward for the bone's side, up, forward). Run on an exported body:
//!     cargo run -p gesto-core --example axes -- assets/anny/anny-male.glb
use gesto_core::{Body, Pose};
use glam::{Quat, Vec3};

fn main() {
    let path = std::env::args().nth(1).expect("glb path");
    let body = Body::from_glb(&std::fs::read(path).unwrap()).unwrap();
    let rest = Pose::rest(&body).joint_positions(&body);
    let right_x = rest[body.bone("upperarm01.R").unwrap()].x.signum();
    let pairs = [
        ("upperleg01.L", "lowerleg01.L"),
        ("upperleg01.R", "lowerleg01.R"),
        ("lowerleg01.L", "foot.L"),
        ("foot.L", "toe3-1.L"),
        ("upperarm01.L", "lowerarm01.L"),
        ("upperarm01.R", "lowerarm01.R"),
        ("lowerarm01.L", "wrist.L"),
        ("wrist.L", "finger3-1.L"),
        ("clavicle.L", "upperarm01.L"),
        ("shoulder01.L", "upperarm01.L"),
        ("spine05", "neck01"),
        ("spine04", "neck01"),
        ("spine03", "neck01"),
        ("spine02", "neck01"),
        ("spine01", "neck01"),
        ("neck01", "head"),
        ("head", "eye.L"),
        ("root", "neck01"),
        ("pelvis.L", "lowerleg01.L"),
        ("upperleg02.L", "foot.L"),
        ("lowerarm02.L", "finger1-1.L"),
    ];
    for (bone, distal) in pairs {
        let (Some(b), Some(d)) = (body.bone(bone), body.bone(distal)) else {
            continue;
        };
        let side = if bone.ends_with(".R") {
            right_x
        } else if bone.ends_with(".L") {
            -right_x
        } else {
            1.0
        };
        let mut line = format!("{bone:>14} -> {distal:<12}");
        for (name, axis) in [("X", Vec3::X), ("Y", Vec3::Y), ("Z", Vec3::Z)] {
            let mut pose = Pose::rest(&body);
            pose.rotations[b] = Quat::from_axis_angle(axis, 30f32.to_radians());
            let moved = pose.joint_positions(&body)[d] - rest[d];
            // outward (away from the midline on the bone's side), up, forward (+Z), in cm
            line += &format!(
                "  {name}: out {:+5.1} up {:+5.1} fwd {:+5.1}",
                moved.x * side * 100.0,
                moved.y * 100.0,
                moved.z * 100.0
            );
        }
        println!("{line}");
    }
}
