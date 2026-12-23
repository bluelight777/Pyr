//! Spellcheck for the message box, like Discord's: a red squiggle under misspelled words, and
//! corrections when you right-click one. The dictionaries (Hunspell format; see
//! assets/dict/README.md) are built in and checked on this PC by spellbook, so nothing you type
//! goes anywhere, and Windows and Linux behave the same.
//!
//! (0.16.26, prognostic: "I wish Pyr's spellcheck was more suggestive of correction words") The
//! corrections are worked out by how people misspell and which words they use (`fixes`), and offered as
//! you type: over a misspelled word you've just finished, or clicked, are the likeliest, one click or Tab
//! away (`offers`).

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, mpsc};

use eframe::egui::{self, Color32, Pos2, Stroke, vec2};
use pyr_engine::state::ServerView;

pub struct Lang {
    pub code: &'static str,
    pub name: &'static str,
    aff: &'static str,
    dic: &'static str,
    /// Its everyday words, the most used first.
    common: &'static str,
}

macro_rules! lang {
    ($code:literal, $name:literal, $common:literal) => {
        Lang {
            code: $code,
            name: $name,
            aff: include_str!(concat!("../assets/dict/", $code, ".aff")),
            dic: include_str!(concat!("../assets/dict/", $code, ".dic")),
            common: include_str!(concat!("../assets/dict/common-", $common, ".txt")),
        }
    };
}

/// The languages to pick from (right-click the message box → Languages).
pub const LANGS: &[Lang] = &[
    lang!("en-US", "English (United States)", "en"),
    lang!("en-GB", "English (United Kingdom)", "en"),
    lang!("es", "Español", "es"),
    lang!("fr", "Français", "fr"),
];

/// A language by its code (English (United States) for one we don't have).
pub fn lang(code: &str) -> &'static Lang {
    LANGS.iter().find(|l| l.code == code).unwrap_or(&LANGS[0])
}

/// Chat words no dictionary has, never underlined.
const CHAT_WORDS: &[&str] = &[
    "afk", "ain't", "bc", "brb", "btw", "cuz", "dm", "dms", "dunno", "emote", "emotes", "ez", "fyi", "gg", "ggs", "gif",
    "gifs", "giphy", "gimme", "gl", "glhf", "gonna", "gotta", "hf", "hmu", "idc", "idk", "ikr", "imho", "imo", "pyr",
    "irl", "jk", "kinda", "lemme", "lmao", "lmfao", "lmk", "lol", "nah", "ngl", "noob", "np", "nvm", "omg", "omfg", "pls",
    "plz", "pog", "poggers", "rn", "rofl", "smh", "tbh", "tho", "thx", "ty", "wanna", "wp", "wtf", "xd", "y'all", "ya",
    "yea", "yeah", "yep",
    // (0.16.26: now that a correction's offered as you go, more of what's meant as it's written.)
    "aight", "asap", "atm", "ayy", "bday", "bff", "bro", "bros", "bruh", "cmon", "cya", "dang", "dat", "dis", "dps", "eta", "fam", "ffs", "finna", "fps", "fr", "ftw", "gtg", "hbu", "hella", "hmm",
    "hrs", "huh", "iirc", "ily", "imma", "jpg", "kk", "lfg", "lfm", "meh", "mhm", "mic", "mics", "mins", "mmo", "mmorpg", "mp", "nerf", "nerfed", "nerfs", "noice", "nope", "npc", "npcs", "nty", "ofc", "ok",
    "omw", "oof", "ooh", "oops", "outta", "png", "ppl", "prob", "probs", "pve", "pvp", "qol", "rng", "rpg", "rpgs", "secs", "sheesh", "sorta", "spec", "specs", "srsly", "sry", "sup", "sus", "tbf", "tldr", "tmrw",
    "tryna", "ttyl", "uh", "uhh", "um", "umm", "ur", "vc", "vs", "welp", "whatcha", "whoa", "wut", "wym", "xp", "yall", "yay", "yeet", "yikes", "yo", "yup", "yw",
    // And names of things people here talk about.
    "amd", "android", "bluetooth", "codex", "discord", "firefox", "fortnite", "github", "google", "hearthbound", "hyprland", "intel", "iphone", "linux", "macbook", "minecraft", "netflix", "nintendo", "nvidia",
    "obs", "omarchy", "playstation", "pyropoly", "reddit", "roblox", "spotify", "steam", "tiktok", "twitch", "ubuntu", "valorant", "wifi", "windows", "xbox", "youtube",
];

enum Dict {
    Loading(mpsc::Receiver<Result<spellbook::Dictionary, String>>),
    Ready(Arc<spellbook::Dictionary>),
    Failed,
}

/// Corrections being worked out for a word (on a thread: it takes some 30 ms), or known.
enum Fixes {
    Coming(mpsc::Receiver<Vec<String>>),
    Known(Vec<String>),
}

/// The loaded dictionary, and what's been checked already (the box is looked at every frame).
#[derive(Default)]
pub struct Speller {
    code: &'static str,
    dict: Option<Dict>,
    seen: HashMap<String, bool>,
    /// Words that are right here though no dictionary has them: people's and roles' names,
    /// words you added, chat words. Built for `extra_for`.
    extra: HashSet<String>,
    extra_for: Option<(String, usize, usize, usize)>,
    /// The names among them, as they're written.
    names: Arc<Vec<String>>,
    fixes: HashMap<String, Fixes>,
    /// Words whose corrections were waved away: not offered again.
    left: HashSet<String>,
}

impl Speller {
    /// Use the dictionary for `code`. True once it's loaded: it loads in the background the
    /// first time (a fraction of a second), so typing never waits for it.
    pub fn ready(&mut self, code: &str, ctx: &egui::Context) -> bool {
        let lang = lang(code);
        if self.code != lang.code || self.dict.is_none() {
            self.code = lang.code;
            self.seen.clear();
            self.fixes.clear();
            let (tx, rx) = mpsc::channel();
            let ctx = ctx.clone();
            let spawned = std::thread::Builder::new().name("pyr-spellcheck".into()).spawn(move || {
                let t = std::time::Instant::now();
                let d = spellbook::Dictionary::new(lang.aff, lang.dic).map_err(|e| e.to_string());
                tracing::info!("spellcheck: {} ready in {} ms", lang.code, t.elapsed().as_millis());
                let _ = tx.send(d);
                ctx.request_repaint();
            });
            self.dict = Some(if spawned.is_ok() { Dict::Loading(rx) } else { Dict::Failed });
        }
        if let Some(Dict::Loading(rx)) = &self.dict {
            self.dict = match rx.try_recv() {
                Ok(Ok(d)) => Some(Dict::Ready(Arc::new(d))),
                Ok(Err(e)) => {
                    tracing::warn!("spellcheck: couldn't read the {} dictionary: {e}", self.code);
                    Some(Dict::Failed)
                }
                Err(mpsc::TryRecvError::Empty) => return false,
                Err(mpsc::TryRecvError::Disconnected) => Some(Dict::Failed),
            };
        }
        matches!(self.dict, Some(Dict::Ready(_)))
    }

    /// Names on this server, and words you added, count as spelled right.
    pub fn know(&mut self, s: &ServerView, added: &[String]) {
        let stamp = (s.key.clone(), s.members.len(), s.roles.len(), added.len());
        if self.extra_for.as_ref() == Some(&stamp) {
            return;
        }
        self.extra_for = Some(stamp);
        let mut extra: HashSet<String> = CHAT_WORDS.iter().map(|w| w.to_string()).collect();
        let mut names = Vec::new();
        let all = s.members.keys().map(|u| s.member_name(u)).chain(s.roles.iter().map(|r| r.name.clone()));
        for name in all.chain(added.iter().cloned()) {
            for w in name.split(|c: char| !c.is_alphanumeric() && !is_apostrophe(c)) {
                if !w.is_empty() && extra.insert(normalize(w).to_lowercase()) && w.chars().count() > 2 {
                    names.push(normalize(w));
                }
            }
        }
        self.extra = extra;
        self.names = Arc::new(names);
        self.seen.clear();
        self.fixes.clear();
    }

    /// Whether `word` is spelled right.
    pub fn correct(&mut self, word: &str) -> bool {
        let w = normalize(word);
        if let Some(&ok) = self.seen.get(&w) {
            return ok;
        }
        let lower = w.to_lowercase();
        let ok = self.extra.contains(&lower)
            || lower.strip_suffix("'s").map(|base| self.extra.contains(base)).unwrap_or(false)
            || match &self.dict {
                Some(Dict::Ready(d)) => d.check(&w) || drawn_out(&lower, |w| d.check(w) || self.extra.contains(w)),
                _ => true,
            };
        if self.seen.len() > 20_000 {
            self.seen.clear();
        }
        self.seen.insert(w, ok);
        ok
    }

    /// Corrections for `word`, the likeliest first; none while they're being worked out (`ctx` is told when
    /// they're there).
    pub fn suggest(&mut self, word: &str, ctx: &egui::Context) -> Option<&[String]> {
        let w = normalize(word);
        let Some(Dict::Ready(d)) = &self.dict else { return None };
        if self.fixes.len() > 500 {
            self.fixes.clear();
        }
        let f = self.fixes.entry(w.clone()).or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let (d, names, code, ctx) = (d.clone(), self.names.clone(), self.code, ctx.clone());
            let spawned = std::thread::Builder::new().name("pyr-spellfix".into()).spawn(move || {
                let _ = tx.send(corrections(&d, lang(code), &w, &names));
                ctx.request_repaint();
            });
            if spawned.is_ok() { Fixes::Coming(rx) } else { Fixes::Known(Vec::new()) }
        });
        if let Fixes::Coming(rx) = f {
            match rx.try_recv() {
                Ok(v) => *f = Fixes::Known(v),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => *f = Fixes::Known(Vec::new()),
            }
        }
        match f {
            Fixes::Known(v) => Some(v),
            Fixes::Coming(_) => None,
        }
    }

    /// The misspelled word whose corrections are offered now, of `bad` (see `misspelled`): the one the cursor
    /// (`at`) is in or right after, or the one before the word being typed. Not one they were waved away for.
    pub fn offered(&self, text: &str, bad: &[Range<usize>], at: usize) -> Option<(Range<usize>, String)> {
        let chars: Vec<char> = text.chars().collect();
        let r = bad.iter().rev().find(|r| r.start <= at)?.clone();
        if at > r.end {
            // (A word or so on from it, on the same line: further on, it's been passed over.)
            let since: String = chars.get(r.end..at)?.iter().collect();
            if since.contains('\n') || since.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() > 1 {
                return None;
            }
        }
        let word: String = chars.get(r.clone())?.iter().collect();
        (!self.left.contains(&normalize(&word))).then_some((r, word))
    }

    /// No corrections offered for `word` any more, till Pyr's opened again (it's still underlined).
    pub fn leave(&mut self, word: &str) {
        self.left.insert(normalize(word));
    }

    /// The misspelled words in `text`, as char ranges. The word you're in the middle of typing
    /// (the one ending at `typing_at`) waits until you've moved on from it.
    pub fn misspelled(&mut self, text: &str, typing_at: Option<usize>) -> Vec<Range<usize>> {
        let chars: Vec<char> = text.chars().collect();
        words(text)
            .into_iter()
            .filter(|r| Some(r.end) != typing_at)
            .filter(|r| {
                let w: String = chars[r.clone()].iter().collect();
                !self.correct(&w)
            })
            .collect()
    }
}

/// Corrections for `w`, by dictionary `d` and how people misspell.
fn corrections(d: &spellbook::Dictionary, lang: &Lang, w: &str, names: &[String]) -> Vec<String> {
    let mut theirs = Vec::new();
    d.suggest(w, &mut theirs);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    crate::fixes::fixes(w, lang.code.starts_with("en"), lang.common, &theirs, |w| d.check(w), &names)
}

/// A word drawn out for effect ("sooo", "yesss"), or a laugh ("hahaha"): not a misspelling, if it's a word
/// without that (`ok`).
fn drawn_out(lower: &str, ok: impl Fn(&str) -> bool) -> bool {
    let chars: Vec<char> = lower.chars().collect();
    let laugh = |a: char| chars.len() >= 4 && chars.iter().all(|c| *c == 'h' || *c == a) && chars.contains(&'h') && chars.contains(&a);
    let lol = chars.len() >= 4 && chars[0] == 'l' && chars.contains(&'o') && chars.iter().all(|c| matches!(c, 'l' | 'o'));
    if ['a', 'e', 'i', 'o'].into_iter().any(laugh) || lol {
        return true;
    }
    if !chars.windows(3).any(|w| w[0] == w[1] && w[1] == w[2]) {
        return false;
    }
    // (Its long letters as one, then as two: "soooo" is "so", "coool" is "cool".)
    let short = |most: usize| {
        let mut out = String::new();
        let mut run = 0;
        for (i, c) in chars.iter().enumerate() {
            run = if i > 0 && chars[i - 1] == *c { run + 1 } else { 1 };
            if run <= most {
                out.push(*c);
            }
        }
        out
    };
    ok(&short(1)) || ok(&short(2))
}

fn is_apostrophe(c: char) -> bool {
    c == '\'' || c == '’'
}

/// Curly apostrophes as the dictionaries spell them.
fn normalize(word: &str) -> String {
    word.replace('’', "'")
}

/// The words in `text` worth checking, as char ranges: runs of letters, with apostrophes
/// inside them ("don't"). Links, e-mail addresses, @mentions, #channels, :emoji:, /commands,
/// `code`, words with digits, single letters and other alphabets are left alone.
pub fn words(text: &str) -> Vec<Range<usize>> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut skip = vec![false; n];
    // Code between backticks (```blocks``` too: an odd number of them opens one).
    let mut code = false;
    for (i, c) in chars.iter().enumerate() {
        if *c == '`' {
            code = !code;
        }
        skip[i] = code || *c == '`';
    }
    // Links and addresses: the whole space-separated piece.
    let mut i = 0;
    while i < n {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        while i < n && !chars[i].is_whitespace() {
            i += 1;
        }
        let piece: String = chars[start..i].iter().collect::<String>().to_lowercase();
        let dotted = chars[start..i].windows(3).any(|w| w[0].is_alphanumeric() && w[1] == '.' && w[2].is_alphanumeric());
        let email = piece.chars().skip(1).any(|c| c == '@') && piece.contains('.');
        if piece.contains("://") || piece.starts_with("www.") || email || dotted {
            skip[start..i].iter_mut().for_each(|s| *s = true);
        }
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if !chars[i].is_alphanumeric() {
            i += 1;
            continue;
        }
        let start = i;
        while i < n
            && (chars[i].is_alphanumeric() || is_apostrophe(chars[i]) && chars.get(i + 1).map(|c| c.is_alphabetic()).unwrap_or(false))
        {
            i += 1;
        }
        let r = start..i;
        let before = start.checked_sub(1).map(|p| chars[p]);
        let after = chars.get(i).copied();
        let marked = matches!(before, Some('@' | '#' | ':' | '/' | '\\' | '<' | '&' | '$' | '%' | '_')) || after == Some('_');
        let word = &chars[r.clone()];
        let latin = word.iter().all(|c| (*c as u32) <= 0x24f || is_apostrophe(*c));
        if word.len() >= 2 && !marked && latin && !word.iter().any(|c| c.is_numeric()) && !skip[r.clone()].iter().any(|s| *s) {
            out.push(r);
        }
    }
    out
}

/// The checkable word at char position `at` (a cursor position, so its end counts too).
pub fn word_at(text: &str, at: usize) -> Option<Range<usize>> {
    words(text).into_iter().find(|r| r.start <= at && at <= r.end)
}

/// Red wavy lines under `bad` (char ranges of the galley's text), the galley drawn at `origin`.
pub fn paint_squiggles(painter: &egui::Painter, galley: &egui::Galley, origin: Pos2, bad: &[Range<usize>]) {
    if bad.is_empty() {
        return;
    }
    let stroke = Stroke::new(1.2_f32, Color32::from_rgb(0xf2, 0x4b, 0x4f));
    let mut idx = 0usize;
    for row in &galley.rows {
        // (left, right, baseline) of the run being underlined in this row.
        let mut run: Option<(f32, f32, f32)> = None;
        for g in &row.glyphs {
            if bad.iter().any(|r| r.contains(&idx)) {
                let x0 = row.pos.x + g.pos.x;
                let x1 = x0 + g.advance_width;
                let y = row.pos.y + g.pos.y;
                run = Some(match run {
                    Some((a, _, y)) => (a, x1, y),
                    None => (x0, x1, y),
                });
            } else if let Some((a, b, y)) = run.take() {
                squiggle(painter, origin + vec2(a, y + 3.0), b - a, stroke);
            }
            idx += 1;
        }
        if let Some((a, b, y)) = run.take() {
            squiggle(painter, origin + vec2(a, y + 3.0), b - a, stroke);
        }
        if row.ends_with_newline {
            idx += 1;
        }
    }
}

fn squiggle(painter: &egui::Painter, start: Pos2, width: f32, stroke: Stroke) {
    let mut pts = Vec::new();
    let mut x = 0.0;
    let mut up = false;
    while x <= width + 0.01 {
        pts.push(start + vec2(x, if up { -1.0 } else { 1.0 }));
        up = !up;
        x += 2.0;
    }
    if pts.len() >= 2 {
        painter.add(egui::Shape::line(pts, stroke));
    }
}

/// Corrections offered over a word in the message box.
#[derive(Clone, Debug)]
pub struct Offer {
    /// Where the word is (chars), and what it is.
    pub range: Range<usize>,
    pub word: String,
    pub fixes: Vec<String>,
    /// Where they were shown last.
    pub rect: egui::Rect,
}

/// What was picked of them.
pub enum Took {
    Fix(String),
    /// It's a word: into the dictionary.
    Word,
}

/// Tells typing in the message box from clicking or moving about in it, by what changed since the last frame.
#[derive(Default)]
pub struct Typed {
    chat: (String, pyr_proto::control::ChannelId),
    text: String,
    at: Option<usize>,
    typing: bool,
}

impl Typed {
    /// Whether what's at the cursor is being typed.
    pub fn typing(&mut self, chat: &(String, pyr_proto::control::ChannelId), text: &str, at: Option<usize>) -> bool {
        if self.chat != *chat || self.text != text {
            (self.chat, self.text, self.typing) = (chat.clone(), text.to_string(), true);
        } else if at.is_some() && self.at.is_some() && at != self.at {
            self.typing = false;
        }
        self.at = at.or(self.at);
        self.typing
    }
}

/// Shows `o` over its word, whose top left is `word`: the likeliest first, with Tab by it, the others a little
/// quieter, and a plus that says it's a word. (All in the letters messages are typed in: a skin's bold is what
/// its titles are in, and in one that has capitals only "the" would be offered as "THE".)
pub fn offer(ui: &egui::Ui, o: &mut Offer, word: Pos2) -> Option<Took> {
    use crate::theme;
    use egui::{Align2, Sense, pos2};
    let mut took = None;
    let area = egui::Area::new(egui::Id::new("spell-offer"))
        .order(egui::Order::Foreground)
        .pivot(Align2::LEFT_BOTTOM)
        .fixed_pos(word + vec2(-13.0, -9.0))
        .constrain(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::new().fill(theme::SIDE()).corner_radius(9).stroke(Stroke::new(1.0_f32, theme::LINE())).inner_margin(3).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 1.0;
                    for (i, fix) in o.fixes.iter().enumerate() {
                        let first = i == 0;
                        let g = ui.painter().layout_no_wrap(fix.clone(), theme::font(14.0), theme::TEXT());
                        let tab = first.then(|| ui.painter().layout_no_wrap("Tab".into(), theme::font(10.0), theme::MUTED()));
                        let more = tab.as_ref().map_or(0.0, |t| t.size().x + 8.0 + 7.0);
                        let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0 + more, 28.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(r, theme::r(7), theme::HOVER());
                        }
                        let x = r.left() + 10.0;
                        let w = g.size().x;
                        let ink = if first || resp.hovered() { theme::TEXT() } else { theme::mix(theme::TEXT(), theme::MUTED(), 0.6) };
                        ui.painter().galley_with_override_text_color(pos2(x, r.center().y - g.size().y / 2.0), g, ink);
                        if let Some(t) = tab {
                            let k = egui::Rect::from_center_size(pos2(x + w + 7.0 + (t.size().x + 8.0) / 2.0, r.center().y), t.size() + vec2(8.0, 3.0));
                            ui.painter().rect_stroke(k, theme::r(4), Stroke::new(1.0_f32, theme::LINE()), egui::StrokeKind::Inside);
                            ui.painter().galley(k.center() - t.size() / 2.0, t, theme::MUTED());
                        }
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, fix));
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            took = Some(Took::Fix(fix.clone()));
                        }
                    }
                    let (r, resp) = ui.allocate_exact_size(vec2(26.0, 28.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, theme::r(7), theme::HOVER());
                    }
                    ui.painter().vline(r.left() - 0.5, r.y_range().shrink(7.0), Stroke::new(1.0_f32, theme::LINE()));
                    crate::icons::plus(ui.painter(), egui::Rect::from_center_size(r.center(), vec2(12.0, 12.0)), if resp.hovered() { theme::TEXT() } else { theme::MUTED() }, 1.6);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("\u{201c}{}\u{201d} is right: add it to the dictionary", o.word)).clicked() {
                        took = Some(Took::Word);
                    }
                });
            });
        });
    o.rect = area.response.rect;
    took
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        words(text).into_iter().map(|r| chars[r].iter().collect()).collect()
    }

    #[test]
    fn picks_out_the_words_to_check() {
        assert_eq!(found("Hello wrld, don't panic!"), ["Hello", "wrld", "don't", "panic"]);
        assert_eq!(found("it’s fine"), ["it’s", "fine"]);
        // Left alone: mentions, channels, emoji codes, commands, links, addresses, code, digits,
        // single letters, other alphabets, snake_case.
        assert!(found("@Kainn #genral :smilee: /giphy https://exmple.com/pth www.foo.bar a@b.cd").is_empty());
        assert!(found("`codde` ```blokc``` h3llo a I привет some_thing exmple.com").is_empty(), "{:?}", found("`codde` ```blokc``` h3llo a I привет some_thing exmple.com"));
        assert_eq!(found("after `code` wrod"), ["after", "wrod"]);
    }

    /// What's offered is written as it will be in the message, never in a skin's title letters (some have
    /// capitals only, and "the" was offered as "THE" in them).
    #[test]
    fn whats_offered_is_written_as_it_will_be() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))), ..Default::default() };
        let fixes: Vec<String> = ["the", "ten", "to"].map(String::from).into();
        let mut o = Offer { range: 8..11, word: "teh".into(), fixes: fixes.clone(), rect: egui::Rect::NOTHING };
        let mut seen = Vec::new();
        for _ in 0..3 {
            let out = ctx.run(input.clone(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    assert!(offer(ui, &mut o, egui::pos2(100.0, 300.0)).is_none());
                });
            });
            seen = out.shapes.into_iter().filter_map(|s| if let egui::Shape::Text(t) = s.shape { Some((t.galley.text().to_string(), t.galley.job.sections[0].format.font_id.family.clone())) } else { None }).collect();
        }
        for fix in &fixes {
            assert_eq!(seen.iter().filter(|(t, f)| t == fix && *f == egui::FontFamily::Proportional).count(), 1, "{fix}: {seen:?}");
        }
        assert!(o.rect.bottom() < 300.0 && o.rect.width() > 100.0, "{:?}", o.rect);
    }

    #[test]
    fn finds_the_word_under_the_pointer() {
        let t = "say helo now";
        assert_eq!(word_at(t, 4), Some(4..8));
        assert_eq!(word_at(t, 8), Some(4..8));
        assert_eq!(word_at(t, 6), Some(4..8));
        assert_eq!(word_at("a  b", 2), None);
    }

    #[test]
    fn every_dictionary_loads_and_checks() {
        for l in LANGS {
            let d = spellbook::Dictionary::new(l.aff, l.dic).unwrap_or_else(|e| panic!("{}: {e}", l.code));
            let (good, bad) = match l.code {
                "es" => ("perro", "perrro"),
                "fr" => ("bonjour", "bonjourr"),
                "en-GB" => ("colour", "colur"),
                _ => ("color", "colur"),
            };
            assert!(d.check(good), "{}: {good}", l.code);
            assert!(!d.check(bad), "{}: {bad}", l.code);
        }
    }

    #[test]
    fn underlines_misspellings_but_not_names_or_the_word_being_typed() {
        let ctx = egui::Context::default();
        let mut sp = Speller::default();
        let t = std::time::Instant::now();
        while !sp.ready("en-US", &ctx) {
            assert!(t.elapsed().as_secs() < 30, "dictionary never loaded");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let mut s = ServerView::new("k".into(), "Camp".into(), String::new());
        s.members.insert(
            "u1".into(),
            pyr_proto::control::Member { user_id: "u1".into(), name: "Kainzor".into(), online: true, ..Default::default() },
        );
        sp.know(&s, &["Firelit".to_string()]);
        let text = "Kainzor's helo, the Firelit gg wrld teh";
        let chars: Vec<char> = text.chars().collect();
        let bad: Vec<String> = sp.misspelled(text, None).into_iter().map(|r| chars[r].iter().collect()).collect();
        assert_eq!(bad, ["helo", "wrld", "teh"]);
        // Still typing "teh": not yet.
        let bad = sp.misspelled(text, Some(chars.len()));
        assert_eq!(bad.len(), 2);
        let mut first = |w: &str| {
            let t = std::time::Instant::now();
            loop {
                if let Some(v) = sp.suggest(w, &ctx) {
                    return v.first().cloned().unwrap_or_default();
                }
                assert!(t.elapsed().as_secs() < 30, "no corrections for {w}");
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        };
        assert_eq!(["helo", "teh", "Kanzor", "firlit"].map(&mut first), ["hello", "the", "Kainzor", "Firelit"]);
        // Capitals at the start of a sentence are fine; wrong ones aren't.
        assert!(sp.correct("Hello") && sp.correct("HELLO") && !sp.correct("hELLO"));
    }

    /// A word drawn out for effect or a laugh isn't a misspelling, and a drawn out misspelling still is.
    #[test]
    fn drawn_out_words_are_words() {
        let ok = |w: &str| ["so", "yes", "cool", "no", "sorry", "good"].contains(&w);
        for w in ["sooo", "yesss", "coool", "noooooo", "goooood", "hahaha", "hehe", "ahahah", "lolol", "looool", "hohoho"] {
            assert!(drawn_out(w, ok), "{w}");
        }
        for w in ["soo", "yess", "helllo", "haha1", "heh", "hah", "sory", "ha", ""] {
            assert!(!drawn_out(w, ok), "{w}");
        }
    }

    /// Which word corrections are offered for: the one just finished, while the next is typed; the one the cursor's
    /// in; not one passed over, on another line, or waved away.
    #[test]
    fn corrections_are_offered_where_youre_writing() {
        let mut sp = Speller::default();
        let word = |sp: &Speller, text: &str, bad: &[Range<usize>], at: usize| sp.offered(text, bad, at).map(|o| o.1);
        let t = "say helo to wrld now";
        let bad = [4..8, 12..16];
        assert_eq!(word(&sp, t, &bad, 3), None);
        for at in [4, 6, 8, 9, 11] {
            assert_eq!(word(&sp, t, &bad, at).as_deref(), Some("helo"), "{at}");
        }
        for at in [12, 14, 17, 20] {
            assert_eq!(word(&sp, t, &bad, at).as_deref(), Some("wrld"), "{at}");
        }
        assert_eq!(word(&sp, t, &bad[..1], 16), None, "two words on");
        assert_eq!(word(&sp, "helo, um", &[0..4], 8).as_deref(), Some("helo"));
        assert_eq!(word(&sp, "helo\nso", &[0..4], 6), None, "another line");
        sp.leave("helo");
        assert_eq!(word(&sp, t, &bad, 6), None);
        assert_eq!(word(&sp, t, &bad, 14).as_deref(), Some("wrld"));
    }

    /// Typing's told from moving about: a word clicked, or gone back to, is offered corrections, and one being typed
    /// isn't yet.
    #[test]
    fn typing_is_told_from_moving_about() {
        let mut t = Typed::default();
        let (a, b) = (("s".to_string(), 1), ("s".to_string(), 2));
        assert!(t.typing(&a, "he", Some(2)) && t.typing(&a, "hel", Some(3)) && t.typing(&a, "hel", Some(3)));
        assert!(!t.typing(&a, "hel", Some(1)), "clicked, or an arrow");
        assert!(!t.typing(&a, "hel", None) && !t.typing(&a, "hel", Some(1)), "(the box was left, and come back to)");
        assert!(t.typing(&a, "hell", Some(4)));
        assert!(t.typing(&b, "hell", Some(4)), "another conversation's");
    }

    /// The everyday words: each once, no empty ones, and every language's dictionary has nearly all of them.
    #[test]
    fn the_everyday_words_are_words() {
        for l in LANGS {
            let d = spellbook::Dictionary::new(l.aff, l.dic).unwrap();
            let words: Vec<&str> = l.common.lines().collect();
            assert_eq!(words.iter().collect::<HashSet<_>>().len(), words.len(), "{}", l.code);
            assert!(words.len() >= 15_000 && words.iter().all(|w| !w.is_empty() && w.trim() == *w));
            let known = words.iter().filter(|w| d.check(w)).count();
            assert!(known * 100 > words.len() * 95, "{}: {known} of {}", l.code, words.len());
        }
    }

    /// What people write, and what they mean: the first correction is it.
    #[test]
    fn the_likeliest_correction_comes_first() {
        let first = |code: &str, w: &str| {
            let l = lang(code);
            let d = spellbook::Dictionary::new(l.aff, l.dic).unwrap();
            corrections(&d, l, w, &["Kainzor".to_string()]).first().cloned().unwrap_or_default()
        };
        let en = "teh the|Teh The|TEH THE|helo hello|hapy happy|sory sorry|wierd weird|definately definitely|recieve receive|alot a lot|infact in fact|dont don't|im I'm|thier their|freind friend|tommorow tomorrow|seperate separate|becuase because|serverr server|fone phone|skool school|nieghbor neighbor|speach speech|wensday Wednesday|probly probably|awsome awesome|kainzr Kainzor|shouldof should have";
        for pair in en.split('|') {
            let (w, right) = pair.split_once(' ').unwrap();
            assert_eq!(first("en-US", w), right, "{w}");
        }
        assert_eq!(first("en-GB", "colur"), "colour");
        assert_eq!((first("fr", "francais"), first("fr", "peutetre"), first("fr", "cest")), ("français".into(), "peut-être".into(), "c'est".into()));
        assert_eq!((first("es", "tambien"), first("es", "porfavor"), first("es", "mañna")), ("también".into(), "por favor".into(), "mañana".into()));
    }
}
