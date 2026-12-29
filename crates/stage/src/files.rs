//! The machines' files: their pictures, films and sounds. They're in the program, or (in a release) each machine's are in a pack of its own that has to be fetched first (build.rs).

use std::sync::OnceLock;

/// All of one machine's files in one, as it's fetched.
pub struct Pack {
    /// Whose: its folder's name, which is the machine's in the rules.
    pub machine: &'static str,
    /// How long it is, and its SHA-256: nothing else is taken for it.
    pub size: u64,
    pub sha256: &'static str,
    /// Where each file is in it: its name, where it begins, and how long it is.
    files: &'static [(&'static str, usize, usize)],
    here: OnceLock<&'static [u8]>,
}

impl Pack {
    pub const fn new(machine: &'static str, sha256: &'static str, size: u64, files: &'static [(&'static str, usize, usize)]) -> Pack {
        Pack { machine, size, sha256, files, here: OnceLock::new() }
    }

    /// The name it's kept under, there and here: another version of it has another.
    pub fn file(&self) -> String {
        format!("{}-{}.pack", self.machine, &self.sha256[..16])
    }

    pub fn is_here(&self) -> bool {
        self.here.get().is_some()
    }

    /// Here it is: whoever has fetched it has seen to it that it's the one (`size`, `sha256`). Its files are there from now on.
    pub fn comes(&self, bytes: &'static [u8]) {
        assert_eq!(bytes.len() as u64, self.size, "{}'s pack", self.machine);
        let _ = self.here.set(bytes);
    }

    fn get(&self, name: &str) -> Option<&'static [u8]> {
        let (_, from, long) = self.files[self.files.binary_search_by_key(&name, |f| f.0).ok()?];
        Some(self.here.get().map_or(&[][..], |b| &b[from..from + long]))
    }
}

include!(concat!(env!("OUT_DIR"), "/kept.rs"));

/// The pack machine `n` (as the rules number them) can't be shown without. None: it's all in the program.
pub fn pack(n: u8) -> Option<&'static Pack> {
    let id = pyr_poker::casino::show::machine(n)?.id;
    PACKS.iter().find(|p| p.machine == id)
}

/// A file, by its path in `assets`. (There's nothing in it as long as its machine's pack isn't here.)
pub(crate) fn kept(path: &str) -> &'static [u8] {
    if let Ok(i) = FILES.binary_search_by_key(&path, |f| f.0) {
        return FILES[i].1;
    }
    let (machine, name) = path.split_once('/').unwrap_or_default();
    PACKS.iter().find(|p| p.machine == machine).and_then(|p| p.get(name)).unwrap_or_else(|| panic!("there's no {path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Packs as build.rs writes them for a release. (A test has every file in the program and no pack: written any other way they'd first fail in a release.)
    static AS_WRITTEN: [Pack; 1] = [Pack::new("zeus", "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff", 5, &[("a.webp", 0, 2), ("b.opus", 2, 3)])];

    #[test]
    fn a_pack_has_its_files_once_its_here() {
        let p = &AS_WRITTEN[0];
        assert_eq!(p.file(), "zeus-0011223344556677.pack");
        assert!(!p.is_here() && p.get("a.webp") == Some(&[][..]) && p.get("c.webp").is_none());
        p.comes(b"abcde");
        assert!(p.is_here() && p.get("a.webp") == Some(&b"ab"[..]) && p.get("b.opus") == Some(&b"cde"[..]));
    }

    /// What a machine asks for is there, and there's nothing that no machine asks for: it would be fetched by everybody for nothing.
    #[test]
    fn every_file_is_asked_for_and_there() {
        let mut asked: Vec<&str> = Vec::new();
        for source in SOURCES {
            // (Every path in it: what's between two quotes and ends as a file does.)
            asked.extend(source.split('"').filter(|w| [".webp", ".mp4", ".opus"].iter().any(|x| w.ends_with(x)) && !w.contains([' ', '\n', '{'])));
        }
        asked.sort();
        asked.dedup();
        let there: Vec<&str> = FILES.iter().map(|f| f.0).collect();
        let (no, idle): (Vec<_>, Vec<_>) = (asked.iter().filter(|a| !there.contains(a)).collect(), there.iter().filter(|t| !asked.contains(t)).collect());
        assert!(no.is_empty(), "asked for, and not there: {no:?}");
        assert!(idle.is_empty(), "there, and nobody asks for them: {idle:?}");
        assert!(there.len() > 1_000 && FILES.iter().all(|f| !f.1.is_empty()));
    }

    const SOURCES: &[&str] = &[
        include_str!("art.rs"),
        include_str!("lib.rs"),
        include_str!("zeus.rs"),
        include_str!("candy.rs"),
        include_str!("../assets/candy/sounds.rs"),
        include_str!("mole.rs"),
        include_str!("../assets/mole/sounds.rs"),
        include_str!("fish.rs"),
        include_str!("../assets/fish/sounds.rs"),
        include_str!("ronin.rs"),
        include_str!("../assets/ronin/sounds.rs"),
        include_str!("lives.rs"),
        include_str!("../assets/lives/sounds.rs"),
        include_str!("frost.rs"),
        include_str!("../assets/frost/sounds.rs"),
        include_str!("light.rs"),
        include_str!("../assets/light/sounds.rs"),
        include_str!("double.rs"),
        include_str!("../assets/double/sounds.rs"),
        include_str!("moon.rs"),
        include_str!("../assets/moon/sounds.rs"),
        include_str!("high.rs"),
        include_str!("../assets/high/sounds.rs"),
        include_str!("grind.rs"),
        include_str!("../assets/grind/sounds.rs"),
        include_str!("sticky.rs"),
        include_str!("../assets/sticky/sounds.rs"),
        include_str!("asgard.rs"),
        include_str!("../assets/asgard/sounds.rs"),
        include_str!("garden.rs"),
        include_str!("../assets/garden/sounds.rs"),
        include_str!("ember.rs"),
        include_str!("../assets/ember/sounds.rs"),
        include_str!("bluff.rs"),
        include_str!("../assets/bluff/sounds.rs"),
    ];

    /// What's said on a machine's page has no "no" in it: its plates, its signs, its cards, what its host says. Every line tells what does happen. (Blue, Dec 27 and 28, 2026: "don't say Don't anywhere on
    /// the slot"; "take out the word Nothing"; "don't use words like this".)
    #[test]
    fn no_machine_says_no() {
        let mut lines = 0;
        // (A list of its sounds, by itself in a file, is names of files, which nobody reads.)
        let read = SOURCES.iter().filter(|s| !s.starts_with("// Its sounds and its music: by name"));
        assert_eq!(read.clone().count(), 19, "every machine's own page is read, and the art's and the stage's");
        for source in read.chain(&[include_str!("zeus/draw.rs"), include_str!("kit.rs"), include_str!("crossing.rs")]) {
            for (line, said) in said(source) {
                // (What's wrong with a machine is told whoever makes it, and nobody else; and so is a sound's name.)
                let ours = line.ends_with("name: \"") || ["panic!(", ".expect(", "unreachable!(", "assert!(", "assert_eq!("].iter().any(|m| line.contains(m));
                assert!(ours || !says_no(said), "\"{said}\"");
                lines += usize::from(said.contains(' '));
            }
        }
        assert!(lines > 250, "only {lines} of them were read");
        // (And it knows one when it reads it.)
        for no in ["Nothing frozen", "NOT ONE LEFT", "He won't", "It didn\u{2019}t look up", "No lives left", "never less"] {
            assert!(says_no(no), "{no}");
        }
        for fine in ["Ready to freeze", "Another note", "A knot", "Nobel", "It's on", "Cantaloupe"] {
            assert!(!says_no(fine), "{fine}");
        }
    }

    /// Whether there's a "no" in it.
    fn says_no(said: &str) -> bool {
        const NO: [&str; 11] = ["no", "not", "none", "nothing", "nobody", "nowhere", "never", "neither", "nor", "without", "cannot"];
        said.replace('\u{2019}', "'").to_lowercase().split(|c: char| !c.is_alphabetic() && c != '\'').any(|w| NO.contains(&w) || w.ends_with("n't"))
    }

    /// Every text in a source, with the line it's on: what's in its comments and in its tests left out.
    fn said(source: &str) -> Vec<(&str, &str)> {
        let source = source.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
        let (b, mut all, mut i) = (source.as_bytes(), Vec::new(), 0);
        while i < b.len() {
            match b[i] {
                b'/' if b.get(i + 1) == Some(&b'/') => i += source[i..].find('\n').unwrap_or(b.len() - i),
                // (A quote as a character.)
                b'\'' if b.get(i + 1) == Some(&b'"') => i += 3,
                b'"' => {
                    let from = i + 1;
                    i = from;
                    while i < b.len() && b[i] != b'"' {
                        i += if b[i] == b'\\' { 2 } else { 1 };
                    }
                    let begins = source[..from].rfind('\n').map_or(0, |n| n + 1);
                    all.push((&source[begins..from], &source[from..i.min(b.len())]));
                    i += 1;
                }
                _ => i += 1,
            }
        }
        all
    }

    /// A pack's files are where it says, once it's here; till then there's nothing in them.
    #[test]
    fn a_packs_files_are_where_it_says() {
        static P: Pack = Pack::new("candy", "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", 6, &[("a.webp", 0, 3), ("him.mp4", 3, 1), ("sound/b.opus", 4, 2)]);
        assert_eq!(P.file(), "candy-0123456789abcdef.pack");
        assert_eq!((P.is_here(), P.get("a.webp"), P.get("c.webp")), (false, Some(&[][..]), None));
        P.comes(b"abcdef");
        assert_eq!((P.is_here(), P.get("a.webp"), P.get("him.mp4"), P.get("sound/b.opus")), (true, Some(&b"abc"[..]), Some(&b"d"[..]), Some(&b"ef"[..])));
    }

    /// In a test everything's in the program, so there's nothing to fetch; and each machine's folder has the name the rules have for it.
    #[test]
    fn a_folder_is_its_machines() {
        assert!(PACKS.is_empty() && pack(pyr_poker::casino::show::FIRST).is_none());
        let mut folders: Vec<&str> = FILES.iter().filter_map(|f| f.0.split_once('/')).map(|f| f.0).filter(|f| *f != "sound").collect();
        folders.dedup();
        let mut machines: Vec<&str> = pyr_poker::casino::show::MACHINES.iter().map(|m| m.id).collect();
        machines.sort();
        assert_eq!(folders, machines);
    }
}
