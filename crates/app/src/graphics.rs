//! How the window opens the graphics card (0.16.24). Blue: "Pyr uses about 250MB", "we want to lower
//! it to less than 100MB".
//!
//! On Windows it was opened three ways at once (Vulkan, DirectX 12 and OpenGL) to pick one of them,
//! Vulkan where there is one, and that set memory aside in blocks of 128 MB before anything was drawn.
//! An empty window on Blue's PC (an RTX 4070 Ti) came to 235 MB of what Task Manager shows; with
//! DirectX 12 alone, its memory asked for as it's needed, the same window is 44 MB
//! (`examples/gpu_memory.rs`), and draws the same picture (`examples/same_picture.rs`: of 1.6 million
//! pixels 247 differ, by 1 or 2 of 255, along the edges of round corners).
//! A PC whose card has no DirectX 12 opens it as before, and OpenGL's last, as ever.

use std::sync::Arc;

use eframe::{egui_wgpu, wgpu};

/// The ways the window can be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draws {
    /// DirectX 12 (Windows).
    Dx12,
    /// Whichever of Vulkan, DirectX 12, Metal and OpenGL there is, the first in that order.
    Any,
    /// OpenGL, without wgpu.
    Gl,
}

/// The ways to try, in turn (`asked`: `--renderer`).
pub fn ways(asked: Option<&str>) -> Vec<Draws> {
    match asked {
        Some("glow") => vec![Draws::Gl],
        Some("wgpu") => vec![Draws::Any],
        Some("dx12") if cfg!(windows) => vec![Draws::Dx12],
        _ if cfg!(windows) => vec![Draws::Dx12, Draws::Any, Draws::Gl],
        _ if cfg!(target_os = "macos") => vec![Draws::Any, Draws::Gl],
        _ => vec![Draws::Gl, Draws::Any],
    }
}

/// Pictures the window can show at once with DirectX 12, which wants to be told (a picture's a place
/// in a table it makes at the start; wgpu's own million is 32 MB of it).
const PLACES: u32 = 65_536;

impl Draws {
    pub fn renderer(self) -> eframe::Renderer {
        match self {
            Draws::Gl => eframe::Renderer::Glow,
            _ => eframe::Renderer::Wgpu,
        }
    }

    /// What egui's told of it.
    pub fn setup(self, options: &mut egui_wgpu::WgpuConfiguration) {
        if self == Draws::Gl {
            return;
        }
        let mut s = egui_wgpu::WgpuSetupCreateNew::default();
        // (egui never draws by way of a buffer that says how much to draw, so nothing's needed to check
        // one: wgpu makes a program for the card to do that with, as the window opens.)
        s.instance_descriptor.flags.remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
        if self == Draws::Dx12 {
            s.instance_descriptor.backends = wgpu::Backends::DX12;
            s.native_adapter_selector = Some(Arc::new(|all, window| {
                let kinds: Vec<_> = all.iter().map(|a| (a.get_info().device_type, window.is_none_or(|w| a.is_surface_supported(w)))).collect();
                best(&kinds).map(|i| all[i].clone()).ok_or_else(|| "no graphics card with DirectX 12".to_string())
            }));
        }
        // (Memory asked for a few megabytes at a time, as the pictures come, not 64 to 256 MB of it
        // at once for a game's worth of them.)
        let usual = s.device_descriptor.clone();
        s.device_descriptor = Arc::new(move |card| {
            let mut d = usual(card);
            d.memory_hints = wgpu::MemoryHints::MemoryUsage;
            if card.get_info().backend == wgpu::Backend::Dx12 {
                d.required_limits.max_non_sampler_bindings = PLACES;
            }
            d
        });
        options.wgpu_setup = s.into();
    }
}

/// Which of the cards draws the window (each: what kind it is, and whether it can): a card of its own
/// before one built into the processor, as wgpu picks for the most speed, and never the processor
/// itself pretending to be one (`None`: then it's opened another way, which may find a real one).
fn best(cards: &[(wgpu::DeviceType, bool)]) -> Option<usize> {
    use wgpu::DeviceType::*;
    let place = |k: wgpu::DeviceType| match k {
        DiscreteGpu => 0,
        IntegratedGpu => 1,
        Other => 2,
        VirtualGpu => 3,
        Cpu => 4,
    };
    (0..cards.len()).filter(|&i| cards[i].1 && cards[i].0 != Cpu).min_by_key(|&i| place(cards[i].0))
}

/// Takes the graphics card away from the window as Windows does when its driver's restarted (this
/// program's hold on it only: no other program notices). Elsewhere than on DirectX 12, wgpu's word that
/// it's gone. For trying what comes after: development builds (`PYR_DEV_GPU_LOST`) and
/// `examples/card_lost.rs`.
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub fn take_away(card: &egui_wgpu::RenderState) {
    #[cfg(windows)]
    {
        use windows::Win32::Graphics::Direct3D12::{ID3D12Device, ID3D12Device5};
        use windows::core::Interface;
        // SAFETY: the device's borrowed while `card` has it. wgpu's `windows` is another version than
        // Pyr's: the same pointer to the same interface, which is all an interface is in either.
        let done = unsafe {
            card.device.as_hal::<wgpu::hal::api::Dx12>().map(|d| {
                let raw: *mut std::ffi::c_void = std::mem::transmute_copy(d.raw_device());
                let device = ID3D12Device::from_raw_borrowed(&raw).ok_or("no device")?;
                let device: ID3D12Device5 = device.cast().map_err(|_| "it can't be removed")?;
                device.RemoveDevice();
                Ok::<_, &str>(device.GetDeviceRemovedReason())
            })
        };
        match done {
            Some(Ok(why)) => return tracing::warn!("taken away: {why:?}"),
            Some(Err(e)) => tracing::warn!("{e}"),
            None => {}
        }
    }
    card.device.destroy();
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;
    use wgpu::DeviceType::*;

    #[test]
    fn a_real_card_draws_the_window() {
        // A Ryzen's own graphics, a Radeon and Windows' drawing on the processor.
        assert_eq!(best(&[(IntegratedGpu, true), (DiscreteGpu, true), (Cpu, true)]), Some(1));
        assert_eq!(best(&[(IntegratedGpu, true), (Cpu, true)]), Some(0));
        // One that can't show this window isn't it; and with nothing but the processor, another way of
        // opening it is tried (an old card has OpenGL, and no DirectX 12).
        assert_eq!(best(&[(DiscreteGpu, false), (IntegratedGpu, true)]), Some(1));
        assert_eq!(best(&[(Cpu, true)]), None);
        assert_eq!(best(&[]), None);
    }

    #[test]
    fn the_ways_are_tried_in_turn() {
        if cfg!(windows) {
            assert_eq!(ways(None), [Draws::Dx12, Draws::Any, Draws::Gl]);
        }
        if cfg!(target_os = "linux") {
            assert_eq!(ways(None), [Draws::Gl, Draws::Any]);
            assert_eq!(ways(Some("dx12")), ways(None), "Windows' own");
        }
        assert_eq!(ways(Some("glow")), [Draws::Gl]);
        assert_eq!(ways(Some("wgpu")), [Draws::Any]);
        assert_eq!(ways(Some("nonsense")), ways(None));
    }

    /// However it's opened, its memory is asked for a little at a time.
    #[test]
    fn nothing_sets_aside_a_games_worth_of_memory() {
        for d in [Draws::Dx12, Draws::Any] {
            let mut o = egui_wgpu::WgpuConfiguration::default();
            d.setup(&mut o);
            let egui_wgpu::WgpuSetup::CreateNew(s) = &o.wgpu_setup else { panic!("not made anew") };
            assert_eq!(s.instance_descriptor.backends == wgpu::Backends::DX12, d == Draws::Dx12);
            // (On this machine's own card, if it has one that wgpu knows.)
            let i = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
            if let Ok(card) = pollster::block_on(i.request_adapter(&Default::default())) {
                let made = (s.device_descriptor)(&card);
                assert!(matches!(made.memory_hints, wgpu::MemoryHints::MemoryUsage));
                assert!(made.required_limits.max_texture_dimension_2d >= 8192);
            }
        }
    }

    /// This machine's card (or its processor, playing one), and its memory's way in (`None`: it has
    /// neither).
    fn card() -> Option<(wgpu::Device, wgpu::Queue)> {
        let i = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let card = pollster::block_on(i.request_adapter(&Default::default())).ok()?;
        println!("on {:?}", card.get_info());
        pollster::block_on(card.request_device(&wgpu::DeviceDescriptor { required_limits: card.limits(), ..Default::default() })).ok()
    }

    /// What's on `id`'s texture, `size` of it, as the window shows it: drawn a pixel to a pixel by
    /// egui's own painter, and read back.
    fn shown(device: &wgpu::Device, queue: &wgpu::Queue, r: &mut egui_wgpu::Renderer, id: egui::TextureId, size: [u32; 2]) -> Vec<u8> {
        use eframe::egui::{ClippedPrimitive, Color32, Mesh, Rect, pos2, vec2};
        let [w, h] = size;
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: size, pixels_per_point: 1.0 };
        let all = Rect::from_min_size(pos2(0.0, 0.0), vec2(w as f32, h as f32));
        let mut mesh = Mesh::with_texture(id);
        mesh.add_rect_with_uv(all, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        let jobs = [ClippedPrimitive { clip_rect: all, primitive: egui::epaint::Primitive::Mesh(mesh) }];
        let onto = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let row = (w * 4).next_multiple_of(256);
        let back = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut enc = device.create_command_encoder(&Default::default());
        assert!(r.update_buffers(device, queue, &mut enc, &jobs, &screen).is_empty());
        let view = onto.create_view(&Default::default());
        let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        r.render(&mut pass.forget_lifetime(), &jobs, &screen);
        enc.copy_texture_to_buffer(
            onto.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &back, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        r.submit(queue, [enc.finish()]);
        back.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let there = back.slice(..).get_mapped_range();
        there.chunks(row as usize).flat_map(|r| r[..w as usize * 4].to_vec()).collect()
    }

    fn painter(device: &wgpu::Device) -> egui_wgpu::Renderer {
        // (Without the grain egui adds so that fades have no steps.)
        let plain = egui_wgpu::RendererOptions { dithering: false, ..Default::default() };
        egui_wgpu::Renderer::new(device, wgpu::TextureFormat::Rgba8Unorm, plain)
    }

    /// Bytes that are nothing like each other, the same ones each time.
    fn noise(seed: u32, n: usize) -> Vec<u8> {
        let mut x = seed.wrapping_mul(2_654_435_761) | 1;
        (0..n)
            .map(|_| {
                (x ^= x << 13, x ^= x >> 17, x ^= x << 5);
                (x >> 24) as u8
            })
            .collect()
    }

    /// (0.16.24) A video's picture is worked out by the graphics card, and it's the one the processor
    /// worked out, if anything truer: every brightness with every color, and sizes that aren't even.
    #[test]
    fn the_card_makes_the_picture_the_processor_did() {
        let Some((device, queue)) = card() else { return println!("no graphics card here") };
        let mut r = painter(&device);
        // (0.16.25: and a film's, written as HD video is, or with all of its range. A share's come as they did.)
        let (sd, hd) = (pyr_engine::state::Colors::default(), pyr_engine::state::Colors { hd: true, full: false });
        let (all, hd_all) = (pyr_engine::state::Colors { hd: false, full: true }, pyr_engine::state::Colors { hd: true, full: true });
        for (n, (size, colors)) in [([640u32, 360u32], sd), ([321, 181], sd), ([1920, 1080], sd), ([1920, 1080], sd), ([1920, 1080], hd), ([640, 360], all), ([640, 360], hd_all), ([2560, 1440], sd), ([2, 2], sd)].into_iter().enumerate() {
            let [w, h] = size;
            let color = (w.div_ceil(2) * h.div_ceil(2)) as usize;
            let (y, u, v) = (noise(n as u32, (w * h) as usize), noise(n as u32 + 100, color), noise(n as u32 + 200, color));
            // (The same place on the card for one video after another, as when a share changes size.)
            let id = egui::TextureId::User(1 << 40);
            let mut enc = device.create_command_encoder(&Default::default());
            let picture = egui_wgpu::video::Picture::Planes(egui_wgpu::video::Planes { size, y: &y, u: &u, v: &v, colors: egui_wgpu::video::Colors { hd: colors.hd, full: colors.full } });
            r.put_video(&device, &queue, &mut enc, id, &picture);
            r.submit(&queue, [enc.finish()]);
            let got = shown(&device, &queue, &mut r, id, size);
            // What it should be, by the sums themselves, and what the processor made of it (which
            // rounds a little on its way, and takes no brightness below 16: no video has any).
            let processor = pyr_engine::video::codec::rgba([&y, &u, &v], w, h, colors);
            assert_eq!(got.len(), processor.len());
            let (mut off, mut processors) = (0f64, 0);
            for (i, light) in y.iter().enumerate() {
                let c = i / w as usize / 2 * w.div_ceil(2) as usize + i % w as usize / 2;
                let (black, light_by, color_by) = if colors.full { (0.0, 1.0, 1.0) } else { (16.0, 255.0 / 219.0, 255.0 / 224.0) };
                let (l, cb, cr) = ((*light as f64 - black) * light_by, (u[c] as f64 - 128.0) * color_by, (v[c] as f64 - 128.0) * color_by);
                // (How much of the brightness each of red, green and blue is: Rec. 601's, and Rec. 709's.)
                let (red, green, blue) = if colors.hd { (0.2126, 0.7152, 0.0722) } else { (0.299, 0.587, 0.114) };
                let (r2, b2) = (2.0 * (1.0 - red), 2.0 * (1.0 - blue));
                let exactly = [l + r2 * cr, l - red / green * r2 * cr - blue / green * b2 * cb, l + b2 * cb];
                for (k, want) in exactly.into_iter().enumerate() {
                    off = off.max((got[i * 4 + k] as f64 - want.clamp(0.0, 255.0)).abs());
                    if colors.full || (16..=235).contains(light) {
                        processors = processors.max(got[i * 4 + k].abs_diff(processor[i * 4 + k]));
                    }
                }
                assert_eq!(got[i * 4 + 3], 255);
            }
            println!("{w} by {h}, {colors:?}: off by {off:.3} at the most, and by {processors} from what the processor made");
            assert!(off < 0.6, "{w} by {h}: off by {off}");
            assert!(processors <= 3, "{w} by {h}: {processors} from the processor's");
        }
        // One that isn't all there is let be; and once it's over, it's gone.
        let id = egui::TextureId::User((1 << 40) + 1);
        let mut enc = device.create_command_encoder(&Default::default());
        let cut = egui_wgpu::video::Picture::Planes(egui_wgpu::video::Planes { size: [64, 64], y: &[0; 100], u: &[], v: &[], colors: Default::default() });
        r.put_video(&device, &queue, &mut enc, id, &cut);
        assert!(r.texture(&id).is_none());
        let made = noise(7, 64 * 48 * 4);
        r.put_video(&device, &queue, &mut enc, id, &egui_wgpu::video::Picture::Rgba { size: [64, 48], pixels: &made });
        r.submit(&queue, [enc.finish()]);
        let opaque = |v: &[u8]| v.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>();
        let got = shown(&device, &queue, &mut r, id, [64, 48]);
        assert_eq!(opaque(&got).len(), 64 * 48 * 3);
        r.free_texture(&id);
        assert!(r.texture(&id).is_none());
    }

    /// What the card's to make of a picture that's drawn as small as `shown`, worked out here (red, green, blue and opacity, a byte each).
    fn smaller(px: &[u8], size: [u32; 2], shown: [u32; 2]) -> Vec<u8> {
        let counts = |far: f64| match far.abs() {
            t if t >= 2.0 => 0.0,
            t if t >= 1.0 => ((-0.5 * t + 2.5) * t - 4.0) * t + 2.0,
            t => (1.5 * t - 2.5) * t * t + 1.0,
        };
        let (mut px, mut now) = (px.to_vec(), size.map(|n| n as usize));
        let shown = shown.map(|n| n as usize);
        let at = |px: &[u8], now: [usize; 2], x: i64, y: i64, c: usize| {
            let (x, y) = (x.clamp(0, now[0] as i64 - 1) as usize, y.clamp(0, now[1] as i64 - 1) as usize);
            f64::from(px[(y * now[0] + x) * 4 + c])
        };
        let made = |to: [usize; 2], color: &dyn Fn(i64, i64, usize) -> f64| -> Vec<u8> {
            let of = |(x, y): (usize, usize)| (0..4).map(move |c| if c == 3 { 255 } else { color(x as i64, y as i64, c).round().clamp(0.0, 255.0) as u8 });
            (0..to[1]).flat_map(|y| (0..to[0]).map(move |x| (x, y))).flat_map(of).collect()
        };
        while now[0] >= 4 * shown[0] && now[1] >= 4 * shown[1] {
            let half = now.map(|n| n.div_ceil(2));
            px = made(half, &|x, y, c| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| at(&px, now, 2 * x + a, 2 * y + b, c)).sum::<f64>() / 4.0);
            now = half;
        }
        for way in 0..2 {
            let to = if way == 0 { [shown[0], now[1]] } else { shown };
            let times = now[way] as f64 / shown[way] as f64;
            px = made(to, &|x, y, c| {
                let middle = ([x, y][way] as f64 + 0.5) * times - 0.5;
                let (mut all, mut much) = (0.0, 0.0);
                for i in (middle - 2.0 * times).ceil() as i64..=(middle + 2.0 * times).floor() as i64 {
                    let k = counts((i as f64 - middle) / times);
                    all += k * if way == 0 { at(&px, now, i, y, c) } else { at(&px, now, x, i, c) };
                    much += k;
                }
                all / much
            });
            now = to;
        }
        px
    }

    /// (0.17.3) A video that's drawn smaller than it is is made just that small, out of all there is of it: as the sums themselves have it,
    /// whatever size it goes from and to, and with no new frame too. Drawn as big as it is, it's as it came.
    #[test]
    fn a_smaller_picture_is_made_of_all_of_it() {
        let Some((device, queue)) = card() else { return println!("no graphics card here") };
        let mut r = painter(&device);
        let id = egui::TextureId::User(1 << 40);
        let put = |r: &mut egui_wgpu::Renderer, size: [u32; 2], pixels: &[u8]| {
            let mut enc = device.create_command_encoder(&Default::default());
            r.put_video(&device, &queue, &mut enc, id, &egui_wgpu::video::Picture::Rgba { size, pixels });
            r.submit(&queue, [enc.finish()]);
        };
        let again = |r: &mut egui_wgpu::Renderer, small: Option<[u32; 2]>| {
            let mut enc = device.create_command_encoder(&Default::default());
            r.show_video(id, small);
            r.finish_videos(&device, &mut enc);
            r.submit(&queue, [enc.finish()]);
        };
        let opaque = |mut px: Vec<u8>| {
            px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
            px
        };
        let off = |a: &[u8], b: &[u8]| {
            assert_eq!(a.len(), b.len());
            a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
        };
        let sizes = [([1280u32, 720u32], [426u32, 240u32]), ([1280, 720], [1201, 676]), ([1280, 720], [320, 180]), ([1280, 720], [233, 131]), ([321, 181], [100, 57]), ([64, 48], [63, 47])];
        for (n, (size, small)) in sizes.into_iter().enumerate() {
            let px = opaque(noise(n as u32 + 9, (size[0] * size[1] * 4) as usize));
            r.show_video(id, Some(small));
            put(&mut r, size, &px);
            let by = off(&shown(&device, &queue, &mut r, id, small), &smaller(&px, size, small));
            println!("{size:?} as {small:?}: off by {by} at the most");
            assert!(by <= 2, "{size:?} as {small:?}: off by {by}");
        }
        // Another size with the same frame, as its window's pulled; and as it came once it isn't drawn smaller.
        let size = [640, 360];
        let px = opaque(noise(77, 640 * 360 * 4));
        put(&mut r, size, &px);
        for small in [[250, 141], [120, 68]] {
            again(&mut r, Some(small));
            assert!(off(&shown(&device, &queue, &mut r, id, small), &smaller(&px, size, small)) <= 2, "{small:?}");
        }
        for whole in [None, Some(size), Some([900, 506])] {
            again(&mut r, whole);
            assert_eq!(off(&shown(&device, &queue, &mut r, id, size), &px), 0, "{whole:?}");
        }
        // Fine lines, a pixel each: straight from the whole of it there's some of them and nothing of the rest, and so they'd flicker as they
        // move. Made smaller it's the even grey they are from far off.
        let lines: Vec<u8> = (0..640 * 360).flat_map(|i| [if i % 640 % 2 == 0 { 255 } else { 0 }; 3].into_iter().chain([255])).collect();
        put(&mut r, size, &lines);
        let small = [213, 120];
        let spread = |px: &[u8]| {
            let light: Vec<u8> = px.chunks(4).map(|p| p[0]).collect();
            // (Not at the sides, where there's nothing past the last line.)
            let inside = light.chunks(small[0] as usize).flat_map(|r| &r[3..r.len() - 3]);
            inside.clone().max().unwrap() - inside.min().unwrap()
        };
        let straight = spread(&shown(&device, &queue, &mut r, id, small));
        again(&mut r, Some(small));
        let made = spread(&shown(&device, &queue, &mut r, id, small));
        println!("fine lines: {straight} between the lightest and the darkest straight from it, {made} made smaller");
        assert!(straight > 150 && made < 12, "{straight}, {made}");
        r.free_texture(&id);
        assert!(r.texture(&id).is_none());
    }

    /// (0.16.24) Pictures go to the card by way of a few buffers, a strip at a time: whole, wherever in
    /// a texture they go, the biggest too.
    #[test]
    fn pictures_get_to_the_card_whole() {
        use eframe::egui::{ColorImage, ImageData, epaint::ImageDelta};
        let Some((device, queue)) = card() else { return println!("no graphics card here") };
        let mut r = painter(&device);
        let picture = |seed: u32, w: usize, h: usize| {
            let mut px = noise(seed, w * h * 4);
            px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
            Arc::new(ColorImage::from_rgba_premultiplied([w, h], &px))
        };
        let bytes = |i: &ColorImage| i.as_raw().to_vec();
        let options = egui::TextureOptions::NEAREST;
        for (n, [w, h]) in [[1usize, 1usize], [37, 500], [1600, 1200], [4096, 4096], [8000, 700], [300, 300]].into_iter().enumerate() {
            let id = egui::TextureId::Managed(n as u64);
            let mut all = picture(n as u32, w, h);
            let mut enc = device.create_command_encoder(&Default::default());
            r.update_texture_with(&device, &queue, &mut enc, id, &ImageDelta { image: ImageData::Color(all.clone()), options, pos: None });
            // Then a piece of it anew, as emoji and moving pictures are.
            if w > 200 {
                let part = picture(99, 100, 50);
                r.update_texture_with(&device, &queue, &mut enc, id, &ImageDelta { image: ImageData::Color(part.clone()), options, pos: Some([90, 7]) });
                let on = Arc::make_mut(&mut all);
                for y in 0..50 {
                    on.pixels[(y + 7) * w + 90..][..100].copy_from_slice(&part.pixels[y * 100..][..100]);
                }
            }
            r.submit(&queue, [enc.finish()]);
            let got = shown(&device, &queue, &mut r, id, [w as u32, h as u32]);
            assert!(got == bytes(&all), "{w} by {h}");
        }
    }
}
