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

/// The sign's own colors: the disc's from its top down, and what's in the bubble (its dots, and a number, which is thinner and so darker).
struct Inks {
    top: [f32; 3],
    foot: [f32; 3],
    dots: [f32; 3],
    number: [f32; 3],
}

impl For {
    fn inks(self) -> Inks {
        match self {
            For::All => Inks { top: [255.0, 170.0, 64.0], foot: [238.0, 76.0, 26.0], dots: [226.0, 84.0, 28.0], number: [188.0, 58.0, 14.0] },
            For::Me => Inks { top: [255.0, 100.0, 98.0], foot: [208.0, 18.0, 44.0], dots: [214.0, 28.0, 50.0], number: [182.0, 12.0, 36.0] },
        }
    }
}

/// The sign that something's waiting to be read, `w` x `h` pixels, BGRA with straight alpha, top row first: a disc across all of it with no outline (Blue, Dec 24: "discords doesn't have
/// a black outline around the red circle"), and a speech bubble on it. In the bubble are three dots, or what it `says`, where there's no room beside it for a number: on the taskbar.
pub fn mark_pixels(w: usize, h: usize, whose: For, says: &str) -> Vec<u8> {
    // (Each pixel by 8 x 8 places in it: at 16 pixels across there's no room for a rough edge.)
    const N: usize = 8;
    let ink = whose.inks();
    // The bubble: its middle, how wide and high it is about that, and its tail's three corners. (Bigger with a number in it, and bigger still where there are few pixels for one.)
    let (mid, half, tail) = match (says.is_empty(), w < 20) {
        (true, _) => ((0.5, 0.465), (0.30, 0.215), [(0.296, 0.551), (0.488, 0.637), (0.272, 0.809)]),
        (false, false) => ((0.5, 0.47), (0.40, 0.315), [(0.24, 0.62), (0.50, 0.76), (0.235, 0.93)]),
        (false, true) => ((0.5, 0.47), (0.425, 0.345), [(0.22, 0.62), (0.50, 0.76), (0.215, 0.95)]),
    };
    let round = half.1 * 0.92;
    let bubble = |x: f32, y: f32| {
        let (dx, dy): (f32, f32) = (((x - mid.0).abs() - half.0 + round).max(0.0), ((y - mid.1).abs() - half.1 + round).max(0.0));
        let side = |i: usize| {
            let (a, b): ((f32, f32), (f32, f32)) = (tail[i], tail[(i + 1) % 3]);
            (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)
        };
        let s = [side(0), side(1), side(2)];
        dx * dx + dy * dy <= round * round || s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
    };
    // (Three dots in it, where there's room for them to be seen.)
    let dots = says.is_empty() && w >= 20;
    let dot = |x: f32, y: f32| dots && [-1.0f32, 0.0, 1.0].iter().any(|k| (x - mid.0 - k * 0.155).powi(2) + (y - mid.1).powi(2) <= 0.054f32.powi(2));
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
                let c = if dot(x, y) { ink.dots } else if bubble(x, y) { [255.0; 3] } else { std::array::from_fn(|i| ink.top[i] + (ink.foot[i] - ink.top[i]) * y) };
                (0..3).for_each(|i| sum[i] += c[i]);
            }
            if on > 0 {
                let i = (py * w + px_) * 4;
                (0..3).for_each(|c| px[i + 2 - c] = (sum[c] / on as f32).round() as u8);
                px[i + 3] = (on as f32 / (N * N) as f32 * 255.0).round() as u8;
            }
        }
    }
    if !says.is_empty() {
        write(&mut px, w, h, says, h as f32 * mid.1, half.0 * 2.0 * 0.80 * w as f32, (h as f32 * if w < 20 { 0.50 } else { 0.46 }).round(), ink.number);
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

/// The sign in the bottom right corner of the icon by the clock, on the icon's own pixels (BGRA, straight alpha). A gap is cut out of the icon round it: the icon's a flame, and it's the
/// color of that itself. (Till 0.17.2 there was a white dot with a dark rim for what isn't to me, and a red one for what is.)
#[cfg_attr(not(windows), allow(dead_code))]
pub fn corner_mark(px: &mut [u8], w: usize, h: usize, whose: For) {
    let d = ((w as f32 * 0.625).round() as usize).clamp(4, w.min(h));
    let (r, gap) = (d as f32 / 2.0, w as f32 / 16.0);
    let (cx, cy) = (w as f32 - r, h as f32 - r);
    for y in 0..h {
        for x in 0..w {
            let far = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let left = 1.0 - (r + gap + 0.5 - far).clamp(0.0, 1.0);
            let a = &mut px[(y * w + x) * 4 + 3];
            *a = (*a as f32 * left).round() as u8;
        }
    }
    let mark = mark_pixels(d, d, whose, "");
    for y in 0..d {
        for x in 0..d {
            let (from, to) = ((y * d + x) * 4, ((y + h - d) * w + x + w - d) * 4);
            // (Under it there's nothing left of the icon.)
            if mark[from + 3] > 0 {
                px[to..to + 4].copy_from_slice(&mark[from..from + 4]);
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

    /// One of the sign's pictures, its pixels as red, green, blue and how much of each is there. (`PYR_SAVE_BADGE`: a folder to put it in.)
    fn picture(size: usize, whose: For, says: &str) -> Vec<[u8; 4]> {
        let px: Vec<[u8; 4]> = mark_pixels(size, size, whose, says).chunks(4).map(|p| [p[2], p[1], p[0], p[3]]).collect();
        if let Some(dir) = std::env::var_os("PYR_SAVE_BADGE") {
            let name = format!("{whose:?}-{size}-{}.png", if says.is_empty() { "dots".into() } else { says.replace('+', "plus") });
            image::RgbaImage::from_raw(size as u32, size as u32, px.concat()).unwrap().save(std::path::Path::new(&dir).join(name)).unwrap();
        }
        px
    }

    const SIZES: [usize; 7] = [16, 20, 24, 28, 32, 40, 48];

    /// (Blue: "why do we have two different symbols?") It's one sign, whosever it is: the same shape to the pixel, white in the same places, and only its color's another. The two are told
    /// apart by how bright they are too, by whoever doesn't see red from green.
    #[test]
    fn its_one_sign_in_two_colors() {
        let seen = |p: &[u8; 4]| p[0] as f32 * 0.30 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11;
        for size in SIZES {
            for says in ["", "3", "9+"] {
                let (all, me) = (picture(size, For::All, says), picture(size, For::Me, says));
                assert!(all.iter().zip(&me).all(|(a, b)| a[3] == b[3]), "{says} at {size}: not the same shape");
                let white = |p: &[u8; 4]| p[..3] == [255; 3];
                assert!(all.iter().zip(&me).all(|(a, b)| white(a) == white(b)), "{says} at {size}: not the same bubble");
                let of = |px: &[[u8; 4]]| {
                    let disc: Vec<f32> = px.iter().filter(|p| p[3] == 255 && p[2] < 120).map(seen).collect();
                    disc.iter().sum::<f32>() / disc.len() as f32
                };
                assert!(of(&all) > of(&me) + 25.0, "{says} at {size}: {} and {}", of(&all), of(&me));
            }
        }
        let (a, b) = (For::All.color(), For::Me.color());
        assert!(a.g() > b.g() + 40 && a.r() > 230 && b.r() > 230, "{a:?} and {b:?}");
    }

    /// It's a speech bubble on a disc of its color, at every size Windows asks for: no rim round it and nothing dark at its edge, out to the sides, its corners see-through, and enough
    /// white in the middle to be seen.
    #[test]
    fn its_a_bubble_on_a_disc() {
        for size in SIZES {
            for whose in [For::All, For::Me] {
                let px = picture(size, whose, "");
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

    /// On the taskbar the number's in the bubble: dark on its white, in the middle, whole inside it, and as high as a digit can be read from.
    #[test]
    fn the_number_is_in_the_bubble() {
        for size in SIZES {
            for whose in [For::All, For::Me] {
                for says in ["1", "3", "7", "8", "9+"] {
                    let px = picture(size, whose, says);
                    // (What the number's darkened: where it'd be white without it.)
                    let blank = picture(size, whose, " ");
                    let ink: Vec<(usize, usize)> = (0..size * size).filter(|i| blank[*i][..3] == [255; 3] && px[*i][2] < 190).map(|i| (i % size, i / size)).collect();
                    let (x0, x1) = (ink.iter().map(|p| p.0).min().unwrap(), ink.iter().map(|p| p.0).max().unwrap());
                    let (y0, y1) = (ink.iter().map(|p| p.1).min().unwrap(), ink.iter().map(|p| p.1).max().unwrap());
                    let high = (y1 + 1 - y0) as f32 / size as f32;
                    assert!(says == "9+" && high >= 0.27 || (0.40..0.60).contains(&high), "{says} at {size}: {high} of it high");
                    assert!(((x0 + x1) as f32 / 2.0 - (size as f32 - 1.0) / 2.0).abs() <= 1.0, "{says} at {size}: from {x0} to {x1}");
                    // Nothing of it hangs out of the bubble: off the white nothing's changed.
                    let out = (0..size * size).filter(|i| blank[*i][2] < 200 && px[*i] != blank[*i]).count();
                    assert_eq!(out, 0, "{says} at {size}: {out} pixels of it off the bubble");
                    // It can be read: well darker than the white it's on.
                    let darkest = ink.iter().map(|p| px[p.1 * size + p.0]).map(|p| p[0] as f32 * 0.30 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11).fold(255.0, f32::min);
                    assert!(darkest < 130.0, "{says} at {size}: {darkest}");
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

    /// On the icon by the clock it's in the bottom right corner, with a gap cut out of the icon round it, and no outline; the rest of the icon's as it was.
    #[test]
    fn the_sign_by_the_clock_is_cut_out_of_the_icon() {
        for size in [16usize, 20, 24, 32] {
            for whose in [For::All, For::Me] {
                let icon = [0x20u8, 0x90, 0xff, 0xff].repeat(size * size);
                let mut px = icon.clone();
                corner_mark(&mut px, size, size, whose);
                let d = (size as f32 * 0.625).round() as usize;
                let mark = mark_pixels(d, d, whose, "");
                let at = |x: usize, y: usize| &px[(y * size + x) * 4..(y * size + x) * 4 + 4];
                assert_eq!(at(size - d / 2 - 1, size - d / 2 - 1), &mark[((d - d / 2 - 1) * d + d - d / 2 - 1) * 4..][..4], "{size}: the sign, in the corner");
                assert_eq!(px[..size * 4 * (size - d - size / 8 - 1)], icon[..size * 4 * (size - d - size / 8 - 1)], "{size}: the icon's as it was over it");
                // From the icon's left edge to the sign, half way up that: the icon, nothing at all, the sign.
                let row: Vec<u8> = (0..size).map(|x| at(x, size - d / 2 - 1)[3]).collect();
                let gap = row.iter().position(|a| *a < 40).unwrap_or_else(|| panic!("{size}: no gap: {row:?}"));
                assert!(row[..gap.saturating_sub(1)].iter().all(|a| *a == 255) && row[gap..].iter().skip_while(|a| **a < 240).all(|a| *a >= 240), "{size}: {row:?}");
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
