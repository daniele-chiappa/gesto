//! Gesto's renderer on wgpu: the skinned body coloured by muscle
//! activation, the floor, the equipment.
//!
//! The same code draws in the browser (WebGPU, or WebGL2 when WebGPU is
//! missing) and natively; the caller owns the device and the target.

use std::borrow::Cow;

use gesto_core::equipment::Prop;
use gesto_core::{Body, Vertex};
use glam::{Mat4, Vec2, Vec3};
use wgpu::util::DeviceExt;

mod palette;
pub mod props;
pub use palette::{Backdrop, MUSCLE_TONE, Palette, SKIN, hex};

pub const MAX_BONES: usize = 128;
pub const MAX_MUSCLES: usize = 256;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

/// The floor under the body: where, how big, and the shadow on it.
#[derive(Clone, Copy, Debug)]
pub struct Floor {
    pub height: f32,
    pub centre: Vec2,
    pub half_side: f32,
    pub shadow_centre: Vec2,
    pub shadow_radius: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FloorUniform {
    centre: [f32; 4],
    shadow: [f32; 4],
    background: [f32; 4],
    /// rgb: the floor, its 10 cm and its 50 cm grid lines (linear)
    floor: [f32; 4],
    minor: [f32; 4],
    major: [f32; 4],
}

/// The muscle map: one muscle id a texel (0 = none), laid on the body's UVs,
/// and how many texels each lies from bare skin (the colour fades over the
/// outer few; none given: no fade).
pub struct MuscleMap<'a> {
    pub width: u32,
    pub height: u32,
    pub ids: &'a [u8],
    pub edge: Option<&'a [u8]>,
}

impl MuscleMap<'_> {
    /// Id and edge distance side by side, as the texture takes them.
    fn texels(&self) -> Vec<u8> {
        let n = (self.width * self.height) as usize;
        let mut out = Vec::with_capacity(2 * n);
        for i in 0..n {
            out.push(self.ids.get(i).copied().unwrap_or(0));
            out.push(self.edge.and_then(|e| e.get(i).copied()).unwrap_or(u8::MAX));
        }
        out
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov_y: f32,
}

impl Camera {
    /// A view from `yaw` (radians about the vertical, 0 = from the front)
    /// and `pitch` (radians above the horizon) that fits the box `min`..`max`.
    pub fn fit(min: Vec3, max: Vec3, yaw: f32, pitch: f32, aspect: f32) -> Camera {
        let fov_y = 30f32.to_radians();
        let fov_x = 2.0 * ((fov_y * 0.5).tan() * aspect).atan();
        let centre = (min + max) * 0.5;
        let back = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
        let right = Vec3::Y.cross(back).normalize();
        let up = back.cross(right);
        let (mut w, mut h, mut d) = (0.0f32, 0.0f32, 0.0f32);
        for k in 0..8 {
            let c = Vec3::new(
                if k & 1 == 0 { min.x } else { max.x },
                if k & 2 == 0 { min.y } else { max.y },
                if k & 4 == 0 { min.z } else { max.z },
            ) - centre;
            w = w.max(c.dot(right).abs());
            h = h.max(c.dot(up).abs());
            d = d.max(c.dot(back).abs());
        }
        let dist = (h / (fov_y * 0.5).tan()).max(w / (fov_x * 0.5).tan()) * 1.08 + d;
        Camera {
            eye: centre + back * dist,
            target: centre,
            fov_y,
        }
    }

    /// A three-quarter view that frames the body.
    pub fn framing(body: &Body, yaw: f32) -> Camera {
        let centre = (body.min + body.max) * 0.5;
        let height = body.max.y - body.min.y;
        let fov_y = 35f32.to_radians();
        let dist = height * 0.62 / (fov_y * 0.5).tan();
        let eye = centre + Vec3::new(yaw.sin() * dist, height * 0.08, yaw.cos() * dist);
        Camera {
            eye,
            target: centre,
            fov_y,
        }
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        // wgpu's clip space is DirectX's: Z in [0, 1], Y up.
        let view = glam::camera::rh::view::look_at_mat4(self.eye, self.target, Vec3::Y);
        let proj = glam::camera::rh::proj::directx::perspective(self.fov_y, aspect, 0.05, 50.0);
        proj * view
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    /// xyz: the camera, model frame
    eye: [f32; 4],
    /// xyz: towards the key, the fill and the rim light (unit, model frame)
    key: [f32; 4],
    fill: [f32; 4],
    rim: [f32; 4],
    skin: [f32; 4],
    /// rgb: the palette's light and full effort colours (linear)
    effort_light: [f32; 4],
    effort_full: [f32; 4],
    /// rgb: a muscle at rest in the muscles view
    muscle_tone: [f32; 4],
    /// x: encode gamma; y: false colours; z: the muscles view; w: 1 when
    /// some muscles are picked out
    flags: [u32; 4],
    /// The muscles picked out: bit `id` of these 256.
    picked: [[u32; 4]; 2],
    /// x: 1 when the skin's colours come from the skin map.
    skin_map: [u32; 4],
}

/// A skin map's texture (RGBA, sRGB) and its view.
fn skin_texture(device: &wgpu::Device, queue: &wgpu::Queue, rgba: &[u8], size: u32) -> wgpu::TextureView {
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("skin map"),
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            rgba,
        )
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// The body's bind group: globals, bones, activations, muscle map, skin.
fn body_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    [globals, bones, activation]: [&wgpu::Buffer; 3],
    map: &wgpu::TextureView,
    skin: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("body"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: bones.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: activation.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(map),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(skin),
            },
        ],
    })
}

fn rgba(c: [f32; 3]) -> [f32; 4] {
    [c[0], c[1], c[2], 1.0]
}

/// The lights, carried by the camera so that every view reads the same:
/// the key above and to the left of the camera, a soft fill from the right,
/// a rim from behind that draws the outline against the dark background.
/// Directions point towards each light.
fn lights(camera: &Camera) -> [[f32; 4]; 3] {
    let forward = (camera.target - camera.eye).normalize_or(Vec3::NEG_Z);
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(forward);
    let dir = |f: f32, r: f32, u: f32| (forward * f + right * r + up * u).normalize().extend(0.0).to_array();
    [dir(-0.5, -0.55, 0.68), dir(-0.4, 0.9, 0.1), dir(0.75, 0.35, 0.55)]
}

pub struct Renderer {
    props_pipeline: wgpu::RenderPipeline,
    props_bind_group: wgpu::BindGroup,
    /// The props' vertices and indices, and how many each holds.
    props_buffers: Option<(wgpu::Buffer, wgpu::Buffer, u64, u64)>,
    props_count: u32,
    /// The equipment to draw with the next frame.
    pub props: Vec<Prop>,
    floor_pipeline: wgpu::RenderPipeline,
    floor_bind_group: wgpu::BindGroup,
    floor_uniform: wgpu::Buffer,
    pub floor: Option<Floor>,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    /// What the body's bind group is made of, to make it again with
    /// another skin.
    layout: wgpu::BindGroupLayout,
    map_view: wgpu::TextureView,
    /// A person's skin from their photos, when there is one.
    skin_map: bool,
    globals: wgpu::Buffer,
    bones: wgpu::Buffer,
    activation: wgpu::Buffer,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    sample_count: u32,
    /// The shader encodes gamma itself when the target is not sRGB.
    encode_gamma: bool,
    targets: Option<Targets>,
    pub show_regions: bool,
    /// The effort colours.
    pub palette: Palette,
    /// What is behind the body.
    pub backdrop: Backdrop,
    /// Muscles at rest drawn in their tone with outlines, not as skin.
    pub muscle_view: bool,
    /// Muscle ids picked out (the legend's); everything else fades to grey.
    pub highlight: Vec<u8>,
    pub activations: [f32; MAX_MUSCLES],
}

struct Targets {
    width: u32,
    height: u32,
    depth: wgpu::TextureView,
    msaa: Option<wgpu::TextureView>,
}

impl Renderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        color_format: wgpu::TextureFormat,
        sample_count: u32,
        body: &Body,
        muscles: &MuscleMap<'_>,
    ) -> Renderer {
        assert!(
            body.bones.len() <= MAX_BONES,
            "{} bones, at most {MAX_BONES}",
            body.bones.len()
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("body"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("body.wgsl"))),
        });

        let uniform = |binding, size: u64| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(size),
            },
            count: None,
        };
        let globals_size = std::mem::size_of::<Globals>() as u64;
        let bones_size = (MAX_BONES * 64) as u64;
        let activation_size = (MAX_MUSCLES * 4) as u64;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("body"),
            entries: &[
                uniform(0, globals_size),
                uniform(1, bones_size),
                uniform(2, activation_size),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        let buffer = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let globals = buffer("globals", globals_size);
        let bones = buffer("bones", bones_size);
        let activation = buffer("activation", activation_size);

        let map = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("muscle map"),
                size: wgpu::Extent3d {
                    width: muscles.width,
                    height: muscles.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg8Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &muscles.texels(),
        );
        let map_view = map.create_view(&wgpu::TextureViewDescriptor::default());
        let no_skin = skin_texture(device, queue, &[255, 255, 255, 255], 1);
        let bind_group = body_bind_group(device, &layout, [&globals, &bones, &activation], &map_view, &no_skin);

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("body"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x2,
            3 => Uint8x4, 4 => Uint8x4, 5 => Unorm16x4, 6 => Unorm16x4
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("body"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: sample_count,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        // The floor: its own small pipeline, same globals.
        let floor_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("floor"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("floor.wgsl"))),
        });
        let floor_size = std::mem::size_of::<FloorUniform>() as u64;
        let floor_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("floor"),
            entries: &[uniform(0, globals_size), uniform(1, floor_size)],
        });
        let floor_uniform = buffer("floor", floor_size);
        let floor_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("floor"),
            layout: &floor_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: floor_uniform.as_entire_binding(),
                },
            ],
        });
        let floor_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("floor"),
            bind_group_layouts: &[Some(&floor_layout)],
            immediate_size: 0,
        });
        let floor_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("floor"),
            layout: Some(&floor_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &floor_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: sample_count,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &floor_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        // The equipment: its own pipeline, the same globals.
        let props_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("props"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("props.wgsl"))),
        });
        let props_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("props"),
            entries: &[uniform(0, globals_size)],
        });
        let props_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("props"),
            layout: &props_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let props_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("props"),
            bind_group_layouts: &[Some(&props_layout)],
            immediate_size: 0,
        });
        let props_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
        let props_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("props"),
            layout: Some(&props_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &props_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<props::PropVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &props_attributes,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: sample_count,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &props_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("body vertices"),
            contents: bytemuck::cast_slice(&body.vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("body indices"),
            contents: bytemuck::cast_slice(&body.indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        Renderer {
            props_pipeline,
            props_bind_group,
            props_buffers: None,
            props_count: 0,
            props: Vec::new(),
            floor_pipeline,
            floor_bind_group,
            floor_uniform,
            floor: None,
            pipeline,
            bind_group,
            layout,
            map_view,
            skin_map: false,
            globals,
            bones,
            activation,
            vertices,
            indices,
            index_count: body.indices.len() as u32,
            sample_count,
            encode_gamma: !color_format.is_srgb(),
            targets: None,
            show_regions: false,
            palette: Palette::default(),
            backdrop: Backdrop::default(),
            muscle_view: false,
            highlight: Vec::new(),
            activations: [0.0; MAX_MUSCLES],
        }
    }

    fn targets(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, width: u32, height: u32) {
        if matches!(&self.targets, Some(t) if t.width == width && t.height == height) {
            return;
        }
        let tex = |label, format, samples| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let depth = tex("depth", DEPTH_FORMAT, self.sample_count);
        let msaa = (self.sample_count > 1).then(|| tex("msaa", format, self.sample_count));
        self.targets = Some(Targets {
            width,
            height,
            depth,
            msaa,
        });
    }

    /// The props' meshes into their buffers, grown when they do not fit.
    fn upload_props(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let m = props::mesh(&self.props);
        self.props_count = m.indices.len() as u32;
        if m.indices.is_empty() {
            return;
        }
        let (vb, ib) = (
            bytemuck::cast_slice::<_, u8>(&m.vertices),
            bytemuck::cast_slice::<_, u8>(&m.indices),
        );
        let fits = matches!(&self.props_buffers, Some((_, _, v, i)) if *v >= vb.len() as u64 && *i >= ib.len() as u64);
        if !fits {
            let buffer = |label, size: u64, usage| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            let (vs, is) = (
                (vb.len() as u64 * 2).next_multiple_of(4),
                (ib.len() as u64 * 2).next_multiple_of(4),
            );
            self.props_buffers = Some((
                buffer("props vertices", vs, wgpu::BufferUsages::VERTEX),
                buffer("props indices", is, wgpu::BufferUsages::INDEX),
                vs,
                is,
            ));
        }
        let (v, i, _, _) = self.props_buffers.as_ref().unwrap();
        queue.write_buffer(v, 0, vb);
        queue.write_buffer(i, 0, ib);
    }

    /// A person's skin from their photos (`size` × `size` RGBA, sRGB, on
    /// the body's UV map), or the preset's colour again.
    pub fn set_skin(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, skin: Option<(&[u8], u32)>) {
        let view = match skin {
            Some((rgba, size)) if rgba.len() == (size * size * 4) as usize && size > 0 => {
                self.skin_map = true;
                skin_texture(device, queue, rgba, size)
            }
            _ => {
                self.skin_map = false;
                skin_texture(device, queue, &[255, 255, 255, 255], 1)
            }
        };
        self.bind_group = body_bind_group(
            device,
            &self.layout,
            [&self.globals, &self.bones, &self.activation],
            &self.map_view,
            &view,
        );
    }

    /// Another build of the same body: the same vertices, reshaped.
    pub fn reshape(&self, queue: &wgpu::Queue, body: &Body) {
        assert_eq!(
            std::mem::size_of_val(body.vertices.as_slice()),
            self.vertices.size() as usize,
            "the same body reshaped"
        );
        queue.write_buffer(&self.vertices, 0, bytemuck::cast_slice(&body.vertices));
    }

    /// Draws one frame into `target` (a view of `format`, `width`×`height`).
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        camera: &Camera,
        joints: &[Mat4],
    ) {
        self.targets(device, format, width, height);
        let [key, fill, rim] = lights(camera);
        let g = Globals {
            view_proj: camera.view_proj(width as f32 / height.max(1) as f32).to_cols_array_2d(),
            eye: camera.eye.extend(1.0).to_array(),
            key,
            fill,
            rim,
            skin: rgba(SKIN),
            effort_light: rgba(self.palette.light),
            effort_full: rgba(self.palette.full),
            muscle_tone: rgba(MUSCLE_TONE),
            flags: [
                self.encode_gamma as u32,
                self.show_regions as u32,
                self.muscle_view as u32,
                self.highlight.iter().any(|id| *id != 0) as u32,
            ],
            picked: {
                let mut bits = [[0u32; 4]; 2];
                for &id in self.highlight.iter().filter(|id| **id != 0) {
                    let id = usize::from(id);
                    bits[id >> 7][(id >> 5) & 3] |= 1 << (id & 31);
                }
                bits
            },
            skin_map: [self.skin_map as u32, 0, 0, 0],
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));
        let mut mats = [[0f32; 16]; MAX_BONES];
        for (i, m) in joints.iter().take(MAX_BONES).enumerate() {
            mats[i] = m.to_cols_array();
        }
        queue.write_buffer(&self.bones, 0, bytemuck::cast_slice(&mats));
        queue.write_buffer(&self.activation, 0, bytemuck::cast_slice(&self.activations));
        if let Some(f) = &self.floor {
            let u = FloorUniform {
                centre: [f.centre.x, f.height, f.centre.y, f.half_side],
                shadow: [f.shadow_centre.x, f.shadow_radius, f.shadow_centre.y, 0.55],
                background: rgba(self.backdrop.background),
                floor: rgba(self.backdrop.floor),
                minor: rgba(self.backdrop.minor),
                major: rgba(self.backdrop.major),
            };
            queue.write_buffer(&self.floor_uniform, 0, bytemuck::bytes_of(&u));
        }

        self.upload_props(device, queue);

        let t = self.targets.as_ref().unwrap();
        let (view, resolve) = match &t.msaa {
            Some(m) => (m, Some(target)),
            None => (target, None),
        };
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("body"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: self.backdrop.background[0] as f64,
                            g: self.backdrop.background[1] as f64,
                            b: self.backdrop.background[2] as f64,
                            a: 1.0,
                        }),
                        store: if resolve.is_some() {
                            wgpu::StoreOp::Discard
                        } else {
                            wgpu::StoreOp::Store
                        },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if self.floor.is_some() {
                pass.set_pipeline(&self.floor_pipeline);
                pass.set_bind_group(0, &self.floor_bind_group, &[]);
                pass.draw(0..6, 0..1);
            }
            if let (Some((v, i, _, _)), true) = (&self.props_buffers, self.props_count > 0) {
                pass.set_pipeline(&self.props_pipeline);
                pass.set_bind_group(0, &self.props_bind_group, &[]);
                pass.set_vertex_buffer(0, v.slice(..));
                pass.set_index_buffer(i.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.props_count, 0, 0..1);
            }
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.index_count, 0, 0..1);
        }
        queue.submit([enc.finish()]);
    }
}
