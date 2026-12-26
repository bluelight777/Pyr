//! Pretend friends (0.17.1): an app that's played together, or that looks at who's in the call, tried by one person. Each of them has it open on a page of their own beside the
//! person's, all of it on this PC, and what one says there the others hear, as over a call. An AI has them too (`studio_friends`): the first that made a game for several put pretend
//! friends into the game itself to try it, and what it couldn't try that way was who comes, who leaves, and what's sent.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui::{self, Vec2, vec2};
use pyr_proto::made::Manifest;
use serde_json::json;

use super::disk::Disk;
use super::person_id;
use super::running::{Around, Asked, Person, Running};

/// As many at the most.
pub const MOST: usize = 3;
/// Who they are. (One more than there can be: nobody's to be beside somebody of their own name.)
const NAMES: [&str; MOST + 1] = ["Mara", "Theo", "Juno", "Wren"];
/// How long what one says is on its way to the others: about as long as over a call.
const ON_ITS_WAY: Duration = Duration::from_millis(80);
/// One that leaves and comes back is away for this long.
const AWAY: Duration = Duration::from_millis(900);
/// Over each of them it says whose it is, and there's as much between them.
pub const LINE: f32 = 28.0;
const BETWEEN: f32 = 12.0;
/// Nobody's page is laid out in less than an app has to work in, however small it's shown.
pub const LEAST: Vec2 = vec2(640.0, 400.0);

pub struct Friend {
    pub name: String,
    id: String,
    /// An AI had them join: they go when it's done.
    ais: bool,
    /// Their page. (None: it isn't there yet; or it isn't played together, and they're only in the call.)
    pub run: Option<Running>,
}

impl Friend {
    pub fn is_ais(&self) -> bool {
        self.ais
    }
}

/// What's been said, on its way: when it's there, who's to hear it, who says it, and what it is.
struct Letter {
    at: Instant,
    to: String,
    from: String,
    data: String,
}

/// They're known by their names, and the person by none ("").
#[derive(Default)]
pub struct Friends {
    all: Vec<Friend>,
    /// Who has it open, whoever's had it open longest first.
    open: Vec<String>,
    /// Who's left for a moment, and when they're back.
    away: Vec<(String, Instant)>,
    post: VecDeque<Letter>,
}

impl Friends {
    pub fn any(&self) -> bool {
        !self.all.is_empty()
    }

    pub fn all(&self) -> &[Friend] {
        &self.all
    }

    pub fn all_mut(&mut self) -> &mut [Friend] {
        &mut self.all
    }

    pub fn page(&mut self, name: &str) -> Option<&mut Running> {
        self.all.iter_mut().find(|f| f.name == name)?.run.as_mut()
    }

    /// Whoever's had it open longest.
    pub fn host(&self) -> Option<&str> {
        self.open.first().map(String::as_str)
    }

    /// One of them (or the person) has left for a moment.
    pub fn is_away(&self, name: &str) -> bool {
        self.away.iter().any(|a| a.0 == name)
    }

    /// One more, if there's room for one: who that is. (`me`: what the person's called.)
    pub fn joins(&mut self, me: &str, ais: bool) -> Option<String> {
        if self.all.len() >= MOST {
            return None;
        }
        let name = NAMES.iter().find(|n| !n.eq_ignore_ascii_case(me.trim()) && self.all.iter().all(|f| f.name != **n))?.to_string();
        if self.all.is_empty() {
            self.open = vec![String::new()];
        }
        self.open.push(name.clone());
        self.all.push(Friend { id: person_id(&format!("a pretend friend called {name}")), name: name.clone(), ais, run: None });
        Some(name)
    }

    pub fn leaves(&mut self, name: &str) {
        self.all.retain(|f| f.name != name);
        self.open.retain(|n| n != name);
        self.away.retain(|a| a.0 != name);
        self.post.retain(|l| l.to != name && l.from != name);
        if self.all.is_empty() {
            *self = Friends::default();
        }
    }

    /// Those an AI had join are gone with it.
    pub fn ais_leave(&mut self) {
        for name in self.all.iter().filter(|f| f.ais).map(|f| f.name.clone()).collect::<Vec<_>>() {
            self.leaves(&name);
        }
    }

    /// One of them (or the person) closes it and opens it again: whoever's had it open longest after them is it now.
    pub fn leaves_and_comes_back(&mut self, name: &str) {
        if self.is_away(name) || !self.open.iter().any(|n| n == name) {
            return;
        }
        self.open.retain(|n| n != name);
        self.post.retain(|l| l.to != name && l.from != name);
        self.away.push((name.to_string(), Instant::now() + AWAY));
    }

    fn person(&self, name: &str, me: &Person) -> Option<Person> {
        let host = self.host() == Some(name);
        if name.is_empty() {
            return Some(Person { host, talking: false, ..me.clone() });
        }
        self.all.iter().find(|f| f.name == name).map(|f| Person { id: f.id.clone(), name: f.name.clone(), talking: false, host })
    }

    /// Who has it open, as one of them knows it: themselves first.
    pub fn people(&self, whose: &str, me: &Person) -> Vec<Person> {
        std::iter::once(whose).chain(self.open.iter().map(String::as_str).filter(|n| *n != whose)).filter_map(|n| self.person(n, me)).collect()
    }

    /// How things are around one of them: they're all in the call, and nobody else is.
    pub fn around(&self, whose: &str, real: &Around) -> Around {
        if self.all.is_empty() {
            return real.clone();
        }
        let others = std::iter::once("").chain(self.all.iter().map(|f| f.name.as_str())).filter(|n| *n != whose);
        let call: Vec<Person> = std::iter::once(whose).chain(others).filter_map(|n| self.person(n, &real.me)).map(|p| Person { host: false, ..p }).collect();
        Around { me: call.first().cloned().unwrap_or_else(|| real.me.clone()), call, theme: real.theme.clone() }
    }

    /// How big each is shown, in a place this big.
    pub fn each(&self, whole: Vec2, together: bool) -> Vec2 {
        let all = if together && self.any() { self.all.len() + 1 } else { 1 };
        let size = places(egui::Rect::from_min_size(egui::Pos2::ZERO, whole), all).0.first().map_or(whole, egui::Rect::size);
        if self.any() { vec2(size.x, (size.y - LINE).max(2.0)) } else { whole }
    }

    /// They begin with the person's own, from the start, with the same files. (`new`: only those that have no page yet, as they join in the middle of it.)
    #[allow(clippy::too_many_arguments)]
    pub fn begin(&mut self, ctx: &egui::Context, files: &[(String, Vec<u8>)], m: &Manifest, real: &Around, disk: &Disk, size: Vec2, new: bool) {
        let size = self.each(size, true);
        for i in 0..self.all.len() {
            if !m.uses("together") {
                self.all[i].run = None;
                continue;
            }
            let (around, people) = (self.around(&self.all[i].name, real), self.people(&self.all[i].name, &real.me));
            match &mut self.all[i].run {
                Some(_) if new => {}
                // (Nothing one of them saves is kept: each time they've never had it open before.)
                Some(r) => {
                    r.around(around);
                    r.with(people);
                    r.anew(ctx, files, m.clone(), Some(json!({})));
                }
                none => {
                    let mut r = Running::quiet(ctx, files, m.clone(), around, disk.clone(), (size, LEAST));
                    r.with(people);
                    *none = Some(r);
                }
            }
        }
    }

    /// What one of them says to the others, or to one of those (`to`, by the id they know them by).
    fn says(&mut self, from: &str, data: &str, to: Option<&str>, me: &Person) {
        // (Whoever's away for a moment says nothing to anybody.)
        if !self.open.iter().any(|n| n == from) {
            return;
        }
        let at = Instant::now() + ON_ITS_WAY;
        let hear: Vec<String> = self.open.iter().filter(|n| *n != from && to.is_none_or(|id| self.person(n, me).is_some_and(|p| p.id == id))).cloned().collect();
        self.post.extend(hear.into_iter().map(|to| Letter { at, to, from: from.to_string(), data: data.to_string() }));
    }

    /// Each step of it: each is told who's there, what one says goes to the others, and they hear it a moment later. What's handed on is what the person's own (`main`) asked of
    /// Pyr: a pretend friend writes to nobody.
    pub fn step(&mut self, ctx: &egui::Context, mut main: Option<&mut Running>, real: &Around) -> Vec<Asked> {
        let now = Instant::now();
        for (name, _) in self.away.extract_if(.., |a| a.1 <= now).collect::<Vec<_>>() {
            self.open.push(name.clone());
            let people = self.people(&name, &real.me);
            let its = if name.is_empty() { main.as_deref_mut() } else { self.page(&name) };
            if let Some(r) = its {
                r.with(people);
                r.from_the_start(ctx);
            }
        }
        let (mut out, mut said) = (Vec::new(), Vec::new());
        for i in 0..=self.all.len() {
            let name = if i == 0 { String::new() } else { self.all[i - 1].name.clone() };
            let (around, people) = (self.around(&name, real), self.people(&name, &real.me));
            let here = !self.is_away(&name);
            let its = if i == 0 { main.as_deref_mut() } else { self.all[i - 1].run.as_mut() };
            let Some(r) = its else { continue };
            r.around(around);
            if here {
                r.with(people);
            }
            for a in r.step() {
                match a {
                    Asked::Together { data, to } => said.push((name.clone(), data, to)),
                    // (Asked for by the person, wherever they were just then.)
                    Asked::Copy(_) => out.push(a),
                    _ if i == 0 => out.push(a),
                    _ => {}
                }
            }
        }
        for (from, data, to) in said {
            self.says(&from, &data, to.as_deref(), &real.me);
        }
        while self.post.front().is_some_and(|l| l.at <= now) {
            let Some(l) = self.post.pop_front() else { break };
            let Some(from) = self.person(&l.from, &real.me) else { continue };
            let its = if l.to.is_empty() { main.as_deref_mut() } else { self.page(&l.to) };
            if let Some(r) = its {
                r.heard(&l.data, &from);
            }
        }
        // (The window may have nothing else to draw till then.)
        if let Some(next) = self.post.front().map(|l| l.at).into_iter().chain(self.away.iter().map(|a| a.1)).min() {
            ctx.request_repaint_after(next.saturating_duration_since(now));
        }
        out
    }
}

/// Where each of so many is shown in a place this big, all alike and as big as can be, with the line for whose it is; and the place that's left over beside the last, if one is.
pub fn places(room: egui::Rect, many: usize) -> (Vec<egui::Rect>, Option<egui::Rect>) {
    let many = many.max(1);
    let size = |cols: usize| {
        let rows = many.div_ceil(cols);
        vec2((room.width() - BETWEEN * (cols - 1) as f32) / cols as f32, (room.height() - BETWEEN * (rows - 1) as f32) / rows as f32)
    };
    // (By how big a page of the least there is would be shown there.)
    let fits = |cols: usize| {
        let s = size(cols);
        (s.x / LEAST.x).min((s.y - LINE) / LEAST.y)
    };
    let cols = (1..=many).max_by(|a, b| fits(*a).total_cmp(&fits(*b))).unwrap_or(1);
    let s = size(cols);
    let at = |i: usize| egui::Rect::from_min_size(room.min + vec2((i % cols) as f32 * (s.x + BETWEEN), (i / cols) as f32 * (s.y + BETWEEN)), s);
    ((0..many).map(at).collect(), (many % cols != 0).then(|| at(many)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rae(name: &str) -> Around {
        Around { me: Person { id: "rae".into(), name: name.into(), talking: false, host: false }, call: vec![Person { id: "x".into(), name: "Otto".into(), talking: true, host: false }], theme: vec![("main", "#101010".into())] }
    }

    fn names(p: &[Person]) -> Vec<String> {
        p.iter().map(|p| format!("{}{}", p.name, if p.host { "*" } else { "" })).collect()
    }

    /// Whoever's had it open longest is the host; the next is once they've gone, or have closed it and opened it again. Each knows themselves first, and only the pretend ones
    /// are in the call.
    #[test]
    fn who_is_there_and_who_decides() {
        let (mut f, real) = (Friends::default(), rae("Rae"));
        assert_eq!(f.around("", &real), real, "with none it's as it is");
        assert_eq!((f.joins("Rae", false).as_deref(), f.joins("Rae", true).as_deref()), (Some("Mara"), Some("Theo")));
        assert_eq!(names(&f.people("", &real.me)), ["Rae*", "Mara", "Theo"]);
        assert_eq!(names(&f.people("Theo", &real.me)), ["Theo", "Rae*", "Mara"]);
        let theirs = f.around("Mara", &real);
        assert_eq!((theirs.me.name.as_str(), names(&theirs.call)), ("Mara", vec!["Mara".into(), "Rae".into(), "Theo".into()]));
        assert_eq!(theirs.theme, real.theme);
        let ids: std::collections::HashSet<String> = theirs.call.iter().map(|p| p.id.clone()).collect();
        assert!(ids.len() == 3 && ids.contains("rae"));
        // The person leaves for a moment.
        f.leaves_and_comes_back("");
        assert_eq!((names(&f.people("Mara", &real.me)), f.is_away("")), (vec!["Mara*".into(), "Theo".into()], true));
        f.leaves_and_comes_back("");
        assert_eq!(f.away.len(), 1, "they're away already");
        std::thread::sleep(AWAY);
        f.step(&egui::Context::default(), None, &real);
        assert_eq!(names(&f.people("", &real.me)), ["Rae", "Mara*", "Theo"]);
        f.leaves("Mara");
        assert_eq!((names(&f.people("", &real.me)), f.host()), (vec!["Rae".into(), "Theo*".into()], Some("Theo")));
        // Those an AI had join go with it; and there are three at the most, none by the person's own name.
        f.joins("Rae", false);
        f.ais_leave();
        assert_eq!(names(&f.people("", &real.me)), ["Rae*", "Mara"]);
        f.leaves("Mara");
        assert!(!f.any() && f.host().is_none());
        let joined: Vec<String> = std::iter::from_fn(|| f.joins(" mara", false)).collect();
        assert_eq!(joined, ["Theo", "Juno", "Wren"]);
    }

    /// What's said is there a moment later, in the order it was said in, for whoever it's for and is still there.
    #[test]
    fn whats_said_is_on_its_way_to_whoever_its_for() {
        let (mut f, real) = (Friends::default(), rae("Rae"));
        (f.joins("Rae", false), f.joins("Rae", false));
        let mara = f.all[0].id.clone();
        f.says("", "1", None, &real.me);
        f.says("Theo", "2", Some("rae"), &real.me);
        f.says("", "3", Some(&mara), &real.me);
        f.says("", "4", Some("nobody"), &real.me);
        let on_its_way = |f: &Friends| f.post.iter().map(|l| format!("{}>{}:{}", l.from, l.to, l.data)).collect::<Vec<_>>();
        assert_eq!(on_its_way(&f), [">Mara:1", ">Theo:1", "Theo>:2", ">Mara:3"]);
        f.leaves_and_comes_back("Theo");
        assert_eq!(on_its_way(&f), [">Mara:1", ">Mara:3"]);
        f.says("Theo", "5", None, &real.me);
        assert_eq!(f.post.len(), 2, "nobody hears whoever's away");
        f.step(&egui::Context::default(), None, &real);
        assert_eq!(f.post.len(), 2, "not there yet");
        std::thread::sleep(ON_ITS_WAY);
        f.step(&egui::Context::default(), None, &real);
        assert!(f.post.is_empty());
    }

    /// As many as there are, each is as big as it can be: over one another in a place that's about square, and beside one another in a wide one.
    #[test]
    fn each_has_a_place() {
        let room = |w: f32, h: f32| egui::Rect::from_min_size(egui::pos2(10.0, 20.0), vec2(w, h));
        let at = |w: f32, h: f32, many: usize| places(room(w, h), many).0;
        assert_eq!(places(room(700.0, 800.0), 1), (vec![room(700.0, 800.0)], None));
        let two = at(700.0, 800.0, 2);
        assert!(two[0].left() == two[1].left() && two[1].top() == two[0].bottom() + BETWEEN && two[1].bottom() == 820.0, "{two:?}");
        let two = at(1700.0, 700.0, 2);
        assert!(two[0].top() == two[1].top() && two[1].left() == two[0].right() + BETWEEN && two[1].right() == 1710.0, "{two:?}");
        // (Three in a place that's about square leave one of four free.)
        let (three, free) = places(room(1470.0, 830.0), 3);
        assert_eq!((three.len(), free), (3, places(room(1470.0, 830.0), 4).0.last().copied()));
        for (w, h) in [(380.0, 420.0), (700.0, 800.0), (1700.0, 1250.0), (2300.0, 500.0)] {
            for many in 1..=MOST + 1 {
                let all = at(w, h, many);
                assert_eq!(all.len(), many);
                for (i, a) in all.iter().enumerate() {
                    assert!(room(w, h).expand(0.1).contains_rect(*a) && a.width() > 90.0 && a.height() > 90.0, "{w} x {h}, {many}: {a:?}");
                    assert!(all[i + 1..].iter().all(|b| !a.shrink(0.1).intersects(*b)));
                }
            }
        }
    }
}
