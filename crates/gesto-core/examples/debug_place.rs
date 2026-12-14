//! Prints the tilt cost of a pose over the body's pitch (a debugging aid):
//!     cargo run -p gesto-core --example debug_place -- <glb> <exercise> <pose> [from to step]
use gesto_core::{Body, joints::Rig, motion::Motion, spec};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let body = Body::from_glb(&std::fs::read(&a[1]).unwrap()).unwrap();
    let rig = Rig::new(&body).unwrap();
    let text = std::fs::read_to_string(&a[2]).unwrap();
    let ex = spec::parse(&spec::block_of_note(&text).unwrap_or(text)).unwrap();
    let (m, issues) = Motion::compile(&ex, &body, &rig);
    let m = m.unwrap_or_else(|| panic!("{issues:?}"));
    let i = m.pose_names.iter().position(|n| *n == a[3]).unwrap();
    let arg = |k: usize, d: i32| a.get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
    for p in (arg(4, 50)..=arg(5, 110)).step_by(arg(6, 4) as usize) {
        let (cost, rows) = m.debug_pitch(&body, &rig, &m.tables[i], p as f32);
        let r: Vec<String> = rows
            .iter()
            .map(|(s, y, h)| format!("{s} y{:+.1} h{:.1}", y * 100.0, h * 100.0))
            .collect();
        println!("pitch {p:3} cost {cost:.4}  {}", r.join("  "));
    }
}
