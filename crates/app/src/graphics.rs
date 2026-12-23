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

#[cfg(test)]
mod tests {
    use super::*;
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
}
