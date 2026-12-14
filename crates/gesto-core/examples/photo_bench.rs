//! The photo wizard's fit on the synthetic subjects of
//! `tools/assets/photo_fixtures.py`, with perfect inputs: each photo's mask
//! drawn from the true posed body by the true camera, the landmarks Anny's
//! keypoints there. What is left is the model's own error: the subjects'
//! ages, proportions and changes the fit does not have.
//!
//!     cargo run --release -p gesto-core --example photo_bench -- <fixtures> [s01,s02…] [--weight] [--scale 0.5]

use std::{fs, path::Path};

use gesto_core::{
    Body,
    measure::Tape,
    photo::{Camera, Fitter, Kind, Photo, render_photo},
    shape::Shapes,
};
use glam::{Mat3, Quat, Vec2, Vec3};

fn vec3s(path: &Path) -> Vec<Vec3> {
    fs::read(path)
        .unwrap()
        .chunks_exact(12)
        .map(|c| {
            let f = |i: usize| f32::from_le_bytes(c[i..i + 4].try_into().unwrap());
            Vec3::new(f(0), f(4), f(8))
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(&args[0]);
    let only: Vec<String> = args
        .get(1)
        .filter(|a| !a.starts_with("--"))
        .map(|a| a.split(',').map(String::from).collect())
        .unwrap_or_default();
    let with_weight = args.iter().any(|a| a == "--weight");
    let found_dir: Option<String> = args.iter().position(|a| a == "--found").map(|i| args[i + 1].clone());
    let scale: f32 = args
        .iter()
        .position(|a| a == "--scale")
        .map(|i| args[i + 1].parse().unwrap())
        .unwrap_or(0.5);
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/anny/");
    let mut subjects: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| {
            let n = e.unwrap().file_name().into_string().unwrap();
            n.strip_suffix(".json").map(String::from)
        })
        .filter(|n| n.starts_with('s') && (only.is_empty() || only.contains(n)))
        .collect();
    subjects.sort();
    // --truth <file>: only each subject's true measures, as JSON.
    if let Some(i) = args.iter().position(|a| a == "--truth") {
        let mut all = serde_json::Map::new();
        for s in &subjects {
            let meta: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.join(format!("{s}.json"))).unwrap()).unwrap();
            let preset_name = meta["preset"].as_str().unwrap();
            let body = Body::from_glb(&fs::read(format!("{assets}anny-{preset_name}.glb")).unwrap()).unwrap();
            let shapes =
                Shapes::from_bytes(&fs::read(format!("{assets}anny-{preset_name}-shapes.bin")).unwrap()).unwrap();
            let tape = Tape::new(&shapes, &body).unwrap();
            let m = tape.measure(&vec3s(&dir.join(format!("{s}-rest.bin"))));
            all.insert(s.clone(), serde_json::to_value(m).unwrap());
        }
        fs::write(&args[i + 1], serde_json::to_string_pretty(&all).unwrap()).unwrap();
        return;
    }
    let names = ["neck", "chest", "waist", "hips", "thigh", "calf", "upperarm"];
    println!(
        "subject preset   kg true/fit   {}   iou f/s/b   steps",
        names.iter().map(|n| format!("{n:>13}")).collect::<String>()
    );
    let mut errs: Vec<Vec<f32>> = vec![Vec::new(); names.len() + 1];
    for s in &subjects {
        let meta: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join(format!("{s}.json"))).unwrap()).unwrap();
        let preset_name = meta["preset"].as_str().unwrap();
        let body = Body::from_glb(&fs::read(format!("{assets}anny-{preset_name}.glb")).unwrap()).unwrap();
        let shapes = Shapes::from_bytes(&fs::read(format!("{assets}anny-{preset_name}-shapes.bin")).unwrap()).unwrap();
        let tape = Tape::new(&shapes, &body).unwrap();
        let rest = vec3s(&dir.join(format!("{s}-rest.bin")));
        let posed = vec3s(&dir.join(format!("{s}-posed.bin")));
        let truth = tape.measure(&rest);
        let mut photos = Vec::new();
        for (kind, key) in [(Kind::Front, "front"), (Kind::Side, "side"), (Kind::Back, "back")] {
            let c = &meta["views"][key]["camera"];
            let m = &c["world_to_camera"];
            let row = |i: usize| {
                Vec3::new(
                    m[i][0].as_f64().unwrap() as f32,
                    m[i][1].as_f64().unwrap() as f32,
                    m[i][2].as_f64().unwrap() as f32,
                )
            };
            let r = Mat3::from_cols(row(0), row(1), row(2)).transpose();
            let t = Vec3::new(
                m[0][3].as_f64().unwrap() as f32,
                m[1][3].as_f64().unwrap() as f32,
                m[2][3].as_f64().unwrap() as f32,
            );
            let size = &c["image_size"];
            // What the browser found (--found): its size sets the scale.
            let found: Option<serde_json::Value> = found_dir.as_ref().map(|d| {
                serde_json::from_slice(&fs::read(Path::new(d).join(format!("{s}-{key}.json"))).unwrap()).unwrap()
            });
            let scale = found.as_ref().map_or(scale, |f| {
                f["w"].as_f64().unwrap() as f32 / size[0].as_f64().unwrap() as f32
            });
            let (w, h) = (
                (size[0].as_f64().unwrap() as f32 * scale).round() as usize,
                (size[1].as_f64().unwrap() as f32 * scale).round() as usize,
            );
            let cam = Camera {
                rot: Quat::from_mat3(&r),
                pos: -(r.transpose() * t),
                f: c["f_px"].as_f64().unwrap() as f32 * scale,
                c: Vec2::new(w as f32, h as f32) / 2.0,
            };
            let truth_photo = render_photo(&shapes, &body, &posed, &cam, kind, w, h);
            match &found {
                None => photos.push(truth_photo),
                Some(f) => {
                    let mask =
                        fs::read(Path::new(found_dir.as_ref().unwrap()).join(format!("{s}-{key}.mask"))).unwrap();
                    // How far MediaPipe's outline lies out of the true one
                    // (px, the area's excess over the perimeter), by threshold.
                    let inside = |m: &[u8], t: u8| m.iter().filter(|&&v| v >= t).count() as f32;
                    let tm = &truth_photo.mask;
                    let perimeter = (1..h - 1)
                        .flat_map(|y| (1..w - 1).map(move |x| (x, y)))
                        .filter(|&(x, y)| {
                            let i = y * w + x;
                            tm[i] >= 128 && (tm[i - 1] < 128 || tm[i + 1] < 128 || tm[i - w] < 128 || tm[i + w] < 128)
                        })
                        .count() as f32;
                    let area = inside(tm, 128);
                    eprintln!(
                        "{s} {key}: outline out by {} px (thresholds 0.2/0.35/0.5/0.65/0.8)",
                        [51u8, 89, 128, 166, 204]
                            .iter()
                            .map(|&t| format!("{:+.2}", (inside(&mask, t) - area) / perimeter))
                            .collect::<Vec<_>>()
                            .join("/")
                    );
                    let lm: Vec<f32> = f["landmarks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_f64().unwrap() as f32)
                        .collect();
                    let focal = f["focal"].as_f64().unwrap() as f32;
                    photos.push(Photo {
                        kind,
                        w,
                        h,
                        mask,
                        landmarks: lm.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
                        focal: (focal > 0.0).then_some(focal),
                    });
                }
            }
        }
        let weight = with_weight.then_some(truth.kg);
        let mut f = Fitter::new(shapes, body, truth.height, weight, photos).unwrap();
        let mut steps = 0;
        while f.step() {
            steps += 1;
        }
        let fit = f.result();
        if std::env::var("BENCH_VERBOSE").is_ok() {
            eprintln!("{s}: {:?}", fit.build);
            for v in &fit.views {
                eprintln!(
                    "  {:?} iou {:.3} edge {:.1} mm f35 {:.1} angles {:?}",
                    v.kind,
                    v.iou,
                    v.edge_mm,
                    v.f35,
                    v.angles.iter().map(|a| a.1.round()).collect::<Vec<_>>()
                );
            }
        }
        let pairs: Vec<(f32, f32)> = fit
            .measures
            .tape()
            .iter()
            .zip(truth.tape())
            .map(|(a, b)| (a.1, b.1))
            .collect();
        errs[0].push(fit.measures.kg - truth.kg);
        for (k, (a, b)) in pairs.iter().enumerate() {
            errs[k + 1].push((a - b) * 100.0);
        }
        println!(
            "{s:<7} {preset_name:<7} {:5.1}/{:5.1}   {}   {}   {steps}",
            truth.kg,
            fit.measures.kg,
            pairs
                .iter()
                .map(|(a, b)| format!("  {:5.1}/{:5.1}", b * 100.0, a * 100.0))
                .collect::<String>(),
            fit.views
                .iter()
                .map(|v| format!("{:.3}", v.iou))
                .collect::<Vec<_>>()
                .join("/"),
        );
    }
    println!("\nmean |error| (kg, then cm) and the worst:");
    for (k, e) in errs.iter().enumerate() {
        let name = if k == 0 { "kg" } else { names[k - 1] };
        let mean = e.iter().map(|x| x.abs()).sum::<f32>() / e.len().max(1) as f32;
        let worst = e
            .iter()
            .cloned()
            .fold(0.0f32, |a, b| if b.abs() > a.abs() { b } else { a });
        let bias = e.iter().sum::<f32>() / e.len().max(1) as f32;
        println!("  {name:<9} mean {mean:5.2}  bias {bias:+5.2}  worst {worst:+6.2}");
    }
}
