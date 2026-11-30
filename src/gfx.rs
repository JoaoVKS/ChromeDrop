//! The compositor: Rune lays out the stage and draws the text; at the stage's effect slot this
//! draws the chrome bubble with its own pipeline.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use rune::compose::{Compositor, DeviceKey, Frame};
use rune::render::EffectSite;

use crate::input::{CAM_H, CAM_W, INPUT, config};
use crate::post::{Post, PostUniforms, SCENE_FORMAT};
use crate::sim::{GPU_LOBES, MAX_DROPS, Sim};
use crate::State;

pub const BUBBLE: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    rect: [f32; 4],
    view: [f32; 4],
    body: [f32; 4],
    misc: [f32; 4],
    modes: [f32; 4],
    phases: [f32; 4],
    /// Chrome tint hue, tint amount, iridescence, background on (0/1).
    look: [f32; 4],
    /// Background brightness, unused ×3.
    bgp: [f32; 4],
    /// Shape: how much shows (0..1), its box width and height, its deepest inside point (px).
    shape: [f32; 4],
    /// Shape rotation (radians), unused ×3.
    shape2: [f32; 4],
    lobes: [[f32; 4]; GPU_LOBES],
    drops: [[f32; 4]; MAX_DROPS],
}

struct Gpu {
    key: DeviceKey,
    layout: wgpu::PipelineLayout,
    bgl: wgpu::BindGroupLayout,
    module: wgpu::ShaderModule,
    pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    ubuf: wgpu::Buffer,
    /// Uniforms for drawing into the offscreen scene (filters on): a separate buffer, since a
    /// buffer write lands before any pass of the frame runs.
    scene_ubuf: wgpu::Buffer,
    scene_group: wgpu::BindGroup,
    cam: wgpu::Texture,
    sampler: wgpu::Sampler,
    /// The background picture, resized whenever the page sends one of a different size.
    bg: wgpu::Texture,
    bg_size: [u32; 2],
    bg_gen: u64,
    /// The main bubble's shape field (R16Float), and which `INPUT.shape_gen` it holds.
    shape: wgpu::Texture,
    shape_size: [u32; 2],
    shape_gen: u64,
    shape_depth: f32,
    /// Whether the texture holds a shape at all (vs. the 1×1 placeholder).
    has_shape: bool,
    group: wgpu::BindGroup,
    frame_gen: u64,
}

fn texture(device: &wgpu::Device, label: &str, w: u32, h: u32) -> wgpu::Texture {
    texture_fmt(device, label, w, h, wgpu::TextureFormat::Rgba8Unorm)
}

/// f32 → IEEE half bits (round to nearest; tiny values flush to zero, which is fine for a
/// distance field).
fn f16_bits(x: f32) -> u16 {
    let b = x.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let man = b & 0x7f_ffff;
    if exp <= 0 {
        return sign;
    }
    if exp >= 31 {
        return sign | 0x7c00;
    }
    let mut h = sign as u32 | ((exp as u32) << 10) | (man >> 13);
    if man & 0x1000 != 0 {
        h += 1; // round; a carry into the exponent is still the right value
    }
    h as u16
}

fn texture_fmt(device: &wgpu::Device, label: &str, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

impl Gpu {
    fn bind(&mut self, device: &wgpu::Device) {
        let cam = self.cam.create_view(&Default::default());
        let bg = self.bg.create_view(&Default::default());
        let shape = self.shape.create_view(&Default::default());
        let make = |ubuf: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("bolha"),
                layout: &self.bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&cam) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&bg) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&shape) },
                ],
            })
        };
        self.group = make(&self.ubuf);
        self.scene_group = make(&self.scene_ubuf);
    }

    fn new(device: &wgpu::Device, key: DeviceKey) -> Gpu {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bolha"),
            source: wgpu::ShaderSource::Wgsl(include_str!("bolha.wgsl").into()),
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bolha"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("bolha"), bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let uniforms = |label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: std::mem::size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let ubuf = uniforms("bolha uniforms");
        let scene_ubuf = uniforms("bolha scene uniforms");
        let cam = texture(device, "bolha camera", CAM_W, CAM_H);
        let bg = texture(device, "bolha background", 1, 1);
        let shape = texture_fmt(device, "bolha shape", 1, 1, wgpu::TextureFormat::R16Float);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bolha"),
            address_mode_u: wgpu::AddressMode::MirrorRepeat,
            address_mode_v: wgpu::AddressMode::MirrorRepeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        // Placeholder until `bind` runs below.
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bolha"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&cam.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&bg.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&shape.create_view(&Default::default())) },
            ],
        });
        let mut gpu = Gpu {
            key, layout, bgl, module, pipelines: HashMap::new(), ubuf, scene_ubuf, scene_group: group.clone(),
            cam, sampler, bg, bg_size: [1, 1], bg_gen: 0,
            shape, shape_size: [1, 1], shape_gen: 0, shape_depth: 0.3, has_shape: false,
            group, frame_gen: 0,
        };
        gpu.bind(device);
        gpu
    }

    fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        let (layout, module) = (&self.layout, &self.module);
        self.pipelines.entry(format).or_insert_with(|| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("bolha"),
                layout: Some(layout),
                vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
    }
}

#[derive(Default)]
pub struct Gfx {
    gpu: Option<Gpu>,
    /// Filters' offscreen targets and passes, made the first time a filter is turned on.
    post: Option<Post>,
    sim: Sim,
    /// How much the camera shows in the chrome, eased in when the first frame arrives.
    cam_weight: f32,
    /// How much of the shape shows right now: eases toward the setting, and back to round
    /// before a new shape is swapped in.
    shape_mix: f32,
}

impl Compositor<State> for Gfx {
    fn animating(&self) -> bool {
        true
    }

    fn release_gpu(&mut self) {
        self.gpu = None;
        self.post = None;
    }

    fn render(&mut self, f: &mut Frame<'_, State>) {
        let (device, queue, size) = (f.device, f.queue, f.size);
        let key = f.device_key();
        if self.gpu.as_ref().is_none_or(|g| g.key != key) {
            self.gpu = Some(Gpu::new(device, key));
            self.post = None;
        }
        let gpu = self.gpu.as_mut().unwrap();

        // New camera pixels? A new background?
        let cfg = config();
        let mut has_frame = false;
        let mut has_bg = false;
        INPUT.with_borrow(|i| {
            has_frame = i.frame_on;
            has_bg = !i.bg.is_empty();
            if i.bg_gen != gpu.bg_gen {
                gpu.bg_gen = i.bg_gen;
                if has_bg {
                    if gpu.bg_size != i.bg_size {
                        gpu.bg = texture(device, "bolha background", i.bg_size[0], i.bg_size[1]);
                        gpu.bg_size = i.bg_size;
                        gpu.bind(device);
                    }
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &gpu.bg, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                        &i.bg,
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(i.bg_size[0] * 4), rows_per_image: None },
                        wgpu::Extent3d { width: i.bg_size[0], height: i.bg_size[1], depth_or_array_layers: 1 },
                    );
                }
            }
            if i.frame_gen != gpu.frame_gen && !i.frame.is_empty() {
                gpu.frame_gen = i.frame_gen;
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture: &gpu.cam, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                    &i.frame,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(CAM_W * 4), rows_per_image: None },
                    wgpu::Extent3d { width: CAM_W, height: CAM_H, depth_or_array_layers: 1 },
                );
            }
        });
        let dt = f.dt as f32;
        let target = if has_frame && cfg.reflect { 1.0 } else { 0.0 };
        self.cam_weight += (target - self.cam_weight) * (1.0 - (-dt * 2.0).exp());

        // Shape: a new one is only swapped in once the old has melted back to round.
        let pending = INPUT.with_borrow(|i| i.shape_gen != gpu.shape_gen);
        if pending && self.shape_mix < 0.03 {
            INPUT.with_borrow(|i| {
                gpu.shape_gen = i.shape_gen;
                gpu.has_shape = !i.shape.is_empty();
                if gpu.has_shape {
                    let [w, h] = i.shape_size;
                    if gpu.shape_size != [w, h] {
                        gpu.shape = texture_fmt(device, "bolha shape", w, h, wgpu::TextureFormat::R16Float);
                        gpu.shape_size = [w, h];
                        gpu.bind(device);
                    }
                    let bytes: Vec<u8> = i.shape.iter().flat_map(|v| f16_bits(*v).to_le_bytes()).collect();
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &gpu.shape, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                        &bytes,
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 2), rows_per_image: None },
                        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    );
                    gpu.shape_depth = i.shape_depth;
                }
            });
        }
        let shape_goal = if pending || !gpu.has_shape { 0.0 } else { cfg.shape_morph };
        self.shape_mix += (shape_goal - self.shape_mix) * (1.0 - (-dt * 5.0).exp());

        // The stage slot, wherever Rune laid it out.
        let mut rect = [0.0, 0.0, size.0 as f32, size.1 as f32];
        for (n, i) in f.rt.instances.iter().enumerate() {
            if i.params[1] == rune::render::KIND_EFFECT && f.rt.marks.get(n).copied().unwrap_or(0) == BUBBLE {
                rect = i.rect;
            }
        }
        let unit = rect[2].min(rect[3]).max(1.0);
        let aspect = [rect[2] / unit, rect[3] / unit];
        let pose = self.sim.step(dt, aspect);
        let mid = [rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5];
        let to_px = |p: [f32; 2]| [mid[0] + p[0] * unit, mid[1] + p[1] * unit];
        let c = to_px(pose.center);
        // With a shape showing, the round body's lobes shrink away: inside the circle they would
        // fill the shape's gaps (and idle ones sit right in its middle, a bead in an O's hole).
        let lobe_scale = 1.0 - if gpu.has_shape { self.shape_mix } else { 0.0 };
        let mut lobes = [[0.0; 4]; GPU_LOBES];
        for (i, l) in pose.lobes.iter().enumerate() {
            let p = to_px([l[0], l[1]]);
            lobes[i] = [p[0], p[1], l[2] * unit * lobe_scale, 0.0];
        }
        let mut drops = [[0.0; 4]; MAX_DROPS];
        for (slot, d) in drops.iter_mut().zip(&pose.drops) {
            let p = to_px([d[0], d[1]]);
            *slot = [p[0], p[1], d[2] * unit, d[3] * unit];
        }
        // The shape's box: its longer side a bit wider than the round bubble, in its aspect.
        let long = 2.5 * pose.radius * unit * cfg.shape_scale;
        let a = gpu.shape_size[0] as f32 / gpu.shape_size[1].max(1) as f32;
        let bx = if a >= 1.0 { [long, long / a] } else { [long * a, long] };
        let angle = (cfg.shape_angle + f.rt.t as f32 * cfg.shape_spin * 360.0).to_radians();
        let srgb = f.srgb_blend();
        let base = Uniforms {
            rect,
            view: [0.0, 0.0, size.0 as f32, size.1 as f32],
            body: [c[0], c[1], pose.radius * unit, f.rt.t as f32],
            misc: [pose.glow, self.cam_weight, if srgb { 1.0 } else { 0.0 }, unit],
            modes: pose.modes,
            phases: pose.phases,
            look: [cfg.hue, cfg.tint, cfg.iridescence, if has_bg { 1.0 } else { 0.0 }],
            bgp: [cfg.bg_bright, 0.0, 0.0, 0.0],
            shape: [if gpu.has_shape { self.shape_mix } else { 0.0 }, bx[0], bx[1], gpu.shape_depth * long],
            shape2: [angle, 0.0, 0.0, 0.0],
            lobes,
            drops,
        };
        crate::input::HUD.set((pose.energy, self.sim.source));
        gpu.pipeline(device, f.format);
        gpu.pipeline(device, wgpu::TextureFormat::Rgba16Float);

        // Filters: draw the bubble offscreen first, run the bloom chain, and composite later.
        let filters = cfg.filters_active();
        if filters {
            gpu.pipeline(device, SCENE_FORMAT);
            let post = self.post.get_or_insert_with(|| Post::new(device));
            post.resize(device, rect[2].round() as u32, rect[3].round() as u32);
            post.prepare_composite(device, f.format);
            post.prepare_composite(device, wgpu::TextureFormat::Rgba16Float);
            let mut u = base;
            u.view = rect;
            u.misc[2] = 1.0; // RGBA8 scene: encode gamma ourselves
            queue.write_buffer(&gpu.scene_ubuf, 0, bytemuck::bytes_of(&u));
            {
                let mut pass = f.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bolha scene"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: post.scene_view(),
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&gpu.pipelines[&SCENE_FORMAT]);
                pass.set_bind_group(0, &gpu.scene_group, &[]);
                pass.draw(0..4, 0..1);
            }
            if cfg.bloom > 0.0 {
                post.bloom(f.encoder);
            }
        }
        let gpu = &*gpu;
        let post = if filters { self.post.as_ref() } else { None };
        let post_base = PostUniforms {
            rect,
            view: [0.0, 0.0, size.0 as f32, size.1 as f32],
            misc: [f.rt.t as f32, 0.0, unit, cfg.bloom_threshold],
            f1: [cfg.grain, cfg.aberration, cfg.bloom, cfg.vignette],
            f2: [cfg.scanlines, cfg.pixelate, cfg.posterize, cfg.saturation],
            f3: [cfg.hue_shift.to_radians(), 0.0, 0.0, 0.0],
        };

        let clear = f.rt.clear_color();
        f.ui.prepare(device, queue, &mut f.rt.text.atlas, &f.rt.instances, size);
        let mut wrote = false;
        f.ui.draw_with(f.encoder, f.target, clear, &mut |pass, site: &EffectSite<'_>| {
            if site.mark != BUBBLE || wrote {
                return;
            }
            wrote = true;
            let view = [site.origin[0], site.origin[1], site.size[0] as f32, site.size[1] as f32];
            let encode = if site.srgb_blend { 1.0 } else { 0.0 };
            if let Some(post) = post {
                let mut u = post_base;
                u.view = view;
                u.misc[1] = encode;
                post.write(queue, &u);
                post.composite(pass, site.format);
                return;
            }
            let mut u = base;
            u.view = view;
            u.misc[2] = encode;
            queue.write_buffer(&gpu.ubuf, 0, bytemuck::bytes_of(&u));
            let Some(pipeline) = gpu.pipelines.get(&site.format) else { return };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &gpu.group, &[]);
            pass.draw(0..4, 0..1);
        });
    }
}
