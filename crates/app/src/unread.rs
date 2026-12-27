//! What's unread across all of Pyr, for the places outside the window that show it: the icon
//! by the clock, the taskbar button and the window's title.

use pyr_engine::state::AppState;
use pyr_proto::control::ChannelKind;

/// A channel's name without the emoji it starts with (that has no place in a line of the system's own letters).
pub fn plain(name: &str) -> &str {
    let rest = crate::emoji::split_lead(name).1.trim();
    if rest.is_empty() { name } else { rest }
}

/// Unread conversations, everywhere.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unread {
    /// Where: direct messages by who sent them (and groups by name), then channels, those that mention me first.
    pub places: Vec<String>,
    /// Mentions and direct messages (what the red badges add up to).
    pub pings: u32,
}

impl Unread {
    /// Muted conversations don't count (unless you're mentioned there), nor do people you
    /// blocked: the same as the dots and badges in the window.
    pub fn of(st: &AppState) -> Unread {
        let several = st.servers.len() > 1;
        let (mut dms, mut channels, mut pings) = (Vec::new(), Vec::new(), 0u32);
        for s in &st.servers {
            let mut ids: Vec<_> = s.unread.iter().chain(s.mentions.keys()).copied().collect();
            ids.sort_unstable();
            ids.dedup();
            for id in ids {
                let mentions = s.mentions.get(&id).copied().unwrap_or(0);
                if let Some(d) = s.dm(id) {
                    if st.blocked.contains(&d.with) || st.muted_channels.contains(&(s.key.clone(), id)) {
                        continue;
                    }
                    let name = s.member_name(&d.with);
                    if !dms.contains(&name) {
                        dms.push(name);
                    }
                    pings += mentions;
                } else if let Some(g) = s.group(id) {
                    // A group, like a direct message (by its name).
                    if st.muted_channels.contains(&(s.key.clone(), id)) {
                        continue;
                    }
                    let name = s.group_name(g, &st.my_uid);
                    if !dms.contains(&name) {
                        dms.push(name);
                    }
                    pings += mentions;
                } else if let Some(c) = s.channel(id) {
                    if !s.unread.contains(&id) && mentions == 0 {
                        continue;
                    }
                    // (A voice channel's chat goes by the channel's name.)
                    let name = format!("{}{}", if c.kind == ChannelKind::Text { "#" } else { "" }, plain(&c.name));
                    channels.push((mentions == 0, if several { format!("{name} ({})", s.name) } else { name }));
                    pings += mentions;
                }
            }
        }
        channels.sort_by_key(|c| c.0);
        dms.extend(channels.into_iter().map(|c| c.1));
        Unread { places: dms, pings }
    }

    pub fn any(&self) -> bool {
        !self.places.is_empty()
    }

    /// For the icon by the clock: `app`, and below it where the unread messages are (Windows
    /// shows at most 127 characters).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn tooltip(&self, app: &str) -> String {
        if !self.any() {
            return app.to_string();
        }
        let mut s = format!("{app}\nUnread: ");
        for (i, p) in self.places.iter().enumerate() {
            let sep = if i == 0 { "" } else { ", " };
            // (Room left for " and 99 more".)
            if s.chars().count() + sep.len() + p.chars().count() > 112 {
                s.push_str(&format!(" and {} more", self.places.len() - i));
                break;
            }
            s.push_str(sep);
            s.push_str(p);
        }
        s
    }

    /// Where they are, in a few words: "The Tavern", "Mara and general", "Mara and 3 more".
    fn at(&self) -> String {
        let name = |p: &String| {
            let p = p.trim_start_matches('#');
            if p.chars().count() > 36 { p.chars().take(35).chain(['…']).collect() } else { p.to_string() }
        };
        match self.places.as_slice() {
            [] => String::new(),
            [a] => name(a),
            [a, b] => format!("{} and {}", name(a), name(b)),
            [a, more @ ..] => format!("{} and {} more", name(a), more.len()),
        }
    }

    /// The window's title (on the taskbar button, over its little picture as it's pointed at, and in Alt+Tab): "(2) Mara · Pyr" for two mentions or direct messages, "New in The
    /// Tavern · Pyr" for other unread messages. (Till 0.17.1 it was "• Pyr", which said nothing of where.) `streaming`: nobody's name goes on the screen.
    pub fn title(&self, app: &str, streaming: bool) -> String {
        match (self.pings, self.any()) {
            (0, false) => app.to_string(),
            (0, _) if streaming => format!("• {app}"),
            (0, _) => format!("New in {} · {app}", self.at()),
            (n, any) if streaming || !any => format!("({}) {app}", n.min(999)),
            (n, _) => format!("({}) {} · {app}", n.min(999), self.at()),
        }
    }
}

/// The badge colors: red for mentions and direct messages, just the red, as Discord's is (0.16.28; it had a dark ring too);
/// light for other unread messages on the icon by the clock, with a dark ring, so it shows on a light taskbar. (On the taskbar's
/// button that was an empty white circle over the icon: it's [`news_pixels`] now.)
#[cfg_attr(not(windows), allow(dead_code))]
pub const RED: [u8; 3] = [0xf2, 0x3f, 0x43];
#[cfg_attr(not(windows), allow(dead_code))]
pub const LIGHT: [u8; 3] = [0xee, 0xe6, 0xdf];
#[cfg_attr(not(windows), allow(dead_code))]
pub const RING: [u8; 3] = [0x15, 0x11, 0x0f];

/// Paint a round badge (with its ring, if it has one) into `w`×`h` BGRA pixels with straight alpha
/// (what Windows icons use), centred at (`cx`, `cy`), smoothed at the edges.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn paint_dot(px: &mut [u8], w: usize, h: usize, (cx, cy): (f32, f32), r: f32, ring: f32, fill: [u8; 3]) {
    for y in 0..h {
        for x in 0..w {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            // How much of the pixel the whole badge (ring included) covers, and the fill.
            let outer = (r + ring + 0.5 - d).clamp(0.0, 1.0);
            if outer <= 0.0 {
                continue;
            }
            // (Of what it covers: a badge with no ring is all its own color out to the edge.)
            let inner = (r + 0.5 - d).clamp(0.0, 1.0) / outer;
            let col: [f32; 3] = std::array::from_fn(|i| RING[i] as f32 * (1.0 - inner) + fill[i] as f32 * inner);
            let i = (y * w + x) * 4;
            let (da, sa) = (px[i + 3] as f32 / 255.0, outer);
            let a = sa + da * (1.0 - sa);
            for (c, v) in col.iter().enumerate() {
                // BGRA: blue first.
                let j = i + 2 - c;
                let dst = px[j] as f32;
                px[j] = if a > 0.0 { ((v * sa + dst * da * (1.0 - sa)) / a).round() as u8 } else { 0 };
            }
            px[i + 3] = (a * 255.0).round() as u8;
        }
    }
}

/// The dot in the bottom right corner of the icon by the clock, on the icon's pixels (BGRA, straight alpha): the red one
/// with no outline, right in the corner, as big as the light one is with its ring.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn corner_dot(px: &mut [u8], w: usize, h: usize, red: bool) {
    let unit = w as f32 / 16.0;
    let (r, ring) = (3.4 * unit, 1.0 * unit);
    let (cx, cy) = (w as f32 - r - ring, h as f32 - r - ring);
    if red { paint_dot(px, w, h, (cx, cy), r + ring, 0.0, RED) } else { paint_dot(px, w, h, (cx, cy), r, ring, LIGHT) }
}

/// The taskbar's mark for what's unread and isn't to me (0.17.2; Blue, Dec 26, of the white circle with a black rim there was: "this white icon looks lousy"): a disc
/// the color of embers across the whole icon, as big as the red one and with no outline either, and a speech bubble on it. BGRA with straight alpha, top row first.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn news_pixels(w: usize, h: usize) -> Vec<u8> {
    // (Each pixel by 8 x 8 places in it: at 16 pixels across there's no room for a rough edge.)
    const N: usize = 8;
    const HI: [f32; 3] = [255.0, 170.0, 64.0];
    const LO: [f32; 3] = [238.0, 76.0, 26.0];
    const DOTS: [f32; 3] = [226.0, 84.0, 28.0];
    // The bubble: how wide and high it is about its middle, and its tail's three corners.
    const MID: (f32, f32) = (0.5, 0.465);
    const HALF: (f32, f32) = (0.30, 0.215);
    const TAIL: [(f32, f32); 3] = [(0.296, 0.551), (0.488, 0.637), (0.272, 0.809)];
    let round = HALF.1 * 0.92;
    let bubble = |x: f32, y: f32| {
        let (dx, dy) = (((x - MID.0).abs() - HALF.0 + round).max(0.0), ((y - MID.1).abs() - HALF.1 + round).max(0.0));
        let side = |i: usize| {
            let (a, b) = (TAIL[i], TAIL[(i + 1) % 3]);
            (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)
        };
        let s = [side(0), side(1), side(2)];
        dx * dx + dy * dy <= round * round || s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
    };
    // (Three dots in it, where there's room for them to be seen.)
    let dots = w >= 20;
    let dot = |x: f32, y: f32| dots && [-1.0f32, 0.0, 1.0].iter().any(|k| (x - MID.0 - k * 0.155).powi(2) + (y - MID.1).powi(2) <= 0.054f32.powi(2));
    let mut px = vec![0u8; w * h * 4];
    for py in 0..h {
        for px_ in 0..w {
            let (mut on, mut sum) = (0u32, [0.0f32; 3]);
            for k in 0..N * N {
                let (x, y) = ((px_ as f32 + ((k % N) as f32 + 0.5) / N as f32) / w as f32, (py as f32 + ((k / N) as f32 + 0.5) / N as f32) / h as f32);
                if (x - 0.5).powi(2) + (y - 0.5).powi(2) > 0.25 {
                    continue;
                }
                on += 1;
                let c = if dot(x, y) { DOTS } else if bubble(x, y) { [255.0; 3] } else { std::array::from_fn(|i| HI[i] + (LO[i] - HI[i]) * y) };
                (0..3).for_each(|i| sum[i] += c[i]);
            }
            if on > 0 {
                let i = (py * w + px_) * 4;
                (0..3).for_each(|c| px[i + 2 - c] = (sum[c] / on as f32).round() as u8);
                px[i + 3] = (on as f32 / (N * N) as f32 * 255.0).round() as u8;
            }
        }
    }
    px
}

/// What the taskbar's red badge says: the number up to nine, then 9+.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn badge_label(pings: u32) -> String {
    if pings > 9 { "9+".into() } else { pings.to_string() }
}

/// The taskbar's red badge, like Discord's: a red disc across the whole icon, with no outline, and `label` on it in white,
/// in Pyr's own font. BGRA with straight alpha, top row first.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn badge_pixels(w: usize, h: usize, label: &str) -> Vec<u8> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
    let mut px = vec![0u8; w * h * 4];
    let r = w as f32 / 2.0;
    paint_dot(&mut px, w, h, (r, h as f32 / 2.0), r, 0.0, RED);
    let Ok(font) = FontRef::try_from_slice(include_bytes!("../assets/fonts/Inter-SemiBold.otf")) else { return px };
    // The glyphs at `size`, from x = 0 on one baseline, and their bounds together.
    let lay = |size: f32| {
        let sf = font.as_scaled(PxScale::from(size));
        let mut x = 0.0;
        let mut glyphs = Vec::new();
        for c in label.chars() {
            let mut g = sf.scaled_glyph(c);
            g.position = point(x, sf.ascent());
            x += sf.h_advance(g.id);
            glyphs.push(g);
        }
        let mut b: Option<ab_glyph::Rect> = None;
        for g in &glyphs {
            if let Some(o) = font.outline_glyph(g.clone()) {
                let r = o.px_bounds();
                b = Some(match b {
                    None => r,
                    Some(a) => ab_glyph::Rect { min: point(a.min.x.min(r.min.x), a.min.y.min(r.min.y)), max: point(a.max.x.max(r.max.x), a.max.y.max(r.max.y)) },
                });
            }
        }
        (glyphs, b)
    };
    // As tall as fits a digit nicely; smaller when wider than the disc allows (9+).
    let mut size = h as f32 * 0.78;
    let (mut glyphs, mut bounds) = lay(size);
    for _ in 0..8 {
        let Some(b) = bounds else { break };
        if b.width() <= r * 1.65 {
            break;
        }
        size *= 0.9;
        (glyphs, bounds) = lay(size);
    }
    let Some(b) = bounds else { return px };
    let (dx, dy) = (w as f32 / 2.0 - (b.min.x + b.max.x) / 2.0, h as f32 / 2.0 - (b.min.y + b.max.y) / 2.0);
    for mut g in glyphs {
        g.position = point(g.position.x + dx, g.position.y + dy);
        let Some(o) = font.outline_glyph(g) else { continue };
        let ob = o.px_bounds();
        o.draw(|gx, gy, cov| {
            let (x, y) = (ob.min.x as i32 + gx as i32, ob.min.y as i32 + gy as i32);
            if x < 0 || y < 0 || x as usize >= w || y as usize >= h || cov <= 0.0 {
                return;
            }
            let i = (y as usize * w + x as usize) * 4;
            let c = cov.min(1.0);
            for j in 0..3 {
                px[i + j] = (px[i + j] as f32 * (1.0 - c) + 255.0 * c).round() as u8;
            }
            px[i + 3] = px[i + 3].max((c * 255.0).round() as u8);
        });
    }
    px
}

#[cfg(test)]
mod tests {
    use pyr_engine::state::{AppState, ServerView};
    use pyr_proto::control::{Channel, ChannelKind, Dm};

    use super::*;

    #[test]
    fn the_badge_counts_to_nine_then_says_nine_plus() {
        assert_eq!((badge_label(1), badge_label(9), badge_label(10), badge_label(250)), ("1".into(), "9".into(), "9+".into(), "9+".into()));
    }

    /// The badge is a red disc with the number on it in white, in the middle.
    #[test]
    fn the_badge_is_red_with_a_white_number_in_the_middle() {
        for (size, label) in [(16, "3"), (24, "9+"), (32, "7")] {
            let px = badge_pixels(size, size, label);
            let at = |x: usize, y: usize| {
                let i = (y * size + x) * 4;
                (px[i + 2], px[i + 1], px[i], px[i + 3])
            };
            if let Some(dir) = std::env::var_os("PYR_SAVE_BADGE") {
                let rgba: Vec<u8> = px.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
                let img = image::RgbaImage::from_raw(size as u32, size as u32, rgba).unwrap();
                let big = image::imageops::resize(&img, size as u32 * 8, size as u32 * 8, image::imageops::FilterType::Nearest);
                big.save(std::path::Path::new(&dir).join(format!("badge-{size}-{}.png", label.replace('+', "plus")))).unwrap();
            }
            let white = (0..size * size).filter(|i| px[i * 4] > 200 && px[i * 4 + 1] > 200 && px[i * 4 + 2] > 200 && px[i * 4 + 3] > 200).count();
            let red = (0..size * size).filter(|i| px[i * 4 + 2] > 200 && px[i * 4 + 1] < 110 && px[i * 4 + 3] > 200).count();
            assert!(white > size * size / 30, "{label} at {size}: {white} white pixels");
            // (Blue, Dec 24: "discords doesn't have a black outline around the red circle".) Nothing on it is dark, out to
            // the smoothed edge, and the red goes right to the sides.
            let dark = px.chunks(4).filter(|p| p[3] > 0 && p[2] < 230).count();
            assert_eq!(dark, 0, "{label} at {size}: {dark} dark pixels");
            for (x, y) in [(0, size / 2), (size - 1, size / 2), (size / 2, 0), (size / 2, size - 1)] {
                assert!(at(x, y).3 > 200 && at(x, y).1 < 120, "{label} at {size}: red to the side at {x}, {y}: {:?}", at(x, y));
            }
            assert!(red > size * size / 4, "{label} at {size}: {red} red pixels");
            assert_eq!(at(0, 0).3, 0, "the corners are see-through");
            // The number sits in the middle: it reaches as far left of centre as right (by its
            // ends: "9+" has more of itself in its 9).
            let xs: Vec<f32> = (0..size * size).filter(|i| px[i * 4] > 200 && px[i * 4 + 2] > 200 && px[i * 4 + 3] > 200).map(|i| (i % size) as f32).collect();
            let (lo, hi) = (xs.iter().cloned().fold(f32::MAX, f32::min), xs.iter().cloned().fold(0.0, f32::max));
            assert!(((lo + hi) / 2.0 - (size as f32 - 1.0) / 2.0).abs() <= 1.5, "{label} at {size}: from {lo} to {hi}");
        }
    }

    /// Pointed at on the taskbar, or in Alt+Tab, Pyr says where to go: as many places as there's room for, the ones that are to me first, and nobody's name while I'm streaming.
    #[test]
    fn the_title_says_where() {
        let of = |places: &[&str], pings: u32| Unread { places: places.iter().map(|p| p.to_string()).collect(), pings };
        assert_eq!(of(&["The Tavern"], 0).title("Pyr", false), "New in The Tavern · Pyr");
        assert_eq!(of(&["#general", "The Tavern"], 0).title("Pyr", false), "New in general and The Tavern · Pyr");
        assert_eq!(of(&["#general", "#a", "#b"], 0).title("Pyr", false), "New in general and 2 more · Pyr");
        assert_eq!(of(&["Mara"], 2).title("Pyr", false), "(2) Mara · Pyr");
        assert_eq!(of(&["Mara", "#general"], 5000).title("Pyr", false), "(999) Mara and general · Pyr");
        assert_eq!((of(&["Mara"], 2).title("Pyr", true).as_str(), of(&["#general"], 0).title("Pyr", true).as_str()), ("(2) Pyr", "• Pyr"));
        assert_eq!(of(&[], 0).title("Pyr", true), "Pyr");
        assert!(of(&["🔥".repeat(100).as_str()], 0).title("Pyr", false).chars().count() < 60);
        // (His own: a voice channel's chat, with an emoji before its name; and one that mentions me goes before one that's only got something new.)
        let mut st = state();
        let s = &mut st.servers[0];
        s.channels.push(Channel { id: 4, kind: ChannelKind::Voice, name: "🍻 The Tavern".into(), ..Default::default() });
        s.unread.insert(4);
        assert_eq!(Unread::of(&st).title("Pyr", false), "New in The Tavern · Pyr");
        assert_eq!(Unread::of(&st).tooltip("Pyr"), "Pyr\nUnread: The Tavern");
        st.servers[0].unread.insert(1);
        st.servers[0].mentions.insert(4, 1);
        assert_eq!(Unread::of(&st).places, ["The Tavern", "#general"]);
        assert_eq!((plain("🍻 The Tavern"), plain("🍻"), plain("general")), ("The Tavern", "🍻", "general"));
    }

    /// (0.17.2) The number on the home button is of those whose pictures are under it: not of a conversation I've muted.
    #[test]
    fn as_many_as_theres_somebody_for() {
        use crate::compact::{waiting, waiting_count};
        let mut st = state();
        st.servers[0].dms.push(Dm { id: 10, with: "mara".into(), last_message: Some(51), last_from: None });
        st.servers[0].mentions.extend([(9, 2), (10, 3), (1, 7)]);
        assert_eq!((waiting(&st).len(), waiting_count(&st)), (2, 5));
        st.muted_channels.insert(("k".into(), 10));
        assert_eq!((waiting(&st).len(), waiting_count(&st)), (1, 2));
    }

    fn channel(id: i64, name: &str) -> Channel {
        Channel { id, kind: ChannelKind::Text, name: name.into(), ..Default::default() }
    }

    fn state() -> AppState {
        let mut s = ServerView::new("k".into(), "Brethren".into(), String::new());
        s.channels = vec![channel(1, "general"), channel(2, "off-topic"), channel(3, "quiet")];
        s.dms = vec![Dm { id: 9, with: "seth".into(), last_message: Some(50), last_from: None }];
        let mut st = AppState::default();
        st.servers.push(s);
        st
    }

    #[test]
    fn nothing_unread() {
        let u = Unread::of(&state());
        assert!(!u.any());
        assert_eq!(u.title("Pyr", false), "Pyr");
        assert_eq!(u.tooltip("Pyr"), "Pyr");
    }

    #[test]
    fn direct_messages_first_then_channels() {
        let mut st = state();
        let s = &mut st.servers[0];
        s.unread.extend([2, 9, 1]);
        s.mentions.insert(9, 2);
        s.mentions.insert(1, 1);
        let u = Unread::of(&st);
        // (Seth isn't in the member list here, so he goes by his id.)
        let seth = st.servers[0].member_name("seth");
        assert_eq!(u.places, [seth.as_str(), "#general", "#off-topic"]);
        assert_eq!(u.pings, 3);
        assert_eq!(u.title("Pyr", false), format!("(3) {seth} and 2 more · Pyr"));
        assert_eq!(u.tooltip("Pyr"), format!("Pyr\nUnread: {seth}, #general, #off-topic"));
    }

    #[test]
    fn groups_count_like_direct_messages() {
        let mut st = state();
        st.my_uid = "me".into();
        let s = &mut st.servers[0];
        s.groups.push(pyr_proto::control::Group {
            id: 12,
            members: vec!["me".into(), "seth".into(), "abel".into()],
            name: "Raid night".into(),
            owner: "me".into(),
            last_message: Some(60),
            last_from: None,
        });
        s.unread.extend([12, 2]);
        s.mentions.insert(12, 2);
        let u = Unread::of(&st);
        assert_eq!(u.places, ["Raid night", "#off-topic"]);
        assert_eq!(u.pings, 2);
        st.muted_channels.insert(("k".into(), 12));
        assert_eq!(Unread::of(&st).places, ["#off-topic"], "a muted group doesn't count");
    }

    #[test]
    fn plain_unread_gets_a_dot_and_muted_or_blocked_dont_count() {
        let mut st = state();
        st.servers[0].unread.extend([2, 9]);
        st.servers[0].mentions.insert(9, 1);
        st.muted_channels.insert(("k".into(), 9));
        let u = Unread::of(&st);
        assert_eq!(u.places, ["#off-topic"]);
        assert_eq!(u.title("Pyr", false), "New in off-topic · Pyr");
        st.muted_channels.clear();
        st.blocked.insert("seth".into());
        assert_eq!(Unread::of(&st).places, ["#off-topic"]);
    }

    /// What's unread and isn't to me is a speech bubble on embers, at every size Windows asks for: no rim round it and nothing dark on it, out to the sides as the red one
    /// is, white enough in the middle to be seen, and with nothing of the red one's color.
    #[test]
    fn whats_unread_is_a_bubble_on_embers() {
        for size in [16usize, 20, 24, 28, 32, 40, 48] {
            let px = news_pixels(size, size);
            let at = |x: usize, y: usize| {
                let i = (y * size + x) * 4;
                (px[i + 2], px[i + 1], px[i], px[i + 3])
            };
            if let Some(dir) = std::env::var_os("PYR_SAVE_BADGE") {
                let rgba: Vec<u8> = px.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
                image::RgbaImage::from_raw(size as u32, size as u32, rgba).unwrap().save(std::path::Path::new(&dir).join(format!("news-{size}.png"))).unwrap();
            }
            assert_eq!(px.chunks(4).filter(|p| p[3] > 0 && p[2] < 215).count(), 0, "{size}: something dark");
            for (x, y) in [(0, size / 2), (size - 1, size / 2), (size / 2, 0), (size / 2, size - 1)] {
                let p = at(x, y);
                assert!(p.3 > 200 && p.0 > 230 && p.1 > 70 && p.1 < 180 && p.2 < 80, "{size}: embers to the side at {x}, {y}: {p:?}");
            }
            assert_eq!((at(0, 0).3, at(size - 1, 0).3, at(0, size - 1).3), (0, 0, 0), "the corners are see-through");
            let white = px.chunks(4).filter(|p| p[0] > 225 && p[1] > 225 && p[2] > 225 && p[3] == 255).count() as f32 / (size * size) as f32;
            assert!((0.10..0.30).contains(&white), "{size}: {white} of it white");
            // (Three dots in the bubble, once they can be told apart.)
            if size >= 24 {
                let row: Vec<bool> = (0..size).map(|x| at(x, (0.465 * size as f32) as usize).2 > 200).collect();
                let whites = row.windows(2).filter(|w| !w[0] && w[1]).count();
                assert_eq!(whites, 4, "{size}: {row:?}");
            }
        }
    }

    #[test]
    fn badge_dots_cover_the_corner_and_leave_the_rest() {
        let (w, h) = (16usize, 16usize);
        let mut px = vec![0u8; w * h * 4];
        // An opaque grey icon, then a red badge bottom right.
        for p in px.chunks_mut(4) {
            p.copy_from_slice(&[0x40, 0x40, 0x40, 0xff]);
        }
        paint_dot(&mut px, w, h, (12.0, 12.0), 3.0, 1.0, RED);
        let at = |x: usize, y: usize| -> [u8; 4] { px[(y * w + x) * 4..(y * w + x) * 4 + 4].try_into().unwrap() };
        assert_eq!(at(12, 12), [RED[2], RED[1], RED[0], 0xff], "the middle is the badge's color (BGRA)");
        assert_eq!(at(2, 2), [0x40, 0x40, 0x40, 0xff], "far from it nothing changes");
        let ring = at(12, 8); // 3.5 px from the centre: on the ring
        assert!(ring[0] < 0x40 && ring[3] == 0xff, "the ring is dark: {ring:?}");

        // On a see-through corner the badge brings its own opacity.
        let mut clear = vec![0u8; w * h * 4];
        paint_dot(&mut clear, w, h, (8.0, 8.0), 5.5, 1.0, LIGHT);
        assert_eq!(clear[(8 * w + 8) * 4 + 3], 0xff);
        assert_eq!(clear[3], 0, "corners stay see-through");
    }

    /// The red dot on the icon by the clock has no dark ring either.
    #[test]
    fn the_red_dot_by_the_clock_has_no_outline() {
        for size in [16usize, 20, 24, 32] {
            let mut px = [0x20u8, 0x90, 0xff, 0xff].repeat(size * size);
            corner_dot(&mut px, size, size, true);
            assert!(px.chunks(4).all(|p| p[2] > 230 && p[3] == 0xff), "{size}: something dark");
            let reds = px.chunks(4).filter(|p| p[1] < 0x50).count();
            assert!(reds > size * size / 5, "{size}: {reds} red pixels");
            assert_eq!(px[..4], [0x20, 0x90, 0xff, 0xff], "the icon's as it was away from it");
            // The light one, for what's only unread, keeps its ring: it's as light as a light taskbar.
            let mut px = [0x20u8, 0x90, 0xff, 0xff].repeat(size * size);
            corner_dot(&mut px, size, size, false);
            assert!(px.chunks(4).any(|p| p[3] == 0xff && p[2] < 0x40), "{size}: its ring");
        }
    }

    #[test]
    fn long_lists_are_cut_to_fit() {
        let mut st = state();
        let s = &mut st.servers[0];
        s.channels = (1..=30).map(|i| channel(i, &format!("channel-number-{i}"))).collect();
        s.unread.extend(1..=30);
        let t = Unread::of(&st).tooltip("Pyr");
        assert!(t.chars().count() <= 127, "{} chars: {t}", t.chars().count());
        assert!(t.ends_with("more"), "{t}");
    }
}
