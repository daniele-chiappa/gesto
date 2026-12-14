//! Prints each pose's support pushes (N/kg) and its loads (a debugging aid):
//!     cargo run -p gesto-core --example debug_load -- <glb> <exercise>
use gesto_core::{Body, joints::Rig, motion::Motion, spec};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let body = Body::from_glb(&std::fs::read(&a[1]).unwrap()).unwrap();
    let rig = Rig::new(&body).unwrap();
    let text = std::fs::read_to_string(&a[2]).unwrap();
    let ex = spec::parse(&spec::block_of_note(&text).unwrap_or(text)).unwrap();
    let (m, issues) = Motion::compile(&ex, &body, &rig);
    let m = m.unwrap_or_else(|| panic!("{issues:?}"));
    for (i, name) in m.pose_names.iter().enumerate() {
        let pose = m.place_pose(&body, &rig, i).pose.unwrap();
        let est = m.estimate(&body, &rig, &pose);
        let p: Vec<String> = est
            .pushes
            .iter()
            .map(|f| format!("{:.2},{:.2},{:.2}", f.x, f.y, f.z))
            .collect();
        println!("{name}: pushes [{}] unbalanced {:.3}", p.join("  "), est.unbalanced);
        println!("   {:?}", &est.demands[..est.demands.len().min(6)]);
    }
}
