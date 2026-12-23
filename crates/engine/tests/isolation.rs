//! Voice isolation: its noise remover (DeepFilterNet3, built into Pyr) loads, and mechanical sounds with nobody
//! talking send nothing at all: typing in a room with a little hiss. A loud electrical hum from a call's first
//! moment is another matter since 0.16.19 (its cold start, so a quiet microphone's first words go out whole): RNNoise
//! takes a pure tone for a voice, and it's heard for up to a quarter of a minute, till the noise remover has warmed to
//! it; then nothing's left of it. That's how the voice call is, and it's locked (CLAUDE.md): this only holds it there.
//!
//! How well it keeps your words while removing such sounds was measured with real recordings
//! (see examples/iso_eval.rs); this guards the parts a change could quietly break.

use std::f32::consts::PI;
use std::time::{Duration, Instant};

use pyr_engine::audio::Controls;
use pyr_engine::audio::capture::CapturePipeline;
use pyr_engine::config::{NoiseSuppression, Settings};

#[test]
fn isolation_loads_its_model_and_typing_alone_sends_nothing() {
    let settings =
        Settings { noise_suppression: NoiseSuppression::Isolation, echo_cancellation: false, auto_gain: false, ..Default::default() };
    if let Err(e) = pyr_engine::audio::dfn::Dfn::new() {
        panic!("the voice isolation model is built in and loads: {e}");
    }
    assert!(CapturePipeline::new(&settings).unwrap().has_dfn(), "the voice isolation model is built in and loads");

    // Typing (sharp clicks every 60 to 190 ms) over a hiss, and over a loud hum too.
    for (hum, secs) in [(0.0, 10), (0.03, 24)] {
        let mut p = CapturePipeline::new(&settings).unwrap();
        let ctl = Controls::default();
        let t0 = Instant::now();
        let mut rng = 0x1234_5678u32;
        let mut rand = move || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            rng as f32 / u32::MAX as f32
        };
        let (mut next_click, mut sent, mut loud, mut late) = (2400usize, 0usize, 0f32, 0f32);
        for i in 0..secs * 100 {
            let mut frame = vec![0f32; 480];
            for (k, s) in frame.iter_mut().enumerate() {
                let n = i * 480 + k;
                *s = hum * (n as f32 * 2.0 * PI * 120.0 / 48_000.0).sin() + (rand() - 0.5) * 0.004;
                if n >= next_click {
                    let t = (n - next_click) as f32;
                    *s += 0.6 * (-t / 40.0).exp() * if n % 2 == 0 { 1.0 } else { -1.0 } * rand();
                    if t > 240.0 {
                        next_click = n + 2_880 + (rand() * 6_240.0) as usize;
                    }
                }
                loud = loud.max(s.abs());
            }
            p.process(&mut frame, &ctl, t0 + Duration::from_millis(i as u64 * 10), &mut |_, _, _| sent += 1);
            if i >= 16 * 100 {
                late = late.max(frame.iter().fold(0.0, |m, v| m.max(v.abs())));
            }
        }
        assert!(loud > 0.3, "the clicks are loud ({loud})");
        if hum == 0.0 {
            assert_eq!(sent, 0, "typing with nobody talking: nothing is sent");
        } else {
            assert!(late < 0.001, "a hum too, a quarter of a minute in: nothing's left of it ({late})");
        }
    }
}
