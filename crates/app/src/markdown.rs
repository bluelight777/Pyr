//! Discord-flavored markdown: **bold**, *italic*, __underline__, ~~strike~~, ||spoilers||, `code`, ```code blocks``` (colored by
//! their language), # headings, -# small print, - lists, 1. numbered ones, > quotes, >>> all the rest quoted, [links](https://…)
//! and @mentions.
//!
//! What's written is taken apart once ([`parts`] a line at a time, [`scan`] within one), for a message as it's shown, its marks gone,
//! and for the box it's being typed in ([`typed`]), where they stay and are only fainter.

use std::ops::Range;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Color32, Rect, Stroke};

use crate::emoji::EmojiRef;
use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Style {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    /// In a spoiler: where that starts.
    spoiler: Option<usize>,
}

#[derive(Debug, PartialEq)]
pub enum Block {
    Text(String),
    /// `#`, `##` or `###`, and what's after it.
    Heading(u8, String),
    /// `-#`: small print.
    Small(String),
    /// A list's: how far in it is, what's before it (a dot, or its number), and what it says.
    Item(u8, String, String),
    Quote(String),
    /// Its language, if it says, and the code.
    Code(String, String),
}

impl Block {
    /// What's written in it (none: code, where a link's no link).
    pub fn prose(&self) -> Option<&str> {
        match self {
            Block::Text(t) | Block::Heading(_, t) | Block::Small(t) | Block::Item(_, _, t) | Block::Quote(t) => Some(t),
            Block::Code(..) => None,
        }
    }
}

/// What a line is, and how many characters say so.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Plain,
    Heading(u8),
    Small,
    Item(u8, String),
    Quote,
    /// `>>>`: this line, and all there is after it.
    Rest,
}

fn line_kind(line: &str) -> (Line, usize) {
    if line.starts_with(">>> ") {
        return (Line::Rest, 4);
    }
    if line == ">" {
        return (Line::Quote, 1);
    }
    if line.starts_with("> ") {
        return (Line::Quote, 2);
    }
    let says = |mark: &str| line.strip_prefix(mark).is_some_and(|t| !t.trim().is_empty());
    for (n, mark) in [(1, "# "), (2, "## "), (3, "### ")] {
        if says(mark) {
            return (Line::Heading(n), mark.len());
        }
    }
    if says("-# ") {
        return (Line::Small, 3);
    }
    let inner = line.trim_start_matches(' ');
    let deep = line.len() - inner.len();
    let depth = (deep / 2).min(5) as u8;
    if let Some(t) = inner.strip_prefix("- ").or_else(|| inner.strip_prefix("* ")).filter(|t| !t.trim().is_empty()) {
        return (Line::Item(depth, if depth % 2 == 0 { "•" } else { "◦" }.into()), line.len() - t.len());
    }
    let digits = inner.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=9).contains(&digits) && inner[digits..].strip_prefix(". ").is_some_and(|t| !t.trim().is_empty()) {
        return (Line::Item(depth, inner[..digits + 1].into()), deep + digits + 2);
    }
    (Line::Plain, 0)
}

/// A block of code's language, if its first line is one, and the code.
fn tagged(code: &str) -> (&str, &str) {
    match code.find('\n') {
        // (Nothing on it is no language, and no line of the code's either.)
        Some(nl) if !code[..nl].contains(' ') && nl < 20 => (&code[..nl], &code[nl + 1..]),
        _ => ("", code),
    }
}

/// Split into text, headings, lists, quotes and fenced code blocks.
pub fn blocks(src: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(start) = rest.find("```") {
        let after = &rest[start + 3..];
        let Some(end) = after.find("```") else { break };
        push_text(&mut out, &rest[..start]);
        let (lang, code) = tagged(&after[..end]);
        out.push(Block::Code(lang.to_string(), code.trim_end_matches('\n').to_string()));
        rest = &after[end + 3..];
    }
    push_text(&mut out, rest);
    out
}

fn push_text(out: &mut Vec<Block>, text: &str) {
    let text = text.trim_matches('\n');
    if text.is_empty() {
        return;
    }
    let (mut para, mut quote): (Vec<&str>, Vec<&str>) = Default::default();
    // (A line with nothing on it, before or after what isn't a paragraph, is the room there is there anyway.)
    let para_ends = |out: &mut Vec<Block>, para: &mut Vec<&str>| {
        let text = para.join("\n");
        para.clear();
        if !text.trim_matches('\n').is_empty() {
            out.push(Block::Text(text.trim_matches('\n').to_string()));
        }
    };
    let quote_ends = |out: &mut Vec<Block>, quote: &mut Vec<&str>| {
        if !quote.is_empty() {
            out.push(Block::Quote(quote.join("\n")));
            quote.clear();
        }
    };
    let mut at = 0;
    for line in text.split('\n') {
        let (kind, n) = line_kind(line);
        if kind != Line::Plain {
            para_ends(out, &mut para);
        }
        if kind != Line::Quote {
            quote_ends(out, &mut quote);
        }
        let says = || line[n..].to_string();
        match kind {
            Line::Plain => para.push(line),
            Line::Heading(h) => out.push(Block::Heading(h, says())),
            Line::Small => out.push(Block::Small(says())),
            Line::Item(d, mark) => out.push(Block::Item(d, mark, says())),
            Line::Quote => quote.push(&line[n..]),
            Line::Rest => {
                out.push(Block::Quote(text[at + n..].to_string()));
                return;
            }
        }
        at += line.len() + 1;
    }
    quote_ends(out, &mut quote);
    para_ends(out, &mut para);
}

/// A clickable region inside a laid-out paragraph (char range → URL).
pub struct LinkSpan {
    pub start: usize,
    pub end: usize,
    pub url: String,
    /// It says something else than where it goes.
    pub named: bool,
}

fn is_url_start(s: &[char]) -> bool {
    // (`legacy::SCHEME`: invite links from before the rename. pyr.gg/…: short invite links,
    // written without https:// the way people write discord.gg/….)
    ["https://", "http://", "pyr://", pyr_proto::legacy::SCHEME].iter().any(|p| starts(s, p)) || bare_pyr_gg(s)
}

fn starts(s: &[char], with: &str) -> bool {
    let mut n = 0;
    with.chars().all(|c| {
        n += 1;
        s.get(n - 1) == Some(&c)
    })
}

/// A pyr.gg link written without its `https://`.
fn bare_pyr_gg(s: &[char]) -> bool {
    starts(s, "pyr.gg/") || starts(s, "www.pyr.gg/")
}

/// What some of a paragraph's characters are.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    /// They say how the rest looks, and aren't shown themselves.
    Mark,
    Text,
    Code,
    Link(String, bool),
    Mention,
    Emoji(EmojiRef),
}

#[derive(Debug)]
struct Piece {
    at: Range<usize>,
    kind: Kind,
    style: Style,
}

/// How many of `c` there are from `i` on.
fn run(chars: &[char], i: usize) -> usize {
    chars[i..].iter().take_while(|c| **c == chars[i]).count()
}

/// Where a lone `mark` that ends what one before `from` starts is. (`_` only at a word's end: `snake_case` is a word.)
fn lone_end(chars: &[char], from: usize, mark: char) -> Option<usize> {
    let mut i = from;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            c if c == mark => {
                let n = run(chars, i);
                if n % 2 == 1 && ends_here(chars, i + n - 1, mark) {
                    return Some(i + n - 1);
                }
                i += n;
            }
            _ => i += 1,
        }
    }
    None
}

fn ends_here(chars: &[char], i: usize, mark: char) -> bool {
    i > 0 && !chars[i - 1].is_whitespace() && (mark != '_' || chars.get(i + 1).is_none_or(|c| !c.is_alphanumeric()))
}

/// Takes a paragraph apart: every character of it is in one of what comes back, in order. `names` (lowercase): who can be mentioned.
fn scan(chars: &[char], names: &[String]) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut style = Style::default();
    // What the italics that are open were opened with.
    let mut slanted = None;
    // (Marks that were looked for and have no end from here on have none further on either.)
    let mut endless: Vec<String> = Vec::new();
    let mut i = 0;
    let mut put = |at: Range<usize>, kind: Kind, style: Style| {
        if at.is_empty() {
            return;
        }
        match out.last_mut() {
            Some(l) if l.kind == Kind::Text && kind == Kind::Text && l.style == style && l.at.end == at.start => l.at.end = at.end,
            _ => out.push(Piece { at, kind, style }),
        }
    };
    while i < chars.len() {
        let c = chars[i];
        // backslash escapes: \* \_ \~ \` \@ \\ show the character itself
        if c == '\\' && chars.get(i + 1).is_some_and(|c| matches!(c, '*' | '_' | '~' | '`' | '@' | '\\' | '>' | '|' | '#' | '[' | '-')) {
            put(i..i + 1, Kind::Mark, style);
            put(i + 1..i + 2, Kind::Text, style);
            i += 2;
            continue;
        }
        // inline code: between as many backticks as it starts with
        if c == '`' {
            let n = run(chars, i);
            let key = "`".repeat(n);
            let mut j = i + n;
            let mut end = None;
            if !endless.contains(&key) {
                while j < chars.len() && end.is_none() {
                    let m = if chars[j] == '`' { run(chars, j) } else { 0 };
                    if m == n {
                        end = Some(j);
                    }
                    j += m.max(1);
                }
            }
            match end {
                Some(e) => {
                    put(i..i + n, Kind::Mark, style);
                    put(i + n..e, Kind::Code, style);
                    put(e..e + n, Kind::Mark, style);
                    i = e + n;
                }
                None => {
                    endless.push(key);
                    put(i..i + n, Kind::Text, style);
                    i += n;
                }
            }
            continue;
        }
        // [a link that says something](https://…)
        if c == '[' {
            if let Some((says, to, end)) = named_link(chars, i) {
                let url: String = chars[to.clone()].iter().collect();
                put(i..i + 1, Kind::Mark, style);
                put(says.clone(), Kind::Link(url, true), style);
                put(says.end..end, Kind::Mark, style);
                i = end;
                continue;
            }
        }
        // links (<https://…>: one with no card, its brackets not shown)
        let boxed = c == '<' && (starts(&chars[i + 1..], "https://") || starts(&chars[i + 1..], "http://"));
        let boxed = boxed.then(|| chars[i + 1..].iter().position(|c| *c == '>' || c.is_whitespace())).flatten().map(|n| i + 1 + n).filter(|e| chars[*e] == '>');
        if let Some(e) = boxed {
            put(i..i + 1, Kind::Mark, style);
            put(i + 1..e, Kind::Link(chars[i + 1..e].iter().collect(), false), style);
            put(e..e + 1, Kind::Mark, style);
            i = e + 1;
            continue;
        }
        if is_url_start(&chars[i..]) && (i == 0 || chars[i - 1].is_whitespace() || matches!(chars[i - 1], '(' | '|')) {
            let mut j = i;
            while j < chars.len() && !chars[j].is_whitespace() && !(style.spoiler.is_some() && starts(&chars[j..], "||")) {
                j += 1;
            }
            // trailing punctuation isn't part of the link
            while j > i && matches!(chars[j - 1], '.' | ',' | ')' | '!' | '?' | ':' | ';') {
                j -= 1;
            }
            let shown: String = chars[i..j].iter().collect();
            let url = if bare_pyr_gg(&chars[i..]) { format!("https://{shown}") } else { shown };
            put(i..j, Kind::Link(url, false), style);
            i = j;
            continue;
        }
        // mentions
        if c == '@' && (i == 0 || chars[i - 1].is_whitespace()) {
            let lower: String = chars[i + 1..].iter().collect::<String>().to_lowercase();
            // The longest known name (people, roles, everyone, here) that follows the @.
            let name = names
                .iter()
                .filter(|n| !n.is_empty() && lower.starts_with(n.as_str()))
                .filter(|n| lower[n.len()..].chars().next().map(|c| !c.is_alphanumeric() && c != '_').unwrap_or(true))
                .map(|n| n.chars().count())
                .max();
            if let Some(n) = name {
                let end = (i + 1 + n).min(chars.len());
                put(i..end, Kind::Mention, style);
                i = end;
                continue;
            }
        }
        // emphasis markers: two of them,
        if matches!(c, '*' | '_' | '~' | '|') && chars.get(i + 1) == Some(&c) {
            let on = match c {
                '*' => style.bold,
                '_' => style.underline,
                '~' => style.strike,
                _ => style.spoiler.is_some(),
            };
            let key = format!("{c}{c}");
            let ends = on || !endless.contains(&key) && chars[i + 2..].windows(2).any(|w| w[0] == c && w[1] == c);
            if ends {
                put(i..i + 2, Kind::Mark, style);
                match c {
                    '*' => style.bold = !on,
                    '_' => style.underline = !on,
                    '~' => style.strike = !on,
                    _ => style.spoiler = (!on).then_some(i),
                }
                i += 2;
                continue;
            }
            endless.push(key);
        }
        // or one.
        if c == '*' || c == '_' {
            if slanted == Some(c) && ends_here(chars, i, c) {
                put(i..i + 1, Kind::Mark, style);
                (style.italic, slanted) = (false, None);
                i += 1;
                continue;
            }
            let key = c.to_string();
            let starts = slanted.is_none() && chars.get(i + 1).is_some_and(|n| !n.is_whitespace() && *n != c) && (c == '*' || i == 0 || !chars[i - 1].is_alphanumeric());
            if starts && !endless.contains(&key) {
                if lone_end(chars, i + 1, c).is_some() {
                    put(i..i + 1, Kind::Mark, style);
                    (style.italic, slanted) = (true, Some(c));
                    i += 1;
                    continue;
                }
                endless.push(key);
            }
        }
        if let Some((n, e)) = crate::emoji::match_at(chars, i) {
            put(i..i + n, Kind::Emoji(e), style);
            i += n;
            continue;
        }
        put(i..i + 1, Kind::Text, style);
        i += 1;
    }
    out
}

/// `[what it says](https://where)` from `i` on: both, and where it ends. (Not when what it says is an address: that's how
/// somebody's sent to another one than they think.)
fn named_link(chars: &[char], i: usize) -> Option<(Range<usize>, Range<usize>, usize)> {
    let most = chars.len().min(i + 300);
    let close = i + 1 + chars[i + 1..most].iter().position(|c| matches!(c, ']' | '[' | '\n'))?;
    if chars[close] != ']' || chars.get(close + 1) != Some(&'(') {
        return None;
    }
    let (says, to) = (i + 1..close, close + 2);
    if !starts(&chars[to..], "https://") && !starts(&chars[to..], "http://") {
        return None;
    }
    let end = to + chars[to..].iter().position(|c| *c == ')' || c.is_whitespace())?;
    let words: String = chars[says.clone()].iter().collect();
    (chars[end] == ')' && !words.trim().is_empty() && !words.contains("://") && !words.contains("www.")).then_some((says, to..end, end + 1))
}

/// How a paragraph's letters are.
#[derive(Clone, Copy)]
struct Look {
    size: f32,
    emoji: f32,
    color: Color32,
    bold: bool,
}

/// What code's written in, on `CODE_BG`.
const CODE: Color32 = Color32::from_rgb(0xf2, 0xd9, 0xc4);

impl Look {
    fn of(size: f32, color: Color32) -> Look {
        Look { size, emoji: size * crate::emoji::SCALE, color, bold: false }
    }

    fn format(&self, st: Style, kind: &Kind) -> TextFormat {
        let (code, link, mention) = (*kind == Kind::Code, matches!(kind, Kind::Link(..)), *kind == Kind::Mention);
        let font = if code {
            theme::mono(self.size - 1.0)
        } else if st.bold || self.bold {
            theme::bold_font(self.size)
        } else {
            theme::font(self.size)
        };
        let mut f = TextFormat::simple(font, self.color);
        f.italics = st.italic;
        if st.spoiler.is_some() {
            f.background = theme::mix(theme::DIM(), theme::MAIN(), 0.72);
        }
        if code {
            f.background = theme::CODE_BG();
            f.color = CODE;
            // (Its letters are smaller: at the foot of the line they'd hang under the others.)
            f.valign = egui::Align::Center;
        }
        if link {
            f.color = theme::LINK();
        }
        if mention {
            f.background = theme::my_name();
            f.color = theme::EMBER2();
        }
        if st.underline || link {
            f.underline = Stroke::new(1.0f32, f.color);
        }
        if st.strike {
            f.strikethrough = Stroke::new(1.0f32, f.color);
        }
        f
    }
}

/// A paragraph laid out: where in it (in characters) its links, its emoji and its spoilers are.
#[derive(Default)]
struct Laid {
    job: LayoutJob,
    links: Vec<LinkSpan>,
    emojis: Vec<(usize, EmojiRef)>,
    /// (And where what's written each of them starts: it's known by that.) Those that are still to be uncovered.
    covered: Vec<(Range<usize>, usize)>,
}

/// Build a styled layout for one paragraph. Returns the job and link spans (in chars).
#[cfg(test)]
pub fn layout(text: &str, size: f32, color: Color32, names: &[String], wrap_width: f32) -> (LayoutJob, Vec<LinkSpan>) {
    let laid = lay(text, Look::of(size, color), names, wrap_width, &|_| true);
    (laid.job, laid.links)
}

/// Lays a paragraph out, with room left for color emoji. `open`: which spoilers can be read.
fn lay(text: &str, look: Look, names: &[String], wrap: f32, open: &dyn Fn(usize) -> bool) -> Laid {
    let chars: Vec<char> = text.chars().collect();
    let (lead, rest) = crate::emoji::formats(look.emoji);
    let mut out = Laid::default();
    out.job.wrap.max_width = wrap;
    let mut at = 0;
    for p in scan(&chars, names) {
        let covered = p.style.spoiler.filter(|s| !open(*s));
        let says: String = chars[p.at.clone()].iter().collect();
        let n = p.at.len();
        let mut format = look.format(p.style, &p.kind);
        match p.kind {
            Kind::Mark => continue,
            Kind::Emoji(e) if covered.is_none() => {
                out.emojis.push((at, e));
                let first = says.chars().next().map_or(0, char::len_utf8);
                out.job.append(&says[..first], 0.0, lead.clone());
                if n > 1 {
                    out.job.append(&says[first..], 0.0, rest.clone());
                }
                at += n;
                continue;
            }
            Kind::Link(url, named) if covered.is_none() => out.links.push(LinkSpan { start: at, end: at + n, url, named }),
            _ => {}
        }
        if let Some(s) = covered {
            // (The room it takes, and nothing of it to be read. An emoji's name isn't what it takes.)
            let c = theme::mix(theme::DIM(), theme::MAIN(), 0.45);
            (format.color, format.background) = (Color32::TRANSPARENT, c);
            (format.underline, format.strikethrough) = (Stroke::NONE, Stroke::NONE);
            match out.covered.last_mut() {
                Some(l) if l.1 == s => l.0.end = at + n,
                _ => out.covered.push((at..at + n, s)),
            }
        }
        out.job.append(&says, 0.0, format);
        at += n;
    }
    out
}

/// Where a galley's characters `of` are, a rectangle for each of its rows.
fn rects(galley: &egui::Galley, of: &Range<usize>) -> Vec<Rect> {
    let (mut out, mut i) = (Vec::new(), 0);
    for row in &galley.rows {
        let mut r = Rect::NOTHING;
        for g in &row.glyphs {
            if of.contains(&i) {
                let x = row.pos.x + g.pos.x;
                r = r.union(Rect::from_min_max(egui::pos2(x, row.min_y()), egui::pos2(x + g.advance_width, row.max_y())));
            }
            i += 1;
        }
        if r.is_positive() {
            out.push(r);
        }
        i += row.ends_with_newline as usize;
    }
    out
}

/// The box a message is typed in, laid out: as it'll look, its marks fainter, and not a character more or less than what's written.
/// `emoji`: room is left for the pictures of them.
pub fn typed(text: &str, names: &[String], wrap: f32, emoji: bool) -> LayoutJob {
    const SIZE: f32 = 14.5;
    let chars: Vec<char> = text.chars().collect();
    let look = Look::of(SIZE, theme::TEXT());
    let faint = |mut f: TextFormat| {
        (f.color, f.underline, f.strikethrough) = (theme::DIM(), Stroke::NONE, Stroke::NONE);
        f
    };
    // What each character looks like, as one of `looks`.
    let mut looks = vec![look.format(Style::default(), &Kind::Text)];
    let mut each = vec![0usize; chars.len()];
    let mut paint = |at: Range<usize>, f: TextFormat, each: &mut Vec<usize>| {
        if looks.last() != Some(&f) {
            looks.push(f);
        }
        each[at].fill(looks.len() - 1);
    };
    let mono = |color| TextFormat { background: theme::CODE_BG(), valign: egui::Align::Center, ..TextFormat::simple(theme::mono(SIZE - 1.0), color) };
    let prose = |from: usize, to: usize, each: &mut Vec<usize>, paint: &mut dyn FnMut(Range<usize>, TextFormat, &mut Vec<usize>)| {
        let mut inside = |at: Range<usize>, look: Look, each: &mut Vec<usize>| {
            for p in scan(&chars[at.clone()], names) {
                let f = look.format(p.style, &p.kind);
                paint(at.start + p.at.start..at.start + p.at.end, if p.kind == Kind::Mark { faint(f) } else { f }, each);
            }
        };
        // (Lines with nothing about them are one paragraph: bold goes on from one to the next.)
        let (mut i, mut para) = (from, from);
        while i < to {
            let end = chars[i..to].iter().position(|c| *c == '\n').map_or(to, |n| i + n);
            let line: String = chars[i..end].iter().collect();
            let (kind, n) = line_kind(&line);
            if kind != Line::Plain {
                inside(para..i, look, each);
                let k = match kind {
                    Line::Heading(h) => Look { bold: true, ..Look::of(heading(h), theme::TEXT()) },
                    Line::Small => Look::of(SMALL, theme::MUTED()),
                    Line::Quote | Line::Rest => Look::of(SIZE, theme::MUTED()),
                    _ => look,
                };
                let end = if kind == Line::Rest { to } else { end };
                // (All that says what a line is, is plain ASCII: as many characters as bytes.)
                each[i..i + n].fill(usize::MAX);
                inside(i + n..end, k, each);
                para = end;
                i = end + 1;
            } else {
                i = end + 1;
            }
        }
        if para < to {
            inside(para..to, look, each);
        }
    };
    let fence = |from: usize| chars[from..].windows(3).position(|w| w == ['`'; 3]).map(|n| from + n);
    let mut i = 0;
    while let Some(open) = fence(i) {
        prose(i, open, &mut each, &mut paint);
        // (One that isn't closed yet is being written.)
        let (close, end) = fence(open + 3).map_or((chars.len(), chars.len()), |c| (c, c + 3));
        let code: String = chars[open + 3..close].iter().collect();
        let (lang, rest) = tagged(&code);
        paint(open..end, mono(theme::DIM()), &mut each);
        let mut at = close - rest.chars().count();
        for (n, color) in colored(lang, rest) {
            paint(at..at + n, mono(color), &mut each);
            at += n;
        }
        i = end;
    }
    prose(i, chars.len(), &mut each, &mut paint);
    let mark = looks.len();
    looks.push(faint(look.format(Style::default(), &Kind::Text)));
    each.iter_mut().filter(|e| **e == usize::MAX).for_each(|e| *e = mark);
    if emoji {
        let (lead, rest) = crate::emoji::formats(look.emoji);
        looks.extend([lead, rest]);
        for (at, n, _) in crate::emoji::find_all(text) {
            each[at..at + n].fill(mark + 2);
            each[at] = mark + 1;
        }
    }
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    let mut i = 0;
    while i < chars.len() {
        let n = each[i..].iter().take_while(|e| **e == each[i]).count();
        // (Each emoji by itself: two that touch are two.)
        job.append(&chars[i..i + n].iter().collect::<String>(), 0.0, looks[each[i]].clone());
        i += n;
    }
    if chars.is_empty() {
        job.append("", 0.0, looks[0].clone());
    }
    job
}

/// How big a heading's letters are, and small print's.
fn heading(h: u8) -> f32 {
    match h {
        1 => 23.0,
        2 => 19.0,
        _ => 16.5,
    }
}
const SMALL: f32 = 12.0;

/// A line of what's written, for where there's only room for that: without its marks, and with nothing of what's in a spoiler.
pub fn plain(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for b in blocks(text) {
        let Some(t) = b.prose() else {
            if let Block::Code(_, code) = &b {
                out.push(code.clone());
            }
            continue;
        };
        let chars: Vec<char> = t.chars().collect();
        let (mut says, mut last) = (String::new(), None);
        for p in scan(&chars, &[]) {
            match p.style.spoiler {
                Some(s) => {
                    if last != Some(s) {
                        says.push_str("(spoiler)");
                    }
                    last = Some(s);
                }
                None if p.kind != Kind::Mark => says.extend(&chars[p.at]),
                None => {}
            }
        }
        out.push(match &b {
            Block::Item(_, mark, _) => format!("{mark} {says}"),
            _ => says,
        });
    }
    out.join(" ").replace('\n', " ")
}

/// Code in its language's colors: how many characters are in each, one after another. (Close enough to read by: it knows words, texts,
/// numbers and comments, not the language.)
fn colored(lang: &str, code: &str) -> Vec<(usize, Color32)> {
    const WORD: Color32 = Color32::from_rgb(0xe8, 0x9a, 0xc7);
    const TEXT: Color32 = Color32::from_rgb(0xa9, 0xd1, 0x8e);
    const NUMBER: Color32 = Color32::from_rgb(0xf0, 0xae, 0x72);
    const NOTE: Color32 = Color32::from_rgb(0x95, 0x88, 0x80);
    const CALL: Color32 = Color32::from_rgb(0x8f, 0xc3, 0xf0);
    const TYPE: Color32 = Color32::from_rgb(0xf0, 0xcf, 0x7c);
    let lang = lang.to_ascii_lowercase();
    let chars: Vec<char> = code.chars().collect();
    let mut out: Vec<(usize, Color32)> = Vec::new();
    let mut put = |n: usize, c: Color32| match out.last_mut() {
        Some(l) if l.1 == c => l.0 += n,
        _ if n > 0 => out.push((n, c)),
        _ => {}
    };
    if lang == "diff" || lang == "patch" {
        for line in code.split_inclusive('\n') {
            put(line.chars().count(), match line.chars().next() {
                Some('+') => TEXT,
                Some('-') => Color32::from_rgb(0xf0, 0x8c, 0x84),
                Some('@') => CALL,
                _ => CODE,
            });
        }
        return out;
    }
    const C: &str = " if else for while do switch case default break continue return const static struct enum class public private protected virtual void int float double char bool long short unsigned signed auto new delete this null nullptr true false namespace using template typename import package final extends implements interface try catch throw finally var val fun override async await string object ";
    let (words, note): (&str, &str) = match lang.as_str() {
        "rust" | "rs" => (" as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while bool char str u8 u16 u32 u64 usize i8 i16 i32 i64 isize f32 f64 ", "//"),
        "js" | "javascript" | "ts" | "typescript" | "jsx" | "tsx" | "json" => (" as async await break case catch class const continue default delete do else enum export extends false finally for from function if import in instanceof interface let new null of return static super switch this throw true try type typeof undefined var void while yield string number boolean any ", "//"),
        "py" | "python" => (" and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return self True try while with yield ", "#"),
        "lua" | "luau" => (" and break continue do else elseif end false for function if in local nil not or repeat return self then true type until while ", "--"),
        "sh" | "bash" | "shell" | "zsh" | "ps1" | "powershell" => (" if then else elif fi for while do done case esac function in return exit export local echo cd param foreach ", "#"),
        "sql" => (" select from where and or not insert into values update set delete create table drop alter join left right inner outer on as order by group having limit null is in like distinct primary key SELECT FROM WHERE AND OR NOT INSERT INTO VALUES UPDATE SET DELETE CREATE TABLE DROP ALTER JOIN LEFT RIGHT INNER OUTER ON AS ORDER BY GROUP HAVING LIMIT NULL IS IN LIKE DISTINCT PRIMARY KEY ", "--"),
        "yaml" | "yml" | "toml" | "ini" | "rb" | "ruby" => (" true false null yes no def end do if else elsif unless class module require nil self return ", "#"),
        "go" => (" break case chan const continue default defer else fallthrough false for func go goto if import interface map nil package range return select struct switch true type var string int bool byte error float64 ", "//"),
        "c" | "h" | "cpp" | "c++" | "hpp" | "cs" | "csharp" | "java" | "kotlin" | "kt" | "swift" | "glsl" | "hlsl" | "wgsl" | "php" | "dart" => (C, "//"),
        "css" | "scss" | "html" | "xml" => ("", ""),
        // (No language, or none it knows: as it's written.)
        _ => {
            put(chars.len(), CODE);
            return out;
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let to_line_end = || chars[i..].iter().position(|c| *c == '\n').unwrap_or(chars.len() - i);
        let n = if !note.is_empty() && starts(&chars[i..], note) {
            let n = to_line_end();
            put(n, NOTE);
            n
        } else if note != "#" && starts(&chars[i..], "/*") || note.is_empty() && starts(&chars[i..], "<!--") {
            let end: [char; 2] = if c == '<' { ['-', '>'] } else { ['*', '/'] };
            let n = chars[i + 2..].windows(2).position(|w| w == end).map_or(chars.len() - i, |n| n + 4);
            put(n, NOTE);
            n
        } else if matches!(c, '"' | '\'' | '`') {
            // (To its end on that line; one that has none there, like Rust's 'a, is no text.)
            let mut j = i + 1;
            while j < chars.len() && chars[j] != c && (chars[j] != '\n' || c == '`') {
                j += if chars[j] == '\\' { 2 } else { 1 };
            }
            let whole = chars.get(j) == Some(&c);
            let n = if whole { j + 1 - i } else { 1 };
            put(n, if whole { TEXT } else { CODE });
            n
        } else if c.is_ascii_digit() {
            let n = chars[i..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == '.' || **c == '_').count();
            put(n, NUMBER);
            n
        } else if c.is_alphabetic() || c == '_' {
            let n = chars[i..].iter().take_while(|c| c.is_alphanumeric() || **c == '_').count();
            let word: String = chars[i..i + n].iter().collect();
            put(n, if words.contains(&format!(" {word} ")) {
                WORD
            } else if chars.get(i + n) == Some(&'(') || chars.get(i + n) == Some(&'!') && chars.get(i + n + 1) == Some(&'(') {
                CALL
            } else if c.is_uppercase() {
                TYPE
            } else {
                CODE
            });
            n
        } else {
            put(1, CODE);
            1
        };
        i += n;
    }
    out
}

/// Turns a server emoji's file id into a texture (or none yet).
pub type CustomEmoji<'a> = &'a mut dyn FnMut(&str) -> Option<egui::TextureId>;

/// A message's text that can be selected along with the rest of its conversation (see
/// `select.rs`).
pub struct Selectable<'a> {
    pub sel: &'a mut crate::select::Selection,
    pub chat: &'a crate::select::Chat,
    pub msg: pyr_proto::control::MessageId,
}

/// Draw a message body; `names` (lowercase) are what @mentions highlight.
pub fn show(ui: &mut egui::Ui, text: &str, color: Color32, names: &[String], custom: CustomEmoji) {
    show_in(ui, text, color, names, custom, None);
}

/// `show`, for a message in a conversation: its text is selected like a web page's (dragging
/// over it and other messages, double-clicking), and its links are opened by the conversation.
pub fn show_selectable(ui: &mut egui::Ui, text: &str, color: Color32, names: &[String], custom: CustomEmoji, sel: Selectable) {
    show_in(ui, text, color, names, custom, Some(sel));
}

/// A message being drawn: who's in it to be mentioned, its emoji's pictures, and what of it's been drawn so far.
struct Drawing<'a, 'b> {
    names: &'a [String],
    custom: CustomEmoji<'a>,
    sel: Option<Selectable<'b>>,
    /// What its spoilers that were uncovered are known by.
    id: egui::Id,
    n: u32,
}

fn show_in(ui: &mut egui::Ui, text: &str, color: Color32, names: &[String], custom: CustomEmoji, sel: Option<Selectable>) {
    let id = match &sel {
        Some(s) => egui::Id::new(("spoilers", s.msg)),
        None => ui.id().with(("spoilers", text)),
    };
    let mut look = Look::of(14.5, color);
    if crate::emoji::is_jumbo(text) {
        look.emoji = crate::emoji::JUMBO_SIZE;
    }
    let mut d = Drawing { names, custom, sel, id, n: 0 };
    d.blocks(ui, blocks(text), look);
}

impl Drawing<'_, '_> {
    fn blocks(&mut self, ui: &mut egui::Ui, blocks: Vec<Block>, look: Look) {
        let width = ui.available_width();
        for block in blocks {
            match block {
                Block::Code(lang, code) => self.code(ui, &lang, code, width),
                Block::Quote(q) => {
                    let bar = ui.painter().add(egui::Shape::Noop);
                    let mut inside = Vec::new();
                    push_text(&mut inside, &q);
                    let r = ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.set_max_width(width - 16.0);
                            if inside.is_empty() {
                                ui.allocate_space(egui::vec2(1.0, 18.0));
                            }
                            self.blocks(ui, inside, Look { color: theme::MUTED(), ..look });
                        });
                    });
                    let r = r.response.rect;
                    ui.painter().set(bar, egui::Shape::rect_filled(Rect::from_min_size(r.min, egui::vec2(4.0, r.height())), 2, theme::DIM()));
                }
                Block::Text(t) => self.paragraph(ui, &t, look, width),
                Block::Heading(h, t) => self.paragraph(ui, &t, Look { bold: true, ..Look::of(heading(h), theme::mix(look.color, theme::TEXT(), 0.7)) }, width),
                Block::Small(t) => self.paragraph(ui, &t, Look::of(SMALL, theme::MUTED()), width),
                Block::Item(depth, mark, t) => {
                    let y = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 2.0);
                    let left = 18.0 * depth as f32;
                    let galley = ui.painter().layout_no_wrap(mark, theme::font(look.size), theme::MUTED());
                    let room = 18.0f32.max(galley.size().x + 7.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(left);
                        let (r, _) = ui.allocate_exact_size(egui::vec2(room, galley.size().y), egui::Sense::hover());
                        ui.painter().galley(egui::pos2(r.right() - 7.0 - galley.size().x, r.top()), galley, theme::MUTED());
                        self.paragraph(ui, &t, look, (width - left - room).max(40.0));
                    });
                    ui.spacing_mut().item_spacing.y = y;
                }
            }
        }
    }

    fn part(&mut self) -> Option<crate::select::Part> {
        self.n += 1;
        self.sel.as_ref().map(|s| crate::select::Part { msg: s.msg, block: self.n - 1 })
    }

    fn code(&mut self, ui: &mut egui::Ui, lang: &str, code: String, width: f32) {
        let mut job = LayoutJob::default();
        job.wrap.max_width = width - 24.0;
        let mut chars = code.chars();
        for (n, color) in colored(lang, &code) {
            job.append(&chars.by_ref().take(n).collect::<String>(), 0.0, TextFormat::simple(theme::mono(13.0), color));
        }
        if code.is_empty() {
            job.append("", 0.0, TextFormat::simple(theme::mono(13.0), CODE));
        }
        let part = self.part();
        let block = egui::Frame::new()
            .fill(theme::CODE_BG())
            .stroke(Stroke::new(1.0f32, theme::LINE()))
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(width - 24.0);
                let galley = ui.fonts_mut(|f| f.layout_job(job));
                match (self.sel.as_mut(), part) {
                    (Some(s), Some(p)) => {
                        s.sel.draw(ui, s.chat, p, galley, Vec::new());
                    }
                    _ => {
                        ui.add(egui::Label::new(galley).selectable(true));
                    }
                }
            })
            .response
            .rect;
        // Pointed at: a button that copies all of it, in its corner.
        let id = self.id.with(("copy", self.n));
        let copied = ui.data(|d| d.get_temp::<f64>(id)).filter(|t| ui.input(|i| i.time) - t < 1.5);
        if ui.rect_contains_pointer(block) || copied.is_some() {
            let b = Rect::from_min_size(block.right_top() + egui::vec2(-32.0, 4.0), egui::vec2(28.0, 24.0));
            let resp = ui.interact(b, id, egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            ui.painter().rect_filled(b, theme::r(5), if resp.hovered() { theme::ELEV2() } else { theme::ELEV() });
            let (icon, ink): (crate::menu::Icon, Color32) = if copied.is_some() { (crate::icons::tick, theme::ONLINE()) } else { (crate::icons::copy, theme::MUTED()) };
            icon(ui.painter(), Rect::from_center_size(b.center(), egui::vec2(15.0, 15.0)), ink);
            if resp.on_hover_text(if copied.is_some() { "Copied" } else { "Copy" }).clicked() {
                ui.ctx().copy_text(code);
                let now = ui.input(|i| i.time);
                ui.data_mut(|d| d.insert_temp(id, now));
            }
            if copied.is_some() {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(400));
            }
        }
    }

    fn paragraph(&mut self, ui: &mut egui::Ui, text: &str, look: Look, width: f32) {
        let part = self.part();
        let spoiler = |s: usize| self.id.with((self.n, s));
        let open = |s: usize| ui.data(|d| d.get_temp::<bool>(spoiler(s))).unwrap_or(false);
        let Laid { job, links, emojis, covered } = lay(text, look, self.names, width, &open);
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let rect = match (self.sel.as_mut(), part) {
            // Selected and its links opened along with the rest of the conversation.
            (Some(s), Some(part)) => s.sel.draw(ui, s.chat, part, galley.clone(), links.iter().map(|l| (l.start, l.end, l.url.clone())).collect()),
            _ => {
                let resp = ui.add(egui::Label::new(galley.clone()).selectable(true).sense(egui::Sense::click()));
                if !links.is_empty() {
                    if let Some(pos) = resp.hover_pos() {
                        let idx = galley.cursor_from_pos(pos - resp.rect.min).index;
                        if links.iter().any(|l| idx >= l.start && idx < l.end) {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                    }
                    if resp.clicked() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            let idx = galley.cursor_from_pos(pos - resp.rect.min).index;
                            if let Some(l) = links.iter().find(|l| idx >= l.start && idx < l.end) {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(l.url.clone()));
                            }
                        }
                    }
                }
                resp.rect
            }
        };
        if !ui.is_rect_visible(rect) {
            return;
        }
        let by = rect.min.to_vec2();
        // A spoiler's uncovered with a click, and stays so.
        for (of, s) in &covered {
            for (i, r) in rects(&galley, of).into_iter().enumerate() {
                let resp = ui.interact(r.translate(by), spoiler(*s).with(i), egui::Sense::click());
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Spoiler: click to see it").clicked() {
                    ui.data_mut(|d| d.insert_temp(spoiler(*s), true));
                }
            }
        }
        // Where a link that says something else goes.
        for l in links.iter().filter(|l| l.named) {
            for (i, r) in rects(&galley, &(l.start..l.end)).into_iter().enumerate() {
                ui.interact(r.translate(by), self.id.with((self.n, "link", l.start, i)), egui::Sense::hover()).on_hover_text(&l.url);
            }
        }
        if !emojis.is_empty() {
            let starts: Vec<usize> = emojis.iter().map(|e| e.0).collect();
            for (r, (_, e)) in crate::emoji::placed(&galley, &starts).into_iter().zip(&emojis) {
                let at = r.translate(by);
                if r.is_positive() && ui.is_rect_visible(at) {
                    crate::emoji::paint(ui.painter(), at, e, &mut *self.custom);
                    if let EmojiRef::Custom { name, .. } = e {
                        let id = ui.id().with(("emoji", r.min.x as i32, r.min.y as i32));
                        ui.interact(at, id, egui::Sense::hover()).on_hover_text(format!(":{name}:"));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_code_and_quotes() {
        let b = blocks("hi\n> quoted\n> more\nafter\n```rust\nfn main() {}\n```\ntail");
        assert_eq!(
            b,
            vec![
                Block::Text("hi".into()),
                Block::Quote("quoted\nmore".into()),
                Block::Text("after".into()),
                Block::Code("rust".into(), "fn main() {}".into()),
                Block::Text("tail".into()),
            ]
        );
    }

    #[test]
    fn finds_links_and_strips_markers() {
        let (job, links) = layout("see https://example.com/x, **bold** and `code`", 14.0, Color32::WHITE, &[], 400.0);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].url, "https://example.com/x");
        assert_eq!(job.text, "see https://example.com/x, bold and code");
        let span: String = job.text.chars().skip(links[0].start).take(links[0].end - links[0].start).collect();
        assert_eq!(span, "https://example.com/x");
    }

    /// Short invite links written the way people write discord.gg ones open as https links.
    #[test]
    fn bare_pyr_gg_links_are_links() {
        let (job, links) = layout("join pyr.gg/qrslmnov! or www.pyr.gg/abc but notpyr.gg/x", 14.0, Color32::WHITE, &[], 400.0);
        assert_eq!(links.iter().map(|l| l.url.as_str()).collect::<Vec<_>>(), vec!["https://pyr.gg/qrslmnov", "https://www.pyr.gg/abc"]);
        assert_eq!(job.text, "join pyr.gg/qrslmnov! or www.pyr.gg/abc but notpyr.gg/x");
        let span: String = job.text.chars().skip(links[0].start).take(links[0].end - links[0].start).collect();
        assert_eq!(span, "pyr.gg/qrslmnov");
    }

    #[test]
    fn lone_asterisk_is_literal() {
        let (job, _) = layout("2 * 3 = 6", 14.0, Color32::WHITE, &[], 400.0);
        assert_eq!(job.text, "2 * 3 = 6");
    }

    #[test]
    fn backslash_escapes_markers() {
        let (job, _) = layout(r"\*not italic\* and \`not code\` but C:\path stays", 14.0, Color32::WHITE, &[], 400.0);
        assert_eq!(job.text, r"*not italic* and `not code` but C:\path stays");
        assert!(job.sections.iter().all(|s| s.format.background == Color32::TRANSPARENT && !s.format.italics));
    }

    /// The words in a paragraph as they're shown, and what's special about them.
    fn said(text: &str) -> Vec<(String, Style)> {
        let chars: Vec<char> = text.chars().collect();
        scan(&chars, &[]).into_iter().filter(|p| p.kind != Kind::Mark).map(|p| (chars[p.at].iter().collect(), p.style)).collect()
    }

    #[test]
    fn marks_are_told_from_what_only_looks_like_them() {
        let (bold, italic) = (Style { bold: true, ..Default::default() }, Style { italic: true, ..Default::default() });
        let none = Style::default();
        assert_eq!(said("_slanted_ and *so*"), vec![("slanted".into(), italic), (" and ".into(), none), ("so".into(), italic)]);
        assert_eq!(said("***both***"), vec![("both".into(), Style { italic: true, ..bold })]);
        assert_eq!(said("*a **b** c*"), vec![("a ".into(), italic), ("b".into(), Style { italic: true, ..bold }), (" c".into(), italic)]);
        for as_it_is in ["snake_case_name", "2 * 3 * 4", "a ** b", "``` not closed", "[no](link)", "||half", "[https://a.com](https://b.com"] {
            let shown: String = said(as_it_is).into_iter().map(|s| s.0).collect();
            assert_eq!(shown, as_it_is);
        }
        assert_eq!(said(r"¯\_(ツ)_/¯").into_iter().map(|s| s.0).collect::<String>(), "¯_(ツ)_/¯");
        assert_eq!(said("``a`b``"), vec![("a`b".into(), none)]);
    }

    #[test]
    fn headings_lists_and_quotes() {
        let b = blocks("# Big\ntext\n\n- one\n  - in\n2. two\n-# small\n#hash\n>>> all\n# of it");
        assert_eq!(
            b,
            vec![
                Block::Heading(1, "Big".into()),
                Block::Text("text".into()),
                Block::Item(0, "•".into(), "one".into()),
                Block::Item(1, "◦".into(), "in".into()),
                Block::Item(0, "2.".into(), "two".into()),
                Block::Small("small".into()),
                Block::Text("#hash".into()),
                Block::Quote("all\n# of it".into()),
            ]
        );
        assert_eq!(blocks("```dark wave, 100 BPM```"), vec![Block::Code("".into(), "dark wave, 100 BPM".into())]);
    }

    #[test]
    fn links_that_say_something() {
        let (job, links) = layout("see [the notes](https://pyr.gg/a) or <https://b.com>", 14.0, Color32::WHITE, &[], 400.0);
        assert_eq!(job.text, "see the notes or https://b.com");
        assert_eq!(links.iter().map(|l| (l.url.as_str(), l.named)).collect::<Vec<_>>(), vec![("https://pyr.gg/a", true), ("https://b.com", false)]);
        // Not one that says it goes somewhere else.
        let (job, _) = layout("[https://bank.com](https://b.com)", 14.0, Color32::WHITE, &[], 400.0);
        assert!(job.text.contains("bank.com](https://b.com"));
    }

    #[test]
    fn a_spoiler_is_covered_and_says_nothing_elsewhere() {
        let laid = lay("it's ||the butler https://a.com||!", Look::of(14.0, Color32::WHITE), &[], 400.0, &|_| false);
        assert_eq!(laid.job.text, "it's the butler https://a.com!");
        assert_eq!(laid.covered, vec![(5..29, 5)]);
        assert!(laid.links.is_empty());
        let format = &laid.job.sections[1].format;
        assert_eq!((format.color, format.background.a()), (Color32::TRANSPARENT, 255));
        assert_eq!(plain("# it's ||the **butler**||!\n- **so** `there`"), "it's (spoiler)! • so there");
    }

    /// The box shows exactly what's typed, whatever that is.
    #[test]
    fn whats_typed_stays_as_it_is() {
        for t in [
            "", "\n", "**bold** and *half", "# Head\n- a\n> q\n>>> rest\nmore", "```rust\nfn main() { \"x\" }\n```\nafter", "```js\nlet a = 'unfin", "||s|| [a](https://b.c) `` ` ``",
            "😀😀 **😀** @x \\* é\n\n", "```", "``````", "-# ", "1. a\n10. b", "```diff\n+a\n-b\n```", "/* */ ```css\n/* x\n```",
        ] {
            for emoji in [false, true] {
                let job = typed(t, &["x".into()], 300.0, emoji);
                assert_eq!(job.text, t);
                assert_eq!(job.sections.last().map_or(0, |s| s.byte_range.end), t.len(), "{t}");
            }
        }
        let bold = typed("a **b**", &[], 300.0, true);
        assert_eq!(bold.sections.iter().map(|s| (&bold.text[s.byte_range.clone()], s.format.color)).collect::<Vec<_>>(), vec![("a ", theme::TEXT()), ("**", theme::DIM()), ("b", theme::TEXT()), ("**", theme::DIM())]);
    }

    #[test]
    fn code_has_colors() {
        for (lang, code) in [("rust", "fn a<'b>() { /* x */ let s = \"é\"; } // end"), ("py", "def f(x): # hi\n  return 'a"), ("", "dark wave"), ("diff", "+a\n-b"), ("html", "<!-- a --><b c=\"d\">"), ("js", "`a\n${b}` /* open")] {
            let c = colored(lang, code);
            assert_eq!(c.iter().map(|c| c.0).sum::<usize>(), code.chars().count(), "{lang}");
            assert_eq!(c.len() > 1, !lang.is_empty());
        }
    }
}
