//! `gesto`: Gesto without a browser, for the MCP plugin and for people.
//!
//!     gesto version
//!     gesto catalog
//!     gesto validate <note.md | exercise.yaml | -> [--body male|female]
//!         [--build height=1.80,weight=82,muscle=0.6]
//!     gesto render <note.md | exercise.yaml | -> --out <sheet.png>
//!         [--body male|female] [--build …] [--views threequarter,side] [--cell 320x400]
//!         [--at <pose>,<pose>… | <seconds>,…] [--msaa 4] [--max-pixels 1300000]
//!         [--palette red|amber|blue|purple|green] [--theme dark|light]
//!         [--view skin|muscles] [--pick <muscle or group>]
//!     gesto render … --frames <n> --out <dir>
//!
//! `catalog` and `validate` print JSON; `validate` exits 1 when the exercise
//! has errors. `render` draws a contact sheet (one column a pose or moment,
//! one row a view) or `n` frames of one repetition, on whatever adapter wgpu
//! finds: a software Vulkan such as lavapipe when there is no GPU
//! (WGPU_BACKEND=vulkan|gl to choose). Bodies and muscle map are built in.
//! `--body` and `--build` stand in for the block's `preset` and `build`.

use std::{
    error::Error,
    fs,
    io::{BufWriter, Read},
    path::{Path, PathBuf},
    process::ExitCode,
    time::Instant,
};

use gesto_core::{
    Body, catalog,
    joints::Rig,
    motion::{self, Motion},
    shape::{self, Shapes},
    spec,
};
use gesto_render::{Backdrop, Camera, Floor, MuscleMap, Palette, Renderer};
use glam::{Vec2, Vec3};

const MALE: &[u8] = include_bytes!("../../../assets/anny/anny-male.glb");
const FEMALE: &[u8] = include_bytes!("../../../assets/anny/anny-female.glb");
const MALE_SHAPES: &[u8] = include_bytes!("../../../assets/anny/anny-male-shapes.bin");
const FEMALE_SHAPES: &[u8] = include_bytes!("../../../assets/anny/anny-female-shapes.bin");
const MUSCLE_MAP: &[u8] = include_bytes!("../../../assets/muscles/muscles.png");

const USAGE: &str = "usage: gesto version | catalog | exercises [name] | validate <file|-> [--body male|female] [--build height=1.80,weight=82,muscle=0.6] | render <file|-> --out <png|dir> [options]";

struct Opts {
    input: Option<String>,
    body: Option<String>,
    build: Option<spec::Build>,
    out: Option<PathBuf>,
    views: Vec<String>,
    cell: (u32, u32),
    at: Option<Vec<String>>,
    frames: Option<u32>,
    msaa: u32,
    /// The sheet's cells shrink to stay within this many pixels.
    max_pixels: u64,
    palette: Palette,
    backdrop: Backdrop,
    muscle_view: bool,
    /// Muscle ids picked out.
    pick: Vec<u8>,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        input: None,
        body: None,
        build: None,
        out: None,
        views: vec!["threequarter".into(), "side".into()],
        cell: (320, 400),
        at: None,
        frames: None,
        msaa: 4,
        max_pixels: 4_000_000,
        palette: Palette::default(),
        backdrop: Backdrop::default(),
        muscle_view: false,
        pick: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} wants a value"));
        match a.as_str() {
            "--body" => o.body = Some(val()?),
            "--build" => o.build = Some(shape::parse_build(&val()?)?),
            "--out" => o.out = Some(val()?.into()),
            "--views" => o.views = val()?.split(',').map(str::to_string).collect(),
            "--cell" => {
                let v = val()?;
                let (w, h) = v.split_once('x').ok_or("--cell is WxH")?;
                o.cell = (
                    w.parse().map_err(|_| "bad --cell")?,
                    h.parse().map_err(|_| "bad --cell")?,
                );
            }
            "--at" => o.at = Some(val()?.split(',').map(str::to_string).collect()),
            "--frames" => o.frames = Some(val()?.parse().map_err(|_| "bad --frames")?),
            "--msaa" => o.msaa = val()?.parse().map_err(|_| "bad --msaa")?,
            "--max-pixels" => o.max_pixels = val()?.parse().map_err(|_| "bad --max-pixels")?,
            "--palette" => {
                let v = val()?;
                o.palette = Palette::named(&v).ok_or_else(|| {
                    let names: Vec<&str> = Palette::ALL.iter().map(|(n, _)| *n).collect();
                    format!("no palette `{v}`: {}", names.join(", "))
                })?;
            }
            "--theme" => {
                o.backdrop = match val()?.as_str() {
                    "dark" => Backdrop::DARK,
                    "light" => Backdrop::LIGHT,
                    v => return Err(format!("no theme `{v}`: dark, light")),
                }
            }
            "--view" => {
                o.muscle_view = match val()?.as_str() {
                    "skin" => false,
                    "muscles" => true,
                    v => return Err(format!("no view `{v}`: skin, muscles")),
                }
            }
            "--pick" => {
                let v = val()?;
                o.pick = catalog::resolve_muscle(&v).ok_or(format!("no muscle or group `{v}`"))?;
            }
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s if o.input.is_none() => o.input = Some(s.to_string()),
            s => return Err(format!("one input only, not also {s}")),
        }
    }
    Ok(o)
}

/// The muscle map: ids, distances to bare skin, and the picture's size.
type Map = (Vec<u8>, Option<Vec<u8>>, png::OutputInfo);

/// The muscle map's ids (red, or the grey of an older map) and distances
/// to bare skin (green), one byte a texel each.
fn muscle_map() -> Result<Map, Box<dyn Error>> {
    let decoder = png::Decoder::new(std::io::Cursor::new(MUSCLE_MAP));
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("muscle map too large")?];
    let mi = reader.next_frame(&mut buf)?;
    buf.truncate(mi.buffer_size());
    if mi.bit_depth != png::BitDepth::Eight {
        return Err("muscle map: 8 bits a channel".into());
    }
    let channels = mi.color_type.samples();
    let ids = buf.iter().step_by(channels).copied().collect();
    let edge = (channels >= 3).then(|| buf.iter().skip(1).step_by(channels).copied().collect());
    Ok((ids, edge, mi))
}

fn read_input(input: &Option<String>) -> Result<String, Box<dyn Error>> {
    let text = match input.as_deref() {
        None | Some("-") => {
            let mut s = String::new();
            std::io::stdin().read_to_string(&mut s)?;
            s
        }
        Some(p) => fs::read_to_string(p)?,
    };
    Ok(spec::block_of_note(&text).unwrap_or(text))
}

fn load_body(name: &str) -> Result<(Body, Rig), Box<dyn Error>> {
    let bytes = match name {
        "male" => MALE,
        "female" => FEMALE,
        _ => return Err(format!("no body `{name}`: male or female").into()),
    };
    let body = Body::from_glb(bytes)?;
    let rig = Rig::new(&body)?;
    Ok((body, rig))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("version") => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        Some("catalog") => catalog_cmd(),
        Some("exercises") => exercises_cmd(args.get(1).map(String::as_str)),
        Some("validate") => parse(&args[1..]).map_err(Into::into).and_then(validate_cmd),
        Some("render") => parse(&args[1..]).map_err(Into::into).and_then(render_cmd),
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("gesto: {e}");
            ExitCode::from(2)
        }
    }
}

fn print_json(v: &impl serde::Serialize) -> Result<(), Box<dyn Error>> {
    println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}

fn catalog_cmd() -> Result<ExitCode, Box<dyn Error>> {
    let (_, rig) = load_body("male")?;
    print_json(&catalog::describe(&rig))?;
    Ok(ExitCode::SUCCESS)
}

/// The library: its list as JSON, or one exercise's note.
fn exercises_cmd(name: Option<&str>) -> Result<ExitCode, Box<dyn Error>> {
    match name {
        None => print_json(&gesto_core::exercises::index())?,
        Some(n) => match gesto_core::exercises::note(n) {
            Some(text) => print!("{text}"),
            None => {
                let names: Vec<&str> = gesto_core::exercises::NOTES.iter().map(|(n, _)| *n).collect();
                return Err(format!("no exercise `{n}` in the library: {}", names.join(", ")).into());
            }
        },
    }
    Ok(ExitCode::SUCCESS)
}

struct Prepared {
    report: motion::Report,
    motion: Option<Motion>,
    body: Body,
    rig: Rig,
}

/// Parses and validates; the report when it cannot go further.
fn prepare(o: &Opts) -> Result<Prepared, Box<dyn Error>> {
    let yaml = read_input(&o.input)?;
    let ex = match spec::parse(&yaml) {
        Ok(ex) => ex,
        Err(e) => {
            let report = motion::Report {
                ok: false,
                errors: vec![motion::Issue {
                    level: motion::Level::Error,
                    at: "yaml".into(),
                    message: e,
                }],
                warnings: vec![],
                rep_seconds: None,
                reps: None,
                phases: vec![],
                poses: Default::default(),
                muscles: vec![],
                targets: None,
                body_kg: None,
                body_m: None,
            };
            let (body, rig) = load_body("male")?;
            return Ok(Prepared {
                report,
                motion: None,
                body,
                rig,
            });
        }
    };
    let name = o.body.clone().or(ex.preset.clone()).unwrap_or_else(|| "male".into());
    let (mut body, mut rig) = load_body(&name)?;
    let mut fitted = Vec::new();
    if let Some(build) = o.build.as_ref().or(ex.build.as_ref()) {
        let shapes = Shapes::from_bytes(if name == "female" { FEMALE_SHAPES } else { MALE_SHAPES })?;
        let fit = shapes.fit(&body, build)?;
        body = shapes.body(&body, fit.params, &fit.locals)?;
        rig = Rig::new(&body)?;
        fitted = fit.warnings();
    }
    // Another preset or a build than the note's: its author's hints are no news.
    let own = o.build.is_none() && ex.preset.as_deref().unwrap_or("male") == name;
    let (mut report, motion) = motion::validate_on(&ex, &body, &rig, own);
    report.warnings.splice(0..0, fitted);
    Ok(Prepared {
        report,
        motion,
        body,
        rig,
    })
}

fn validate_cmd(o: Opts) -> Result<ExitCode, Box<dyn Error>> {
    let report = prepare(&o)?.report;
    print_json(&report)?;
    Ok(if report.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn view_angles(name: &str) -> Result<(f32, f32), String> {
    let deg = |y: f32, p: f32| (y.to_radians(), p.to_radians());
    Ok(match name {
        "front" => deg(0.0, 8.0),
        "threequarter" => deg(35.0, 12.0),
        "side" => deg(90.0, 5.0),
        "back" => deg(180.0, 8.0),
        "top" => deg(0.0, 85.0),
        "high" => deg(30.0, 45.0),
        "below" => deg(0.0, -70.0),
        _ => {
            return Err(format!(
                "view `{name}`: front, threequarter, side, back, top, high, below"
            ));
        }
    })
}

fn render_cmd(o: Opts) -> Result<ExitCode, Box<dyn Error>> {
    let out = o.out.clone().ok_or("render wants --out")?;
    let Prepared {
        report,
        motion,
        body,
        rig,
    } = prepare(&o)?;
    let Some(motion) = motion else {
        print_json(&report)?;
        return Ok(ExitCode::from(1));
    };

    // The moments to draw: named poses, seconds, or every pose in phase order.
    let moments: Vec<(String, f32)> = match (&o.frames, &o.at) {
        (Some(n), _) => {
            let n = (*n).max(1);
            (0..n)
                .map(|i| {
                    (
                        format!("{:.2}s", motion.rep_seconds * i as f32 / n as f32),
                        motion.rep_seconds * i as f32 / n as f32,
                    )
                })
                .collect()
        }
        (None, Some(at)) => at
            .iter()
            .map(|a| {
                match motion
                    .phases
                    .iter()
                    .find(|p| motion.pose_names[p.to] == *a || motion.pose_names[p.from] == *a)
                {
                    Some(p) => {
                        let t = if motion.pose_names[p.to] == *a {
                            p.start + p.seconds
                        } else {
                            p.start
                        };
                        Ok((a.clone(), t.min(motion.rep_seconds - 1e-3).max(0.0)))
                    }
                    None => a
                        .parse::<f32>()
                        .map(|t| (format!("{t}s"), t))
                        .map_err(|_| format!("--at {a}: not a pose of the phases nor seconds")),
                }
            })
            .collect::<Result<_, _>>()?,
        (None, None) => {
            let mut seen = Vec::new();
            let mut m = Vec::new();
            for p in &motion.phases {
                for (pose, t) in [(p.from, p.start), (p.to, p.start + p.seconds)] {
                    if !seen.contains(&pose) {
                        seen.push(pose);
                        m.push((
                            motion.pose_names[pose].clone(),
                            t.min(motion.rep_seconds - 1e-3).max(0.0),
                        ));
                    }
                }
            }
            m
        }
    };
    if moments.len() > 12 && o.frames.is_none() {
        return Err(format!("{} moments: at most 12 in a sheet", moments.len()).into());
    }
    if o.views.len() > 4 {
        return Err("at most 4 views".into());
    }
    let views: Vec<(String, (f32, f32))> = if o.frames.is_some() {
        vec![(o.views[0].clone(), view_angles(&o.views[0])?)]
    } else {
        o.views
            .iter()
            .map(|v| Ok((v.clone(), view_angles(v)?)))
            .collect::<Result<_, String>>()?
    };

    // Pose every moment; one box for all, so the cells share a scale.
    let frames: Vec<_> = moments.iter().map(|(_, t)| motion.frame(&body, &rig, *t)).collect();
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut coms = Vec::new();
    let mut joints = Vec::new();
    for f in &frames {
        f.pose.joint_matrices(&body, &mut joints);
        for v in body.vertices.iter().step_by(7) {
            let s = v.skinned(&joints);
            lo = lo.min(s);
            hi = hi.max(s);
        }
        if let Some((a, b)) = gesto_render::props::bounds(&f.props) {
            lo = lo.min(a);
            hi = hi.max(b);
        }
        let jp = f.pose.joint_positions(&body);
        coms.push(jp[body.bone("spine05").ok_or("no spine05")?]);
    }
    lo.y = lo.y.min(0.0);

    let t0 = Instant::now();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))?;
    let info = adapter.get_info();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("gesto"),
        required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }))?;
    let (ids, edge, mi) = muscle_map()?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::new(
        &device,
        &queue,
        format,
        o.msaa.max(1),
        &body,
        &MuscleMap {
            width: mi.width,
            height: mi.height,
            ids: &ids,
            edge: edge.as_deref(),
        },
    );
    renderer.palette = o.palette;
    renderer.backdrop = o.backdrop;
    renderer.muscle_view = o.muscle_view;
    renderer.highlight = o.pick.clone();

    let (mut cw, mut ch) = o.cell;
    if o.frames.is_none() {
        let cells = (moments.len() * views.len()) as f64;
        let scale = (o.max_pixels as f64 / (cells * cw as f64 * ch as f64)).sqrt();
        if scale < 1.0 {
            cw = ((cw as f64 * scale) as u32 / 8 * 8).max(64);
            ch = ((ch as f64 * scale) as u32 / 8 * 8).max(80);
        }
    }
    let (cw, ch) = (cw, ch);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cell"),
        size: wgpu::Extent3d {
            width: cw,
            height: ch,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let row = (cw * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (row * ch) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let centre = (lo + hi) * 0.5;
    let mut draw = |frame: &motion::Frame, com: Vec3, cam: &Camera| -> Result<Vec<u8>, Box<dyn Error>> {
        frame.pose.joint_matrices(&body, &mut joints);
        renderer.props = frame.props.clone();
        renderer
            .activations
            .copy_from_slice(&frame.activations[..gesto_render::MAX_MUSCLES]);
        // From under the floor (the below view) the floor would hide the body.
        renderer.floor = (cam.eye.y > 0.0).then(|| Floor {
            height: 0.0,
            centre: Vec2::new(centre.x, centre.z),
            half_side: 1.8,
            shadow_centre: Vec2::new(com.x, com.z),
            shadow_radius: 0.45,
        });
        renderer.render(&device, &queue, &view, format, cw, ch, cam, &joints);
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(ch),
                },
            },
            wgpu::Extent3d {
                width: cw,
                height: ch,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([enc.finish()]);
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
        device.poll(wgpu::PollType::wait_indefinitely())?;
        let mut rgba = Vec::with_capacity((cw * ch * 4) as usize);
        {
            let data = slice.get_mapped_range().map_err(|e| format!("readback: {e:?}"))?;
            for y in 0..ch as usize {
                rgba.extend_from_slice(&data[y * row as usize..y * row as usize + (cw * 4) as usize]);
            }
        }
        readback.unmap();
        Ok(rgba)
    };

    let aspect = cw as f32 / ch as f32;
    let mut files = Vec::new();
    if o.frames.is_some() {
        fs::create_dir_all(&out)?;
        let (_, (yaw, pitch)) = views[0];
        let cam = Camera::fit(lo, hi, yaw, pitch, aspect);
        for (i, f) in frames.iter().enumerate() {
            let rgba = draw(f, coms[i], &cam)?;
            let path = out.join(format!("frame-{i:03}.png"));
            write_png(&path, cw, ch, &rgba)?;
            files.push(path.display().to_string());
        }
    } else {
        let (cols, rows) = (frames.len() as u32, views.len() as u32);
        let (sw, sh) = (cw * cols, ch * rows);
        let mut sheet = vec![0u8; (sw * sh * 4) as usize];
        for (r, (_, (yaw, pitch))) in views.iter().enumerate() {
            let cam = Camera::fit(lo, hi, *yaw, *pitch, aspect);
            for (c, f) in frames.iter().enumerate() {
                let rgba = draw(f, coms[c], &cam)?;
                for y in 0..ch as usize {
                    let dst = ((r * ch as usize + y) * sw as usize + c * cw as usize) * 4;
                    sheet[dst..dst + (cw * 4) as usize]
                        .copy_from_slice(&rgba[y * (cw * 4) as usize..(y + 1) * (cw * 4) as usize]);
                }
            }
        }
        if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir)?;
        }
        write_png(&out, sw, sh, &sheet)?;
        files.push(out.display().to_string());
    }

    let phase_of = |t: f32| motion.phases.iter().rposition(|p| p.start <= t).unwrap_or(0);
    print_json(&serde_json::json!({
        "ok": report.ok,
        "files": files,
        "columns": moments.iter().map(|(label, t)| serde_json::json!({
            "label": label, "seconds": t, "phase": motion.phases[phase_of(*t)].label,
        })).collect::<Vec<_>>(),
        "rows": views.iter().map(|(v, _)| v.clone()).collect::<Vec<_>>(),
        "cell": format!("{cw}x{ch}"),
        "warnings": report.warnings,
        "adapter": info.name, "backend": format!("{:?}", info.backend),
        "render_ms": (t0.elapsed().as_secs_f64() * 1e3).round(),
    }))?;
    Ok(ExitCode::SUCCESS)
}

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut enc = png::Encoder::new(BufWriter::new(fs::File::create(path)?), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    enc.write_header()?.write_image_data(rgba)?;
    Ok(())
}
