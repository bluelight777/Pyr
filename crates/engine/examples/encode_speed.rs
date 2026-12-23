//! How long the processor takes over a share's pictures (0.16.23): each step's time on `test:motion`
//! or `test:text`, a picture at a time, as fast as it goes.
//!
//!   encode_speed [test:motion|test:text] [width] [height] [fps] [bitrate] [pictures]

use pyr_engine::video::codec::{H264Decoder, H264Encoder, to_i420};
use pyr_engine::video::testsrc::{MOTION_ID, Scene, read_stamp};
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize, or: &str| a.get(i).cloned().unwrap_or_else(|| or.to_string());
    let id = arg(0, MOTION_ID);
    let n = |i: usize, or: &str| arg(i, or).parse::<u32>().unwrap();
    let (w, h, fps, bitrate, pictures) = (n(1, "1920"), n(2, "1080"), n(3, "60"), n(4, "8000000"), n(5, "300"));
    let mut scene = Scene::for_id(&id, w, h).expect("test:motion or test:text");
    let mut enc = H264Encoder::new(true, bitrate, fps).unwrap();
    enc.set_motion(id == MOTION_ID);
    let mut dec = H264Decoder::new().unwrap();
    let (mut color, mut encode, mut decode) = (Vec::new(), Vec::new(), Vec::new());
    let (mut bytes, mut out, mut read) = (0usize, 0u32, 0u32);
    for i in 0..pictures {
        let f = scene.frame(i as u64, fps, i + 1);
        let t = Instant::now();
        let yuv = to_i420(&f).unwrap();
        color.push(t.elapsed());
        let t = Instant::now();
        let e = enc.encode(&yuv).unwrap();
        encode.push(t.elapsed());
        let Some(e) = e else { continue };
        bytes += e.data.len();
        out += 1;
        let t = Instant::now();
        let d = dec.decode(&e.data, true).unwrap();
        decode.push(t.elapsed());
        read += d.map(|d| (d.width, d.height, d.rgba())).is_some_and(|(w, h, rgba)| read_stamp(&rgba, w, h) == Some(i + 1)) as u32;
    }
    let ms = |v: &mut Vec<Duration>| {
        v.sort();
        let sum: Duration = v.iter().sum();
        format!("{:>6.2} ms on average, {:>6.2} at most in 95 of 100", sum.as_secs_f64() * 1000.0 / v.len().max(1) as f64, v[v.len() * 95 / 100].as_secs_f64() * 1000.0)
    };
    println!("{id} {w}x{h} at {fps} fps, {} kbps asked for: {out} of {pictures} pictures, {} kbps, {read} read back", bitrate / 1000, bytes as u64 * 8 * fps as u64 / pictures as u64 / 1000);
    println!("  colours {}", ms(&mut color));
    println!("  encoded {} (on {} cores by the end)", ms(&mut encode), enc.slices);
    println!("  decoded {}", ms(&mut decode));
}
