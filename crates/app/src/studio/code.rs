//! The Studio's own look at code: a script, a page, a style sheet or a list of settings, in the colors of the skin that's
//! worn. It tells words, strings, numbers and remarks apart, which is what makes code easy to read; it doesn't understand it.

use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Color32, FontId, Galley};

use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Plain,
    Word,
    Text,
    Number,
    Remark,
    /// A tag's name in a page, a property in a style sheet, a name in a list of settings.
    Name,
    Sign,
}

const WORDS: &[&str] = &[
    "async", "await", "break", "case", "catch", "class", "const", "continue", "default", "delete", "do", "else", "export", "extends", "false", "finally", "for", "from", "function", "if", "import",
    "in", "instanceof", "let", "new", "null", "of", "return", "static", "super", "switch", "this", "throw", "true", "try", "typeof", "undefined", "var", "void", "while", "yield",
];

/// How a file's told apart: by its ending.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    Script,
    Page,
    Style,
    Settings,
    None,
}

pub fn lang(path: &str) -> Lang {
    match path.rsplit('.').next().unwrap_or_default().to_ascii_lowercase().as_str() {
        "js" | "mjs" => Lang::Script,
        "html" | "svg" => Lang::Page,
        "css" => Lang::Style,
        "json" => Lang::Settings,
        _ => Lang::None,
    }
}

/// `text` in its parts, each with what it is; put together again they're all of it.
pub fn parts(text: &str, lang: Lang) -> Vec<(std::ops::Range<usize>, Kind)> {
    let mut out = Vec::new();
    match lang {
        Lang::None => out.push((0..text.len(), Kind::Plain)),
        Lang::Page => page(text, &mut out),
        l => script(text, 0..text.len(), l, &mut out),
    }
    out
}

fn put(out: &mut Vec<(std::ops::Range<usize>, Kind)>, r: std::ops::Range<usize>, k: Kind) {
    if r.is_empty() {
        return;
    }
    match out.last_mut() {
        Some((last, was)) if *was == k && last.end == r.start => last.end = r.end,
        _ => out.push((r, k)),
    }
}

/// Where a string that began at `at` with `quote` is over (at the end of its line, if it isn't closed there).
fn string_end(b: &[u8], at: usize, end: usize, quote: u8) -> usize {
    let mut i = at + 1;
    while i < end {
        match b[i] {
            b'\\' => i += 1,
            b'\n' if quote != b'`' => return i,
            c if c == quote => return i + 1,
            _ => {}
        }
        i += 1;
    }
    end
}

fn script(text: &str, r: std::ops::Range<usize>, lang: Lang, out: &mut Vec<(std::ops::Range<usize>, Kind)>) {
    let (b, end) = (text.as_bytes(), r.end);
    let is = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$') || c >= 0x80 || (lang == Lang::Style && c == b'-');
    let mut i = r.start;
    while i < end {
        let (c, next) = (b[i], b.get(i + 1).copied().filter(|_| i + 1 < end).unwrap_or(0));
        let from = i;
        let kind = match c {
            b'/' if next == b'*' => {
                i = text[i..end].find("*/").map_or(end, |n| i + n + 2);
                Kind::Remark
            }
            b'/' if next == b'/' && lang == Lang::Script => {
                i = text[i..end].find('\n').map_or(end, |n| i + n);
                Kind::Remark
            }
            b'"' | b'\'' | b'`' => {
                i = string_end(b, i, end, c);
                // (A name in a list of settings is a string that's followed by a colon.)
                if lang == Lang::Settings && text[i..end].trim_start().starts_with(':') { Kind::Name } else { Kind::Text }
            }
            c if c.is_ascii_digit() || (c == b'#' && lang == Lang::Style && next.is_ascii_hexdigit()) => {
                i += 1;
                while i < end && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'.' | b'_' | b'%')) {
                    i += 1;
                }
                Kind::Number
            }
            c if is(c) => {
                while i < end && is(b[i]) {
                    i += 1;
                }
                let w = &text[from..i];
                if lang == Lang::Style {
                    if text[i..end].trim_start_matches(' ').starts_with(':') { Kind::Name } else { Kind::Plain }
                } else if WORDS.contains(&w) {
                    Kind::Word
                } else {
                    Kind::Plain
                }
            }
            c if c.is_ascii_whitespace() => {
                i += 1;
                Kind::Plain
            }
            _ => {
                i += 1;
                Kind::Sign
            }
        };
        put(out, from..i, kind);
    }
}

/// A page: its tags, and the scripts and styles in it as what they are.
fn page(text: &str, out: &mut Vec<(std::ops::Range<usize>, Kind)>) {
    let b = text.as_bytes();
    let mut i = 0;
    while i < text.len() {
        if text[i..].starts_with("<!--") {
            let end = text[i..].find("-->").map_or(text.len(), |n| i + n + 3);
            put(out, i..end, Kind::Remark);
            i = end;
        } else if b[i] == b'<' && b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, b'/' | b'!')) {
            let from = i + 1 + usize::from(b.get(i + 1) == Some(&b'/'));
            put(out, i..from, Kind::Sign);
            let mut j = from;
            while j < text.len() && (b[j].is_ascii_alphanumeric() || matches!(b[j], b'-' | b'!' | b':')) {
                j += 1;
            }
            let name = text[from..j].to_ascii_lowercase();
            put(out, from..j, Kind::Name);
            // What's in the tag.
            while j < text.len() && b[j] != b'>' {
                let at = j;
                let kind = match b[j] {
                    q @ (b'"' | b'\'') => {
                        j = text[j + 1..].find(q as char).map_or(text.len(), |n| j + n + 2);
                        Kind::Text
                    }
                    b'=' | b'/' => {
                        j += 1;
                        Kind::Sign
                    }
                    _ => {
                        while j < text.len() && !matches!(b[j], b'"' | b'\'' | b'=' | b'/' | b'>') {
                            j += 1;
                        }
                        Kind::Plain
                    }
                };
                put(out, at..j, kind);
            }
            if j < text.len() {
                put(out, j..j + 1, Kind::Sign);
                j += 1;
            }
            i = j;
            if matches!(name.as_str(), "script" | "style") && b[from - 1] == b'<' {
                let low = text[i..].to_ascii_lowercase();
                let end = low.find(&format!("</{name}")).map_or(text.len(), |n| i + n);
                script(text, i..end, if name == "script" { Lang::Script } else { Lang::Style }, out);
                i = end;
            }
        } else {
            let one = text[i..].chars().next().map_or(1, char::len_utf8);
            let end = text[i + one..].find('<').map_or(text.len(), |n| i + one + n);
            put(out, i..end, Kind::Plain);
            i = end;
        }
    }
}

fn color(k: Kind) -> Color32 {
    let on = |c| theme::readable(c, theme::SIDE(), 4.0);
    match k {
        Kind::Plain => theme::BODY(),
        Kind::Word => on(theme::EMBER2()),
        Kind::Text => on(theme::mix(theme::ONLINE(), theme::TEXT(), 0.25)),
        Kind::Number => on(Color32::from_rgb(0xe2, 0xb3, 0x5a)),
        Kind::Remark => on(theme::DIM()),
        Kind::Name => on(Color32::from_rgb(0x7a, 0xb8, 0xf0)),
        Kind::Sign => theme::mix(theme::BODY(), theme::MUTED(), 0.5),
    }
}

/// `text` laid out in its colors. (Laid out once: it's asked for again each frame, and it's only looked through when it's
/// changed.)
pub fn galley(ui: &egui::Ui, text: &str, lang: Lang, font: &FontId, wrap: f32) -> Arc<Galley> {
    #[derive(Default)]
    struct Paint;
    impl egui::util::cache::ComputerMut<(&str, Lang, u32, [Color32; 3]), LayoutJob> for Paint {
        fn compute(&mut self, (text, lang, size, _): (&str, Lang, u32, [Color32; 3])) -> LayoutJob {
            let font = theme::mono(size as f32 / 10.0);
            let mut job = LayoutJob::default();
            for (r, k) in parts(text, lang) {
                job.append(&text[r], 0.0, TextFormat { font_id: font.clone(), color: color(k), ..Default::default() });
            }
            job
        }
    }
    type Painted = egui::util::cache::FrameCache<LayoutJob, Paint>;
    let skin = [theme::SIDE(), theme::BODY(), theme::EMBER2()];
    let mut job = ui.ctx().memory_mut(|m| m.caches.cache::<Painted>().get((text, lang, (font.size * 10.0).round() as u32, skin)));
    job.wrap.max_width = wrap;
    ui.fonts_mut(|f| f.layout_job(job))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(text: &str, path: &str) -> Vec<(String, Kind)> {
        let p = parts(text, lang(path));
        assert_eq!(p.iter().map(|(r, _)| &text[r.clone()]).collect::<String>(), text, "something's missing");
        p.into_iter().map(|(r, k)| (text[r].trim().to_string(), k)).filter(|(t, _)| !t.is_empty()).collect()
    }

    #[test]
    fn words_strings_numbers_and_remarks() {
        let s = |t: &str, k| (t.to_string(), k);
        assert_eq!(says("let a = 'it\\'s' // no\n", "a.js"), [s("let", Kind::Word), s("a", Kind::Plain), s("=", Kind::Sign), s("'it\\'s'", Kind::Text), s("// no", Kind::Remark)]);
        assert_eq!(says("f(12.5, `a\nb`)", "a.js")[2], s("12.5", Kind::Number));
        assert_eq!(says("f(12.5, `a\nb`)", "a.js")[4], s("`a\nb`", Kind::Text));
        assert_eq!(says("{ \"name\": \"Polls\" }", "app.json")[1..4], [s("\"name\"", Kind::Name), s(":", Kind::Sign), s("\"Polls\"", Kind::Text)]);
        assert_eq!(says("a { color: #fff }", "a.css")[2], s("color", Kind::Name));
        assert_eq!(says("a { color: #fff }", "a.css")[4], s("#fff", Kind::Number));
        let page = says("<!doctype html><p class=\"x\">héllo<script>let b = 1</script><!-- a -->", "index.html");
        for want in [s("p", Kind::Name), s("\"x\"", Kind::Text), s("héllo", Kind::Plain), s("let", Kind::Word), s("1", Kind::Number), s("<!-- a -->", Kind::Remark)] {
            assert!(page.contains(&want), "{want:?} isn't in {page:?}");
        }
    }

    /// Whatever's written, half of it or nonsense, comes back whole, and nothing's cut in the middle of a letter.
    #[test]
    fn half_written_code_is_all_there() {
        for t in ["", "'", "`${", "/*", "<", "</", "<script>", "<script>let", "<a href=\"", "\\", "é'é\\é", "<!--", "<p =", "#", "0x", "“”", "a\\"] {
            for path in ["a.js", "a.html", "a.css", "a.json", "a.txt"] {
                says(t, path);
            }
        }
    }
}
