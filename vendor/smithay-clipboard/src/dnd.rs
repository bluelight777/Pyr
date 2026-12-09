//! Files dragged onto a window of this program on Wayland (Pyr's, 0.16.18).
//!
//! winit 0.30 takes no drags on Wayland, so a file dragged from a file manager onto Pyr's window
//! did nothing there (Prog, on Omarchy: "I have trouble both pasting an image in here and drag
//! dropping in Pyr"). This clipboard's worker has the program's data device, the only one: a
//! compositor sends drags to a program's first data device (Hyprland to that one alone), so the
//! drags are heard here, beside the clipboard, rather than on a device of their own, which would
//! take the clipboard's place on Hyprland. A drag offering files (`text/uri-list`) is accepted as
//! a copy (never a move: the file stays where it was); what happens is queued for the program
//! (`take_events`), which puts it into its window's input as winit does on X11 and Windows, and
//! the program is woken (`set_waker`).

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::Mutex;

/// The type of a list of files dragged (RFC 2483).
pub const URI_LIST: &str = "text/uri-list";

/// What a drag of files did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Files are being dragged over a window.
    Hovered,
    /// They were dropped on it: their paths.
    Dropped(Vec<PathBuf>),
    /// They left without being dropped (or what was dropped wasn't files).
    Left,
}

static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
#[allow(clippy::type_complexity)]
static WAKER: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);

/// What drags have done since the last call, oldest first.
pub fn take_events() -> Vec<Event> {
    std::mem::take(&mut *EVENTS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Called (on the clipboard's thread) whenever a drag does something, to wake the program's
/// window.
pub fn set_waker(waker: impl Fn() + Send + 'static) {
    *WAKER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(waker));
}

pub(crate) fn push(event: Event) {
    EVENTS.lock().unwrap_or_else(|e| e.into_inner()).push(event);
    if let Some(waker) = WAKER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        waker();
    }
}

/// The files in a `text/uri-list`: one URI a line, `#` lines comments; `file://` URIs on this
/// machine (no host, or localhost) only, percent-decoded.
pub fn paths_of(list: &[u8]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in list.split(|b| *b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let line = trim(line);
        if line.is_empty() || line[0] == b'#' {
            continue;
        }
        let Some(rest) = strip_prefix_ignore_case(line, b"file://") else { continue };
        // file:///path, file://localhost/path (another machine's: not here).
        let path = if rest.first() == Some(&b'/') {
            rest
        } else if let Some(p) = strip_prefix_ignore_case(rest, b"localhost/") {
            &rest[rest.len() - p.len() - 1..]
        } else {
            continue;
        };
        if let Some(bytes) = percent_decode(path) {
            out.push(PathBuf::from(OsStr::from_bytes(&bytes)));
        }
    }
    out
}

fn trim(mut s: &[u8]) -> &[u8] {
    while let [b' ' | b'\t', rest @ ..] = s {
        s = rest;
    }
    while let [rest @ .., b' ' | b'\t'] = s {
        s = rest;
    }
    s
}

fn strip_prefix_ignore_case<'a>(s: &'a [u8], prefix: &[u8]) -> Option<&'a [u8]> {
    (s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix)).then(|| &s[prefix.len()..])
}

fn percent_decode(s: &[u8]) -> Option<Vec<u8>> {
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'%' {
            let (hi, lo) = (hex(*s.get(i + 1)?)?, hex(*s.get(i + 2)?)?);
            out.push(hi << 4 | lo);
            i += 3;
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_uri_list_gives_the_files_on_this_machine() {
        let list = b"# from a file manager\r\nfile:///home/prog/Pictures/My%20cat.png\r\nfile://localhost/tmp/a%23b.txt\r\n\
                     file://elsewhere/srv/x.png\r\nhttps://example.com/y.png\r\nFILE:///home/prog/%C3%A9t%C3%A9.jpg\n\n";
        assert_eq!(
            paths_of(list),
            vec![
                PathBuf::from("/home/prog/Pictures/My cat.png"),
                PathBuf::from("/tmp/a#b.txt"),
                PathBuf::from("/home/prog/\u{e9}t\u{e9}.jpg"),
            ]
        );
        assert_eq!(paths_of(b"file:///bad%2"), Vec::<PathBuf>::new(), "a broken escape: left out");
        assert_eq!(paths_of(b""), Vec::<PathBuf>::new());
    }

    #[test]
    fn what_a_drag_does_is_kept_until_taken_and_wakes_the_program() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let woken = Arc::new(AtomicUsize::new(0));
        let w = woken.clone();
        set_waker(move || {
            w.fetch_add(1, Ordering::SeqCst);
        });
        push(Event::Hovered);
        push(Event::Dropped(vec![PathBuf::from("/tmp/x.png")]));
        assert_eq!(take_events(), vec![Event::Hovered, Event::Dropped(vec![PathBuf::from("/tmp/x.png")])]);
        assert_eq!(take_events(), vec![]);
        assert_eq!(woken.load(Ordering::SeqCst), 2);
    }
}
