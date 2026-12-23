//! Whether the window looks the same whichever way the graphics card's opened (0.16.24, see
//! `src/graphics.rs`): a page with everything Pyr draws (text at its sizes, round corners, lines,
//! soft shadows, fades, a photo and a video made smaller, an emoji) drawn off the screen with DirectX
//! 12, Vulkan and OpenGL, and each pixel compared with Vulkan's, the way 0.16.23 and before drew it here.
//! Nothing's shown.
//!
//!   same_picture [where to put the pictures]

#[path = "../src/graphics.rs"]
#[allow(dead_code)]
mod graphics;

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, pos2, vec2};
use eframe::{egui_wgpu, wgpu};

const SIZE: [u32; 2] = [1600, 1000];

/// A photograph's worth of colors that change everywhere, `w` by `h`.
fn photo(w: usize, h: usize) -> egui::ColorImage {
    let px = (0..w * h).map(|i| {
        let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
        let wave = |a: f32, b: f32, c: f32| (((x * a + y * b) * std::f32::consts::TAU + c).sin() * 0.5 + 0.5) * 255.0;
        Color32::from_rgb(wave(3.0, 1.0, 0.0) as u8, wave(1.0, 5.0, 1.0) as u8, wave(17.0, 11.0, 2.0) as u8)
    });
    egui::ColorImage::new([w, h], px.collect())
}

fn page(ctx: &egui::Context, tex: &[egui::TextureHandle]) {
    egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x2b, 0x22, 0x1d)).inner_margin(20)).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(520.0);
                for size in [9.0f32, 11.0, 12.5, 14.0, 15.0, 18.0, 24.0, 34.0] {
                    ui.label(egui::RichText::new(format!("{size} The fire crackles: 0123456789, “quoted”, fi fl Ærø ñ")).size(size).color(Color32::from_rgb(0xf2, 0xe6, 0xdb)));
                }
                ui.label("The quick brown fox jumps over the lazy dog. ".repeat(12));
                let _ = ui.button("A button");
                let mut on = true;
                ui.checkbox(&mut on, "A tick box");
            });
            let (r, _) = ui.allocate_exact_size(vec2(1000.0, 940.0), Sense::hover());
            let p = ui.painter();
            for i in 0..12 {
                let q = Rect::from_min_size(r.min + vec2((i % 6) as f32 * 160.3, (i / 6) as f32 * 90.7), vec2(150.0, 80.0));
                p.add(egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(150) }.as_shape(q, CornerRadius::same(12)));
                p.rect_filled(q, CornerRadius::same(i as u8 * 3), Color32::from_rgb(60 + i as u8 * 12, 70, 200 - i as u8 * 10));
                p.rect_stroke(q, CornerRadius::same(i as u8 * 3), Stroke::new(0.5 + i as f32 * 0.4, Color32::from_white_alpha(120)), StrokeKind::Middle);
            }
            for i in 0..14 {
                let c = r.min + vec2(40.0 + i as f32 * 66.6, 240.0);
                p.circle_filled(c, 6.0 + i as f32 * 1.9, Color32::from_rgb(255, 122, 61).gamma_multiply(0.2 + i as f32 * 0.05));
                p.circle_stroke(c, 8.0 + i as f32 * 1.9, Stroke::new(1.5, Color32::from_rgb(35, 165, 90)));
                p.line_segment([c, c + vec2(i as f32 * 7.0, 60.0)], Stroke::new(0.7 + i as f32 * 0.3, Color32::from_white_alpha(200)));
            }
            let mut fade = egui::Mesh::default();
            let q = Rect::from_min_size(r.min + vec2(0.0, 330.0), vec2(960.0, 60.0));
            for (at, c) in [(q.left_top(), Color32::RED), (q.right_top(), Color32::TRANSPARENT), (q.right_bottom(), Color32::BLUE), (q.left_bottom(), Color32::from_black_alpha(90))] {
                fade.colored_vertex(at, c);
            }
            fade.add_triangle(0, 1, 2);
            fade.add_triangle(0, 2, 3);
            p.add(Shape::mesh(fade));
            // Pictures: as they are, made smaller, and cut round.
            let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            let mut x = r.left();
            for (t, w) in tex.iter().zip([300.0, 480.0, 128.0]) {
                let s = t.size_vec2();
                let q = Rect::from_min_size(pos2(x, r.top() + 410.0), vec2(w, w * s.y / s.x));
                p.add(egui::epaint::RectShape::filled(q, CornerRadius::same(14), Color32::WHITE).with_texture(t.id(), uv));
                x += w + 11.3;
            }
            for i in 0..7 {
                let c = r.min + vec2(40.0 + i as f32 * 71.0, 800.0);
                p.add(egui::epaint::RectShape::filled(Rect::from_center_size(c, vec2(48.0, 48.0)), CornerRadius::same(24), Color32::WHITE).with_texture(tex[0].id(), uv));
            }
        });
    });
}

fn draw(how: graphics::Draws, backends: wgpu::Backends) -> Result<(String, Vec<u8>), String> {
    let mut o = egui_wgpu::WgpuConfiguration::default();
    how.setup(&mut o);
    let egui_wgpu::WgpuSetup::CreateNew(s) = &o.wgpu_setup else { return Err("no setup".into()) };
    let mut d = s.instance_descriptor.clone();
    d.backends = backends;
    let instance = wgpu::Instance::new(&d);
    let card = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: s.power_preference, ..Default::default() })).map_err(|e| e.to_string())?;
    let name = format!("{} ({:?})", card.get_info().name, card.get_info().backend);
    let (device, queue) = pollster::block_on(card.request_device(&(s.device_descriptor)(&card))).map_err(|e| e.to_string())?;
    // (What a window's own surface is, on every card.)
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let mut renderer = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());

    let ctx = egui::Context::default();
    let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0] as f32, SIZE[1] as f32))), ..Default::default() };
    let tex: Vec<_> = [photo(300, 225), photo(1920, 1080), photo(1024, 1024)].into_iter().map(|i| ctx.load_texture("t", i, egui::TextureOptions::LINEAR)).collect();
    // (Twice: the first lays the text out.)
    let mut sets = Vec::new();
    let mut out = ctx.run(input(), |c| page(c, &tex));
    sets.append(&mut out.textures_delta.set);
    out = ctx.run(input(), |c| page(c, &tex));
    sets.append(&mut out.textures_delta.set);
    for (id, delta) in &sets {
        renderer.update_texture(&device, &queue, *id, delta);
    }
    let prims = ctx.tessellate(out.shapes, 1.0);
    let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: SIZE, pixels_per_point: 1.0 };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let row = (SIZE[0] * 4).next_multiple_of(256);
    let back = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * SIZE[1]) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut enc = device.create_command_encoder(&Default::default());
    let more = renderer.update_buffers(&device, &queue, &mut enc, &prims, &screen);
    {
        let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store }, depth_slice: None })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        renderer.render(&mut pass.forget_lifetime(), &prims, &screen);
    }
    enc.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &back, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
        wgpu::Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 },
    );
    queue.submit(more.into_iter().chain([enc.finish()]));
    let slice = back.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
    let data = slice.get_mapped_range();
    let px = data.chunks(row as usize).flat_map(|r| r[..SIZE[0] as usize * 4].chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255])).collect();
    Ok((name, px))
}

fn main() {
    let to = std::env::args().nth(1);
    let ways = [("vulkan", graphics::Draws::Any, wgpu::Backends::VULKAN), ("dx12", graphics::Draws::Dx12, wgpu::Backends::DX12), ("gl", graphics::Draws::Any, wgpu::Backends::GL)];
    let mut first: Option<Vec<u8>> = None;
    for (n, how, b) in ways {
        let (name, px) = match draw(how, b) {
            Ok(x) => x,
            Err(e) => {
                println!("{n}: not here ({e})");
                continue;
            }
        };
        if let Some(to) = &to {
            image::save_buffer(format!("{to}/{n}.png"), &px, SIZE[0], SIZE[1], image::ExtendedColorType::Rgba8).unwrap();
        }
        let Some(was) = &first else {
            println!("{n}: {name}, {} pixels", px.len() / 4);
            first = Some(px);
            continue;
        };
        let away = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        let mut by = [0usize; 256];
        for (a, b) in px.chunks_exact(4).zip(was.chunks_exact(4)) {
            by[away(a, b) as usize] += 1;
        }
        let most = by.iter().rposition(|n| *n > 0).unwrap();
        println!("{n}: {name}: the same {} of {}; 1 of 255 away {}, 2 {}, more {}; the most {most}", by[0], px.len() / 4, by[1], by[2], by[3..].iter().sum::<usize>());
    }
}
