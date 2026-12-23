//! What the graphics side of a window like Pyr's costs in memory (Windows, 0.16.23): a window that's
//! never shown, a graphics device made the way egui makes Pyr's, the textures Pyr has, and a video
//! frame that changes sixty times a second. Prints what Task Manager calls the program's memory (its
//! private working set) and what it has set aside in all, after each step.
//!
//!   gpu_memory <default|dx12|vulkan|gl> <perf|memory> [seconds] [most bindings]

#[cfg(windows)]
fn main() {
    use eframe::{egui_wgpu, wgpu};
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;

    let a: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize, or: &str| a.get(i).cloned().unwrap_or_else(|| or.to_string());
    let backends = match arg(0, "default").as_str() {
        "dx12" => wgpu::Backends::DX12,
        "vulkan" => wgpu::Backends::VULKAN,
        "gl" => wgpu::Backends::GL,
        _ => wgpu::Backends::PRIMARY | wgpu::Backends::GL,
    };
    let little = arg(1, "perf") == "memory";
    let secs: u64 = arg(2, "3").parse().unwrap();
    let bindings: Option<u32> = a.get(3).map(|n| n.parse().unwrap());

    let was = std::cell::Cell::new(memory());
    let say = |what: &str| {
        let m = memory();
        let w = was.replace(m);
        println!("{what:<44} {:>7.1} MB ({:+6.1})   set aside {:>7.1} MB ({:+7.1})", m.0, m.0 - w.0, m.1, m.1 - w.1);
    };
    say("started");

    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    let hwnd = unsafe {
        let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: windows::core::w!("pyr-gpu-memory"), ..Default::default() };
        RegisterClassW(&class);
        // (Never shown.)
        CreateWindowExW(WINDOW_EX_STYLE(0), windows::core::w!("pyr-gpu-memory"), windows::core::w!(""), WS_OVERLAPPEDWINDOW, 0, 0, 1280, 800, None, None, None, None).unwrap()
    };

    let mut setup = egui_wgpu::WgpuSetupCreateNew::default();
    setup.instance_descriptor.backends = backends;
    let instance = wgpu::Instance::new(&setup.instance_descriptor);
    say("an instance");
    let surface = unsafe {
        let mut h = raw_window_handle::Win32WindowHandle::new(std::num::NonZeroIsize::new(hwnd.0 as isize).unwrap());
        h.hinstance = std::num::NonZeroIsize::new(windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap().0 as isize);
        instance
            .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: raw_window_handle::WindowsDisplayHandle::new().into(), raw_window_handle: h.into() })
            .unwrap()
    };
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: setup.power_preference, compatible_surface: Some(&surface), force_fallback_adapter: false })).expect("an adapter");
    let info = adapter.get_info();
    say(&format!("an adapter: {} on {:?}", info.name.chars().take(18).collect::<String>(), info.backend));
    let mut d = (setup.device_descriptor)(&adapter);
    if little {
        d.memory_hints = wgpu::MemoryHints::MemoryUsage;
    }
    if let Some(n) = bindings {
        d.required_limits.max_non_sampler_bindings = n;
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&d)).expect("a device");
    say("a device");
    let caps = surface.get_capabilities(&adapter);
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format: caps.formats.iter().copied().find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm)).unwrap_or(caps.formats[0]),
        width: 1280,
        height: 800,
        present_mode: wgpu::PresentMode::AutoVsync,
        desired_maximum_frame_latency: 2,
        alpha_mode: caps.alpha_modes[0],
        view_formats: vec![],
    };
    surface.configure(&device, &config);
    say("a swap chain, 1280 by 800");
    let texture = |w: u32, h: u32| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    };
    let put = |t: &wgpu::Texture, w: u32, h: u32, v: u8| {
        let px = vec![v; (w * h * 4) as usize];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &px,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    };
    let settle = || {
        queue.submit(std::iter::empty());
        for _ in 0..10 {
            let _ = device.poll(wgpu::PollType::Poll);
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    let small: Vec<_> = (0..60)
        .map(|i| {
            let t = texture(256, 256);
            put(&t, 256, 256, i);
            t
        })
        .collect();
    settle();
    say("sixty pictures of 256 by 256");
    let big = texture(4096, 4096);
    put(&big, 4096, 4096, 3);
    settle();
    say("a picture of 4096 by 4096");
    let video = texture(1920, 1080);
    let start = Instant::now();
    let mut n = 0u64;
    while start.elapsed() < Duration::from_secs(secs) {
        put(&video, 1920, 1080, n as u8);
        let frame = match surface.get_current_texture() {
            Ok(f) => Some(f),
            Err(_) => None,
        };
        let mut enc = device.create_command_encoder(&Default::default());
        if let Some(f) = &frame {
            let view = f.texture.create_view(&Default::default());
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
        }
        queue.submit([enc.finish()]);
        if let Some(f) = frame {
            f.present();
        }
        n += 1;
        std::thread::sleep((start + Duration::from_micros(16_667 * n)).saturating_duration_since(Instant::now()));
    }
    say(&format!("a video at sixty, {n} frames"));
    settle();
    std::thread::sleep(Duration::from_secs(2));
    say("two seconds after it");
    drop((small, big, video));
}

/// (what Task Manager calls the program's memory, everything it has set aside), MB.
#[cfg(windows)]
fn memory() -> (f64, f64) {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
    use windows::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, m.cb);
        (m.PrivateWorkingSetSize as f64 / 1048576.0, m.PrivateUsage as f64 / 1048576.0)
    }
}

#[cfg(not(windows))]
fn main() {
    println!("only on Windows");
}
