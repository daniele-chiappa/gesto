//! Gesto's viewer in the browser. JavaScript loads the assets and drives the
//! frames; this side owns wgpu, the body and the pose.

use gesto_core::handles::{self, Grab, Handle, Pins};
use gesto_core::{
    Body, Pose,
    demo::Squat,
    edit, editor,
    joints::Rig,
    load::Estimate,
    motion,
    motion::Motion,
    photo,
    shape::{Fit, Shapes},
    spec,
    spec::Exercise,
};
use gesto_render::{Backdrop, Camera, Floor, MuscleMap, Palette, Renderer};
use glam::{Mat4, Vec2, Vec3, Vec4};
use wasm_bindgen::prelude::*;

/// The photo wizard: a person's build from three photos, fitted in steps
/// between the page's frames (gesto_core::photo). The photos stay in this
/// page: the masks and landmarks come from MediaPipe in the browser.
#[wasm_bindgen]
pub struct PhotoWizard {
    preset: Body,
    shapes: Shapes,
    photos: Vec<photo::Photo>,
    images: Vec<Vec<u8>>,
    fitter: Option<photo::Fitter>,
}

#[wasm_bindgen]
impl PhotoWizard {
    /// The preset's body (`anny-<preset>.glb`) and its grid of builds.
    #[wasm_bindgen(constructor)]
    pub fn new(glb: &[u8], shapes: &[u8]) -> Result<PhotoWizard, JsError> {
        console_error_panic_hook::set_once();
        let shapes = Shapes::from_bytes(shapes).map_err(|e| JsError::new(&e))?;
        if !shapes.has_locals() {
            return Err(JsError::new("this grid of builds has no measures (an older file)"));
        }
        Ok(PhotoWizard {
            preset: Body::from_glb(glb).map_err(|e| JsError::new(&e.to_string()))?,
            shapes,
            photos: Vec::new(),
            images: Vec::new(),
            fitter: None,
        })
    }

    /// A photo (`front`, `side`, `back`), `w` × `h`: the person's mask (one
    /// byte a pixel), MediaPipe's 33 landmarks (x, y in pixels and
    /// visibility, 99 numbers), the focal length in pixels when the photo
    /// says it (else 0), and its colours (RGBA) for the skin.
    #[allow(clippy::too_many_arguments)]
    pub fn add_photo(
        &mut self,
        kind: &str,
        w: u32,
        h: u32,
        focal: f32,
        landmarks: &[f32],
        mask: Vec<u8>,
        rgba: Vec<u8>,
    ) -> Result<(), JsError> {
        let kind = match kind {
            "front" => photo::Kind::Front,
            "side" => photo::Kind::Side,
            "back" => photo::Kind::Back,
            _ => return Err(JsError::new("a photo is front, side or back")),
        };
        let (w, h) = (w as usize, h as usize);
        if mask.len() != w * h || rgba.len() != w * h * 4 || landmarks.len() != 33 * 3 {
            return Err(JsError::new(
                "a photo: a mask and the colours of its size, 33 landmarks",
            ));
        }
        self.photos.push(photo::Photo {
            kind,
            w,
            h,
            mask,
            landmarks: landmarks.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
            focal: (focal > 0.0).then_some(focal),
        });
        self.images.push(rgba);
        self.fitter = None;
        Ok(())
    }

    /// Starts the fit: the person's height (metres) and weight (kg, 0 when
    /// not given).
    pub fn start(&mut self, height: f32, weight: f32) -> Result<(), JsError> {
        let weight = (weight > 0.0).then_some(weight);
        let fitter = photo::Fitter::new(
            self.shapes.clone(),
            self.preset.clone(),
            height,
            weight,
            self.photos.clone(),
        )
        .map_err(|e| JsError::new(&e))?;
        self.fitter = Some(fitter);
        Ok(())
    }

    /// One step of the fit; false once it is done.
    pub fn step(&mut self) -> bool {
        self.fitter.as_mut().is_some_and(|f| f.step())
    }

    /// How far the fit is (0..1).
    pub fn progress(&self) -> f32 {
        self.fitter.as_ref().map_or(0.0, |f| f.progress())
    }

    /// What the fit found, as JSON: the build (with its shape), the
    /// measures, each photo's overlap and outline, the notes.
    pub fn result(&mut self) -> Result<String, JsError> {
        let f = self.fitter.as_mut().ok_or_else(|| JsError::new("no fit started"))?;
        serde_json::to_string(&f.result()).map_err(|e| JsError::new(&e.to_string()))
    }

    /// The skin from the photos, `size` × `size` RGBA on the body's UV map.
    pub fn texture(&self, size: u32) -> Result<Vec<u8>, JsError> {
        let f = self.fitter.as_ref().ok_or_else(|| JsError::new("no fit started"))?;
        f.texture(&self.images, size as usize).map_err(|e| JsError::new(&e))
    }
}

/// The ```gesto block of a note (its YAML), or nothing: the viewer's
/// examples are notes, and a note's block is what the page saves.
#[wasm_bindgen]
pub fn block_of_note(text: &str) -> Option<String> {
    spec::block_of_note(text)
}

/// The colour a palette gives a muscle at `effort` (0..1), sRGB `#rrggbb`,
/// on the skin or (the muscles view) the muscle's tone: the legend's, as
/// the body has it before the light; the default palette for an unknown
/// name.
#[wasm_bindgen]
pub fn effort_colour(palette: &str, effort: f32, muscles_view: bool) -> String {
    let p = Palette::named(palette).unwrap_or_default();
    let rest = if muscles_view {
        gesto_render::MUSCLE_TONE
    } else {
        gesto_render::SKIN
    };
    gesto_render::hex(p.at(rest, effort))
}

/// The exercise library (`gesto_core::exercises`): its list, as JSON.
#[wasm_bindgen]
pub fn exercises() -> String {
    serde_json::to_string(&gesto_core::exercises::index()).unwrap_or_default()
}

/// A library exercise's note.
#[wasm_bindgen]
pub fn exercise_note(name: &str) -> Option<String> {
    gesto_core::exercises::note(name).map(str::to_string)
}

/// The pose library (`gesto_core::library`), as JSON.
#[wasm_bindgen]
pub fn library_poses() -> String {
    serde_json::to_string(gesto_core::library::poses()).unwrap_or_default()
}

#[wasm_bindgen]
pub struct Viewer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    view_format: wgpu::TextureFormat,
    renderer: Renderer,
    body: Body,
    /// The preset's body as loaded, and its grid of builds once the page
    /// gives it.
    preset: Body,
    shapes: Option<Shapes>,
    /// The person's build, standing in for the block's.
    mine: Option<spec::Build>,
    /// The preset's name (`male`, `female`), to tell a note's own body.
    body_name: String,
    /// The build the body has now, as asked and as worked out.
    built: Option<(spec::Build, Fit)>,
    squat: Squat,
    rig: Rig,
    motion: Option<Motion>,
    /// The box the exercise's frames fill, for the camera.
    extent: Option<(Vec3, Vec3)>,
    pitch: f32,
    pose: Pose,
    joints: Vec<Mat4>,
    backend: String,
    adapter: String,
    yaw: f32,
    /// Activations set by the page, one a muscle id; the demo's otherwise.
    activations: Option<Vec<f32>>,
    /// The exercise last read (even when it does not compile).
    exercise: Option<Exercise>,
    /// The key pose the editor shows instead of the movement.
    shown: Option<String>,
    /// That pose, placed on its contacts, and its time in the repetition.
    key: Option<(String, Pose, f32, Estimate)>,
    /// The last frame's camera and aspect, for the handles.
    camera: Option<(Camera, f32)>,
    /// A handle's drag under way: the pose it changes, alone (one side).
    grab: Option<(Grab, String, bool)>,
    /// Every muscle id's activation over one repetition, `CURVE_SAMPLES`
    /// moments, worked out when first asked for after a load.
    curves: Option<Vec<Vec<f32>>>,
}

fn fit_json(f: &Fit) -> serde_json::Value {
    serde_json::json!({
        "muscle": f.params.muscle, "weight": f.params.weight, "height": f.params.height,
        "height_m": f.height, "kg": f.kg,
        "height_range": [f.height_range.0, f.height_range.1],
        "kg_range": [f.kg_range.0, f.kg_range.1],
        "notes": f.notes.iter().map(|(at, m)| serde_json::json!({"at": at, "message": m})).collect::<Vec<_>>(),
    })
}

impl Viewer {
    /// Gives the body the build asked for (the preset's when none), working
    /// it out only when it changes; what could not be had, as warnings.
    fn reshape(&mut self, want: Option<spec::Build>) -> Vec<motion::Issue> {
        if want.as_ref() == self.built.as_ref().map(|(b, _)| b) {
            return self.built.as_ref().map(|(_, f)| f.warnings()).unwrap_or_default();
        }
        let body = match (&want, &self.shapes) {
            (None, _) => {
                self.built = None;
                self.preset.clone()
            }
            (Some(_), None) => {
                return vec![motion::Issue {
                    level: motion::Level::Warning,
                    at: "build".into(),
                    message: "the builds are not loaded: the preset's body".into(),
                }];
            }
            (Some(w), Some(shapes)) => match shapes
                .fit(&self.preset, w)
                .and_then(|f| Ok((shapes.body(&self.preset, f.params, &f.locals)?, f)))
            {
                Ok((body, fit)) => {
                    self.built = Some((w.clone(), fit));
                    body
                }
                Err(e) => {
                    return vec![motion::Issue {
                        level: motion::Level::Warning,
                        at: "build".into(),
                        message: e,
                    }];
                }
            },
        };
        let rig = match Rig::new(&body) {
            Ok(rig) => rig,
            Err(e) => {
                self.built = None;
                return vec![motion::Issue {
                    level: motion::Level::Warning,
                    at: "build".into(),
                    message: format!("this build has no skeleton ({e}): the body before it"),
                }];
            }
        };
        self.renderer.reshape(&self.queue, &body);
        self.squat = Squat::new(&body);
        self.rig = rig;
        self.body = body;
        self.extent = None;
        self.key = None;
        self.curves = None;
        self.built.as_ref().map(|(_, f)| f.warnings()).unwrap_or_default()
    }
}

/// Moments of a repetition a muscle's curve has.
const CURVE_SAMPLES: usize = 96;

#[wasm_bindgen]
impl Viewer {
    /// `backend`: "webgpu", "webgl2" or "auto" (WebGPU when the browser has it).
    /// `muscle_edge`: texels from each texel to bare skin (the map's green),
    /// for the colours' fade; left out, no fade.
    #[allow(clippy::too_many_arguments)]
    pub async fn create(
        canvas: web_sys::HtmlCanvasElement,
        backend: String,
        glb: Vec<u8>,
        muscle_ids: Vec<u8>,
        map_width: u32,
        map_height: u32,
        sample_count: u32,
        muscle_edge: Option<Vec<u8>>,
    ) -> Result<Viewer, JsError> {
        console_error_panic_hook::set_once();
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = match backend.as_str() {
            "webgpu" => wgpu::Backends::BROWSER_WEBGPU,
            "webgl2" => wgpu::Backends::GL,
            _ => wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL,
        };
        let instance = wgpu::util::new_instance_with_webgpu_detection(desc).await;
        let (width, height) = (canvas.width().max(1), canvas.height().max(1));
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(|e| JsError::new(&format!("surface: {e}")))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|e| JsError::new(&format!("adapter: {e}")))?;
        let info = adapter.get_info();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("gesto"),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| JsError::new(&format!("device: {e}")))?;

        let mut config = surface
            .get_default_config(&adapter, width, height)
            .ok_or_else(|| JsError::new("surface not supported by the adapter"))?;
        // Draw in sRGB when the surface allows an sRGB view of its format.
        let srgb = config.format.add_srgb_suffix();
        let view_format = if srgb != config.format { srgb } else { config.format };
        if view_format != config.format {
            config.view_formats.push(view_format);
        }
        surface.configure(&device, &config);

        let body = Body::from_glb(&glb).map_err(|e| JsError::new(&e.to_string()))?;
        let map = MuscleMap {
            width: map_width,
            height: map_height,
            ids: &muscle_ids,
            edge: muscle_edge.as_deref(),
        };
        let renderer = Renderer::new(&device, &queue, view_format, sample_count.max(1), &body, &map);
        let squat = Squat::new(&body);
        let rig = Rig::new(&body).map_err(|e| JsError::new(&e))?;
        let pose = Pose::rest(&body);
        Ok(Viewer {
            surface,
            device,
            queue,
            config,
            view_format,
            renderer,
            squat,
            rig,
            motion: None,
            extent: None,
            pitch: 0.12,
            pose,
            joints: Vec::new(),
            preset: body.clone(),
            shapes: None,
            mine: None,
            body_name: "male".into(),
            built: None,
            body,
            backend: format!("{:?}", info.backend),
            adapter: format!("{} ({:?})", info.name, info.device_type),
            yaw: 0.6,
            activations: None,
            exercise: None,
            shown: None,
            key: None,
            camera: None,
            grab: None,
            curves: None,
        })
    }

    pub fn backend(&self) -> String {
        self.backend.clone()
    }

    pub fn adapter(&self) -> String {
        self.adapter.clone()
    }

    pub fn surface_format(&self) -> String {
        format!("{:?} as {:?}", self.config.format, self.view_format)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(&self.device, &self.config);
    }

    pub fn set_yaw(&mut self, yaw: f32) {
        self.yaw = yaw;
    }

    /// Muscle activations in [0, 1] by id (index 0 is skin); empty: back to the demo's.
    pub fn set_activations(&mut self, values: Vec<f32>) {
        self.activations = (!values.is_empty()).then_some(values);
    }

    pub fn set_pitch(&mut self, pitch: f32) {
        self.pitch = pitch;
    }

    /// Reads an exercise (a ```gesto block's YAML, or a note holding one)
    /// and plays it from then on when it has no errors. Returns the
    /// validation report as JSON.
    /// The preset's name, as the blocks write it (`male` when not told).
    pub fn set_body_name(&mut self, name: &str) {
        self.body_name = name.to_string();
    }

    /// The grid of builds of the preset (`anny-<preset>-shapes.bin`).
    pub fn set_shapes(&mut self, bytes: Vec<u8>) -> Result<(), JsError> {
        self.shapes = Some(Shapes::from_bytes(&bytes).map_err(|e| JsError::new(&e))?);
        Ok(())
    }

    /// The person's build (`{"height": 1.8, "weight": 82, "muscle": 0.6}`,
    /// any of them), shown instead of the block's; empty for the block's.
    /// The next load reshapes the body.
    pub fn set_mine(&mut self, json: &str) -> Result<(), JsError> {
        self.mine = if json.trim().is_empty() {
            None
        } else {
            Some(serde_json::from_str(json).map_err(|e| JsError::new(&e.to_string()))?)
        };
        Ok(())
    }

    /// Whether this text (or the person's build) wants a build the viewer
    /// has no grid for yet: the page fetches it, then loads.
    pub fn needs_shapes(&self, text: &str) -> bool {
        if self.shapes.is_some() {
            return false;
        }
        let yaml = spec::block_of_note(text).unwrap_or_else(|| text.to_string());
        self.mine.is_some() || spec::parse(&yaml).is_ok_and(|ex| ex.build.is_some())
    }

    /// A build worked out without showing it, as JSON: Anny's values, the
    /// height and mass reached, the ranges, the notes.
    pub fn fit_build(&self, json: &str) -> Result<String, JsError> {
        let shapes = self.shapes.as_ref().ok_or_else(|| JsError::new("no grid of builds"))?;
        let want: spec::Build = serde_json::from_str(json).map_err(|e| JsError::new(&e.to_string()))?;
        let f = shapes.fit(&self.preset, &want).map_err(|e| JsError::new(&e))?;
        Ok(fit_json(&f).to_string())
    }

    /// The build the body has now (JSON), or "null" for the preset's.
    pub fn build_now(&self) -> String {
        self.built
            .as_ref()
            .map_or_else(|| "null".into(), |(_, f)| fit_json(f).to_string())
    }

    pub fn load_exercise(&mut self, text: &str) -> String {
        let yaml = spec::block_of_note(text).unwrap_or_else(|| text.to_string());
        let report = match spec::parse(&yaml) {
            Ok(ex) => {
                let notes = self.reshape(self.mine.clone().or(ex.build.clone()));
                // The person's build: the «Corpo» tab tells its reach, not
                // every exercise's report.
                let notes = if self.mine.is_some() { Vec::new() } else { notes };
                // Another preset or the person's build: the IK adapting the
                // angles is no news for the note's author.
                let own = self.mine.is_none() && ex.preset.as_deref().unwrap_or("male") == self.body_name;
                let (mut report, motion) = motion::validate_on(&ex, &self.body, &self.rig, own);
                report.warnings.splice(0..0, notes);
                if let Some(m) = motion {
                    let e = extent(&self.body, &self.rig, &m);
                    // While a pose is being edited the camera stays put as
                    // long as the body fits.
                    let keep = self.shown.is_some() && self.extent.is_some_and(|c| inside(e, c, 0.05));
                    if !keep {
                        self.extent = Some(e);
                    }
                    self.motion = Some(m);
                }
                self.exercise = Some(ex);
                self.key = None;
                self.curves = None;
                serde_json::to_string(&report)
            }
            Err(e) => serde_json::to_string(&serde_json::json!({
                "ok": false, "errors": [{"level": "error", "at": "yaml", "message": e}], "warnings": [],
            })),
        };
        report.unwrap_or_default()
    }

    /// Seconds of one repetition of the loaded exercise (0 without one).
    pub fn rep_seconds(&self) -> f32 {
        self.motion.as_ref().map(|m| m.rep_seconds).unwrap_or(0.0)
    }

    /// The phase under way at `t`, as the report names it.
    pub fn phase_at(&self, t: f32) -> String {
        match &self.motion {
            Some(m) => {
                let (_, i, _) = m.table_at(t);
                m.phases[i].label.clone()
            }
            None => String::new(),
        }
    }

    /// Draws the loaded exercise at `t` seconds of a repetition, or the
    /// key pose [`Viewer::show_pose`] chose.
    pub fn play(&mut self, t: f32) -> bool {
        if self.shown.is_some() && self.place_key() {
            let Some((_, pose, at, estimate)) = &self.key else {
                return false;
            };
            self.pose = pose.clone();
            let at = *at;
            if let Some(m) = &self.motion {
                self.renderer.props = m.props(&self.body, &self.pose);
                let n = self.renderer.activations.len();
                self.renderer.activations.fill(0.0);
                let mut a = vec![0.0; n];
                m.activations_at(estimate, at, &mut a);
                self.renderer.activations.copy_from_slice(&a);
            }
            return self.draw();
        }
        let Some(m) = &self.motion else { return self.frame(0.0) };
        let f = m.frame(&self.body, &self.rig, t);
        self.pose = f.pose;
        self.renderer.props = f.props;
        let n = f.activations.len().min(self.renderer.activations.len());
        self.renderer.activations.fill(0.0);
        self.renderer.activations[..n].copy_from_slice(&f.activations[..n]);
        self.draw()
    }

    /// Shows a key pose of the exercise instead of the movement (the
    /// editor's chosen pose); an empty name goes back to the movement.
    pub fn show_pose(&mut self, name: &str) {
        self.shown = (!name.is_empty()).then(|| name.to_string());
        self.key = None;
    }

    /// When the repetition reaches a pose, seconds (0 for a pose no phase
    /// uses).
    pub fn pose_time(&self, name: &str) -> f32 {
        let Some(m) = &self.motion else { return 0.0 };
        let Some(i) = m.pose_names.iter().position(|n| n == name) else {
            return 0.0;
        };
        m.phases
            .iter()
            .find(|p| p.to == i)
            .map(|p| p.start + p.seconds)
            .or_else(|| m.phases.iter().find(|p| p.from == i).map(|p| p.start))
            .unwrap_or(0.0)
    }

    /// Compiles an exercise without validating it, to follow a drag or a
    /// slider: the body shows it from then on, the camera stays where it
    /// is. False when it does not compile (the body keeps the last one).
    pub fn preview(&mut self, text: &str) -> bool {
        let yaml = spec::block_of_note(text).unwrap_or_else(|| text.to_string());
        let Ok(ex) = spec::parse(&yaml) else { return false };
        let (m, _) = Motion::compile(&ex, &self.body, &self.rig);
        let Some(m) = m else { return false };
        self.motion = Some(m);
        self.exercise = Some(ex);
        self.key = None;
        true
    }

    /// Frames the camera on the exercise shown now (after a preview).
    pub fn fit(&mut self) {
        if let Some(m) = &self.motion {
            self.extent = Some(extent(&self.body, &self.rig, m));
        }
    }

    /// Applies one change of the editor (JSON of `gesto_core::edit::Op`)
    /// to a block's YAML: `{ok, text}` or `{ok: false, error}`.
    pub fn edit(&self, text: &str, op: &str) -> String {
        let done = serde_json::from_str::<edit::Op>(op)
            .map_err(|e| e.to_string())
            .and_then(|op| edit::apply(text, &op, &self.rig));
        match done {
            Ok(text) => serde_json::json!({"ok": true, "text": text}),
            Err(e) => serde_json::json!({"ok": false, "error": e}),
        }
        .to_string()
    }

    /// The block as the editor lists it (`gesto_core::edit::outline`), or
    /// `{error}`.
    pub fn outline(&self, text: &str) -> String {
        match edit::outline(text) {
            Ok(v) => v.to_string(),
            Err(e) => serde_json::json!({"error": e}).to_string(),
        }
    }

    /// A key pose as the editor shows it (`gesto_core::editor::info`), or
    /// `{}` without an exercise.
    pub fn pose_info(&mut self, name: &str) -> String {
        let placed = match self.place_key() {
            true if self.shown.as_deref() == Some(name) => self.key.as_ref().map(|k| k.1.clone()),
            _ => None,
        };
        match &self.exercise {
            Some(ex) if ex.poses.contains_key(name) => {
                editor::info(&self.body, &self.rig, ex, name, placed.as_ref()).to_string()
            }
            _ => "{}".into(),
        }
    }

    /// The handles of the pose shown, where the last frame drew them:
    /// `[{id, x, y, depth, lock}]`, x and y from 0 to 1 across the canvas
    /// (y down), `lock` why the handle cannot move (none when it can).
    pub fn handles(&self) -> String {
        let (Some((name, pose, _, _)), Some(ex), Some((cam, aspect))) = (&self.key, &self.exercise, &self.camera)
        else {
            return "[]".into();
        };
        let vp = cam.view_proj(*aspect);
        let pins = Pins::of(ex, name);
        let first = editor::first_pose(ex) == Some(name.as_str());
        let list: Vec<serde_json::Value> = Handle::ALL
            .iter()
            .filter_map(|&h| {
                let p = handles::point(&self.body, pose, h)?;
                let c = vp * Vec4::new(p.x, p.y, p.z, 1.0);
                if c.w <= 0.0 {
                    return None;
                }
                Some(serde_json::json!({
                    "id": h.id(),
                    "x": (c.x / c.w + 1.0) * 0.5,
                    "y": (1.0 - c.y / c.w) * 0.5,
                    "depth": c.z / c.w,
                    "lock": handles::locked(h, &pins, first),
                }))
            })
            .collect();
        serde_json::Value::Array(list).to_string()
    }

    /// Takes hold of a handle of the pose shown; `alone`: only its side
    /// moves. False when it cannot move.
    pub fn grab(&mut self, id: &str, alone: bool) -> bool {
        self.grab = None;
        if !self.place_key() {
            return false;
        }
        let (Some(h), Some((name, pose, _, _)), Some(ex), Some(m)) =
            (Handle::parse(id), &self.key, &self.exercise, &self.motion)
        else {
            return false;
        };
        let pins = Pins::of(ex, name);
        let first = editor::first_pose(ex) == Some(name.as_str());
        if handles::locked(h, &pins, first).is_some() {
            return false;
        }
        let Some(i) = m.pose_names.iter().position(|n| n == name) else {
            return false;
        };
        let Some(g) = Grab::new(&self.body, h, pose.clone(), m.tables[i].clone(), pins) else {
            return false;
        };
        self.grab = Some((g, name.clone(), alone));
        true
    }

    /// The change that takes the handle held under the pointer (x, y from
    /// 0 to 1 across the canvas), in the plane facing the camera through
    /// where the drag started: JSON of an `Op`, empty when nothing moves.
    pub fn drag(&self, x: f32, y: f32) -> String {
        let (Some((g, name, alone)), Some(ex), Some((cam, aspect))) = (&self.grab, &self.exercise, &self.camera) else {
            return String::new();
        };
        let inv = cam.view_proj(*aspect).inverse();
        let ndc = Vec2::new(x * 2.0 - 1.0, 1.0 - y * 2.0);
        let at = |z: f32| {
            let p = inv * Vec4::new(ndc.x, ndc.y, z, 1.0);
            p.truncate() / p.w
        };
        let (near, far) = (at(0.0), at(1.0));
        let dir = (far - near).normalize_or_zero();
        let normal = (cam.target - cam.eye).normalize_or_zero();
        let d = dir.dot(normal);
        if d.abs() < 1e-6 {
            return String::new();
        }
        let target = near + dir * ((g.start - near).dot(normal) / d);
        let rows = g.reach(&self.body, &self.rig, target);
        if rows.is_empty() {
            return String::new();
        }
        let op = editor::drag_op(&self.rig, ex, name, g.handle, &rows, *alone);
        serde_json::to_string(&op).unwrap_or_default()
    }

    /// Lets go of the handle.
    pub fn release(&mut self) {
        self.grab = None;
    }

    /// The effort colours by name ("red", "amber", "blue", "purple",
    /// "green"); false for an unknown name, which leaves them as they are.
    pub fn set_palette(&mut self, name: &str) -> bool {
        match gesto_render::Palette::named(name) {
            Some(p) => {
                self.renderer.palette = p;
                true
            }
            None => false,
        }
    }

    pub fn set_show_regions(&mut self, on: bool) {
        self.renderer.show_regions = on;
    }

    /// A person's skin from their photos (`size` × `size` RGBA on the
    /// body's UV map), or the preset's colour again (empty).
    pub fn set_skin(&mut self, rgba: Vec<u8>, size: u32) {
        let skin = (!rgba.is_empty()).then_some((rgba.as_slice(), size));
        self.renderer.set_skin(&self.device, &self.queue, skin);
    }

    /// The light backdrop (a page in a light theme) or the dark one.
    pub fn set_theme(&mut self, light: bool) {
        self.renderer.backdrop = if light { Backdrop::LIGHT } else { Backdrop::DARK };
    }

    /// The muscles view: muscles at rest in their tone, outlined; or the
    /// skin, with only the muscles at work showing.
    pub fn set_muscle_view(&mut self, on: bool) {
        self.renderer.muscle_view = on;
    }

    /// Picks out a muscle or a group (a key, a side with _l or _r): the
    /// rest of the body fades to grey. Empty, or a key that is not one,
    /// picks nothing (false for the latter).
    pub fn set_pick(&mut self, key: &str) -> bool {
        let ids = if key.is_empty() {
            Some(Vec::new())
        } else {
            gesto_core::catalog::resolve_muscle(key)
        };
        self.renderer.highlight = ids.clone().unwrap_or_default();
        ids.is_some()
    }

    /// The muscles at work in the last frame drawn, by key (the larger
    /// side), from 5% up, the strongest first: JSON `[[key, value], …]`.
    pub fn muscles_now(&self) -> String {
        let mut by: Vec<(&str, f32)> = Vec::new();
        for m in gesto_core::catalog::muscles() {
            let v = self.renderer.activations.get(m.id as usize).copied().unwrap_or(0.0);
            match by.iter_mut().find(|(k, _)| *k == m.key) {
                Some(e) => e.1 = e.1.max(v),
                None => by.push((&m.key, v)),
            }
        }
        by.retain(|(_, v)| *v >= 0.05);
        by.sort_by(|a, b| b.1.total_cmp(&a.1));
        let out: Vec<(&str, f32)> = by.into_iter().map(|(k, v)| (k, (v * 100.0).round() / 100.0)).collect();
        serde_json::to_string(&out).unwrap_or_default()
    }

    /// A muscle's (or group's, or one side's) activation over the
    /// repetition: the larger of its ids at `CURVE_SAMPLES` moments evenly
    /// from 0; empty without an exercise or for an unknown key.
    pub fn curve(&mut self, key: &str) -> Vec<f32> {
        let Some(ids) = gesto_core::catalog::resolve_muscle(key) else {
            return Vec::new();
        };
        let Some(m) = &self.motion else { return Vec::new() };
        let curves = self.curves.get_or_insert_with(|| {
            (0..CURVE_SAMPLES)
                .map(|i| {
                    m.frame(&self.body, &self.rig, m.rep_seconds * i as f32 / CURVE_SAMPLES as f32)
                        .activations
                })
                .collect()
        });
        curves
            .iter()
            .map(|a| {
                ids.iter()
                    .map(|id| a.get(*id as usize).copied().unwrap_or(0.0))
                    .fold(0.0, f32::max)
            })
            .collect()
    }

    /// Draws the squat at `phase` (0 standing, 1 deepest). False when the
    /// frame was skipped (surface busy or being reconfigured).
    pub fn frame(&mut self, phase: f32) -> bool {
        self.squat.pose(&self.body, phase, &mut self.pose);
        match &self.activations {
            Some(a) => {
                let n = a.len().min(self.renderer.activations.len());
                self.renderer.activations.fill(0.0);
                self.renderer.activations[..n].copy_from_slice(&a[..n]);
            }
            None => Squat::activations(phase, &mut self.renderer.activations),
        }
        self.draw()
    }
}

impl Viewer {
    /// Places the key pose shown, once a change; false when the exercise
    /// has no such pose.
    fn place_key(&mut self) -> bool {
        let Some(name) = &self.shown else { return false };
        if self.key.as_ref().is_some_and(|k| &k.0 == name) {
            return true;
        }
        let Some(m) = &self.motion else { return false };
        let Some(i) = m.pose_names.iter().position(|n| n == name) else {
            return false;
        };
        let Some(pose) = m.place_pose(&self.body, &self.rig, i).pose else {
            return false;
        };
        let at = self.pose_time(name);
        let estimate = m.estimate(&self.body, &self.rig, &pose);
        self.key = Some((name.clone(), pose, at, estimate));
        true
    }

    fn draw(&mut self) -> bool {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
            _ => return false,
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.view_format),
            ..Default::default()
        });
        self.pose.joint_matrices(&self.body, &mut self.joints);
        let aspect = self.config.width as f32 / self.config.height.max(1) as f32;
        let camera = match self.extent {
            Some((lo, hi)) => {
                let spine = self
                    .body
                    .bone("spine05")
                    .map(|b| self.pose.joint_positions(&self.body)[b]);
                let centre = (lo + hi) * 0.5;
                let com = spine.unwrap_or(centre);
                self.renderer.floor = Some(Floor {
                    height: 0.0,
                    centre: Vec2::new(centre.x, centre.z),
                    half_side: 1.8,
                    shadow_centre: Vec2::new(com.x, com.z),
                    shadow_radius: 0.45,
                });
                Camera::fit(lo, hi, self.yaw, self.pitch, aspect)
            }
            None => Camera::framing(&self.body, self.yaw),
        };
        self.camera = Some((camera, aspect));
        self.renderer.render(
            &self.device,
            &self.queue,
            &view,
            self.view_format,
            self.config.width,
            self.config.height,
            &camera,
            &self.joints,
        );
        self.queue.present(frame);
        true
    }
}

/// Whether box `a` lies inside box `b` grown by `margin`.
fn inside(a: (Vec3, Vec3), b: (Vec3, Vec3), margin: f32) -> bool {
    a.0.cmpge(b.0 - Vec3::splat(margin)).all() && a.1.cmple(b.1 + Vec3::splat(margin)).all()
}

/// The box a repetition fills: 16 moments, a vertex in 13, the
/// equipment, and the floor.
fn extent(body: &Body, rig: &Rig, m: &Motion) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut mats = Vec::new();
    for k in 0..16 {
        let f = m.frame(body, rig, m.rep_seconds * k as f32 / 16.0);
        f.pose.joint_matrices(body, &mut mats);
        for v in body.vertices.iter().step_by(13) {
            let s = v.skinned(&mats);
            lo = lo.min(s);
            hi = hi.max(s);
        }
        if let Some((a, b)) = gesto_render::props::bounds(&f.props) {
            lo = lo.min(a);
            hi = hi.max(b);
        }
    }
    lo.y = lo.y.min(0.0);
    (lo, hi)
}
