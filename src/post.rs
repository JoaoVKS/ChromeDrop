//! Post effects: when any filter is on, the bubble is drawn into `scene` (offscreen, RGBA8,
//! gamma-encoded), the bloom chain runs over it, and `composite` draws the result into Rune's
//! pass at the stage's slot. With every filter off none of this runs.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};

/// Bloom levels: 1/2, 1/4 ... 1/32 of the stage.
const LEVELS: usize = 5;
pub const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct PostUniforms {
    pub rect: [f32; 4],
    pub view: [f32; 4],
    /// Time, encode sRGB on output (0/1), device px per stage unit, bloom threshold.
    pub misc: [f32; 4],
    /// Grain, chromatic aberration, bloom intensity, vignette.
    pub f1: [f32; 4],
    /// Scanlines, pixelate, posterize, saturation.
    pub f2: [f32; 4],
    /// Hue shift in radians, then spare.
    pub f3: [f32; 4],
}

struct Target {
    view: wgpu::TextureView,
}

fn target(device: &wgpu::Device, label: &str, w: u32, h: u32) -> Target {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: SCENE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    Target { view: tex.create_view(&Default::default()) }
}

pub struct Post {
    bgl: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    module: wgpu::ShaderModule,
    extract: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    composite: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    ubuf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    black: wgpu::TextureView,
    size: [u32; 2],
    scene: Option<Target>,
    levels: Vec<Target>,
    /// extract (scene → L1), down (Li → Li+1), up (Li+1 → Li), composite (scene + L1).
    g_extract: Option<wgpu::BindGroup>,
    g_down: Vec<wgpu::BindGroup>,
    g_up: Vec<wgpu::BindGroup>,
    g_composite: Option<wgpu::BindGroup>,
}

impl Post {
    pub fn new(device: &wgpu::Device) -> Post {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bolha post"),
            source: wgpu::ShaderSource::Wgsl(include_str!("post.wgsl").into()),
        });
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bolha post"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                tex_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                tex_entry(3),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("bolha post"), bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let full = |entry: &str, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("bolha post"),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: SCENE_FORMAT, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let add = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent::REPLACE,
        };
        let extract = full("fs_extract", None);
        let down = full("fs_down", None);
        let up = full("fs_up", Some(add));
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bolha post uniforms"),
            size: std::mem::size_of::<PostUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bolha post"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let black = target(device, "bolha post black", 1, 1).view;
        Post {
            bgl, layout, module, extract, down, up, composite: HashMap::new(), ubuf, sampler, black,
            size: [0, 0], scene: None, levels: Vec::new(),
            g_extract: None, g_down: Vec::new(), g_up: Vec::new(), g_composite: None,
        }
    }

    fn group(&self, device: &wgpu::Device, src: &wgpu::TextureView, bloom: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bolha post"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(bloom) },
            ],
        })
    }

    /// Makes the offscreen targets match the stage (device px).
    pub fn resize(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        if self.size == [w, h] && self.scene.is_some() {
            return;
        }
        self.size = [w, h];
        let scene = target(device, "bolha scene", w, h);
        self.levels = (1..=LEVELS)
            .map(|i| target(device, "bolha bloom", (w >> i).max(1), (h >> i).max(1)))
            .collect();
        self.g_extract = Some(self.group(device, &scene.view, &self.black));
        self.g_down = (0..LEVELS - 1).map(|i| self.group(device, &self.levels[i].view, &self.black)).collect();
        self.g_up = (0..LEVELS - 1).map(|i| self.group(device, &self.levels[i + 1].view, &self.black)).collect();
        self.g_composite = Some(self.group(device, &scene.view, &self.levels[0].view));
        self.scene = Some(scene);
    }

    pub fn scene_view(&self) -> &wgpu::TextureView {
        &self.scene.as_ref().expect("resize first").view
    }

    pub fn write(&self, queue: &wgpu::Queue, u: &PostUniforms) {
        queue.write_buffer(&self.ubuf, 0, bytemuck::bytes_of(u));
    }

    fn pass<'e>(encoder: &'e mut wgpu::CommandEncoder, view: &'e wgpu::TextureView, clear: bool) -> wgpu::RenderPass<'e> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("bolha post"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    /// Bright pass, then down the chain, then back up adding each level onto the one below.
    pub fn bloom(&self, encoder: &mut wgpu::CommandEncoder) {
        {
            let mut p = Self::pass(encoder, &self.levels[0].view, true);
            p.set_pipeline(&self.extract);
            p.set_bind_group(0, self.g_extract.as_ref().unwrap(), &[]);
            p.draw(0..3, 0..1);
        }
        for i in 0..LEVELS - 1 {
            let mut p = Self::pass(encoder, &self.levels[i + 1].view, true);
            p.set_pipeline(&self.down);
            p.set_bind_group(0, &self.g_down[i], &[]);
            p.draw(0..3, 0..1);
        }
        for i in (0..LEVELS - 1).rev() {
            let mut p = Self::pass(encoder, &self.levels[i].view, false);
            p.set_pipeline(&self.up);
            p.set_bind_group(0, &self.g_up[i], &[]);
            p.draw(0..3, 0..1);
        }
    }

    pub fn prepare_composite(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        let (layout, module) = (&self.layout, &self.module);
        self.composite.entry(format).or_insert_with(|| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("bolha composite"),
                layout: Some(layout),
                vertex: wgpu::VertexState { module, entry_point: Some("vs_site"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some("fs_composite"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
    }

    /// Draws the filtered stage into Rune's pass.
    pub fn composite(&self, pass: &mut wgpu::RenderPass<'_>, format: wgpu::TextureFormat) {
        let Some(pipeline) = self.composite.get(&format) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, self.g_composite.as_ref().unwrap(), &[]);
        pass.draw(0..4, 0..1);
    }
}
