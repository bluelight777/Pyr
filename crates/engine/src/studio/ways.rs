//! A project's ways back and on: as it was before an AI started on something, to go back to ([`Project::back`]), and as it was before that again ([`Project::on`]), a step at a
//! time, each as far as it goes. What a step leaves is kept with the other way first, so nothing's lost by pressing either, however often.
//!
//! With a way goes what had been saved right before something else first began on that after it: a new version may begin by writing over it all. That's seen to where a version's
//! begun, whoever made it and however it came to be there ([`Project::begins_on`]): when it was left to whatever had made the change, there was always one more road past it. It comes
//! back with the step while what came after is new: till the person's been at that for ten minutes ([`NEW`], [`Project::used`]), and not before they've so much as seen it. What
//! they've saved in the hours since is theirs. There's two of what's saved ([`Saved`]), and another version may begin on the one today, and on the other tomorrow or never.
//!
//! All of it is beside the project's folder, so it's the same after Pyr's been closed: `<id>.back/<when>/` and `<id>.ahead/<when>/` are its files, `<when>.saves` and the like what
//! was saved, and `<when>.run.json` and `<when>.own.json` say that it's there, and since when. `<id>.run.on` and `<id>.own.on` say which files are on what's saved now.

use super::*;

/// Ways kept of a project, back and on each.
pub(super) const WAYS: usize = 20;
/// As many files are put aside of what a project had saved.
const ASIDE: usize = 40;
/// So long after the person's begun to use another version, what had been saved before that goes back with it (ms).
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
pub enum Saved {
    Run,
    Own,
}

impl Saved {
    const BOTH: [Saved; 2] = [Saved::Run, Saved::Own];

    /// What says since when, beside a way.
    fn since(self) -> &'static str {
        match self {
            Saved::Run => "run.json",
            Saved::Own => "own.json",
        }
    }
}

/// Since when what comes after a way has been on what was saved, and since when the person's been at that (none: they haven't yet).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
struct Since {
    at: i64,
    #[serde(default)]
    used: Option<i64>,
}

impl Since {
    fn is_new(&self) -> bool {
        // (Counted from when they were at it: they'd gone for lunch while an AI was at work, and Undo had its files back and none of what they had saved, and took the one copy
        // of that away. An outside reader, Dec 26. Either way: this PC's clock may have been set.)
        self.used.is_none_or(|t| pyr_proto::now_ms().saturating_sub(t).abs() < NEW)
    }
}

/// The ways that got what was saved as a version began on it ([`Project::begins_on`]), and which files were on that till then.
#[derive(Debug, Default, PartialEq)]
pub struct Given {
    to: Vec<(Way, i64)>,
    before: Option<String>,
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

    /// (None: nothing else has begun on that since. One that's there and can't be read, or was cut off as it was written, says that there's something all the same: it's written last.)
    fn since(&self, way: Way, at: i64, which: Saved) -> Option<Since> {
        let b = there(&self.beside(way, at, which.since())).map_or_else(|_| Some(Vec::new()), |b| b)?;
        Some(serde_json::from_slice(&b).unwrap_or(Since { at: 0, used: None }))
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
        for w in Saved::BOTH {
            self.puts_aside(way, at, w);
            self.lets_go(way, at, w);
        }
        let _ = std::fs::remove_dir_all(from);
    }

    /// What had been saved goes with a way that's used up, and isn't what there is now: they'd been at what came after it for a while, so what they have saved since is theirs. It's the one
    /// copy there is of what was there before, so it's put aside and not thrown away. (The last [`ASIDE`] files of that.)
    fn puts_aside(&self, way: Way, at: i64, which: Saved) {
        if self.since(way, at, which).is_none() || self.saved_as(way, at, which) {
            return;
        }
        let dir = self.dir.with_extension("aside");
        let _ = std::fs::create_dir_all(&dir);
        // (By when it was kept; and after whatever's there by that, which may have been put there in this very moment.)
        let there = self.aside();
        let by = if there.contains(&at) && dir.join(format!("{at}.{}", self.saved(which)[0].1)).exists() { there.last().map_or(at, |last| last + 1) } else { at };
        for (_, what) in self.saved(which) {
            let (from, to) = (self.beside(way, at, what), dir.join(format!("{by}.{what}")));
            let _ = held(|| std::fs::rename(&from, &to));
        }
        let mut all: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        all.sort();
        for old in all.iter().take(all.len().saturating_sub(ASIDE)) {
            let _ = std::fs::remove_file(old);
        }
    }

    /// What's been put aside, by when that was kept, the oldest first ([`saved_then`](Project::saved_then)).
    pub fn aside(&self) -> Vec<i64> {
        let there = std::fs::read_dir(self.dir.with_extension("aside")).into_iter().flatten().flatten();
        let mut v: Vec<i64> = there.filter_map(|e| e.file_name().to_str()?.split_once('.')?.0.parse().ok()).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// What was put aside then is what's saved again, and what's saved now is put aside in its place: that's theirs to say, where a step has left what's saved as it is. (`hold`: as with
    /// a step.) What's there now is kept before anything of it's written over.
    pub fn saved_then(&self, at: i64, hold: impl FnOnce()) -> Result<()> {
        let dir = self.dir.with_extension("aside");
        let of = |at: i64, what: &str| dir.join(format!("{at}.{what}"));
        let with: Vec<Saved> = Saved::BOTH.into_iter().filter(|w| self.saved(*w).iter().any(|(_, what)| of(at, what).exists())).collect();
        if with.is_empty() {
            bail!("What it had saved then isn't there any more.");
        }
        hold();
        let now = self.aside().last().map_or(0, |last| last + 1).max(pyr_proto::now_ms());
        let all: Vec<(PathBuf, &str)> = with.into_iter().flat_map(|w| self.saved(w)).collect();
        for (is, what) in all.iter().filter(|(is, _)| is.exists()) {
            held(|| std::fs::copy(is, of(now, what))).with_context(|| format!("couldn't keep {}", is.display()))?;
        }
        let tmp = self.dir.with_extension("undo.new");
        for (is, what) in &all {
            let was = of(at, what);
            let r = if was.exists() {
                std::fs::copy(&was, &tmp).and_then(|_| held(|| std::fs::rename(&tmp, is)))
            } else if is.exists() {
                held(|| std::fs::remove_file(is))
            } else {
                Ok(())
            };
            r.with_context(|| format!("couldn't write {}", is.display()))?;
        }
        for (_, what) in &all {
            let _ = std::fs::remove_file(of(at, what));
        }
        Ok(())
    }

    /// What had been saved doesn't go with that way any more. (What says it's there first.)
    fn lets_go(&self, way: Way, at: i64, which: Saved) {
        for what in std::iter::once(which.since()).chain(self.saved(which).into_iter().map(|s| s.1)) {
            let _ = std::fs::remove_file(self.beside(way, at, what));
        }
    }

    /// Keeps it as it is now, to come back to: before an AI starts on something, or a file's put in another's place. Nothing's kept twice over. (One that has what was saved before
    /// something else began on that is another: that's what it's there for.)
    pub fn keep(&self) -> Result<()> {
        let files = self.all()?;
        if self.along(Way::Back).last().is_some_and(|at| self.has_nothing_else(*at, &files)) {
            return Ok(());
        }
        self.puts_by(Way::Back, &files).map(drop)
    }

    /// Whether that way back leads to what's there now, and to nothing that was saved.
    fn has_nothing_else(&self, at: i64, files: &Files) -> bool {
        Saved::BOTH.into_iter().all(|w| self.since(Way::Back, at, w).is_none()) && self.leads_to(Way::Back, at, files)
    }

    /// What it has saved, as it is at this moment, goes with that way: what comes after it begins on that now. (All of it, or none.)
    fn goes_with(&self, way: Way, at: i64, which: Saved) -> Result<()> {
        let copied = self.saved(which).into_iter().try_for_each(|(now, what)| {
            let to = self.beside(way, at, what);
            let r = held(|| match std::fs::copy(&now, &to) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && !now.exists() => if to.exists() { std::fs::remove_file(&to) } else { Ok(()) },
                r => r.map(drop),
            });
            r.with_context(|| format!("couldn't keep {}", now.display()))
        });
        let its = self.beside(way, at, which.since());
        let noted = copied.and_then(|()| {
            let b = serde_json::to_vec(&Since { at: pyr_proto::now_ms(), used: None })?;
            std::fs::write(&its, b).with_context(|| format!("couldn't write {}", its.display()))
        });
        if noted.is_err() {
            self.lets_go(way, at, which);
        }
        noted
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

    /// These files of it (`its`: what they go by, the same for the same version of it alone) are about to begin on what's saved: here in the Studio, or in this very Pyr. What that is at this moment goes with each way that leads to something else and has
    /// none of it yet, back or on: it's how things were when what came after that began. This is asked right before each start of it on that, with nothing in between, and where it can't
    /// be done it doesn't begin on that. Which ways those were, for where it doesn't begin after all.
    ///
    /// (Where it's the version that's been on it all along there's nothing to keep: it goes on, and what they save next is no other version's doing.)
    ///
    /// (It was done as an AI handed over what it had written, and went with the last way: nothing went with any where the last led nowhere else, where something had been changed by hand
    /// meanwhile, or where the switch that has it on in this very Pyr was flipped while the AI was at it. An outside reader, Dec 26.)
    pub fn begins_on(&self, which: Saved, files: &Files, its: &str) -> Result<Given> {
        // (A skin saves nothing.)
        if self.sort == Sort::Skin {
            return Ok(Given::default());
        }
        let mut given = Given { to: Vec::new(), before: std::fs::read_to_string(self.on_it(which)).ok() };
        if given.before.as_deref() == Some(its) {
            return Ok(given);
        }
        for way in [Way::Back, Way::On] {
            for at in self.along(way) {
                if self.since(way, at, which).is_some() || self.leads_to(way, at, files) {
                    continue;
                }
                if let Err(e) = self.goes_with(way, at, which) {
                    self.didnt_begin(which, given);
                    return Err(e);
                }
                given.to.push((way, at));
            }
        }
        self.goes_on(which, its);
        Ok(given)
    }

    /// That version is on what's saved, and has been: it goes on. (Where this can't be written it's taken for another the next time it begins: then more is kept than there need be.)
    pub fn goes_on(&self, which: Saved, its: &str) {
        let _ = std::fs::write(self.on_it(which), its);
    }

    /// Where it's said which files are on what's saved.
    fn on_it(&self, which: Saved) -> PathBuf {
        self.dir.with_extension(match which {
            Saved::Run => "run.on",
            Saved::Own => "own.on",
        })
    }

    /// It didn't begin on it: what there is goes on being the one before's, and what the next one begins on is still to come.
    pub fn didnt_begin(&self, which: Saved, given: Given) {
        given.to.into_iter().for_each(|(way, at)| self.lets_go(way, at, which));
        let its = self.on_it(which);
        let _ = given.before.map_or_else(|| std::fs::remove_file(&its), |b| std::fs::write(&its, b));
    }

    /// The person's at it, as it's been since something else began on what's saved: ten minutes from here on, that's theirs.
    pub fn used(&self, which: Saved) {
        for way in [Way::Back, Way::On] {
            for at in self.along(way) {
                if let Some(s) = self.since(way, at, which).filter(|s| s.used.is_none()) {
                    let _ = serde_json::to_vec(&Since { used: Some(pyr_proto::now_ms()), ..s }).map(|b| std::fs::write(self.beside(way, at, which.since()), b));
                }
            }
        }
    }

    /// Whoever was at it is done. With nothing changed in the end there's no way back from it: pressed then, Undo had what was done since.
    pub fn is_done(&self) {
        let Ok(now) = self.all() else { return };
        while let Some(at) = self.along(Way::Back).last().copied().filter(|at| self.has_nothing_else(*at, &now)) {
            self.used_up(Way::Back, at);
            // (One that can't be taken away isn't asked for again and again.)
            if self.along(Way::Back).last() == Some(&at) {
                break;
            }
        }
    }

    /// Whether these are the files a way leads to. (In whatever order they were read.)
    fn leads_to(&self, way: Way, at: i64, files: &Files) -> bool {
        self.kept(way, at).all().is_ok_and(|k| k.len() == files.len() && k.iter().all(|f| files.contains(f)))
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
            let was = self.kept(way, at).all()?;
            let with: Vec<Saved> = Saved::BOTH.into_iter().filter(|w| self.since(way, at, *w).is_some_and(|s| s.is_new())).collect();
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
            let saved = with.iter().filter(|w| self.since(other, by, **w).is_some()).map(|w| self.saved_again(other, by, *w)).fold(true, |all, r| all && r.is_ok());
            let files = self.all().and_then(|half| self.becomes(&half, &now)).is_ok();
            // (Where that couldn't be done either, there's no other copy of it: it's there to be gone on to.)
            if saved && files {
                self.used_up(other, by);
            }
            return Err(e);
        }
        self.used_up(way, at);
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

    /// Makes it as it'd be so long on.
    fn later(p: &Project, ms: i64) {
        for (way, which) in [Way::Back, Way::On].into_iter().flat_map(|w| Saved::BOTH.map(|s| (w, s))) {
            for at in p.along(way) {
                if let Some(s) = p.since(way, at, which) {
                    let s = Since { at: s.at - ms, used: s.used.map(|t| t - ms) };
                    std::fs::write(p.beside(way, at, which.since()), serde_json::to_vec(&s).unwrap()).unwrap();
                }
            }
        }
    }

    /// The person's been at it for ten minutes, here and there.
    fn ten_minutes(p: &Project) {
        Saved::BOTH.into_iter().for_each(|w| p.used(w));
        later(p, NEW);
    }

    /// It begins as it is now, here in the Studio or in this very Pyr. Whether that was on what's saved for the first time after some way.
    fn begins(p: &Project, which: Saved) -> bool {
        let its = p.read("main.js").map(|b| String::from_utf8(b).unwrap()).unwrap_or_default();
        !p.begins_on(which, &p.most_of_it(), &its).unwrap().to.is_empty()
    }

    fn both_begin(p: &Project) {
        Saved::BOTH.into_iter().for_each(|w| _ = begins(p, w));
    }

    /// A step, and what's there then begins, as it does in the Studio and in one's own Pyr.
    fn back(p: &Project, hold: impl FnOnce()) -> bool {
        let r = p.back(hold).unwrap();
        both_begin(p);
        r
    }

    fn on(p: &Project, hold: impl FnOnce()) -> bool {
        let r = p.on(hold).unwrap();
        both_begin(p);
        r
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

    /// What they had saved comes back with a step while the version that's undone is new to them: as it was when that began on it, and not when it was begun to be written. And on
    /// again, as it was after all.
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
        begins(&p, Saved::Run);
        has.own("list a b c");
        begins(&p, Saved::Own);
        // (It wrote over both. Begun here again, after a change by hand: that's not what they had before.)
        has.run("");
        has.own("");
        assert!(!begins(&p, Saved::Own));
        let held = std::cell::Cell::new(0);
        let hold = || held.set(held.get() + 1);
        assert!(back(&p, hold));
        assert_eq!((js(&p), has.is(), held.get()), (one.clone(), now("best 4", "list a b c"), 1));
        assert!(on(&p, hold));
        assert_eq!((js(&p), has.is(), held.get()), ("// two".into(), now("", ""), 2));
        assert!(back(&p, hold));
        assert_eq!((js(&p), has.is(), held.get()), (one.clone(), now("best 4", "list a b c"), 3));
        // What's done in the one that was gone back to is there when that's gone back to again.
        has.run("best 5");
        assert!(on(&p, hold) && has.is().0.is_empty() && back(&p, hold));
        assert_eq!((js(&p), has.is().0), (one.clone(), "best 5".into()));
        // Once they've been at it for ten minutes it's all theirs, and its files alone come and go. Nobody's to hold on to anything.
        ten_minutes(&p);
        held.set(0);
        assert!(on(&p, hold));
        assert_eq!((js(&p), has.is().0, held.get()), ("// two".into(), "best 5".into(), 0));
        // (That began on it just now, though.)
        has.run("");
        assert!(back(&p, hold));
        assert_eq!((js(&p), has.is().0, held.get()), (one, "best 5".into(), 1));
        // Nothing had been saved by then.
        writes(&p, "// three");
        for (at, _) in p.saved(Saved::Run) {
            std::fs::remove_file(at).unwrap();
        }
        begins(&p, Saved::Run);
        has.run("best 1");
        assert!(back(&p, hold) && !p.saves().exists());
        let _ = std::fs::remove_dir_all(c);
    }

    /// They'd gone for lunch while an AI was at work: what they had is there with Undo however long after that is. It's only once they've been at the new one for a while that what they
    /// have is theirs. (Ten minutes after the AI was done, Undo had its files back, and took away the one copy there was of what had been saved.)
    #[test]
    fn whoevers_away_loses_nothing() {
        let (c, p) = project("away", Sort::Plugin);
        let has = Has(&p);
        let one = js(&p);
        let both = |t: &str| {
            has.run(t);
            has.own(t);
        };
        both("a long list");
        writes(&p, "// two");
        both_begin(&p);
        both("");
        later(&p, 48 * NEW);
        assert!(back(&p, || ()));
        assert_eq!((js(&p), has.is()), (one.clone(), now("a long list", "a long list")));
        assert!(on(&p, || ()) && has.is() == now("", ""));
        // Back from lunch, and at it for five minutes.
        p.used(Saved::Run);
        later(&p, NEW / 2);
        p.used(Saved::Run);
        assert!(back(&p, || ()) && has.is() == now("a long list", "a long list"));
        // At one of the two for ten, and not at the other yet.
        assert!(on(&p, || ()));
        both("milk");
        p.used(Saved::Own);
        later(&p, NEW / 2);
        p.used(Saved::Own);
        later(&p, NEW / 2);
        assert!(back(&p, || ()));
        assert_eq!((js(&p), has.is()), (one, now("a long list", "milk")));
        // (That they'd had a list before is known yet, for whoever looks for it: it was the one copy of that. What came back isn't there twice.)
        let aside = || {
            let mut v: Vec<(String, String)> = std::fs::read_dir(p.dir.with_extension("aside")).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().split_once('.').unwrap().1.to_string(), std::fs::read_to_string(e.path()).unwrap())).collect();
            v.sort();
            v
        };
        assert_eq!(aside(), ["own", "timers", "version"].map(|w| (w.to_string(), "a long list".to_string())));
        // They want that back too: it is, and what was there now is put aside for it. That goes on as often as they like.
        let at = p.aside();
        assert_eq!(at.len(), 1);
        assert!(p.saved_then(17, || panic!("nothing's held for nothing")).is_err());
        p.saved_then(at[0], || ()).unwrap();
        assert_eq!((has.is(), aside()), (now("a long list", "a long list"), ["own", "timers", "version"].map(|w| (w.to_string(), "milk".to_string())).to_vec()));
        p.saved_then(p.aside()[0], || ()).unwrap();
        assert_eq!(has.is(), now("a long list", "milk"));
        std::thread::sleep(std::time::Duration::from_millis(5));
        for n in 0..ASIDE {
            writes(&p, &format!("// {n}"));
            has.run(&format!("{n}"));
            begins(&p, Saved::Run);
            has.run("");
            ten_minutes(&p);
            assert!(back(&p, || ()));
        }
        assert!(aside().len() == ASIDE && aside().iter().all(|(w, _)| w == "saves"));
        // Cut off in the middle of its being noted since when: it's there, and comes back.
        writes(&p, "// three");
        has.run("another long list");
        begins(&p, Saved::Run);
        has.run("");
        std::fs::write(p.beside(Way::Back, *p.ways_back().last().unwrap(), Saved::Run.since()), "{\"at\":17").unwrap();
        assert!(back(&p, || ()) && has.is().0 == "another long list");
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
        begins(&p, Saved::Run);
        // (It didn't start as it's on here: the one before is on still, and saves.)
        has.run("");
        has.own("list a b");
        assert!(back(&p, || ()));
        assert_eq!((js(&p).as_str(), has.is()), ("// two, which begins with nothing", now("best 4", "list a b")));
        has.run("");
        has.own("");
        assert!(back(&p, || ()));
        assert_eq!((js(&p), has.is()), (one.clone(), now("best 4", "list a b")));
        // Undone while it was still being written.
        writes(&p, "// four");
        has.own("list a b c");
        assert!(back(&p, || panic!("nothing of theirs runs in that")));
        assert_eq!((js(&p), has.is()), (one, now("best 4", "list a b c")));
        // It was off here, or didn't start: it begins days later, for the first time. What there was here till then comes back with it.
        writes(&p, "// five");
        begins(&p, Saved::Run);
        ten_minutes(&p);
        has.own("list a b c d");
        // (It doesn't start after all, and the one before goes on.)
        let given = p.begins_on(Saved::Own, &p.most_of_it(), &js(&p)).unwrap();
        assert!(!given.to.is_empty());
        p.didnt_begin(Saved::Own, given);
        has.own("list a b c d e");
        assert!(begins(&p, Saved::Own));
        has.own("");
        assert!(back(&p, || ()));
        assert_eq!(has.is().1, "list a b c d e");
        // Days after that, one they've changed by hand begins here again: that's theirs.
        writes(&p, "// six");
        both_begin(&p);
        ten_minutes(&p);
        has.own("list f");
        p.write("main.js", b"// six and a half").unwrap();
        assert!(!begins(&p, Saved::Own));
        assert!(back(&p, || ()));
        assert_eq!(has.is().1, "list f");
        let _ = std::fs::remove_dir_all(c);
    }

    /// Whichever way back there is by then, and wherever the last of them leads: what they had goes with each that had none of it. They've typed the next wish while an AI was at the one
    /// before; an AI was to write something that couldn't be written; and it was switched on here while the AI was at it.
    #[test]
    fn whatever_ways_there_are_nothings_lost() {
        let (c, p) = project("next", Sort::Plugin);
        let has = Has(&p);
        let one = js(&p);
        has.run("best 4");
        has.own("list a");
        writes(&p, "// two");
        // (The last leads to what's there already, and is no way back of itself.)
        p.keep().unwrap();
        both_begin(&p);
        has.run("");
        has.own("");
        p.write("main.js", b"// three").unwrap();
        both_begin(&p);
        assert!(back(&p, || ()) && js(&p) == "// two" && has.is() == now("", "") && back(&p, || ()));
        assert_eq!((js(&p), has.is()), (one.clone(), now("best 4", "list a")));
        // Its half is on here for a moment, as the switch is flipped: that's no reason to have what it made of the list back.
        writes(&p, "// half of four");
        begins(&p, Saved::Own);
        has.own("");
        p.write("main.js", b"// four").unwrap();
        begins(&p, Saved::Run);
        begins(&p, Saved::Own);
        has.run("");
        assert!(back(&p, || ()));
        assert_eq!((js(&p), has.is()), (one, now("best 4", "list a")));
        let _ = std::fs::remove_dir_all(c);
    }

    /// What's on in their own Pyr goes on as it was while an AI's version comes and goes in the Studio: what they add to their list meanwhile is no other version's doing, and stays.
    #[test]
    fn one_that_goes_on_is_no_other_version() {
        let (c, p) = project("goes-on", Sort::Plugin);
        let has = Has(&p);
        let one = js(&p);
        both_begin(&p);
        has.run("best 4");
        has.own("milk");
        writes(&p, "// two");
        begins(&p, Saved::Run);
        has.run("");
        // (Undone before it was ever on there, and it's told to go on as it is now: that's as it was.)
        assert!(back(&p, || ()));
        has.own("milk, bread");
        p.used(Saved::Own);
        assert!(p.on(|| ()).unwrap());
        assert_eq!((js(&p).as_str(), has.is()), ("// two", now("", "milk, bread")));
        // Begun there now, it has that to go back to.
        both_begin(&p);
        has.own("");
        assert!(back(&p, || ()));
        assert_eq!((js(&p), has.is()), (one, now("best 4", "milk, bread")));
        let _ = std::fs::remove_dir_all(c);
    }

    /// Where what's saved can't be kept, it's said, and no way has the half of it: it isn't to begin on that then.
    #[test]
    fn it_begins_on_nothing_that_cant_be_kept() {
        let (c, p) = project("full", Sort::Plugin);
        let has = Has(&p);
        let one = js(&p);
        has.run("best 4");
        has.own("list a");
        writes(&p, "// two");
        let at = p.ways_back()[0];
        // (There's a folder in the way of one of them.)
        std::fs::create_dir_all(p.beside(Way::Back, at, "timers").join("a")).unwrap();
        assert!(p.begins_on(Saved::Own, &p.all().unwrap(), "two").unwrap_err().to_string().contains("couldn't keep"));
        assert!(p.since(Way::Back, at, Saved::Own).is_none() && !p.beside(Way::Back, at, "own").exists());
        begins(&p, Saved::Run);
        has.run("");
        assert!(back(&p, || ()));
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
        begins(&p, Saved::Run);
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
        let done = |p: &Project| {
            p.is_done();
            begins(p, Saved::Run);
        };
        has.run("best 4");
        writes(&p, "// two");
        p.write("main.js", one.as_bytes()).unwrap();
        done(&p);
        assert!(p.ways_back().is_empty());
        writes(&p, "// three");
        done(&p);
        has.run("");
        p.write("main.js", one.as_bytes()).unwrap();
        begins(&p, Saved::Run);
        assert!(back(&p, || ()));
        assert_eq!((js(&p), has.is().0), (one.clone(), "best 4".into()));
        assert!(on(&p, || ()) && has.is().0.is_empty() && back(&p, || ()));
        assert!(!back(&p, || ()));
        // It's told to put it back, and to do something else then: each has its own.
        writes(&p, "// four");
        done(&p);
        has.run("best 0");
        writes(&p, &one);
        done(&p);
        has.run("best 1");
        writes(&p, "// five");
        done(&p);
        has.run("best 2");
        for (text, best) in [(one.as_str(), "best 1"), ("// four", "best 0"), (one.as_str(), "best 4")] {
            assert!(back(&p, || ()));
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
        begins(&p, Saved::Run);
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
        for w in Saved::BOTH {
            assert!(!begins(&p, w));
        }
        assert_eq!(std::fs::read_dir(p.ways(Way::Back)).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(c);
    }
}
