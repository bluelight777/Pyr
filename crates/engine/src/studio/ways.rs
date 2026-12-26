//! A project's ways back and on: as it was before an AI started on something, to go back to ([`Project::back`]), and as it was before that again ([`Project::on`]), a step at a
//! time, each as far as it goes. What a step leaves is kept with the other way first, so nothing's lost by pressing either, however often.
//!
//! With a way goes what the person had saved right before what came after it began on that: a new version may begin by writing over it all. It comes back with the step while
//! that's new ([`NEW`]): what they've saved in the hours since is theirs. And one that never began on it had nothing to do with it. There's two of what's saved ([`Saved`]), and
//! another version may begin on the one today, and on the other tomorrow or never.
//!
//! All of it is beside the project's folder, so it's the same after Pyr's been closed: `<id>.back/<when>/` and `<id>.ahead/<when>/` are its files, `<when>.saves` and the like what
//! was saved, and `<when>.since` which of that is there, and since when.

use super::*;

/// Ways kept of a project, back and on each.
pub(super) const WAYS: usize = 20;
/// So long after another version's begun on what's saved, that goes back with it (ms).
const NEW: i64 = 600_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Back,
    On,
}

impl Way {
    fn name(self) -> &'static str {
        match self {
            Way::Back => "back",
            Way::On => "ahead",
        }
    }

    fn other(self) -> Way {
        match self {
            Way::Back => Way::On,
            Way::On => Way::Back,
        }
    }
}

/// What it's saved: as it's run in the Studio, or as it's on in this very Pyr (with what it's to be woken for there, and which version of it that is).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Saved {
    Run,
    Own,
}

/// Since when what comes after a way has been on what was saved (none: it never was, or that couldn't be kept).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
struct Since {
    run: Option<i64>,
    own: Option<i64>,
}

impl Since {
    fn of(&self, which: Saved) -> Option<i64> {
        match which {
            Saved::Run => self.run,
            Saved::Own => self.own,
        }
    }

    fn is_new(&self, which: Saved) -> bool {
        // (Either way: this PC's clock may have been set.)
        self.of(which).is_some_and(|t| pyr_proto::now_ms().saturating_sub(t).abs() < NEW)
    }
}

type Files = [(String, Vec<u8>)];

impl Project {
    fn ways(&self, way: Way) -> PathBuf {
        self.dir.with_extension(way.name())
    }

    /// Which there are, the oldest first: the last is where the next step goes.
    fn along(&self, way: Way) -> Vec<i64> {
        let Ok(rd) = std::fs::read_dir(self.ways(way)) else { return Vec::new() };
        let mut v: Vec<i64> = rd.flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).collect();
        v.sort_unstable();
        v
    }

    pub fn ways_back(&self) -> Vec<i64> {
        self.along(Way::Back)
    }

    /// Whether it's been put back, and can be as it was before that again.
    pub fn can_go_on(&self) -> bool {
        !self.along(Way::On).is_empty()
    }

    /// It as it was then.
    fn kept(&self, way: Way, at: i64) -> Project {
        Project { dir: self.ways(way).join(at.to_string()), ..self.clone() }
    }

    fn beside(&self, way: Way, at: i64, what: &str) -> PathBuf {
        self.ways(way).join(format!("{at}.{what}"))
    }

    fn since(&self, way: Way, at: i64) -> Since {
        std::fs::read(self.beside(way, at, "since")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Where it saves, and what each goes by beside a way.
    fn saved(&self, which: Saved) -> Vec<(PathBuf, &'static str)> {
        let (own, timers) = self.own();
        match which {
            Saved::Run => vec![(self.saves(), "saves")],
            Saved::Own => vec![(own, "own"), (timers, "timers"), (self.own_version(), "version")],
        }
    }

    /// Puts these files by as the last of a way. Which that is.
    fn puts_by(&self, way: Way, files: &Files) -> Result<i64> {
        let there = self.along(way);
        // (After all of them, whatever this PC's clock has been set to since: the last one's the one that's gone to.)
        let at = there.last().map_or(0, |last| last + 1).max(pyr_proto::now_ms());
        // (Whole, or not at all: with Pyr closed in the middle of it, half of it was gone back to.)
        let (to, half) = (self.kept(way, at), Project { dir: self.beside(way, at, "new"), ..self.clone() });
        let _ = std::fs::remove_dir_all(&half.dir);
        let put = std::fs::create_dir_all(&half.dir).with_context(|| format!("couldn't make {}", half.dir.display())).and_then(|()| half.just(files)).and_then(|()| {
            held(|| std::fs::rename(&half.dir, &to.dir)).with_context(|| format!("couldn't make {}", to.dir.display()))
        });
        if let Err(e) = put {
            let _ = std::fs::remove_dir_all(&half.dir);
            return Err(e);
        }
        for old in there.iter().take((there.len() + 1).saturating_sub(WAYS)) {
            self.used_up(way, *old);
        }
        Ok(at)
    }

    fn used_up(&self, way: Way, at: i64) {
        // (Off the list first: what's left of one that couldn't all be taken away isn't one.)
        let gone = self.beside(way, at, "gone");
        let from = if held(|| std::fs::rename(self.kept(way, at).dir, &gone)).is_ok() { gone } else { self.kept(way, at).dir };
        for what in ["since", "saves", "own", "timers", "version"] {
            let _ = std::fs::remove_file(self.beside(way, at, what));
        }
        let _ = std::fs::remove_dir_all(from);
    }

    /// Keeps it as it is now, to come back to: before an AI starts on something, or a file's put in another's place. Nothing's kept twice over. (One that has what was saved before
    /// something else began on that is another: that's what it's there for.)
    pub fn keep(&self) -> Result<()> {
        let files = self.all()?;
        if self.along(Way::Back).last().is_some_and(|at| self.since(Way::Back, *at) == Since::default() && self.is_as(Way::Back, *at, &files)) {
            return Ok(());
        }
        self.puts_by(Way::Back, &files).map(drop)
    }

    fn is_as(&self, way: Way, at: i64, files: &Files) -> bool {
        self.kept(way, at).all().is_ok_and(|k| k == files)
    }

    /// What it has saved, as it is at this moment, goes with that way: what comes after it begins on that now.
    fn goes_with(&self, way: Way, at: i64, which: Saved) -> Result<()> {
        let copied = self.saved(which).into_iter().try_for_each(|(now, what)| {
            let to = self.beside(way, at, what);
            let r = if now.exists() {
                std::fs::copy(&now, &to).map(drop)
            } else if to.exists() {
                std::fs::remove_file(&to)
            } else {
                Ok(())
            };
            r.with_context(|| format!("couldn't keep {}", now.display()))
        });
        // (Half of it isn't what was saved then, and having none would take away what there is now: with a disk that's full, nothing comes back.)
        let (mut since, when) = (self.since(way, at), copied.is_ok().then(pyr_proto::now_ms));
        match which {
            Saved::Run => since.run = when,
            Saved::Own => since.own = when,
        }
        let its = self.beside(way, at, "since");
        let noted = serde_json::to_vec(&since).map_err(std::io::Error::from).and_then(|b| std::fs::write(&its, b));
        if noted.is_err() {
            let _ = std::fs::remove_file(&its);
        }
        copied.and(noted.with_context(|| format!("couldn't write {}", its.display())))
    }

    /// What it had saved then is what it has saved.
    fn saved_again(&self, way: Way, at: i64, which: Saved) -> Result<()> {
        let tmp = self.dir.with_extension("undo.new");
        self.saved(which).into_iter().try_for_each(|(now, what)| {
            let was = self.beside(way, at, what);
            let r = if was.exists() {
                std::fs::copy(&was, &tmp).and_then(|_| held(|| std::fs::rename(&tmp, &now)))
            } else if now.exists() {
                std::fs::remove_file(&now)
            } else {
                Ok(())
            };
            if r.is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
            r.with_context(|| format!("couldn't write {}", now.display()))
        })
    }

    /// What an AI has written begins on what the person has saved in it: it's theirs now. That goes with the last way back, as it is at this moment. (And with nothing changed in the
    /// end, there's no way back from it.)
    pub fn begins(&self) {
        let Some(at) = self.last_back() else { return };
        if self.since(Way::Back, at) == Since::default() && self.all().is_ok_and(|now| self.is_as(Way::Back, at, &now)) {
            return self.used_up(Way::Back, at);
        }
        self.goes_back_with(at, Saved::Run);
    }

    /// And as it's on in this very Pyr: another version of it's about to begin there. The one before was on till now, and saved. That goes with the way back that this version came after,
    /// the first time it begins: maybe days after it did in the Studio, where it was off here till now. (There may be a way since that's kept what nobody has begun: they had typed their
    /// next wish while an AI was at this one, and what they had here went with neither.) Which that is, for where it doesn't begin after all.
    pub fn begins_here(&self) -> Option<i64> {
        let at = self.along(Way::Back).into_iter().rev().find(|at| self.since(Way::Back, *at).run.is_some())?;
        if self.since(Way::Back, at).own.is_some() {
            return None;
        }
        self.goes_back_with(at, Saved::Own);
        Some(at)
    }

    /// It didn't begin: what there is here is the one before's still.
    pub fn didnt_begin_here(&self, at: i64) {
        let s = Since { own: None, ..self.since(Way::Back, at) };
        if self.kept(Way::Back, at).dir.is_dir() {
            let _ = serde_json::to_vec(&s).map(|b| std::fs::write(self.beside(Way::Back, at, "since"), b));
        }
    }

    /// (A skin saves nothing.)
    fn last_back(&self) -> Option<i64> {
        self.along(Way::Back).last().copied().filter(|_| self.sort != Sort::Skin)
    }

    fn goes_back_with(&self, at: i64, which: Saved) {
        if let Err(e) = self.goes_with(Way::Back, at, which) {
            tracing::warn!("what {} had saved couldn't be kept with a way back: {e:#}", self.id);
        }
    }

    /// Whether what it has saved is what went with that way.
    fn saved_as(&self, way: Way, at: i64, which: Saved) -> bool {
        self.saved(which).iter().all(|(now, what)| std::fs::read(now).ok() == std::fs::read(self.beside(way, at, what)).ok())
    }

    /// Makes it just these files.
    fn becomes(&self, now: &Files, was: &Files) -> Result<()> {
        for (path, _) in now.iter().filter(|(p, _)| !was.iter().any(|(w, _)| w == p) && p != self.sort.manifest()) {
            self.remove(path)?;
        }
        let changed: Vec<(String, Vec<u8>)> = was.iter().filter(|f| !now.contains(f)).cloned().collect();
        self.just(&changed)
    }

    /// Puts it back as it was kept last, and that way back's used up: the one before is next. False when there's none. `hold`: what it had saved comes back with it, so what's running
    /// of it is to save nothing more. (Not asked where it doesn't.)
    pub fn back(&self, hold: impl FnOnce()) -> Result<bool> {
        self.step(Way::Back, hold)
    }

    /// Puts it as it was before it was last put back.
    pub fn on(&self, hold: impl FnOnce()) -> Result<bool> {
        self.step(Way::On, hold)
    }

    fn step(&self, way: Way, hold: impl FnOnce()) -> Result<bool> {
        let now = self.all()?;
        let mut to = None;
        for at in self.along(way).into_iter().rev() {
            let (was, since) = (self.kept(way, at).all()?, self.since(way, at));
            let with: Vec<Saved> = [Saved::Run, Saved::Own].into_iter().filter(|w| since.is_new(*w)).collect();
            // (Its files may be put back by hand already, and what had been saved isn't.)
            if was != now || !with.iter().all(|w| self.saved_as(way, at, *w)) {
                to = Some((at, was, with));
                break;
            }
            // (It's like that already.)
            self.used_up(way, at);
        }
        let Some((at, was, with)) = to else { return Ok(false) };
        if !with.is_empty() {
            hold();
        }
        let (other, by) = (way.other(), self.puts_by(way.other(), &now)?);
        let go = || -> Result<()> {
            with.iter().try_for_each(|w| self.goes_with(other, by, *w))?;
            with.iter().try_for_each(|w| self.saved_again(way, at, *w))?;
            self.becomes(&now, &was)
        };
        if let Err(e) = go() {
            // (As it was, as far as that goes, and the step's there to be tried again. It was used up, with the only copy there was of what had been saved.)
            let since = self.since(other, by);
            let saved = with.iter().filter(|w| since.of(**w).is_some()).map(|w| self.saved_again(other, by, *w)).fold(true, |all, r| all && r.is_ok());
            let files = self.all().and_then(|half| self.becomes(&half, &now)).is_ok();
            // (Where that couldn't be done either, there's no other copy of it: it's there to be gone on to.)
            if saved && files {
                self.used_up(other, by);
            }
            return Err(e);
        }
        self.used_up(way, at);
        // (It begins on what there's saved now, and maybe for the first time: it may be one an AI wrote over a moment later. Where it isn't, what it began on then is kept.)
        if let Some(at) = self.last_back().filter(|at| !self.since(Way::Back, *at).is_new(Saved::Run)) {
            self.goes_back_with(at, Saved::Run);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(what: &str, sort: Sort) -> (PathBuf, Project) {
        let c = std::env::temp_dir().join(format!("pyr-ways-{what}-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&c).unwrap();
        let p = start(&c, sort, "Mine", "").unwrap();
        (c, p)
    }

    /// Makes it as it'd be ten minutes on.
    fn ten_minutes(p: &Project) {
        for way in [Way::Back, Way::On] {
            for at in p.along(way) {
                let s = p.since(way, at);
                let s = Since { run: s.run.map(|t| t - NEW), own: s.own.map(|t| t - NEW) };
                std::fs::write(p.beside(way, at, "since"), serde_json::to_vec(&s).unwrap()).unwrap();
            }
        }
    }

    /// What it's saved as it runs in the Studio, and as it's on here (with its timers and its version).
    struct Has<'a>(&'a Project);

    impl Has<'_> {
        fn run(&self, t: &str) {
            std::fs::write(self.0.saves(), t).unwrap();
        }
        fn own(&self, t: &str) {
            self.0.saved(Saved::Own).iter().for_each(|(at, _)| std::fs::write(at, t).unwrap());
        }
        fn is(&self) -> (String, String) {
            let v: Vec<String> = self.0.saved(Saved::Own).iter().map(|(at, _)| std::fs::read_to_string(at).unwrap_or_default()).collect();
            assert!(v.iter().all(|t| *t == v[0]), "{v:?}");
            (std::fs::read_to_string(self.0.saves()).unwrap_or_default(), v[0].clone())
        }
    }

    fn now(run: &str, own: &str) -> (String, String) {
        (run.into(), own.into())
    }

    fn js(p: &Project) -> String {
        String::from_utf8(p.read("main.js").unwrap()).unwrap()
    }

    fn writes(p: &Project, js: &str) {
        p.keep().unwrap();
        p.write("main.js", js.as_bytes()).unwrap();
    }

    /// What something else has hold of for a moment is waited for, on Windows, and what can't be done for any other reason isn't.
    #[test]
    fn what_somebody_has_open_is_waited_for() {
        use std::io::{Error, ErrorKind};
        let tries = |code: i32, till: u32| {
            let mut n = 0;
            let r = held(|| {
                n += 1;
                if n > till { Ok(n) } else { Err(Error::from_raw_os_error(code)) }
            });
            r.unwrap_or(0)
        };
        assert_eq!(tries(32, 3), if cfg!(windows) { 4 } else { 0 });
        let t = std::time::Instant::now();
        assert!(held(|| Err::<(), _>(Error::from(ErrorKind::NotFound))).is_err() && t.elapsed().as_millis() < 500);
        assert_eq!(tries(32, u32::MAX), 0, "not for good");
    }

    /// Before an AI starts on something it's kept as it is, and it goes back to that, one step at a time; and on again, one at a time, as far as it went.
    #[test]
    fn theres_a_way_back_and_on() {
        let (c, p) = project("both", Sort::App);
        assert!(!p.back(|| ()).unwrap() && !p.on(|| ()).unwrap(), "nothing's changed yet");
        let first = p.all().unwrap();
        p.keep().unwrap();
        p.keep().unwrap();
        assert_eq!(p.ways_back().len(), 1, "the same thing was kept twice");
        p.write("index.html", b"<p>two").unwrap();
        p.write("more.js", b"2").unwrap();
        p.keep().unwrap();
        let second = p.all().unwrap();
        p.write("index.html", b"<p>three").unwrap();
        p.remove("more.js").unwrap();
        let third = p.all().unwrap();
        // (Back, on, and back again went two steps back, and the second was gone for good. Back twice, and the third was.)
        let steps: [(bool, &Files); 9] = [(false, &second), (true, &third), (false, &second), (false, &first), (true, &second), (true, &third), (false, &second), (false, &first), (true, &second)];
        for (i, (on, is)) in steps.into_iter().enumerate() {
            assert!(if on { p.on(|| ()) } else { p.back(|| ()) }.unwrap());
            assert!(p.all().unwrap() == is, "step {i}");
        }
        assert!(p.on(|| ()).unwrap() && !p.can_go_on() && !p.on(|| ()).unwrap());
        // One that's like it is already is no step.
        p.keep().unwrap();
        assert!(p.back(|| ()).unwrap() && p.all().unwrap() == second);
        // With this PC's clock set back an hour, the last that's kept is the last there is all the same.
        let (last, late) = (*p.ways_back().last().unwrap(), pyr_proto::now_ms() + 3_600_000);
        std::fs::rename(p.kept(Way::Back, last).dir, p.kept(Way::Back, late).dir).unwrap();
        p.keep().unwrap();
        p.write("index.html", b"<p>four").unwrap();
        assert!(p.back(|| ()).unwrap() && p.all().unwrap() == second);
        for n in 0..WAYS + 5 {
            p.write("index.html", format!("{n}").as_bytes()).unwrap();
            p.keep().unwrap();
        }
        assert_eq!(p.ways_back().len(), WAYS);
        let _ = std::fs::remove_dir_all(c);
    }

    /// What they had saved comes back with a step while the version that's undone has only just begun on that: as it was when it did, and not when that was begun to be written. And
    /// on again, as it was after all.
    #[test]
    fn whats_saved_goes_back_with_the_version_that_began_on_it() {
        let (c, p) = project("saved", Sort::Plugin);
        let has = Has(&p);
        let one = js(&p);
        has.run("best 4");
        has.own("list a");
        writes(&p, "// two");
        // The one that's on here goes on while the next is written, and saves; and while the next begins in the Studio.
        has.own("list a b");
        p.begins();
        has.own("list a b c");
        p.begins_here();
        // (It wrote over both. Begun here again, after a change by hand: that's not what they had before.)
        has.run("");
        has.own("");
        p.begins_here();
        let held = std::cell::Cell::new(0);
        let hold = || held.set(held.get() + 1);
        assert!(p.back(hold).unwrap());
        assert_eq!((js(&p), has.is(), held.get()), (one.clone(), now("best 4", "list a b c"), 1));
        assert!(p.on(hold).unwrap());
        assert_eq!((js(&p), has.is(), held.get()), ("// two".into(), now("", ""), 2));
        assert!(p.back(hold).unwrap());
        assert_eq!((js(&p), has.is(), held.get()), (one.clone(), now("best 4", "list a b c"), 3));
        // What's done in the one that was gone back to is there when that's gone back to again.
        has.run("best 5");
        assert!(p.on(hold).unwrap() && has.is().0.is_empty() && p.back(hold).unwrap());
        assert_eq!((js(&p), has.is().0), (one.clone(), "best 5".into()));
        // Ten minutes on it's all theirs, and its files alone come and go. Nobody's to hold on to anything.
        ten_minutes(&p);
        held.set(0);
        assert!(p.on(hold).unwrap());
        assert_eq!((js(&p), has.is().0, held.get()), ("// two".into(), "best 5".into(), 0));
        // (That began on it just now, though.)
        has.run("");
        assert!(p.back(hold).unwrap());
        assert_eq!((js(&p), has.is().0, held.get()), (one, "best 5".into(), 1));
        // Nothing had been saved by then.
        writes(&p, "// three");
        for (at, _) in p.saved(Saved::Run) {
            std::fs::remove_file(at).unwrap();
        }
        p.begins();
        has.run("best 1");
        assert!(p.back(hold).unwrap() && !p.saves().exists());
        let _ = std::fs::remove_dir_all(c);
    }

    /// A version that never began on what they have saved had nothing to do with it: undone, that stays as it is. What's gone back to then begins on it, and that's kept: it may
    /// be one that never had either.
    #[test]
    fn one_that_never_began_leaves_whats_saved() {
        let (c, p) = project("never", Sort::Plugin);
        let has = Has(&p);
        let one = js(&p);
        has.run("best 4");
        has.own("list a");
        writes(&p, "// two, which begins with nothing");
        writes(&p, "// three");
        p.begins();
        // (It didn't start as it's on here: the one before is on still, and saves.)
        has.run("");
        has.own("list a b");
        assert!(p.back(|| ()).unwrap());
        assert_eq!((js(&p).as_str(), has.is()), ("// two, which begins with nothing", now("best 4", "list a b")));
        p.begins_here();
        has.run("");
        has.own("");
        assert!(p.back(|| ()).unwrap());
        assert_eq!((js(&p), has.is()), (one.clone(), now("best 4", "list a b")));
        // Undone while it was still being written.
        writes(&p, "// four");
        has.own("list a b c");
        assert!(p.back(|| panic!("nothing of theirs runs in that")).unwrap());
        assert_eq!((js(&p), has.is()), (one, now("best 4", "list a b c")));
        // It was off here, or didn't start: it begins days later, for the first time. What there was here till then comes back with it.
        writes(&p, "// five");
        p.begins();
        ten_minutes(&p);
        has.own("list a b c d");
        let at = p.begins_here().unwrap();
        // (It doesn't start after all, and the one before goes on.)
        p.didnt_begin_here(at);
        has.own("list a b c d e");
        assert_eq!(p.begins_here(), Some(at));
        has.own("");
        assert!(p.back(|| ()).unwrap());
        assert_eq!(has.is().1, "list a b c d e");
        // Days after that, one they've changed by hand begins here again: that's theirs.
        writes(&p, "// six");
        p.begins();
        p.begins_here();
        ten_minutes(&p);
        has.own("list f");
        assert_eq!(p.begins_here(), None);
        assert!(p.back(|| ()).unwrap());
        assert_eq!(has.is().1, "list f");
        let _ = std::fs::remove_dir_all(c);
    }

    /// They've typed the next wish while an AI was at the one before: the way back from that is there already as this one begins here. What they had here goes with this one's all the same.
    #[test]
    fn the_next_wish_is_no_reason_to_lose_whats_here() {
        let (c, p) = project("next", Sort::Plugin);
        let has = Has(&p);
        let one = js(&p);
        has.run("best 4");
        has.own("list a");
        writes(&p, "// two");
        p.begins();
        p.keep().unwrap();
        p.begins_here();
        has.own("");
        p.write("main.js", b"// three").unwrap();
        p.begins();
        p.begins_here();
        assert!(p.back(|| ()).unwrap() && js(&p) == "// two" && p.back(|| ()).unwrap());
        assert_eq!((js(&p), has.is()), (one, now("best 4", "list a")));
        let _ = std::fs::remove_dir_all(c);
    }

    /// Half a way back, from a Pyr that was closed in the middle of it, isn't one. And where neither a step can be made nor what was there put back, there's a whole copy of that yet.
    #[test]
    fn nothing_but_whole_ones() {
        let (c, p) = project("whole", Sort::Plugin);
        writes(&p, "// two");
        let half = p.beside(Way::Back, pyr_proto::now_ms() + 1000, "new");
        std::fs::create_dir_all(&half).unwrap();
        std::fs::write(half.join("plugin.json"), "{}").unwrap();
        assert_eq!(p.ways_back().len(), 1);
        std::fs::write(p.saves(), "best 4").unwrap();
        p.begins();
        std::fs::write(p.saves(), "best 0").unwrap();
        // (There's a folder where what comes back is made ready: neither goes.)
        std::fs::create_dir_all(p.dir.with_extension("undo.new").join("a")).unwrap();
        assert!(p.back(|| ()).is_err() && js(&p) == "// two");
        assert_eq!((p.ways_back().len(), p.can_go_on()), (1, true));
        let on = p.along(Way::On)[0];
        assert_eq!((std::fs::read(p.kept(Way::On, on).dir.join("main.js")).unwrap(), std::fs::read(p.beside(Way::On, on, "saves")).unwrap()), (b"// two".to_vec(), b"best 0".to_vec()));
        let _ = std::fs::remove_dir_all(c);
    }

    /// An AI that has changed nothing in the end leaves no way back from it: pressed then, Undo had what they'd done since. And where its files were put back by hand, or by an AI that was
    /// told to, what had been saved comes back all the same.
    #[test]
    fn whats_saved_comes_back_though_its_files_have() {
        let (c, p) = project("by-hand", Sort::Plugin);
        let has = Has(&p);
        let one = js(&p);
        has.run("best 4");
        writes(&p, "// two");
        p.write("main.js", one.as_bytes()).unwrap();
        p.begins();
        assert!(p.ways_back().is_empty());
        writes(&p, "// three");
        p.begins();
        has.run("");
        p.write("main.js", one.as_bytes()).unwrap();
        assert!(p.back(|| ()).unwrap());
        assert_eq!((js(&p), has.is().0), (one.clone(), "best 4".into()));
        assert!(p.on(|| ()).unwrap() && has.is().0.is_empty() && p.back(|| ()).unwrap());
        assert!(!p.back(|| ()).unwrap());
        // It's told to put it back, and to do something else then: each has its own.
        writes(&p, "// four");
        p.begins();
        has.run("best 0");
        writes(&p, &one);
        p.begins();
        has.run("best 1");
        writes(&p, "// five");
        p.begins();
        has.run("best 2");
        for (text, best) in [(one.as_str(), "best 1"), ("// four", "best 0"), (one.as_str(), "best 4")] {
            assert!(p.back(|| ()).unwrap());
            assert_eq!((js(&p).as_str(), has.is().0.as_str()), (text, best));
        }
        let _ = std::fs::remove_dir_all(c);
    }

    /// A step that can't be made leaves everything as it was, and is there to be made again: with what had been saved.
    #[test]
    fn a_step_thats_failed_can_be_made_again() {
        let (c, p) = project("failed", Sort::Plugin);
        let has = Has(&p);
        let one = js(&p);
        has.run("best 4");
        writes(&p, "// two");
        p.begins();
        has.run("best 0");
        // What's saved can't be written, and then its files can't: there's a folder in the way.
        for (in_the_way, text) in [(p.saves(), "best 0"), (p.dir.join("main.js"), "// two")] {
            std::fs::remove_file(&in_the_way).unwrap();
            std::fs::create_dir_all(in_the_way.join("a")).unwrap();
            assert!(p.back(|| ()).is_err() && !p.can_go_on() && p.ways_back().len() == 1, "{}", in_the_way.display());
            std::fs::remove_dir_all(&in_the_way).unwrap();
            assert!(in_the_way == p.saves() || has.is().0 == "best 0", "what had been put back already is as it was");
            std::fs::write(&in_the_way, text).unwrap();
            assert_eq!(js(&p), "// two");
        }
        assert!(p.back(|| ()).unwrap());
        assert_eq!((js(&p), has.is().0), (one, "best 4".into()));
        let _ = std::fs::remove_dir_all(c);
    }

    /// A skin saves nothing, so there's nothing to go with its ways.
    #[test]
    fn a_skin_has_nothing_saved() {
        let (c, p) = project("skin", Sort::Skin);
        p.keep().unwrap();
        p.write("a.txt", b"a").unwrap();
        p.begins();
        p.begins_here();
        assert_eq!(std::fs::read_dir(p.ways(Way::Back)).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(c);
    }
}
