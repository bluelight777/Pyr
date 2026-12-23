//! Which word a misspelled one was meant to be (0.16.26). prognostic, by way of Blue: "I wish Pyr's
//! spellcheck was more suggestive of correction words."
//!
//! The dictionary's own corrections know what's spelled like it, not what people write: for "teh" it has
//! "eh" and "tech" as well as "the". So every common word near enough is weighed too, by how it's likely to have
//! come out wrong: letters the wrong way round, one left out or twice, the key next to it, a vowel for
//! another, letters that sound the same, a missing apostrophe, two words run together. And of two as near,
//! the one people use more comes first. The people here count as words.
//!
//! `common` is a language's everyday words, one a line, the most used first (assets/dict, where they're
//! from is said there).

/// The most words offered.
pub const MOST: usize = 6;
/// What a word that isn't among the common ones is taken to be as rare as.
const RARE: f32 = 60_000.0;
/// How much rarer words are held back: a word used a hundred times less is about this many times 4.6 further off.
const USED: f32 = 0.1;

/// How much further off a word is for its first letter being wrong.
const FIRST: f32 = 0.3;

/// What people write that no rule gets to, or that's nearer to another word.
const KNOWN: &[(&str, &str)] = &[
    ("prolly", "probably"), ("probly", "probably"), ("prob", "probably"), ("becos", "because"), ("becoz", "because"), ("coz", "because"), ("bcuz", "because"), ("bcoz", "because"), ("collegue", "colleague"),
    ("collegues", "colleagues"), ("enuf", "enough"), ("sargent", "sergeant"), ("nucular", "nuclear"), ("libary", "library"), ("liberry", "library"), ("supposably", "supposedly"), ("expresso", "espresso"),
    ("tho", "though"), ("thru", "through"), ("nite", "night"), ("lite", "light"), ("wut", "what"), ("wat", "what"), ("dat", "that"), ("dis", "this"), ("da", "the"), ("ur", "your"), ("u", "you"), ("r", "are"),
    ("wendsday", "Wednesday"), ("wensday", "Wednesday"), ("defiantly", "definitely"), ("defenetly", "definitely"), ("definetly", "definitely"), ("definently", "definitely"), ("defiently", "definitely"),
    ("restraunt", "restaurant"), ("resteraunt", "restaurant"), ("mischevious", "mischievous"), ("vise-versa", "vice versa"), ("excape", "escape"), ("excetera", "etcetera"), ("altho", "although"), ("cmon", "c'mon"), ("shouldof", "should have"),
    ("couldof", "could have"), ("wouldof", "would have"), ("shoulda", "should have"), ("coulda", "could have"), ("woulda", "would have"), ("musta", "must have"),
];

/// Corrections for `word`, the likeliest first. `english`: how English sounds and is misspelled counts. `theirs`:
/// the dictionary's own. `ok`: whether the dictionary has a word. `names`: what's right here besides (people's
/// names).
pub fn fixes(word: &str, english: bool, common: &str, theirs: &[String], ok: impl Fn(&str) -> bool, names: &[&str]) -> Vec<String> {
    let typed: Vec<char> = word.to_lowercase().chars().collect();
    if typed.is_empty() || typed.len() > 40 {
        return theirs.iter().take(MOST).cloned().collect();
    }
    let known = |w: &str| KNOWN.iter().find(|k| english && k.0 == w).map(|k| k.1);
    let far = reach(typed.len());
    let small = word.chars().next().is_some_and(|c| !c.is_uppercase());
    // (A name, written small, is likelier to be another word: but not "im", or a day.)
    let name = |w: &str| if small && w.chars().next().is_some_and(char::is_uppercase) && !w.starts_with("I'") && !w.ends_with("day") && !w.ends_with("uary") { 0.45 } else { 0.0 };
    let mut found: Vec<(f32, String)> = Vec::new();
    let mut offer = |score: f32, w: &str| {
        let w = w.replace('\u{2019}', "'");
        match found.iter_mut().find(|f| f.1.eq_ignore_ascii_case(&w)) {
            Some(f) if score < f.0 => f.0 = score,
            Some(_) => {}
            None => found.push((score, w)),
        }
    };
    let mut room = Room::default();
    // How often each half of two words run together is used (its place among the common ones).
    let mut places: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let lower: String = typed.iter().collect();
    room.set(&typed, english);
    for (rank, w) in common.lines().enumerate() {
        if rank < 4000 && (lower.starts_with(w) || lower.ends_with(w)) {
            places.insert(w, rank);
        }
        if let Some(off) = room.off(w, far) {
            offer(off + USED * ((rank + 8) as f32).ln() + name(w), w);
        }
    }
    if let Some(w) = known(&lower) {
        offer(0.0, w);
    }
    for (i, w) in theirs.iter().enumerate() {
        // (It cuts words in two wherever both halves are ones: "sup rise". That's done better below. Other
        // languages than English do have words with a hyphen, and it's easily left out: "peut-être".)
        let hyphen = w.contains('-') && !lower.contains('-');
        if w.contains(' ') || (hyphen && english) {
            continue;
        }
        // (Its own order counts a little, among words nothing else tells apart.)
        let off = room.off(w, f32::INFINITY).unwrap_or(4.0);
        offer(off + USED * RARE.ln() + 0.02 * i as f32 + name(w) - if hyphen { 0.6 } else { 0.0 }, w);
    }
    for w in names {
        if let Some(off) = room.off(w, far.min(1.3)) {
            offer(off + USED * 3_000f32.ln(), w);
        }
    }
    // Two words with no space between them.
    for cut in lower.char_indices().map(|(i, _)| i).skip(1) {
        let (a, b) = lower.split_at(cut);
        if let (Some(&x), Some(&y)) = (places.get(a), places.get(b)) {
            // (Of one letter, only "a" and "i" are words; and rarer words make up any letters by chance.)
            let short = (a.chars().count() == 1 && !matches!(a, "a" | "i")) || (b.chars().count() == 1 && b != "a" && b != "i");
            if !short {
                offer(0.85 + USED * 0.5 * (((x + 8) as f32).ln() + ((y + 8) as f32).ln()) + if x.max(y) > 1500 { 0.5 } else { 0.0 }, &format!("{a} {b}"));
            }
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    // (Much further off than the best isn't it, but there's always something to pick from.)
    let best = found.first().map_or(0.0, |f| f.0);
    let mut out: Vec<String> = Vec::new();
    for (score, w) in found {
        if out.len() == MOST || (out.len() >= 3 && score > best + 1.6) {
            break;
        }
        let w = as_typed(word, &w);
        if w != word && !out.contains(&w) && w.split(' ').all(|p| ok(p) || names.iter().any(|n| n.eq_ignore_ascii_case(p))) {
            out.push(w);
        }
    }
    out
}

/// How far off a word may be: a short one hardly, a long one more.
fn reach(n: usize) -> f32 {
    match n {
        0..=2 => 1.05,
        3 => 1.35,
        4 => 1.7,
        _ => (0.42 * n as f32).min(3.6),
    }
}

/// `fix`, capital letters as in `word`: "Teh" is "The", "TEH" is "THE". (One with its own, "I'm" or a name, keeps
/// them.)
fn as_typed(word: &str, fix: &str) -> String {
    let letters: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
    let first = letters.first().is_some_and(|c| c.is_uppercase());
    if letters.len() > 1 && letters.iter().all(|c| c.is_uppercase()) {
        return fix.to_uppercase();
    }
    let mut c = fix.chars();
    match c.next() {
        Some(f) if first => f.to_uppercase().chain(c).collect(),
        _ => fix.to_string(),
    }
}

/// Letters written for others that sound the same: what's written, what was meant, and what it costs. (People
/// write what they hear: "fone" for "phone" often, "phorm" for "form" hardly ever.)
const SOUNDS: &[(&str, &str, f32)] = &[
    ("f", "ph", 0.5), ("ph", "f", 0.9), ("f", "gh", 0.6), ("k", "ck", 0.5), ("ck", "k", 0.6), ("k", "ch", 0.6), ("c", "ck", 0.6), ("k", "c", 0.6), ("c", "k", 0.7), ("s", "sc", 0.5), ("sc", "s", 0.7),
    ("s", "c", 0.6), ("c", "s", 0.6), ("s", "z", 0.6), ("z", "s", 0.6), ("s", "ps", 0.6), ("sh", "ti", 0.6), ("sh", "ci", 0.6), ("sh", "ch", 0.7), ("shun", "tion", 0.4), ("shun", "sion", 0.5), ("tion", "sion", 0.4),
    ("sion", "tion", 0.4), ("n", "kn", 0.5), ("n", "gn", 0.6), ("r", "wr", 0.5), ("r", "rh", 0.5), ("w", "wh", 0.5), ("wh", "w", 0.7), ("t", "ght", 0.6), ("t", "th", 0.7), ("th", "t", 0.8), ("x", "cs", 0.6), ("x", "cc", 0.6),
    ("x", "xc", 0.5), ("j", "dg", 0.6), ("g", "dg", 0.6), ("ch", "tch", 0.5), ("tch", "ch", 0.6), ("kw", "qu", 0.5), ("cw", "qu", 0.5), ("m", "mb", 0.6), ("ite", "ight", 0.4), ("i", "igh", 0.6), ("oo", "ou", 0.6),
    ("ou", "oo", 0.8), ("oo", "ew", 0.6), ("u", "oo", 0.6), ("ee", "ea", 0.5), ("ea", "ee", 0.5), ("ee", "ie", 0.5), ("ie", "ei", 0.3), ("ei", "ie", 0.3), ("ee", "ei", 0.5), ("y", "ie", 0.7), ("ey", "y", 0.5),
    ("er", "re", 0.5), ("er", "or", 0.45), ("or", "er", 0.45), ("er", "ar", 0.45), ("ar", "er", 0.6), ("er", "our", 0.6), ("or", "our", 0.4), ("our", "or", 0.5), ("ant", "ent", 0.35), ("ent", "ant", 0.35),
    ("ance", "ence", 0.35), ("ence", "ance", 0.35), ("ancy", "ency", 0.35), ("ency", "ancy", 0.35), ("able", "ible", 0.35), ("ible", "able", 0.35), ("ous", "ious", 0.5), ("us", "ous", 0.4), ("ous", "us", 0.6), ("al", "le", 0.6),
    ("el", "le", 0.5), ("le", "el", 0.5), ("el", "al", 0.5), ("al", "el", 0.6), ("o", "au", 0.6), ("ow", "ou", 0.6), ("ou", "ow", 0.6), ("uff", "ough", 0.5), ("oe", "ow", 0.6), ("ise", "ize", 0.4), ("ize", "ise", 0.4),
    ("ly", "ely", 0.4), ("ely", "ly", 0.5), ("ly", "ally", 0.4), ("ally", "ly", 0.4), ("cally", "cly", 0.3), ("full", "ful", 0.3), ("il", "ile", 0.6), ("ed", "t", 0.7), ("d", "ed", 0.5), ("a", "er", 0.7), ("ur", "er", 0.6), ("er", "ure", 0.6),
];

const KEYS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];

/// Next to each other on the keyboard.
fn beside(a: char, b: char) -> bool {
    let at = |c: char| KEYS.iter().enumerate().find_map(|(y, r)| r.find(c).map(|x| (x as f32 + y as f32 * 0.4, y as f32)));
    match (at(a), at(b)) {
        (Some((ax, ay)), Some((bx, by))) => (ax - bx).abs() < 1.1 && (ay - by).abs() < 1.1,
        _ => false,
    }
}

/// A letter without its accent.
fn plain(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'ÿ' => 'y',
        c => c,
    }
}

fn vowel(c: char) -> bool {
    matches!(plain(c), 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

/// `a` written for `b`.
fn instead(a: char, b: char) -> f32 {
    if a == b {
        0.0
    } else if plain(a) == plain(b) {
        0.15
    } else if vowel(a) && vowel(b) {
        0.6
    } else if matches!((a, b), ('g', 'j') | ('j', 'g') | ('q', 'k') | ('k', 'q') | ('m', 'n') | ('n', 'm') | ('v', 'f') | ('f', 'v') | ('d', 't') | ('t', 'd') | ('b', 'p') | ('p', 'b')) {
        0.75
    } else if beside(a, b) {
        0.75
    } else {
        1.1
    }
}

/// A letter too many, or one missing: `c`, with `by` before and `then` after it.
fn extra(c: char, by: Option<char>, then: Option<char>) -> f32 {
    if c == '\'' {
        0.1
    } else if by == Some(c) || then == Some(c) {
        0.4
    } else if vowel(c) || c == 'h' {
        0.7
    } else {
        0.85
    }
}

/// The table two words are compared in, used again for each.
#[derive(Default)]
struct Room {
    typed: Vec<char>,
    /// The sounds that end at each letter of `typed`.
    heard: Vec<Vec<(usize, &'static str, f32)>>,
    /// What each letter of it costs left out.
    out: Vec<f32>,
    to: Vec<char>,
    cost: Vec<f32>,
}

impl Room {
    /// The word everything's compared with.
    fn set(&mut self, typed: &[char], english: bool) {
        let n = typed.len();
        self.typed = typed.to_vec();
        self.heard = (0..=n).map(|i| SOUNDS.iter().filter(|s| english && ends(&typed[..i], s.0)).map(|s| (s.0.len(), s.1, s.2)).collect()).collect();
        // (The first letter's hardly ever the wrong one: not here, nor left out, nor another's. But an "h" goes
        // unheard.)
        self.out = (0..n).map(|i| extra(typed[i], (i > 0).then(|| typed[i - 1]), typed.get(i + 1).copied()) + if i == 0 { FIRST } else { 0.0 }).collect();
    }

    /// How far off it is from `word`, if that's no more than `far`.
    fn off(&mut self, word: &str, far: f32) -> Option<f32> {
        self.to.clear();
        self.to.extend(word.chars().flat_map(char::to_lowercase));
        let (typed, to, cost) = (&self.typed, &self.to, &mut self.cost);
        let (n, m) = (typed.len(), to.len());
        if m == 0 || (far.is_finite() && n.abs_diff(m) as f32 * 0.35 > far) {
            return None;
        }
        let w = m + 1;
        cost.clear();
        cost.resize((n + 1) * w, f32::INFINITY);
        cost[0] = 0.0;
        for j in 1..=m {
            cost[j] = cost[j - 1] + extra(to[j - 1], (j > 1).then(|| to[j - 2]), to.get(j).copied()) + if j == 1 && to[0] != 'h' { FIRST } else { 0.0 };
        }
        for i in 1..=n {
            let t = typed[i - 1];
            cost[i * w] = cost[(i - 1) * w] + self.out[i - 1];
            let mut least = cost[i * w];
            for j in 1..=m {
                let c = to[j - 1];
                let near = cost[(i - 1) * w + j - 1];
                let mut best = if t == c { near } else { near + instead(t, c) + if i == 1 && j == 1 { FIRST } else { 0.0 } };
                best = best.min(cost[(i - 1) * w + j] + self.out[i - 1]);
                best = best.min(cost[i * w + j - 1] + extra(c, (j > 1).then(|| to[j - 2]), to.get(j).copied()));
                if i > 1 && j > 1 && t != c && t == to[j - 2] && typed[i - 2] == c {
                    best = best.min(cost[(i - 2) * w + j - 2] + 0.5);
                }
                for &(x, y, more) in &self.heard[i] {
                    if ends(&to[..j], y) {
                        best = best.min(cost[(i - x) * w + j - y.len()] + more);
                    }
                }
                cost[i * w + j] = best;
                least = least.min(best);
            }
            // (A sound can be up to four letters back: a row that's too far off everywhere is still followed by one that
            // may not be, so a little more is let by.)
            if least > far + 0.6 {
                return None;
            }
        }
        let off = cost[n * w + m];
        (off <= far).then_some(off)
    }
}

/// `s` (of plain letters) is at the end of `chars`.
fn ends(chars: &[char], s: &str) -> bool {
    chars.len() >= s.len() && chars[chars.len() - s.len()..].iter().copied().eq(s.chars())
}
