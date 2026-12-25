//! The fire in the icon by the clock, lit while you're talking (0.16.24, Blue: "I want Pyr to light up
//! in the bottom right tray icon when I'm speaking. I want it to look amazing.").
//!
//! The campfire Pyr's icon has flares up the moment your voice goes out, burns while you talk, higher
//! the louder you are, and settles back when you stop. Its frames were made from the icon itself (see
//! `tools/tray-fire`): the logs never move, and the resting icon isn't touched, only drawn over while
//! there's a fire. `tray.rs` shows them; what's here is only which picture it is, so it can be tried
//! (and looked at, `the_fire_at_every_size`) without Windows.

/// The frames: `SIDE` square, `ACROSS` in a row, the flaring up (from the fire the icon has to its
/// height) and then the burning (which ends as it began).
const SHEET: &[u8] = include_bytes!("../assets/icon/speaking.webp");
const SIDE: u32 = 112;
const ACROSS: u32 = 6;
const FLARE: usize = 12;
const BURN: usize = 24;
/// How many of the burning ones a second.
const BURNS_AT: f32 = 12.0;

/// How long it takes to flare up, how long it burns on after the last of your voice (so it doesn't
/// gutter between words), and how long it takes to settle.
const RISES: f32 = 0.25;
const HOLDS: f32 = 0.18;
const SETTLES: f32 = 0.6;

/// How it burns now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fire {
    /// From 0, the icon as it rests, to 1, ablaze.
    heat: f32,
    /// How loud you've been lately, 0 to 1.
    loud: f32,
    /// How long ago your voice stopped, and where the burning is, in seconds.
    quiet: f32,
    burning: f32,
}

impl Fire {
    /// `dt` seconds on. `voice`: how loud you are while your voice is going out, 0 to 1 (`None`: it
    /// isn't).
    pub fn step(&mut self, dt: f32, voice: Option<f32>) {
        let dt = dt.clamp(0.0, 0.5);
        self.burning = (self.burning + dt) % (BURN as f32 / BURNS_AT);
        match voice {
            Some(v) => {
                self.quiet = 0.0;
                self.heat = (self.heat + dt / RISES).min(1.0);
                // (Up with a word at once, down again more slowly.)
                let (v, by) = (v.clamp(0.0, 1.0), if v > self.loud { 0.06 } else { 0.3 });
                self.loud += (v - self.loud) * (1.0 - (-dt / by).exp());
            }
            None => {
                self.quiet += dt;
                if self.quiet > HOLDS {
                    self.heat = (self.heat - dt / SETTLES).max(0.0);
                }
                self.loud *= (-dt / 0.3).exp();
            }
        }
    }

    /// It's the icon as it rests.
    pub fn out(&self) -> bool {
        self.heat <= 0.0
    }
}

/// The fire's frames at the icon's size.
pub struct Frames {
    side: usize,
    /// The icon as it rests: BGRA, straight alpha. (Its own see-through corners are the fire's too.)
    rest: Vec<u8>,
    flare: Vec<Vec<u8>>,
    burn: Vec<Vec<u8>>,
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Frames {
    /// For the icon `rest`, `side` pixels square.
    pub fn new(rest: Vec<u8>, side: usize) -> Option<Frames> {
        if side == 0 || rest.len() != side * side * 4 {
            return None;
        }
        let sheet = image::load_from_memory_with_format(SHEET, image::ImageFormat::WebP).ok()?.to_rgb8();
        // (Up to 32 pixels the icon's drawn with a bigger fire, its tile to the edges: see
        // tools/make-icons.py. The frames are cut to match, so the logs stay where they are.)
        let shows = if side <= 32 { (SIDE as f32 * 0.83).round() as u32 } else { SIDE };
        let frame = |i: usize| -> Vec<u8> {
            let (x, y) = (i as u32 % ACROSS * SIDE, i as u32 / ACROSS * SIDE);
            let at = (SIDE - shows) / 2;
            let cut = image::imageops::crop_imm(&sheet, x + at, y + at, shows, shows).to_image();
            image::imageops::resize(&cut, side as u32, side as u32, image::imageops::FilterType::Lanczos3).into_raw()
        };
        Some(Frames { side, rest, flare: (0..FLARE).map(frame).collect(), burn: (FLARE..FLARE + BURN).map(frame).collect() })
    }

    // (Only Windows's tray asks.)
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn side(&self) -> usize {
        self.side
    }

    /// The icon with `fire` in it: BGRA, straight alpha.
    pub fn draw(&self, fire: &Fire) -> Vec<u8> {
        let mut px = self.rest.clone();
        if fire.out() {
            return px;
        }
        let two = |frames: &[Vec<u8>], at: f32, round: bool| {
            let i = at.floor() as usize;
            let next = if round { (i + 1) % frames.len() } else { (i + 1).min(frames.len() - 1) };
            (i.min(frames.len() - 1), next, at.fract())
        };
        // It grows through the flare's frames to its height, and burns once it's nearly there.
        let (fa, fb, fk) = two(&self.flare, (fire.heat / 0.8).min(1.0) * (FLARE - 1) as f32, false);
        let (ba, bb, bk) = two(&self.burn, fire.burning * BURNS_AT, true);
        let burns = smooth(0.65, 1.0, fire.heat);
        let lit = smooth(0.0, 0.3, fire.heat);
        // Louder, brighter: a murmur burns low and amber, a shout white-hot.
        let gain = 1.0 + burns * (fire.loud - 0.45) * 0.62;
        for (i, p) in px.chunks_exact_mut(4).enumerate() {
            for c in 0..3 {
                let at = i * 3 + c;
                let mix = |f: &[Vec<u8>], a: usize, b: usize, k: f32| f[a][at] as f32 * (1.0 - k) + f[b][at] as f32 * k;
                let v = mix(&self.flare, fa, fb, fk) * (1.0 - burns) + mix(&self.burn, ba, bb, bk) * burns;
                // (B, G, R, A.)
                let out = &mut p[2 - c];
                *out = (*out as f32 * (1.0 - lit) + (v * gain).min(255.0) * lit).round() as u8;
            }
        }
        px
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The icon as it rests at `side`, from the drawings it's made from.
    fn rest(side: usize) -> Vec<u8> {
        let ico = include_bytes!("../assets/icon/pyr.ico");
        // (An .ico's directory: 16 bytes an entry, its picture a PNG or a BMP.)
        let n = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        let entry = (0..n).map(|i| &ico[6 + i * 16..22 + i * 16]).find(|e| e[0] as usize == side % 256).unwrap_or_else(|| panic!("no {side} in pyr.ico"));
        let (len, at) = (u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize, u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize);
        let img = &ico[at..at + len];
        if img.starts_with(b"\x89PNG") {
            return image::load_from_memory(img).unwrap().to_rgba8().pixels().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        }
        // A BMP without its file header: 32 bits a pixel, the bottom row first.
        let (head, w) = (u32::from_le_bytes(img[..4].try_into().unwrap()) as usize, u32::from_le_bytes(img[4..8].try_into().unwrap()) as usize);
        assert_eq!((w, u16::from_le_bytes(img[14..16].try_into().unwrap())), (side, 32));
        (0..side).rev().flat_map(|y| img[head + y * side * 4..head + (y + 1) * side * 4].to_vec()).collect()
    }

    fn light(px: &[u8]) -> f32 {
        px.chunks_exact(4).map(|p| (p[0] as f32 + p[1] as f32 + p[2] as f32) * p[3] as f32 / 765.0).sum::<f32>() / (px.len() / 4) as f32
    }

    /// It lights within a tenth of a second, burns while I talk, doesn't gutter between words, and is
    /// the icon as it rests, to the byte, once I've stopped.
    #[test]
    fn it_lights_when_i_talk_and_settles_when_i_stop() {
        let at_rest = rest(24);
        let frames = Frames::new(at_rest.clone(), 24).unwrap();
        let mut f = Fire::default();
        assert!(f.out() && frames.draw(&f) == at_rest);
        f.step(0.08, Some(0.5));
        assert!(!f.out() && light(&frames.draw(&f)) > light(&at_rest) * 1.1, "lit at once: {} from {}", light(&frames.draw(&f)), light(&at_rest));
        for _ in 0..6 {
            f.step(0.08, Some(0.5));
        }
        let ablaze = light(&frames.draw(&f));
        assert!(ablaze > light(&at_rest) * 1.8, "{ablaze} from {}", light(&at_rest));
        // Between words.
        f.step(0.08, None);
        f.step(0.08, None);
        assert!(light(&frames.draw(&f)) > ablaze * 0.85);
        f.step(0.08, Some(0.5));
        // And after the last of them.
        let mut took = 0.0;
        while !f.out() {
            f.step(0.08, None);
            took += 0.08;
            assert!(took < 1.0, "it goes on burning");
        }
        assert!(took > 0.5, "it settles, and isn't put out: {took}");
        assert!(frames.draw(&f) == at_rest);
    }

    #[test]
    fn louder_is_brighter() {
        let frames = Frames::new(rest(32), 32).unwrap();
        let after = |v: f32| {
            let mut f = Fire::default();
            (0..12).for_each(|_| f.step(0.08, Some(v)));
            light(&frames.draw(&f))
        };
        let (murmur, talk, shout) = (after(0.0), after(0.45), after(1.0));
        assert!(murmur * 1.15 < talk && talk * 1.08 < shout, "{murmur}, {talk}, {shout}");
        assert!(murmur > light(&frames.rest) * 1.35, "even a murmur shows: {murmur} from {}", light(&frames.rest));
    }

    /// Its corners are the icon's own at every size the tray has, and the burning ends as it began.
    #[test]
    fn it_keeps_the_icons_shape() {
        for side in [16, 20, 24, 32, 40, 48] {
            let r = rest(side);
            let frames = Frames::new(r.clone(), side).unwrap();
            let mut f = Fire::default();
            for _ in 0..40 {
                f.step(0.083, Some(0.7));
                let px = frames.draw(&f);
                assert!(px.len() == r.len() && px.chunks_exact(4).zip(r.chunks_exact(4)).all(|(a, b)| a[3] == b[3]), "{side}");
            }
            let away = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as f32).sum::<f32>() / a.len() as f32;
            let steps = (1..BURN).map(|i| away(&frames.burn[i - 1], &frames.burn[i])).fold(0.0, f32::max);
            assert!(away(&frames.burn[BURN - 1], &frames.burn[0]) < steps * 1.2, "the burning jumps as it starts over");
        }
        assert!(Frames::new(vec![0; 12], 16).is_none());
    }

    /// What it costs: its frames cut once in a run, and each picture of it.
    #[test]
    fn it_takes_next_to_nothing() {
        let r = rest(32);
        let t = std::time::Instant::now();
        let frames = Frames::new(r, 32).unwrap();
        let cut = t.elapsed();
        let mut f = Fire::default();
        let t = std::time::Instant::now();
        for _ in 0..1000 {
            f.step(0.083, Some(0.7));
            std::hint::black_box(frames.draw(&f));
        }
        let each = t.elapsed() / 1000;
        println!("cut in {cut:?}, each picture {each:?}, {} KB kept", (FLARE + BURN) * 32 * 32 * 3 / 1024);
        assert!(each < std::time::Duration::from_millis(1), "{each:?}");
    }

    /// Not a test: a strip of the fire over two seconds of talk at every size the tray has, on a dark
    /// taskbar and a light one, to look at. `PYR_TRAY_FIRE=<file.png> cargo test ... -- --ignored`
    #[test]
    #[ignore = "makes a picture to look at"]
    fn the_fire_at_every_size() {
        let Ok(to) = std::env::var("PYR_TRAY_FIRE") else { return };
        const TICKS: usize = 26;
        let sizes = [16usize, 20, 24, 32, 40, 48];
        let zoom = |s: usize| if s <= 24 { 3 } else { 2 };
        let (w, h) = (TICKS * 100 + 8, sizes.iter().map(|s| (s * zoom(*s) + 8) * 2).sum::<usize>() + 8);
        let mut out = image::RgbaImage::from_pixel(w as u32, h as u32, image::Rgba([90, 90, 90, 255]));
        let mut y = 8;
        for ground in [[32u8, 32, 32], [238, 238, 238]] {
            for s in sizes {
                let frames = Frames::new(rest(s), s).unwrap();
                let (mut f, z) = (Fire::default(), zoom(s));
                for k in 0..TICKS {
                    // (A word, a louder one, a pause, a murmur, and done.)
                    let voice = match k {
                        0 | 13 | 19.. => None,
                        1..=6 => Some(0.45),
                        7..=12 => Some(0.95),
                        _ => Some(0.1),
                    };
                    f.step(1.0 / 12.0, voice);
                    let px = frames.draw(&f);
                    for (i, p) in px.chunks_exact(4).enumerate() {
                        let a = p[3] as f32 / 255.0;
                        let c = [p[2], p[1], p[0]].iter().zip(ground).map(|(c, g)| (*c as f32 * a + g as f32 * (1.0 - a)).round() as u8).collect::<Vec<_>>();
                        for (dx, dy) in (0..z * z).map(|q| (q % z, q / z)) {
                            out.put_pixel((8 + k * 100 + (i % s) * z + dx) as u32, (y + (i / s) * z + dy) as u32, image::Rgba([c[0], c[1], c[2], 255]));
                        }
                    }
                }
                y += s * z + 8;
            }
        }
        out.save(to).unwrap();
    }
}
