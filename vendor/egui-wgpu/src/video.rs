//! Videos, with their colors worked out by the graphics card (Pyr 0.16.24).
//!
//! A decoder makes a frame as brightness for each pixel and two planes of color for each four (I420):
//! half the bytes of the same picture in red, green and blue. That was worked out on the processor,
//! copied twice more, and sent; now the planes are sent as they are, and a small program on the card
//! makes the picture of them, on a texture that's drawn like any other. The sums are the ones the
//! processor did (BT.601, limited range, each color for its four pixels), so it's the same picture.
//! (0.16.25: a film can be written another way, as HD video is or with all of its range: see `Colors`.)

use crate::{Renderer, Texture};

/// A frame of a video. (Its rows are right after one another: `size[0]` bytes for each of brightness,
/// half of it, rounded up, for each of color.)
pub struct Planes<'a> {
    pub size: [u32; 2],
    pub y: &'a [u8],
    pub u: &'a [u8],
    pub v: &'a [u8],
    pub colors: Colors,
}

/// How a video's brightness and colors add up (Pyr 0.16.25). As it comes: BT.601, limited range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Colors {
    /// BT.709, as HD video is.
    pub hd: bool,
    /// All of its range is used (0 is black, 255 white).
    pub full: bool,
}

impl Colors {
    /// The sums: its brightness less the second, times the first; then how much of the red plane goes into
    /// red and comes out of green, and of the blue plane out of green and into blue.
    pub fn sums(self) -> [f32; 8] {
        let [a, b, c, d] = match (self.hd, self.full) {
            (false, false) => [1.596_026_8, 0.812_967_64, 0.391_762_3, 2.017_232_2],
            (true, false) => [1.792_741, 0.532_909_3, 0.213_248_6, 2.112_401_8],
            (false, true) => [1.402, 0.714_136_3, 0.344_136_3, 1.772],
            (true, true) => [1.5748, 0.468_124_27, 0.187_324_27, 1.8556],
        };
        let [light, black] = if self.full { [1.0, 0.0] } else { [1.164_383_6, 16.0] };
        [light, black, 0.0, 0.0, a, b, c, d]
    }
}

impl Planes<'_> {
    /// How big its planes of color are.
    pub fn color_size(&self) -> [u32; 2] {
        self.size.map(|n| n.div_ceil(2))
    }

    /// Whether there's as much of it as it says.
    pub fn whole(&self) -> bool {
        let [w, h] = self.size.map(|n| n as usize);
        let [cw, ch] = self.color_size().map(|n| n as usize);
        w > 0 && h > 0 && self.y.len() >= w * h && self.u.len() >= cw * ch && self.v.len() >= cw * ch
    }
}

/// A frame as it's sent to the card.
pub enum Picture<'a> {
    Planes(Planes<'a>),
    /// Made already: red, green, blue and opacity for each pixel, row right after row.
    Rgba { size: [u32; 2], pixels: &'a [u8] },
}

impl Picture<'_> {
    pub fn size(&self) -> [u32; 2] {
        match self {
            Picture::Planes(p) => p.size,
            Picture::Rgba { size, .. } => *size,
        }
    }

    /// Whether there's as much of it as it says.
    pub fn whole(&self) -> bool {
        match self {
            Picture::Planes(p) => p.whole(),
            Picture::Rgba { size: [w, h], pixels } => *w > 0 && *h > 0 && pixels.len() as u64 >= u64::from(*w) * u64::from(*h) * 4,
        }
    }
}

/// Something that has a frame of a video.
pub trait Frame: Send + Sync {
    fn picture(&self) -> Picture<'_>;
}

/// What makes pictures of planes: made with the first video.
pub(crate) struct Maker {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

/// A video's textures: its picture (one of egui's own), and what that's made of, if it is.
pub(crate) struct Video {
    size: [u32; 2],
    picture: wgpu::Texture,
    made_of: Option<MadeOf>,
}

struct MadeOf {
    planes: [wgpu::Texture; 3],
    colors: Colors,
    from: wgpu::BindGroup,
    onto: wgpu::TextureView,
}

impl Maker {
    fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("egui_video"),
            source: wgpu::ShaderSource::Wgsl(include_str!("video.wgsl").into()),
        });
        let plane = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sums = wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("egui_video"),
            entries: &[plane(0), plane(1), plane(2), sums],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("egui_video"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("egui_video"),
                bind_group_layouts: &[&layout],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("all_of_it"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("its_color"),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        Self { pipeline, layout }
    }
}

impl Renderer {
    /// A video's next frame onto `id`'s texture (made, or made again, for a frame of another size).
    pub fn put_video(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        id: epaint::TextureId,
        frame: &Picture<'_>,
    ) {
        let size = frame.size();
        if !frame.whole() {
            log::warn!("A video's frame isn't all there: {size:?}");
            return;
        }
        let colors = if let Picture::Planes(p) = frame { Some(p.colors) } else { None };
        let same = |v: &Video| v.size == size && v.made_of.as_ref().map(|m| m.colors) == colors;
        if !self.videos.get(&id).is_some_and(same) {
            self.make_video(device, id, frame);
        }
        let video = &self.videos[&id];
        let (frame, made_of) = match (frame, &video.made_of) {
            (Picture::Planes(p), Some(m)) => (p, m),
            (Picture::Rgba { pixels, .. }, _) => {
                let row = size[0] as usize * 4;
                self.uploads.picture(device, queue, encoder, &video.picture, [0, 0], size, 4, pixels, row);
                return;
            }
            _ => return,
        };
        let color = frame.color_size();
        for (texture, bytes, size) in [
            (&made_of.planes[0], frame.y, size),
            (&made_of.planes[1], frame.u, color),
            (&made_of.planes[2], frame.v, color),
        ] {
            self.uploads.picture(device, queue, encoder, texture, [0, 0], size, 1, bytes, size[0] as usize);
        }
        let Some(maker) = &self.video_maker else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("egui_video"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &made_of.onto,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&maker.pipeline);
        pass.set_bind_group(0, &made_of.from, &[]);
        pass.draw(0..3, 0..1);
    }

    /// The textures for a video whose frames are like `frame`.
    fn make_video(&mut self, device: &wgpu::Device, id: epaint::TextureId, frame: &Picture<'_>) {
        use wgpu::{TextureFormat, TextureUsages};
        let size = frame.size();
        let texture = |size: [u32; 2], format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("egui_video"),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let (picture, made_of) = match frame {
            Picture::Rgba { .. } => (texture(size, TextureFormat::Rgba8Unorm, TextureUsages::COPY_DST), None),
            Picture::Planes(p) => {
                let maker = self.video_maker.get_or_insert_with(|| Maker::new(device));
                let planes = [size, p.color_size(), p.color_size()].map(|size| texture(size, TextureFormat::R8Unorm, TextureUsages::COPY_DST));
                let views = planes.each_ref().map(|t| t.create_view(&Default::default()));
                let sums: Vec<u8> = p.colors.sums().iter().flat_map(|v| v.to_ne_bytes()).collect();
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("egui_video"),
                    size: sums.len() as u64,
                    usage: wgpu::BufferUsages::UNIFORM,
                    mapped_at_creation: true,
                });
                buffer.slice(..).get_mapped_range_mut().copy_from_slice(&sums);
                buffer.unmap();
                let part = |i: u32, resource| wgpu::BindGroupEntry { binding: i, resource };
                let from = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("egui_video"),
                    layout: &maker.layout,
                    entries: &[
                        part(0, wgpu::BindingResource::TextureView(&views[0])),
                        part(1, wgpu::BindingResource::TextureView(&views[1])),
                        part(2, wgpu::BindingResource::TextureView(&views[2])),
                        part(3, buffer.as_entire_binding()),
                    ],
                });
                let picture = texture(size, TextureFormat::Rgba8Unorm, TextureUsages::RENDER_ATTACHMENT);
                let onto = picture.create_view(&Default::default());
                (picture, Some(MadeOf { planes, colors: p.colors, from, onto }))
            }
        };
        let options = epaint::textures::TextureOptions::LINEAR;
        let sampler = self.samplers.entry(options).or_insert_with(|| crate::renderer::create_sampler(options, device));
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("egui_video"),
            layout: &self.texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&picture.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        self.textures.insert(id, Texture { texture: Some(picture.clone()), bind_group, options: Some(options) });
        self.videos.insert(id, Video { size, picture, made_of });
    }
}
