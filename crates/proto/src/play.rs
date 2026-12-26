//! Playing together (Pyr 0.17.0): what the Pyrs of people in a call tell each other about an app they have open that was made
//! in the Studio ([`crate::made`]), and what the app itself sends to the others'. End-to-end encrypted like the call's sound and
//! pictures (with the sender's call key, as track [`crate::media::track::PLAY`]): the server passes it on
//! ([`crate::control::Request::Play`], [`crate::control::Event::Played`]) and can't read which app it is, or what's said in it.
//!
//! ```text
//! 0 version=1 | 1 word | 2..6 to (a session; 0: everyone) | 6..14 since | 14 how long the app's name is | its name | what was sent
//! ```

use crate::control::SessionId;

/// The most an app sends at once.
pub const MAX_DATA: usize = 4096;
/// The longest an app's name is here (`id@version`, or a project's own while it's being made).
pub const MAX_APP: usize = 100;
/// The most a note is, encrypted (the server takes no more).
pub const MAX_SEALED: usize = HEAD + MAX_APP + MAX_DATA + 16;
const VERSION: u8 = 1;
const HEAD: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    /// I have it open, since then, and for so long (`data`: how many ms, by a clock nobody sets).
    Here,
    /// I haven't any more.
    Gone,
    /// The app says something to the others'.
    Said,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub word: Word,
    /// Who it's for, by their session (0: everyone who gets it): sealed in with it, so the server can't hand something meant
    /// for one of them to another.
    pub to: SessionId,
    /// When its sender opened the app, or brought it into this call, by their own clock (ms since 1970): whoever has had it open longest is the host. Somebody who
    /// comes to those who have had it open for longer than they have says a moment after them, whatever their clock says.
    pub since: i64,
    pub app: String,
    pub data: String,
}

impl Note {
    /// As it's sent (before encryption). None when it's too long to be.
    pub fn encode(&self) -> Option<Vec<u8>> {
        if self.app.is_empty() || self.app.len() > MAX_APP || self.data.len() > MAX_DATA {
            return None;
        }
        let word = match self.word {
            Word::Here => 1,
            Word::Gone => 2,
            Word::Said => 3,
        };
        let mut b = Vec::with_capacity(HEAD + self.app.len() + self.data.len());
        b.extend([VERSION, word]);
        b.extend(self.to.to_be_bytes());
        b.extend(self.since.to_be_bytes());
        b.push(self.app.len() as u8);
        b.extend(self.app.as_bytes());
        b.extend(self.data.as_bytes());
        Some(b)
    }

    /// From what came (after decryption). None for what isn't one, or is a newer Pyr's in a way this one doesn't know.
    pub fn decode(b: &[u8]) -> Option<Note> {
        if b.len() < HEAD || b[0] != VERSION {
            return None;
        }
        let word = match b[1] {
            1 => Word::Here,
            2 => Word::Gone,
            3 => Word::Said,
            _ => return None,
        };
        let n = b[14] as usize;
        let (app, data) = b[HEAD..].split_at_checked(n)?;
        if n == 0 || n > MAX_APP || data.len() > MAX_DATA {
            return None;
        }
        Some(Note {
            word,
            to: SessionId::from_be_bytes(b[2..6].try_into().ok()?),
            since: i64::from_be_bytes(b[6..14].try_into().ok()?),
            app: std::str::from_utf8(app).ok()?.to_string(),
            data: std::str::from_utf8(data).ok()?.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_reads_back_as_it_was_and_nothing_else_is_one() {
        let n = Note { word: Word::Said, to: 77, since: 1_798_000_000_123, app: "trivia-night@1.2".into(), data: r#"{"answer":2,"wer":"Müller"}"#.into() };
        let b = n.encode().unwrap();
        assert_eq!(Note::decode(&b).unwrap(), n);
        for word in [Word::Here, Word::Gone] {
            let n = Note { word, to: 0, data: String::new(), ..n.clone() };
            assert_eq!(Note::decode(&n.encode().unwrap()).unwrap(), n);
        }
        // Full, it's what the server still takes.
        let full = Note { app: "a".repeat(MAX_APP), data: "x".repeat(MAX_DATA), ..n.clone() };
        assert_eq!(full.encode().unwrap().len() + 16, MAX_SEALED);
        assert_eq!(Note { data: "x".repeat(MAX_DATA + 1), ..n.clone() }.encode(), None);
        assert_eq!(Note { app: "a".repeat(MAX_APP + 1), ..n.clone() }.encode(), None);
        assert_eq!(Note { app: String::new(), ..n }.encode(), None);
        // Cut short, from a newer Pyr, or not words.
        assert_eq!(Note::decode(&[]), None);
        assert_eq!(Note::decode(&b[..HEAD]), None, "its app's name cut off");
        for (at, to) in [(0, 9), (1, 9), (14, 0), (14, 255), (HEAD, 0xff)] {
            let mut odd = b.clone();
            odd[at] = to;
            assert_eq!(Note::decode(&odd), None, "byte {at} as {to}");
        }
    }
}
