//! A drawing somebody wrote (SVG), made into a picture: an AI that has nothing but words has no other way to make one, and one that has would have to write its bytes out, a
//! letter at a time. (The third real AI in the Studio, Dec 26: 220,000 of them, five times over.) A page with no way out of it draws it, as any page draws a picture.

use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use eframe::egui;
use serde_json::{Value, json};

use crate::webview::{self, App, Said, Size, TELL, Web};

/// How long it's given, the page's own beginning too.
const LONGEST: Duration = Duration::from_secs(25);
/// The longer side of what's behind a chat; and the most there is.
pub const WIDE: u32 = 2560;
/// The most a page can hand over in one go, whoever it's for: three million letters are heard of it, and these are four for three. (One that came to more was drawn, never heard,
/// and said to have taken too long.)
const HANDED: usize = pyr_engine::studio::door::DRAWN;

/// What it's to be, by the name it's to have.
fn kind(path: &str) -> Option<&'static str> {
    match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "webp" => Some("image/webp"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        _ => None,
    }
}

const PAGE: &str = r#"<!doctype html><script>
(async () => {
  const { text, long, kind, most } = {given}
  const say = v => tell(JSON.stringify(v))
  const read = t => new DOMParser().parseFromString(t, 'image/svg+xml')
  try {
    let d = read(text)
    // (Without its xmlns it's a page's SVG, and no picture's.)
    if (d.documentElement.localName === 'svg' && !d.documentElement.namespaceURI) d = read(text.replace(/<svg\b/, '<svg xmlns="http://www.w3.org/2000/svg"'))
    const bad = d.querySelector('parsererror')
    if (bad) return say({ wrong: 'It can\'t be read as SVG: ' + bad.textContent.replace(/\s+/g, ' ').replace(/^.*following errors: ?/, '').replace(/ ?Below is a rendering.*$/, '').trim().slice(0, 300) })
    const s = d.documentElement
    if (s.localName !== 'svg') return say({ wrong: 'It has to be one <svg>, and begins with <' + s.localName + '>.' })
    // (It isn't asked for, and there'd be a torn picture in its place.)
    const far = [...d.querySelectorAll('image, feImage, use')].map(i => i.getAttribute('href') || i.getAttributeNS('http://www.w3.org/1999/xlink', 'href') || '').find(h => h && !/^(#|data:)/i.test(h.trim()))
    if (far) return say({ wrong: 'There\'s something from elsewhere in it (' + far.slice(0, 80) + '). Only what\'s in the SVG itself is drawn.' })
    const box = (s.getAttribute('viewBox') || '').trim().split(/[\s,]+/).map(Number)
    const side = k => { const v = s.getAttribute(k) || ''; return /%\s*$/.test(v) ? 0 : parseFloat(v) || 0 }
    let [w, h] = box.length === 4 && box[2] > 0 && box[3] > 0 ? [box[2], box[3]] : [0, 0]
    if (!w) {
      [w, h] = [side('width'), side('height')]
      if (!(w > 0 && h > 0)) return say({ wrong: 'Its <svg> needs a viewBox, like viewBox="0 0 1600 1000".' })
      s.setAttribute('viewBox', `0 0 ${w} ${h}`)
    }
    const k = long / Math.max(w, h)
    ;[w, h] = [Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k))]
    s.setAttribute('width', w); s.setAttribute('height', h)
    const i = new Image()
    await new Promise((ok, no) => { i.onload = ok; i.onerror = () => no(new Error('there\'s something in it that can\'t be drawn')); i.src = URL.createObjectURL(new Blob([new XMLSerializer().serializeToString(d)], { type: 'image/svg+xml' })) })
    const c = document.createElement('canvas'); [c.width, c.height] = [w, h]
    c.getContext('2d').drawImage(i, 0, 0, w, h)
    // (As good as there's room for.)
    let out = ''
    for (const q of [0.92, 0.85, 0.75, 0.62, 0.5]) {
      out = c.toDataURL(kind, q).split(',')[1]
      if (out.length * 0.75 <= most) return say({ done: out })
    }
    say({ big: Math.round(out.length * 0.75 / 1000) })
  } catch (e) { say({ wrong: 'It couldn\'t be drawn: ' + (e && e.message || e) }) }
})()
</script>"#;

/// `svg` as a picture by that name: `long` pixels on its longer side, and no bigger than `most`.
pub fn drawn(ctx: &egui::Context, svg: &str, path: &str, long: u32, most: usize) -> Result<Vec<u8>> {
    let Some(kind) = kind(path) else { bail!("A drawing is made into a picture: give it a name that ends in .webp, .jpg or .png.") };
    if !webview::can() {
        bail!("There's nothing on this PC that Pyr could draw it with (on Linux it takes Chromium, Chrome, Brave, Edge or Vivaldi).");
    }
    let most = most.min(HANDED);
    let given = json!({ "text": svg, "long": long.clamp(16, WIDE), "kind": kind, "most": most }).to_string().replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    let app = App {
        files: [("index.html".to_string(), ("text/html; charset=utf-8", PAGE.replacen("{given}", &given, 1).into_bytes()))].into_iter().collect(),
        bridge: format!("const tell = {TELL}"),
        sites: Vec::new(),
        sound: false,
    };
    let web = Web::app(ctx, app, Size { w: 64, h: 64, scale: 1.0 });
    let t = Instant::now();
    while t.elapsed() < LONGEST {
        for s in web.said() {
            match s {
                Said::Words(w) => {
                    let v: Value = serde_json::from_str(&w).unwrap_or_default();
                    if let Some(b) = v["done"].as_str() {
                        let b: String = b.chars().filter(|c| *c != '=').map(|c| match c {
                            '+' => '-',
                            '/' => '_',
                            c => c,
                        }).collect();
                        return pyr_proto::b64::decode(&b).map_err(|_| anyhow::anyhow!("What was drawn couldn't be read."));
                    }
                    if let Some(k) = v["big"].as_u64() {
                        bail!("Drawn, it comes to {k} KB, and {} KB is the most: a name that ends in .webp or .jpg makes it smaller, and so does less grain in it.", most / 1000);
                    }
                    bail!("{}", v["wrong"].as_str().unwrap_or("It couldn't be drawn."));
                }
                Said::Over(why) => bail!("It couldn't be drawn: {why}"),
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    bail!("It took longer than {} seconds to draw: fewer blurs and less noise in it are quicker.", LONGEST.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What's written is what's drawn, as big as it's asked for, in the kind its name says; and what can't be is said, with where.
    #[test]
    fn a_drawing_is_made_into_a_picture() {
        if !webview::can() {
            println!("no web view here: not tried");
            return;
        }
        let _one = webview::ONE.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = egui::Context::default();
        let svg = r##"<svg viewBox="0 0 1600 1000"><defs><linearGradient id="g"><stop offset="0" stop-color="#001030"/><stop offset="1" stop-color="#30ff90"/></linearGradient><filter id="b"><feGaussianBlur stdDeviation="20"/></filter></defs><rect width="1600" height="1000" fill="url(#g)"/><circle cx="800" cy="500" r="200" fill="#ff0000" filter="url(#b)"/></svg>"##;
        for (name, first) in [("behind.webp", &b"RIFF"[..]), ("behind.jpg", &[0xff, 0xd8]), ("icon.PNG", &[0x89, b'P', b'N', b'G'])] {
            let b = drawn(&ctx, svg, name, 640, 700_000).unwrap();
            assert!(b.starts_with(first), "{name}: {:?}", &b[..4]);
            let i = image::load_from_memory(&b).unwrap().to_rgb8();
            assert_eq!(i.dimensions(), (640, 400), "{name}");
            let near = |x: u32, y: u32, c: [u8; 3]| i.get_pixel(x, y).0.iter().zip(c).all(|(a, b)| a.abs_diff(b) < 24);
            assert!(near(4, 4, [0, 16, 48]) && near(635, 395, [48, 255, 144]) && near(320, 200, [255, 0, 0]), "{name}");
        }
        let no = |svg: &str, name: &str, most: usize| drawn(&ctx, svg, name, 400, most).unwrap_err().to_string();
        assert!(no("<svg viewBox=\"0 0 9 9\"><rect></svg>", "a.webp", 700_000).contains("line 1"), "{}", no("<svg viewBox=\"0 0 9 9\"><rect></svg>", "a.webp", 700_000));
        assert!(no("<svg><rect/></svg>", "a.webp", 700_000).contains("viewBox"));
        assert!(no(svg, "a.svg", 700_000).contains(".webp") && no(svg, "a.png", 900).contains("KB is the most"));
        // Nothing in it reaches out, nor runs. (What it'd have from outside would be here, on this very PC: it's never asked for.)
        let outside = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        outside.set_nonblocking(true).unwrap();
        let at = outside.local_addr().unwrap().to_string();
        let sly = r##"<svg viewBox="0 0 10 10" onload="tell('{}')"><style>@import url("http://AT/a.css"); rect { mask: url("http://AT/a.svg#m"); mask: none }</style><script>tell('{}')</script><rect width="10" height="10" fill="#0000ff"/></svg>"##.replace("AT", &at);
        assert_eq!(image::load_from_memory(&drawn(&ctx, &sly, "a.png", 10, 700_000).unwrap()).unwrap().to_rgb8().get_pixel(5, 5).0, [0, 0, 255]);
        for tag in [r#"image href="http://AT/a.png""#, r#"image xlink:href="http://AT/a.png" xmlns:xlink="http://www.w3.org/1999/xlink""#, r#"use href="http://AT/a.svg#a""#] {
            let e = no(&format!(r#"<svg viewBox="0 0 10 10"><{}/></svg>"#, tag.replace("AT", &at)), "a.png", 700_000);
            assert!(e.contains("from elsewhere") && e.contains(&at), "{e}");
        }
        assert!(outside.accept().is_err(), "it was asked for");
        // One that comes to more than a page can hand over is said to be too big, and at once: it was drawn, and nobody heard of it.
        let grain = r##"<svg viewBox="0 0 1600 1000"><filter id="n"><feTurbulence baseFrequency="0.9" numOctaves="4"/></filter><rect width="1600" height="1000" filter="url(#n)"/></svg>"##;
        let e = drawn(&ctx, grain, "a.png", 1600, pyr_proto::made::MAX_FILE).unwrap_err().to_string();
        assert!(e.contains("2200 KB is the most"), "{e}");
    }
}
