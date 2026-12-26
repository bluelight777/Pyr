//! A project's ways back and on: as it was before an AI started on something, to go back to ([`Project::back`]), and as it was before that again ([`Project::on`]), a step at a
//! time, each as far as it goes. What a step leaves is kept with the other way first, so nothing's lost by pressing either, however often.
//!
//! With a way goes what had been saved right before something else first began on that after it: a new version may begin by writing over it all. That's seen to where a version's
//! begun, whoever made it and however it came to be there ([`Project::begins_on`]): when it was left to whatever had made the change, there was always one more road past it. It comes
//! back with the step where the version that's gone to would miss something in what's saved now ([`fits`]: a list that's empty, or that's kept in another way), and while what came
//! after is new: till the person's used that for ten minutes in all ([`NEW`], [`Project::used`]). Else what's saved stays: they'd gone back for the old look, and what they'd added to
//! their list since was gone from it. What doesn't come back is put aside, and so is what there was where a version begins that nobody can go back from ([`ASIDE`]): there's always a
//! copy, and only they know which one they want ([`Project::saved_then`]). There's two of what's saved ([`Saved`]), and another version may begin on the one today, and on the other tomorrow or never.
//!
//! All of it is beside the project's folder, so it's the same after Pyr's been closed: `<id>.back/<when>/` and `<id>.ahead/<when>/` are its files, `<when>.saves` and the like what
//! was saved, and `<when>.run.json` and `<when>.own.json` say that it's there, and since when. `<id>.run.on` and `<id>.own.on` say which files are on what's saved now.

use super::*;
use serde_json::Value;

/// Ways kept of a project, back and on each.
pub(super) const WAYS: usize = 20;
/// As many copies are put aside of what a project had saved, and so often at most where that's done for a version somebody types (ms): an evening of that pushed the good one out.
const ASIDE: usize = 20;
const EACH_ASIDE: i64 = 600_000;
/// Till the person's used another version in so many minutes, what had been saved before that goes back with it.
const NEW: u32 = 10;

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

/// Since when what comes after a way has been on what was saved, and in how many minutes since the person's done something in that.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
struct Since {
    at: i64,
    used: u32,
    /// Which version that was, by what it goes by.
    by: String,
}

impl Since {
    fn is_new(&self) -> bool {
        // (By what they've done, and by no clock: they'd gone for lunch while an AI was at work, and Undo had its files back and none of what they had saved, and took the one copy of
        // that away. An outside reader, Dec 26.)
        self.used < NEW
    }
}

/// One thing at a time is done to what's kept, whichever thread it's done on: the one for the Studio's files, or one that starts what's on in one's own Pyr.
static ONE: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

/// Whether a version from before finds all it knows of in what's saved now: each thing's there and of the same kind, no list is shorter, no number lower, and nothing's empty that
/// wasn't. (Their best was 900. The new one forgot it, and they'd scored 1 in that before they went back: 1 isn't what they had.)
fn fits(was: &Value, is: &Value) -> bool {
    let nothing = |v: &Value| match v {
        Value::Null | Value::Bool(false) => true,
        Value::Bool(true) => false,
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
    };
    match (was, is) {
        // (Whatever's there now, there was nothing; or it's a switch.)
        (Value::Null, _) | (Value::Bool(_), Value::Bool(_)) => true,
        (Value::Number(a), Value::Number(b)) => nothing(was) || a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| b >= a),
        (Value::String(_), Value::String(_)) => nothing(was) || !nothing(is),
        (Value::Array(a), Value::Array(b)) => a.len() <= b.len() && a.iter().zip(b).all(|(a, b)| fits(a, b)),
        (Value::Object(a), Value::Object(b)) => a.iter().all(|(k, v)| nothing(v) || b.get(k).is_some_and(|b| fits(v, b))),
        _ => false,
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
        Some(serde_json::from_slice(&b).unwrap_or_default())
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
            if self.puts_aside(way, at, w) {
                self.lets_go(way, at, w);
            }
        }
        let _ = std::fs::remove_dir_all(from);
    }

    /// What had been saved goes with a way that's used up, and what there is now hasn't all of that: it's put aside, and not thrown away. False: it couldn't be, so it stays where it is.
    fn puts_aside(&self, way: Way, at: i64, which: Saved) -> bool {
        if self.since(way, at, which).is_none() || self.has_all_of(way, at, which) {
            return true;
        }
        // (By when it was kept; and after whatever's there by that, which may have been put there in this very moment.)
        let by = if self.put_aside(at, self.saved(which)[0].1).exists() { self.aside().last().map_or(at, |last| last + 1) } else { at };
        let moved = std::fs::create_dir_all(self.dir.with_extension("aside")).and_then(|()| {
            self.saved(which).into_iter().filter(|(_, what)| self.beside(way, at, what).exists()).try_for_each(|(_, what)| held(|| std::fs::rename(self.beside(way, at, what), self.put_aside(by, what))))
        });
        if let Err(e) = &moved {
            tracing::warn!("what {} had saved couldn't be put aside: {e}", self.id);
        }
        self.sweeps_aside();
        moved.is_ok()
    }

    fn put_aside(&self, at: i64, what: &str) -> PathBuf {
        self.dir.with_extension("aside").join(format!("{at}.{what}"))
    }

    /// (The oldest go, and all there is of each: counted by its files, one with a plugin's timers and its version pushed two others out.)
    fn sweeps_aside(&self) {
        let all = self.aside();
        for old in all.iter().take(all.len().saturating_sub(ASIDE)) {
            for (_, what) in Saved::BOTH.into_iter().flat_map(|w| self.saved(w)) {
                let _ = std::fs::remove_file(self.put_aside(*old, what));
            }
        }
    }

    /// Another version begins, and no way there is takes what's saved with it (somebody types, and that makes none): a copy's put aside, if the last there is hasn't got all of it and
    /// isn't from a moment ago.
    fn copies_aside(&self, which: Saved) -> Result<()> {
        let (now, first) = (pyr_proto::now_ms(), self.saved(which)[0].clone());
        let last = self.aside().into_iter().rev().find(|at| self.put_aside(*at, first.1).exists());
        if !first.0.exists() || last.is_some_and(|at| (now - at).abs() < EACH_ASIDE || std::fs::read(self.put_aside(at, first.1)).ok() == std::fs::read(&first.0).ok()) {
            return Ok(());
        }
        std::fs::create_dir_all(self.dir.with_extension("aside"))?;
        let at = self.aside().last().map_or(0, |last| last + 1).max(now);
        for (is, what) in self.saved(which).into_iter().filter(|(is, _)| is.exists()) {
            held(|| std::fs::copy(&is, self.put_aside(at, what))).with_context(|| format!("couldn't keep {}", is.display()))?;
        }
        self.sweeps_aside();
        Ok(())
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
        let _one = ONE.lock();
        let of = |at: i64, what: &str| self.put_aside(at, what);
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
        // (It's no version's that's been on it.)
        self.nobodys(Saved::Run);
        self.nobodys(Saved::Own);
        Ok(())
    }

    /// What had been saved doesn't go with that way any more. What says it's there goes first, and with that there still the rest stays: a note with nothing beside it says that nothing had
    /// been saved.
    fn lets_go(&self, way: Way, at: i64, which: Saved) {
        let gone = |what: &str| {
            let is = self.beside(way, at, what);
            held(|| std::fs::remove_file(&is)).is_ok() || !is.exists()
        };
        if gone(which.since()) {
            self.saved(which).into_iter().for_each(|(_, what)| _ = gone(what));
        }
    }

    /// Keeps it as it is now, to come back to: before an AI starts on something, or a file's put in another's place. Nothing's kept twice over. (One that has what was saved before
    /// something else began on that is another: that's what it's there for.)
    pub fn keep(&self) -> Result<()> {
        let _one = ONE.lock();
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
    fn goes_with(&self, way: Way, at: i64, which: Saved, by: &str) -> Result<()> {
        let copied = self.saved(which).into_iter().try_for_each(|(now, what)| {
            let to = self.beside(way, at, what);
            // (Which version was on is said as the step's taken; by the time another begins on what's saved, it's that one that's on.)
            if what == "version" && to.exists() {
                return Ok(());
            }
            let r = held(|| match std::fs::copy(&now, &to) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && !now.exists() => if to.exists() { std::fs::remove_file(&to) } else { Ok(()) },
                r => r.map(drop),
            });
            r.with_context(|| format!("couldn't keep {}", now.display()))
        });
        let its = self.beside(way, at, which.since());
        let noted = copied.and_then(|()| {
            let b = serde_json::to_vec(&Since { at: pyr_proto::now_ms(), used: 0, by: by.to_string() })?;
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
        let _one = ONE.lock();
        let mut given = Given { to: Vec::new(), before: std::fs::read_to_string(self.on_it(which)).ok() };
        if given.before.as_deref() == Some(its) {
            return Ok(given);
        }
        for way in [Way::Back, Way::On] {
            for at in self.along(way) {
                if self.since(way, at, which).is_some() || self.leads_to(way, at, files) {
                    continue;
                }
                if let Err(e) = self.goes_with(way, at, which, its) {
                    self.takes_back(which, given);
                    return Err(e);
                }
                given.to.push((way, at));
            }
        }
        if given.to.is_empty() {
            self.copies_aside(which)?;
        }
        self.is_on(which, its);
        Ok(given)
    }

    /// That version is on what's saved, and has been: it goes on. (Another may have been about to begin, and Pyr was closed in that very moment: what was kept for that is let go of, as
    /// this one saves more.)
    pub fn goes_on(&self, which: Saved, its: &str) {
        let _one = ONE.lock();
        let noted = std::fs::read_to_string(self.on_it(which)).ok().filter(|n| n != its);
        for (way, at) in [Way::Back, Way::On].into_iter().flat_map(|way| self.along(way).into_iter().map(move |at| (way, at))) {
            if noted.is_some() && self.since(way, at, which).is_some_and(|s| Some(&s.by) == noted.as_ref()) && self.puts_aside(way, at, which) {
                self.lets_go(way, at, which);
            }
        }
        self.is_on(which, its);
    }

    /// (Where this can't be written it's nobody's, and what begins next is taken for another: then more is kept than there need be.)
    fn is_on(&self, which: Saved, its: &str) {
        if std::fs::write(self.on_it(which), its).is_err() {
            self.nobodys(which);
        }
    }

    fn nobodys(&self, which: Saved) {
        let is = self.on_it(which);
        let _ = held(|| std::fs::remove_file(&is));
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
        let _one = ONE.lock();
        self.takes_back(which, given);
    }

    fn takes_back(&self, which: Saved, given: Given) {
        given.to.into_iter().for_each(|(way, at)| self.lets_go(way, at, which));
        given.before.map_or_else(|| self.nobodys(which), |b| self.is_on(which, &b));
    }

    /// The person's done something in it, as it's been since something else began on what's saved: that's another minute of theirs. (Asked once a minute, for as long as they do.)
    pub fn used(&self, which: Saved) {
        let _one = ONE.lock();
        for way in [Way::Back, Way::On] {
            for at in self.along(way) {
                if let Some(s) = self.since(way, at, which).filter(Since::is_new) {
                    let _ = serde_json::to_vec(&Since { used: s.used + 1, ..s }).map(|b| std::fs::write(self.beside(way, at, which.since()), b));
                }
            }
        }
    }

    /// Whoever was at it is done. With nothing changed in the end there's no way back from it: pressed then, Undo had what was done since.
    pub fn is_done(&self) {
        let _one = ONE.lock();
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

    /// Whether what it has saved now has all that went with that way ([`fits`]). (What it's to be woken for, and which version that was, go with it whatever they are.)
    fn has_all_of(&self, way: Way, at: i64, which: Saved) -> bool {
        let (now, what) = self.saved(which)[0].clone();
        let (Ok(now), Ok(was)) = (there(&now), there(&self.beside(way, at, what))) else { return false };
        if was == now {
            return true;
        }
        // (Nothing had been saved by then. What can't be read by what's in it has nothing anybody could find.)
        let read = |b: Option<Vec<u8>>| b.map_or(Some(Value::Null), |b| serde_json::from_slice(&b).ok());
        read(was).zip(read(now)).is_some_and(|(was, now)| fits(&was, &now))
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
        let _one = ONE.lock();
        let now = self.all()?;
        let mut to = None;
        for at in self.along(way).into_iter().rev() {
            let was = self.kept(way, at).all()?;
            let with: Vec<Saved> = Saved::BOTH.into_iter().filter(|w| self.since(way, at, *w).is_some_and(|s| s.is_new()) && !self.has_all_of(way, at, *w)).collect();
            // (Its files may be put back by hand already, and what had been saved isn't.)
            if was != now || !with.is_empty() {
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
            with.iter().try_for_each(|w| self.goes_with(other, by, *w, ""))?;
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
        // What they've saved stays as it is where nothing of it's gone, and the version that's on that in their own Pyr is the one that was on it then: with the one that's just been undone
        // named there, that went on, in the project it wasn't in any more.
        let was = self.beside(way, at, "version");
        if !with.contains(&Saved::Own) && was.exists() {
            // (And the one that's on now goes with the way back to this.)
            let is = self.own_version();
            let _ = if is.exists() { held(|| std::fs::copy(&is, self.beside(other, by, "version"))) } else { Ok(0) };
            if held(|| std::fs::copy(&was, &is)).is_ok() {
                self.nobodys(Saved::Own);
            }
        }
        self.used_up(way, at);
        // (What's saved is another's again. Undone while it was off in their own Pyr, and written anew just as it was, the one that had emptied their list was taken for the one that had been
        // on it all along.)
        with.into_iter().for_each(|w| self.nobodys(w));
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

    /// The person's used it for ten minutes, here and there.
    fn ten_minutes(p: &Project) {
        Saved::BOTH.into_iter().for_each(|w| minutes(p, w, NEW));
    }

    fn minutes(p: &Project, which: Saved, n: u32) {
        (0..n).for_each(|_| p.used(which));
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
        fn run_is(&self) -> String {
            std::fs::read_to_string(self.0.saves()).unwrap_or_default()
        }
        fn is(&self) -> (String, String) {
            // (Which version's on it is another matter: that goes with a step also where what's saved stays as it is.)
            let v: Vec<String> = self.0.saved(Saved::Own).iter().filter(|(_, what)| *what != "version").map(|(at, _)| std::fs::read_to_string(at).unwrap_or_default()).collect();
            assert!(v.len() == 2 && v[0] == v[1], "{v:?}");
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

    /// Nothing of what they've saved is gone, so it stays as it is; and the version that's on it in their own Pyr is the one that was on it then, there and back.
    #[test]
    fn the_version_that_was_on_it_goes_on() {
        let (c, p) = project("version", Sort::Plugin);
        let saves = |t: &str, v: &str| {
            for (at, what) in p.saved(Saved::Own) {
                std::fs::write(at, if what == "version" { v } else { t }).unwrap();
            }
        };
        let on_it = || (std::fs::read_to_string(p.own().0).unwrap(), std::fs::read_to_string(p.own_version()).unwrap());
        saves("{\"n\":1}", "one");
        writes(&p, "// two");
        begins(&p, Saved::Own);
        saves("{\"n\":5}", "two");
        assert!(back(&p, || panic!("nothing's to be held: what's saved stays")));
        assert_eq!(on_it(), ("{\"n\":5}".into(), "one".into()));
        assert!(on(&p, || panic!("nor now")));
        assert_eq!(on_it(), ("{\"n\":5}".into(), "two".into()));
        let _ = std::fs::remove_dir_all(c);
    }

    /// They'd gone for lunch while an AI was at work: what they had is there with Undo however long after that is, and so it is when they'd used the new one for a while before they went.
    /// It's only once that's ten minutes in all that what they have is theirs. (Ten minutes after the AI was done, Undo had its files back, and took away the one copy there was of what had
    /// been saved.)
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
        assert!(back(&p, || ()));
        assert_eq!((js(&p), has.is()), (one.clone(), now("a long list", "a long list")));
        assert!(on(&p, || ()) && has.is() == now("", ""));
        minutes(&p, Saved::Run, NEW - 1);
        assert!(back(&p, || ()) && has.is() == now("a long list", "a long list"));
        // One of the two they've used for ten minutes, and the other for nine.
        assert!(on(&p, || ()));
        both("milk");
        minutes(&p, Saved::Own, NEW);
        minutes(&p, Saved::Run, NEW - 1);
        assert!(back(&p, || ()));
        assert_eq!((js(&p), has.is()), (one, now("a long list", "milk")));
        // (That they'd had a list before is known yet, for whoever looks for it: it was the one copy of that. What came back isn't there twice.)
        let aside = || {
            let mut v: Vec<(String, String)> = std::fs::read_dir(p.dir.with_extension("aside")).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().split_once('.').unwrap().1.to_string(), std::fs::read_to_string(e.path()).unwrap())).collect();
            v.sort();
            v
        };
        let all_of = |t: &str| ["own", "timers", "version"].iter().all(|w| aside().contains(&(w.to_string(), t.to_string())));
        assert!(all_of("a long list"), "{:?}", aside());
        // They want that back too: it is, and what was there now is put aside for it. That goes on as often as they like.
        let when = |t: &str| *p.aside().iter().find(|a| std::fs::read_to_string(p.put_aside(**a, "own")).is_ok_and(|x| x == t)).unwrap();
        assert!(p.saved_then(17, || panic!("nothing's held for nothing")).is_err());
        p.saved_then(when("a long list"), || ()).unwrap();
        assert!(has.is() == now("a long list", "a long list") && ["own", "timers"].iter().all(|w| aside().contains(&(w.to_string(), "milk".into()))), "{:?} {:?}", has.is(), aside());
        p.saved_then(when("milk"), || ()).unwrap();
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
        assert!(aside().len() == ASIDE && aside().iter().all(|(w, _)| w == "saves"), "{:?}", aside());
        // Cut off in the middle of its being noted since when: it's there, and comes back.
        writes(&p, "// three");
        has.run("another long list");
        begins(&p, Saved::Run);
        has.run("");
        std::fs::write(p.beside(Way::Back, *p.ways_back().last().unwrap(), Saved::Run.since()), "{\"at\":17,\"used\":1").unwrap();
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

    /// What's saved stays where a version from before finds all it knows of in that, whoever's added to it and however soon: and what's gone from it, or is kept in another way, is no such
    /// thing.
    #[test]
    fn what_still_fits_stays() {
        let v = |s: &str| serde_json::from_str::<Value>(s).unwrap();
        for (was, is, stays) in [
            (r#"{"n":5}"#, r#"{"n":500}"#, true),
            (r#"{"list":["milk"]}"#, r#"{"list":["milk","bread"],"color":"red"}"#, true),
            (r#"{"list":[{"t":"milk","done":false,"by":null}]}"#, r#"{"list":[{"t":"Milk","done":true,"by":"Rae"}]}"#, true),
            (r#"{"list":[],"name":"","best":0,"on":false}"#, "{}", true),
            ("null", r#"{"n":1}"#, true),
            (r#"{"on":true}"#, r#"{"on":false}"#, true),
            (r#"{"best":40}"#, r#"{"best":0}"#, false),
            (r#"{"best":900}"#, r#"{"best":1}"#, false),
            (r#"{"best":-3,"n":2.5}"#, r#"{"best":-3,"n":2.5}"#, true),
            (r#"{"list":["milk","bread"]}"#, r#"{"list":["milk"]}"#, false),
            (r#"{"list":["milk"]}"#, r#"{"list":[{"t":"milk"}]}"#, false),
            (r#"{"list":["milk"]}"#, r#"{"todos":["milk"]}"#, false),
            (r#"{"list":["milk"]}"#, r#"{}"#, false),
            (r#"{"names":{"Rae":4,"Mara":7}}"#, r#"{"names":{"Rae":5,"Mara":7,"Theo":1}}"#, true),
            (r#"{"n":5}"#, "null", false),
            (r#"{"n":5}"#, r#"{"n":"5"}"#, false),
        ] {
            assert_eq!(fits(&v(was), &v(is)), stays, "{was} {is}");
        }
        // They go back for the old look: what they've added since is there yet, and nobody's to hold on to anything. (Weeks of what a plugin had counted by itself went.)
        let (c, p) = project("fits", Sort::Plugin);
        let has = Has(&p);
        let one = js(&p);
        let own = || std::fs::read_to_string(p.own().0).unwrap_or_default();
        has.run(r#"{"list":["milk"]}"#);
        has.own(r#"{"pings":3}"#);
        writes(&p, "// two");
        both_begin(&p);
        has.run(r#"{"list":["milk","bread"]}"#);
        std::fs::write(p.own().0, r#"{"pings":4000}"#).unwrap();
        assert!(back(&p, || panic!("nothing goes back")));
        assert_eq!((js(&p), has.run_is(), own()), (one, r#"{"list":["milk","bread"]}"#.into(), r#"{"pings":4000}"#.into()));
        assert!(p.aside().is_empty(), "nothing's gone, so there's nothing to put by");
        // One that empties the list has it back, and the other's as it was.
        writes(&p, "// three");
        both_begin(&p);
        has.run(r#"{"list":[]}"#);
        assert!(back(&p, || ()));
        assert_eq!((has.run_is(), own()), (r#"{"list":["milk","bread"]}"#.into(), r#"{"pings":4000}"#.into()));
        let _ = std::fs::remove_dir_all(c);
    }

    /// Whatever begins on what's saved, there's a copy of what was there before that: where somebody types there's no way back to have one, and `pyr.saved.list =` over a line that has
    /// something else in it empties a list as well as an AI does. Not each letter's: an evening of that would push the good one out.
    #[test]
    fn theres_a_copy_whoever_wrote_it() {
        let (c, p) = project("typed", Sort::Plugin);
        let has = Has(&p);
        both_begin(&p);
        has.run("a long list");
        for (i, text) in ["// t", "// ty", "// typ"].into_iter().enumerate() {
            p.write("main.js", text.as_bytes()).unwrap();
            assert!(!begins(&p, Saved::Run), "there's no way that takes it");
            has.run(&format!("wiped {i}"));
        }
        let at = p.aside();
        assert_eq!((at.len(), std::fs::read_to_string(p.put_aside(at[0], "saves")).unwrap().as_str()), (1, "a long list"));
        // Ten minutes on there's another of what there is by then, and not the same twice.
        let ago = at[0] - EACH_ASIDE;
        std::fs::rename(p.put_aside(at[0], "saves"), p.put_aside(ago, "saves")).unwrap();
        p.write("main.js", b"// type").unwrap();
        begins(&p, Saved::Run);
        assert_eq!((p.aside().len(), p.aside()[0]), (2, ago));
        p.saved_then(ago, || ()).unwrap();
        assert_eq!(has.run_is(), "a long list");
        let _ = std::fs::remove_dir_all(c);
    }

    /// Undone while it was off in their own Pyr, and then written anew just as it was: it's another's that begins there, and what's saved is kept from it once more. And one that was about to
    /// begin as Pyr was closed never did: what's saved by the one that went on is what the next has a copy of.
    #[test]
    fn whose_it_is_is_known() {
        let (c, p) = project("whose", Sort::Plugin);
        let has = Has(&p);
        has.own("a long list");
        p.goes_on(Saved::Own, "one");
        writes(&p, "// two");
        begins(&p, Saved::Own);
        has.own("");
        assert!(p.back(|| ()).unwrap() && has.is().1 == "a long list");
        writes(&p, "// two");
        assert!(begins(&p, Saved::Own), "it's another's");
        has.own("");
        assert!(p.back(|| ()).unwrap() && has.is().1 == "a long list");
        p.goes_on(Saved::Own, "one");
        writes(&p, "// three");
        begins(&p, Saved::Own);
        // (Pyr was gone there. The one before goes on, for days.)
        p.goes_on(Saved::Own, "one");
        has.own("a longer list");
        begins(&p, Saved::Own);
        has.own("");
        assert!(p.back(|| ()).unwrap());
        assert_eq!(has.is().1, "a longer list");
        let _ = std::fs::remove_dir_all(c);
    }

    /// What can't be put aside isn't thrown away for that.
    #[test]
    fn what_cant_be_put_aside_stays_where_it_is() {
        let (c, p) = project("no-room", Sort::Plugin);
        let has = Has(&p);
        std::fs::write(p.dir.with_extension("aside"), "in the way").unwrap();
        has.run("a long list");
        writes(&p, "// two");
        let at = p.ways_back()[0];
        begins(&p, Saved::Run);
        has.run("");
        ten_minutes(&p);
        assert!(p.back(|| ()).unwrap() && has.run_is().is_empty());
        assert_eq!(std::fs::read_to_string(p.beside(Way::Back, at, "saves")).unwrap(), "a long list");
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
