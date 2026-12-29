//! What's unread across all of Pyr, for the places outside the window that show it: the icon
//! by the clock, the taskbar button and the window's title.

use pyr_engine::state::AppState;
use pyr_proto::control::ChannelKind;

/// A channel's name without the emoji it starts with (that has no place in a line of the system's own letters).
pub fn plain(name: &str) -> &str {
    let rest = crate::emoji::split_lead(name).1.trim();
    if rest.is_empty() { name } else { rest }
}

/// Whose something new is. (0.17.3; Blue, of the orange pill with a speech bubble on it and the plain red one under it: "why do we have two different symbols? shouldn't these be
/// consolidated if they both indicate a message is waiting?", and "I like the orange one better as far as it's design, if you could make that one orange or red".) There's one sign for
/// everything that waits to be read, in the window (`trail.rs`), on the taskbar's button and on the icon by the clock, and its color says whose it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum For {
    /// Everybody's who's there: embers.
    All,
    /// Mine: I'm mentioned in it, or it's a direct message, or somebody's sent it to me: red.
    Me,
}

/// Unread conversations, everywhere.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unread {
    /// Where: direct messages by who sent them (and groups by name), then channels, those that mention me first.
    pub places: Vec<String>,
    /// Mentions and direct messages (what the red signs add up to).
    pub pings: u32,
    /// How many other new messages there are (0: that isn't known, as after a long time away).
    pub new: u32,
}

impl Unread {
    /// Muted conversations don't count (unless you're mentioned there), nor do people you
    /// blocked: the same as the dots and badges in the window.
    pub fn of(st: &AppState) -> Unread {
        let several = st.servers.len() > 1;
        let (mut dms, mut channels, mut pings) = (Vec::new(), Vec::new(), 0u32);
        // (Of the channels that don't mention me: how many in each, where it's known.)
        let mut new = Vec::new();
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
                    if mentions == 0 {
                        new.push(s.new_in(id).unwrap_or(0));
                    }
                }
            }
        }
        channels.sort_by_key(|c| c.0);
        dms.extend(channels.into_iter().map(|c| c.1));
        Unread { places: dms, pings, new: together(new) }
    }

    /// What the sign outside the window says: whose what's waiting is, and how many (0: not known). None: there's nothing.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn sign(&self) -> Option<(For, u32)> {
        if self.pings > 0 { Some((For::Me, self.pings)) } else { self.any().then_some((For::All, self.new)) }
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

/// All of them together: 0, that isn't known, if it isn't of one of them.
pub fn together(all: impl IntoIterator<Item = u32>) -> u32 {
    let mut all = all.into_iter().peekable();
    if all.peek().is_none() { 0 } else { all.try_fold(0u32, |sum, n| (n > 0).then(|| sum.saturating_add(n))).unwrap_or(0) }
}

/// The sign's own colors, from its top down: the disc's beside a number, with the three dots in its bubble; and those of the bubble a white number stands in, deeper, for it to be read from.
struct Inks {
    top: [f32; 3],
    foot: [f32; 3],
    dots: [f32; 3],
    bubble: [[f32; 3]; 2],
}

impl For {
    fn inks(self) -> Inks {
        match self {
            For::All => Inks { top: [255.0, 170.0, 64.0], foot: [238.0, 76.0, 26.0], dots: [226.0, 84.0, 28.0], bubble: [[252.0, 138.0, 30.0], [234.0, 78.0, 16.0]] },
            For::Me => Inks { top: [255.0, 100.0, 98.0], foot: [208.0, 18.0, 44.0], dots: [214.0, 28.0, 50.0], bubble: [[242.0, 58.0, 64.0], [208.0, 18.0, 42.0]] },
        }
    }
}

/// The mark that something's waiting to be read, for Pyr's own lists, where the number's beside it: `n` pixels across, BGRA with straight alpha, top row first. A disc across all of it with no
/// outline (Blue, Dec 24: "discords doesn't have a black outline around the red circle"), and on it a speech bubble with three dots.
pub fn mark_pixels(n: usize, whose: For) -> Vec<u8> {
    // (Each pixel by 8 x 8 places in it: at 16 pixels across there's no room for a rough edge.)
    const N: usize = 8;
    let ink = whose.inks();
    // The bubble: its middle, how wide and high it is about that, and its tail's three corners.
    let (mid, half, tail) = ((0.5, 0.465), (0.30, 0.215), [(0.296, 0.551), (0.488, 0.637), (0.272, 0.809)]);
    let round = half.1 * 0.92;
    let bubble = |x: f32, y: f32| {
        let (dx, dy): (f32, f32) = (((x - mid.0).abs() - half.0 + round).max(0.0), ((y - mid.1).abs() - half.1 + round).max(0.0));
        dx * dx + dy * dy <= round * round || from_corners((x, y), &tail) <= 0.0
    };
    // (Three dots in it, where there's room for them to be seen.)
    let dot = |x: f32, y: f32| n >= 20 && [-1.0f32, 0.0, 1.0].iter().any(|k| (x - mid.0 - k * 0.155).powi(2) + (y - mid.1).powi(2) <= 0.054f32.powi(2));
    let mut px = vec![0u8; n * n * 4];
    for (at, out) in px.chunks_mut(4).enumerate() {
        let (mut on, mut sum) = (0u32, [0.0f32; 3]);
        for k in 0..N * N {
            let of = |pixel: usize, k: usize| (pixel as f32 + (k as f32 + 0.5) / N as f32) / n as f32;
            let (x, y) = (of(at % n, k % N), of(at / n, k / N));
            if (x - 0.5).powi(2) + (y - 0.5).powi(2) > 0.25 {
                continue;
            }
            on += 1;
            let c = if dot(x, y) { ink.dots } else if bubble(x, y) { [255.0; 3] } else { between(ink.top, ink.foot, y) };
            (0..3).for_each(|i| sum[i] += c[i]);
        }
        if on > 0 {
            (0..3).for_each(|c| out[2 - c] = (sum[c] / on as f32).round() as u8);
            out[3] = (on as f32 / (N * N) as f32 * 255.0).round() as u8;
        }
    }
    px
}

fn between(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// How far a place is from a shape with those corners: less than nothing inside it.
fn from_corners(p: (f32, f32), corners: &[(f32, f32)]) -> f32 {
    let (mut near, mut inside) = (f32::MAX, false);
    for (i, a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        let (e, v) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
        let k = ((v.0 * e.0 + v.1 * e.1) / (e.0 * e.0 + e.1 * e.1)).clamp(0.0, 1.0);
        near = near.min((v.0 - e.0 * k).hypot(v.1 - e.1 * k));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < e.0 * v.1 / e.1 + a.0 {
            inside = !inside;
        }
    }
    if inside { -near } else { near }
}

/// Where the body of the bubble `n` pixels across ends: on a whole pixel, so it's sharp there.
fn foot(n: usize) -> usize {
    (n as f32 * 0.8).round() as usize
}

/// How far a place is from that bubble, in pixels: its body, wider than it's high and well rounded, and its tail, which goes down to the campfire it's over.
fn from_bubble(x: f32, y: f32, n: usize) -> f32 {
    let (w, h) = (n as f32, foot(n) as f32);
    let r = w * 0.315;
    let (dx, dy) = ((x - w / 2.0).abs() - w / 2.0 + r, (y - h / 2.0).abs() - h / 2.0 + r);
    let body = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
    body.min(from_corners((x, y), &[(w * 0.205, w * 0.62), (w * 0.56, h - w * 0.02), (w * 0.205, w)]))
}

/// The sign where there's no room for a number beside it: on the taskbar's button and on the icon by the clock. The speech bubble itself, `n` pixels across, all of its color, and what it
/// `says` in it in white; or three dots, when it's not known how many are waiting. (It was the disc with a white bubble in it, and in that the number. Blue, Dec 27: "these look like pool
/// balls like an 8 ball".)
pub fn bubble_pixels(n: usize, whose: For, says: &str) -> Vec<u8> {
    let [top, end] = whose.inks().bubble;
    let mut px = vec![0u8; n * n * 4];
    let place = |at: usize| (at as f32 % n as f32 + 0.5, (at / n) as f32 + 0.5);
    for (at, out) in px.chunks_mut(4).enumerate() {
        let (x, y) = place(at);
        let on = (0.5 - from_bubble(x, y, n)).clamp(0.0, 1.0);
        if on > 0.0 {
            let c = between(top, end, y / n as f32);
            (0..3).for_each(|i| out[2 - i] = c[i].round() as u8);
            out[3] = (on * 255.0).round() as u8;
        }
    }
    let foot = foot(n);
    if says.is_empty() {
        // (Three dots, where they can be told apart.)
        let (r, apart, mid) = ((n as f32 * 0.07).max(1.0), n as f32 * 0.235, foot as f32 / 2.0);
        for (at, out) in px.chunks_mut(4).enumerate().filter(|_| n >= 12) {
            let (x, y) = place(at);
            let on = [-1.0f32, 0.0, 1.0].iter().map(|k| r + 0.5 - (x - n as f32 / 2.0 - k * apart).hypot(y - mid)).fold(0.0, f32::max).min(1.0);
            (0..3).for_each(|i| out[i] = (out[i] as f32 + (255.0 - out[i] as f32) * on).round() as u8);
        }
    } else {
        // (As high as it may be with as much over it as under it, both of them whole pixels.)
        let high = (4..=foot).filter(|h| (foot - h) % 2 == 0).min_by_key(|h| ((*h as f32 - n as f32 * 0.545).abs() * 100.0) as i32).unwrap_or(foot);
        write(&mut px, n, n, says, foot as f32 / 2.0, n as f32 * 0.80, high as f32, [255.0; 3]);
    }
    px
}

/// Writes `says` across the middle of BGRA pixels, about `mid`, in Pyr's own letters: `high` pixels high (a whole number of them, and it stands on a whole one, so it's sharp), or less
/// where it'd be wider than `most`.
fn write(px: &mut [u8], w: usize, h: usize, says: &str, mid: f32, most: f32, high: f32, ink: [f32; 3]) {
    use ab_glyph::{Font, FontRef, Glyph, PxScale, ScaleFont, point};
    let Ok(font) = FontRef::try_from_slice(include_bytes!("../assets/fonts/Inter-SemiBold.otf")) else { return };
    // (A digit is six tenths as high as these letters are said to be.)
    const DIGIT: f32 = 0.601;
    // The glyphs on one line, and from where to where they really are.
    let lay = |high: f32| -> (Vec<Glyph>, f32, f32) {
        let sf = font.as_scaled(PxScale::from(high / DIGIT));
        let (mut x, mut all, mut ends) = (0.0, Vec::new(), (f32::MAX, f32::MIN));
        for c in says.chars() {
            let mut g = sf.scaled_glyph(c);
            g.position = point(x, 0.0);
            x += sf.h_advance(g.id);
            // (To a sixteenth of a pixel.)
            let mut big = g.clone();
            big.scale = PxScale::from(high / DIGIT * 16.0);
            big.position = point(g.position.x * 16.0, 0.0);
            if let Some(o) = font.outline_glyph(big) {
                let b = o.px_bounds();
                ends = (ends.0.min(b.min.x / 16.0), ends.1.max(b.max.x / 16.0));
            }
            all.push(g);
        }
        (all, ends.0, ends.1)
    };
    let mut high = high;
    let (mut all, mut from, mut to) = lay(high);
    while to - from > most && high > 4.0 {
        high -= 0.5;
        (all, from, to) = lay(high);
    }
    let foot = (mid + high / 2.0).round();
    let along = w as f32 / 2.0 - (from + to) / 2.0;
    for mut g in all {
        g.position = point(g.position.x + along, foot);
        let Some(o) = font.outline_glyph(g) else { continue };
        let at = o.px_bounds();
        o.draw(|gx, gy, cov| {
            let (x, y) = (at.min.x as i32 + gx as i32, at.min.y as i32 + gy as i32);
            if x < 0 || y < 0 || x as usize >= w || y as usize >= h || cov <= 0.0 {
                return;
            }
            let (i, c) = ((y as usize * w + x as usize) * 4, cov.min(1.0));
            (0..3).for_each(|j| px[i + 2 - j] = (px[i + 2 - j] as f32 * (1.0 - c) + ink[j] * c).round() as u8);
        });
    }
}

/// What the taskbar's says: the number up to nine, then 9+. (0, how many isn't known: nothing, and it has its dots.)
#[cfg_attr(not(windows), allow(dead_code))]
pub fn label(n: u32) -> String {
    match n {
        0 => String::new(),
        1..=9 => n.to_string(),
        _ => "9+".into(),
    }
}

/// The sign on the icon by the clock, on the icon's own pixels (BGRA, straight alpha): the bubble that's on the taskbar's button, with no number, and as it's there, over the upper right
/// corner with its tail to the campfire. (In the lower one it lay over the fire and pointed away from it.) A gap is cut out of the icon round it: the icon's a flame, and it's the color of
/// that itself. (Till 0.17.2 there was a white dot with a dark rim for what isn't to me, and a red one for what is.)
#[cfg_attr(not(windows), allow(dead_code))]
pub fn corner_mark(px: &mut [u8], w: usize, h: usize, whose: For) {
    let d = ((w as f32 * 0.6).round() as usize).clamp(4, w.min(h));
    let gap = w as f32 / 16.0;
    let mark = bubble_pixels(d, whose, "");
    for y in 0..h {
        for x in 0..w {
            let to = (y * w + x) * 4;
            let far = from_bubble((x + d) as f32 - w as f32 + 0.5, y as f32 + 0.5, d);
            px[to + 3] = (px[to + 3] as f32 * (far - gap + 0.5).clamp(0.0, 1.0)).round() as u8;
            // (Under it there's nothing left of the icon.)
            if x + d >= w && y < d {
                let from = (y * d + x + d - w) * 4;
                if mark[from + 3] > 0 {
                    px[to..to + 4].copy_from_slice(&mark[from..from + 4]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use pyr_engine::state::{AppState, ServerView};
    use pyr_proto::control::{Channel, ChannelKind, Dm};

    use super::*;

    #[test]
    fn the_sign_counts_to_nine_then_says_nine_plus() {
        assert_eq!([0, 1, 9, 10, 250].map(label), ["", "1", "9", "9+", "9+"]);
    }

    /// What's to me is what the sign's of, if anything is; else how many there are, as far as that's known of all of them.
    #[test]
    fn whose_it_is_and_how_many() {
        let mut st = state();
        assert_eq!(Unread::of(&st).sign(), None);
        // (Two new in #general, and in #off-topic it's not known how many.)
        let s = &mut st.servers[0];
        for (c, id) in [(1, 11), (1, 12)] {
            s.unread.insert(c);
            s.fresh.entry(c).or_default().ids.insert(id);
        }
        assert_eq!(Unread::of(&st).sign(), Some((For::All, 2)));
        st.servers[0].unread.insert(2);
        assert_eq!(Unread::of(&st).sign(), Some((For::All, 0)));
        st.servers[0].mentions.insert(2, 3);
        assert_eq!(Unread::of(&st).sign(), Some((For::Me, 3)));
        assert_eq!((together([]), together([4]), together([4, 5]), together([4, 0, 5])), (0, 4, 9, 0));
    }

    /// Pixels as red, green, blue and how much of each is there. (`PYR_SAVE_BADGE`: a folder to put them in as a picture.)
    fn seen(name: &str, size: usize, whose: For, px: Vec<u8>) -> Vec<[u8; 4]> {
        let px: Vec<[u8; 4]> = px.chunks(4).map(|p| [p[2], p[1], p[0], p[3]]).collect();
        if let Some(dir) = std::env::var_os("PYR_SAVE_BADGE") {
            let name = format!("{whose:?}-{size}-{}.png", name.replace('+', "plus"));
            image::RgbaImage::from_raw(size as u32, size as u32, px.concat()).unwrap().save(std::path::Path::new(&dir).join(name)).unwrap();
        }
        px
    }

    /// The mark in Pyr's own lists, and the bubble on the taskbar.
    fn mark(size: usize, whose: For) -> Vec<[u8; 4]> {
        seen("mark", size, whose, mark_pixels(size, whose))
    }

    fn bubble(size: usize, whose: For, says: &str) -> Vec<[u8; 4]> {
        seen(if says.is_empty() { "dots" } else { says }, size, whose, bubble_pixels(size, whose, says))
    }

    const SIZES: [usize; 7] = [16, 20, 24, 28, 32, 40, 48];

    fn bright(p: &[u8; 4]) -> f32 {
        p[0] as f32 * 0.30 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11
    }

    /// (Blue: "why do we have two different symbols?") It's one sign, whosever it is: the same shape to the pixel, white in the same places, and only its color's another. The two are told
    /// apart by how bright they are too, by whoever doesn't see red from green.
    #[test]
    fn its_one_sign_in_two_colors() {
        for size in SIZES {
            let both = |whose| [mark(size, whose), bubble(size, whose, ""), bubble(size, whose, "3"), bubble(size, whose, "9+")];
            for (n, (all, me)) in both(For::All).iter().zip(&both(For::Me)).enumerate() {
                assert!(all.iter().zip(me).all(|(a, b)| a[3] == b[3]), "{n} at {size}: not the same shape");
                // (White in one of them is white in the other, or a shade off it at the edge of a digit.)
                let least = |p: &[u8; 4]| p[..3].iter().copied().min().unwrap_or(0);
                assert!(all.iter().zip(me).all(|(a, b)| least(a).max(least(b)) < 254 || least(a).min(least(b)) > 240), "{n} at {size}: not white in the same places");
                let of = |px: &[[u8; 4]]| {
                    let color: Vec<f32> = px.iter().filter(|p| p[3] == 255 && p[2] < 120).map(bright).collect();
                    color.iter().sum::<f32>() / color.len() as f32
                };
                assert!(of(all) > of(me) + 25.0, "{n} at {size}: {} and {}", of(all), of(me));
            }
        }
        let (a, b) = (For::All.color(), For::Me.color());
        assert!(a.g() > b.g() + 40 && a.r() > 230 && b.r() > 230, "{a:?} and {b:?}");
    }

    /// In the lists it's a speech bubble on a disc of its color, at every size it's asked for: no rim round it and nothing dark at its edge, out to the sides, its corners see-through, and
    /// enough white in the middle to be seen.
    #[test]
    fn in_the_lists_its_a_bubble_on_a_disc() {
        for size in SIZES {
            for whose in [For::All, For::Me] {
                let px = mark(size, whose);
                let at = |x: usize, y: usize| px[y * size + x];
                assert_eq!(px.iter().filter(|p| p[3] > 0 && p[0] < 200).count(), 0, "{whose:?} at {size}: something dark");
                for (x, y) in [(0, size / 2), (size - 1, size / 2), (size / 2, 0), (size / 2, size - 1)] {
                    let p = at(x, y);
                    assert!(p[3] > 200 && p[0] >= 205 && p[1] < 180 && p[2] < 110, "{whose:?} at {size}: its color to the side at {x}, {y}: {p:?}");
                }
                assert_eq!((at(0, 0)[3], at(size - 1, 0)[3], at(0, size - 1)[3]), (0, 0, 0), "the corners are see-through");
                let white = px.iter().filter(|p| p[..3].iter().all(|c| *c > 225) && p[3] == 255).count() as f32 / (size * size) as f32;
                assert!((0.10..0.30).contains(&white), "{whose:?} at {size}: {white} of it white");
                // (Three dots in the bubble, once they can be told apart.)
                if size >= 24 {
                    let row: Vec<bool> = (0..size).map(|x| at(x, (0.465 * size as f32) as usize)[2] > 200).collect();
                    assert_eq!(row.windows(2).filter(|w| !w[0] && w[1]).count(), 4, "{whose:?} at {size}: {row:?}");
                }
            }
        }
    }

    /// (Blue, of a white spot with a number in it on a colored disc: "these look like pool balls like an 8 ball".) On the taskbar the sign's the bubble itself: wider than it's high, all of its
    /// color, no white on it but what's written, and nothing dark. And its tail points at the campfire ("the red speech bubble should point toward Pyr logo"): Windows puts the sign over the
    /// icon's upper right corner, so that's under it at the left, and there's nothing at the right.
    #[test]
    fn on_the_taskbar_its_a_bubble_and_no_ball() {
        for size in SIZES {
            for whose in [For::All, For::Me] {
                let px = bubble(size, whose, " ");
                let at = |x: f32, y: f32| px[(y * size as f32) as usize * size + (x * size as f32) as usize];
                assert_eq!(px.iter().filter(|p| p[3] > 0 && (p[0] < 200 || p[1] > 150 || p[2] > 80)).count(), 0, "{whose:?} at {size}: something that isn't its color");
                // How far down it goes at each place along it: the body at the right and in the middle, the tail at the left.
                let down = |x: f32| (0..size).filter(|y| px[y * size + (x * size as f32) as usize][3] > 127).max().unwrap_or(0) + 1;
                assert_eq!((down(0.65), down(0.75)), (foot(size), foot(size)), "{whose:?} at {size}: its foot");
                assert!(down(0.24) as f32 >= size as f32 * 0.93, "{whose:?} at {size}: its tail ends at {}", down(0.24));
                assert_eq!((at(0.02, 0.95)[3], at(0.80, 0.95)[3], at(0.0, 0.0)[3], at(0.99, 0.0)[3]), (0, 0, 0, 0), "{whose:?} at {size}: beside its tail, and its corners");
                // Where its tail ends is over the icon, as Windows lays the two: 24 dots of sign on 36 of icon, 21 from its left and 9 above it.
                let tip = (0..size * size).filter(|i| px[*i][3] > 127).max().map(|i| (i % size, i / size)).unwrap();
                let (x, y) = (21.0 + tip.0 as f32 / size as f32 * 24.0, tip.1 as f32 / size as f32 * 24.0 - 9.0);
                assert!((18.0..30.0).contains(&x) && (10.0..18.0).contains(&y), "{whose:?} at {size}: its tail ends at {x}, {y} of the icon");
                // Out to both sides and to the top, so it's as big as it can be.
                assert!(at(0.0, 0.4)[3] == 255 && at(0.99, 0.4)[3] == 255 && at(0.5, 0.0)[3] == 255, "{whose:?} at {size}: its sides");
                // How many isn't known: three dots, white, as far from its left side as from its right.
                let dots = bubble(size, whose, "");
                let row: Vec<u8> = (0..size).map(|x| dots[foot(size) / 2 * size + x][2]).collect();
                assert_eq!(row.windows(2).filter(|w| w[0] <= 150 && w[1] > 150).count(), 3, "{whose:?} at {size}: {row:?}");
                assert!(row.iter().zip(row.iter().rev()).all(|(a, b)| a.abs_diff(*b) < 40), "{whose:?} at {size}: {row:?}");
            }
        }
    }

    /// The number's in the middle of the bubble's body: white on its color, whole inside it, as much over it as under it, and as high as a digit can be read from.
    #[test]
    fn the_number_is_in_the_bubble() {
        for size in SIZES {
            for whose in [For::All, For::Me] {
                for says in ["1", "3", "7", "8", "9+"] {
                    let (px, blank) = (bubble(size, whose, says), bubble(size, whose, " "));
                    let ink: Vec<(usize, usize)> = (0..size * size).filter(|i| px[*i][2] > 150).map(|i| (i % size, i / size)).collect();
                    let (x0, x1) = (ink.iter().map(|p| p.0).min().unwrap(), ink.iter().map(|p| p.0).max().unwrap());
                    let (y0, y1) = (ink.iter().map(|p| p.1).min().unwrap(), ink.iter().map(|p| p.1).max().unwrap());
                    let high = (y1 + 1 - y0) as f32 / size as f32;
                    assert!(says == "9+" && high >= 0.33 || (0.45..0.60).contains(&high), "{says} at {size}: {high} of it high");
                    assert!(((x0 + x1) as f32 / 2.0 - (size as f32 - 1.0) / 2.0).abs() <= 1.0, "{says} at {size}: from {x0} to {x1}");
                    assert!(y0.abs_diff(foot(size) - 1 - y1) <= 1, "{says} at {size}: from {y0} to {y1} of {}", foot(size));
                    // Nothing of it hangs out of the bubble: where that isn't whole nothing's changed.
                    let out = (0..size * size).filter(|i| blank[*i][3] < 255 && px[*i] != blank[*i]).count();
                    assert_eq!(out, 0, "{says} at {size}: {out} pixels of it off the bubble");
                    // It can be read: white, and well brighter than what it's on.
                    let on = ink.iter().map(|p| bright(&blank[p.1 * size + p.0])).fold(0.0, f32::max);
                    assert!(ink.iter().any(|p| bright(&px[p.1 * size + p.0]) > 245.0) && on < 165.0, "{says} at {size}: on {on}");
                }
            }
        }
    }

    /// Pointed at on the taskbar, or in Alt+Tab, Pyr says where to go: as many places as there's room for, the ones that are to me first, and nobody's name while I'm streaming.
    #[test]
    fn the_title_says_where() {
        let of = |places: &[&str], pings: u32| Unread { places: places.iter().map(|p| p.to_string()).collect(), pings, new: 0 };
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

    /// On the icon by the clock it's in the upper right corner, with a gap cut out of the icon round it, and no outline; the rest of the icon's as it was, and most of the fire's to be seen.
    #[test]
    fn the_sign_by_the_clock_is_cut_out_of_the_icon() {
        for size in [16usize, 20, 24, 32] {
            for whose in [For::All, For::Me] {
                let icon = [0x20u8, 0x90, 0xff, 0xff].repeat(size * size);
                let mut px = icon.clone();
                corner_mark(&mut px, size, size, whose);
                seen("clock", size, whose, px.clone());
                let d = (size as f32 * 0.6).round() as usize;
                let sign = bubble_pixels(d, whose, "");
                let at = |x: usize, y: usize| &px[(y * size + x) * 4..(y * size + x) * 4 + 4];
                let (mx, my) = (d - d / 2, foot(d) / 2);
                assert_eq!(at(size - d + mx, my), &sign[(my * d + mx) * 4..][..4], "{size}: the sign, in the corner");
                let under = size * 4 * (d + size / 8 + 1);
                assert_eq!(px[under..], icon[under..], "{size}: the icon's as it was under it");
                // From the icon's left edge to the sign, half way up that: the icon, nothing at all, the sign.
                let row: Vec<u8> = (0..size).map(|x| at(x, my)[3]).collect();
                let gap = row.iter().position(|a| *a < 40).unwrap_or_else(|| panic!("{size}: no gap: {row:?}"));
                assert!(row[..gap.saturating_sub(1)].iter().all(|a| *a == 255) && row[gap..].iter().skip_while(|a| **a < 240).all(|a| *a >= 240), "{size}: {row:?}");
                let whole = (0..size * size).filter(|i| px[i * 4..i * 4 + 4] == icon[i * 4..i * 4 + 4]).count() as f32 / (size * size) as f32;
                assert!(whole > 0.55, "{size}: only {whole} of the icon is as it was");
                assert!(px.chunks(4).all(|p| p[3] < 255 || p[2] > 200), "{size}: something dark");
            }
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
