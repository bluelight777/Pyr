//! A few seconds of video kept to try decoders on (0.16.24), and what a decoder makes of one.
//!
//!   h264_sample make <file> [card]   test:motion at 640 by 360, from the processor's encoder, or the
//!                                    graphics card's (Windows)
//!   h264_sample read <file>          its pictures' SHA-256, and what the decoder took of the memory
//!
//! crates/engine/assets/video has the two that are tried (see video/codec.rs): what the decoder made of
//! them before anything in it was changed is written there.

use pyr_engine::video::codec::{H264Decoder, H264Encoder, to_i420};
use pyr_engine::video::testsrc::{MOTION_ID, Scene};

const SIZE: (u32, u32) = (640, 360);
const PICTURES: u32 = 60;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match (a.first().map(String::as_str), a.get(1)) {
        (Some("make"), Some(file)) => make(file, a.get(2).is_some()),
        (Some("read"), Some(file)) => read(file),
        _ => println!("make <file> [card] | read <file>"),
    }
}

fn make(file: &str, card: bool) {
    let mut scene = Scene::for_id(MOTION_ID, SIZE.0, SIZE.1).unwrap();
    let mut out = Vec::new();
    let mut put = |data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
    };
    if card {
        #[cfg(windows)]
        {
            use pyr_engine::video::hw;
            let mut up = hw::Uploads::new().expect("a graphics card");
            let mut enc = hw::Card::default();
            for i in 0..PICTURES {
                let mut f = scene.frame(i as u64, 60, i + 1);
                let on = up.put(&mut f.data, SIZE.0, SIZE.1).unwrap();
                for p in enc.frame(&on, SIZE.0, SIZE.1, 60, 1_200_000, i == 40).unwrap() {
                    put(&p.data);
                }
            }
        }
    } else {
        let mut enc = H264Encoder::new(true, 1_200_000, 60).unwrap();
        enc.set_motion(true);
        for i in 0..PICTURES {
            let f = scene.frame(i as u64, 60, i + 1);
            if let Some(e) = enc.encode(&to_i420(&f).unwrap()).unwrap() {
                put(&e.data);
            }
        }
    }
    std::fs::write(file, &out).unwrap();
    println!("{} bytes", out.len());
}

fn read(file: &str) {
    let all = std::fs::read(file).unwrap();
    let mut dec = H264Decoder::new().unwrap();
    let (mut at, mut n) = (0, 0);
    let mut made = Vec::new();
    while at + 4 <= all.len() {
        let len = u32::from_le_bytes(all[at..at + 4].try_into().unwrap()) as usize;
        let d = dec.decode(&all[at + 4..at + 4 + len], true).unwrap();
        at += 4 + len;
        if let Some(d) = d {
            n += 1;
            made.extend_from_slice(pyr_proto::release::sha256_hex(&d.rgba()).as_bytes());
        }
    }
    println!("{n} pictures: {}", pyr_proto::release::sha256_hex(&made));
}
