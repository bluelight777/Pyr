//! A slot drawn off the screen, frame by frame, to pictures and films: nothing's shown, and it takes as long as it takes, so a film's as smooth as the game's meant to be.
//!
//!   lab film <out.mp4> <wide> <high> <dots a point> <films' folder> <what happens…>
//!   lab stills <folder> <wide> <high> <dots a point> <films' folder> <what happens…>
//!
//! `LAB_ON=candy`: which machine (Zeus, if it isn't said). `LAB_MUTE=1`: it needn't have its sounds yet. `LAB_CLOCK=3600`: as if Pyr had been open for so many seconds (its clock begins there).
//!
//! What happens, one after another, each once the one before it is over:
//!   spin:any | none | win | glad (a win of ten to fifteen times the bet) | chain:<n> | tease | party:<level> [:<seed to look from>]
//!        and on Zeus  bolt | mult:<n> | fit | storm | seat;  on Candy Quake  quake:<n> | times:<n> | strike | mine;  on Mole Money  chest:<kind> | blast | drill | sings | lift;
//!        on Fish & Chips  eats:<n> | ways:<reels> | koi | tide;  on Neon Ronin  duel:<n> | loses | ko | dojo;  on Nine Lives  wakes (kept:8) | tomb;
//!        on Frostbeard  freezes:<n> | four (four frozen) | melts | bridge;
//!        on Last Light  lit (one more) | out (the little flame) | under:<n> (a win, more than so many times over) | wildfire | all (all lit);
//!        on Double Trouble  red | green | blue | purple (she pours that one) | pours:<n> | tease (two cauldrons) | pots:<n>
//!        on The Daily Grind  make:<size> | chain:<n> | triple | pours:<n> | calls | payday | friday | golden | party:<n> (desk:<sixteen digits, row by row>[:<days>] lays the desk)
//!        on Sticky Fingers  grabs:<n> (so many times) | has:<n> | raccoon[:<n>] | soup | dry (soup, with nothing found yet) | tease (two keys) | tears (kept:97) | heist | party:<n>
//!        on High Note  chain:<n> | glass:<n> (so many break) | mood | tease (two roses) | gala | encore (kept:9) | house | highc
//!        on To the Moon  lines:<n> | fuel:<n> | lifts:<n> | red (kept:19) | both (kept:19) | tease (two moons) | moons:<n> | moonlift (a flight, and three moons)
//!        on Fortune of Asgard  ways:<n> (a win, and so many ways through the reels) | strikes:<n> | steps:<n> | rides:<n> (reels) | stone | spare (stones:5,…) | tease (two horns) | horns | bridge (stones:5,5,4 god:2)
//!        on Rock Garden  has:<n> (of a kind) | kinds:<n> (together) | stone:<1-3> (grey, mossy, golden; it's over once it's home) | joins (another comes on the way) | waters | flower (nothing but flowers) | spring (kept:11) | party:<n>
//!        on Ember Dragon  counts:<n> (so many numbers, one after another) | finds:<n> (that number: kept:<n-1>) | nine (kept:<8 or less>) | tease (two bells) | bells | four (bells) | coals (nothing but embers) | party:<n>
//!        on Pyr Sevens  nudge | hold | siren | sevens:<n> (that many on the line) | comes:<n> (so many come: guests:<n>) | everybody (three of them) | phoenix | tease (two sevens) | party (guests:6) | party:<n>
//!   buy[:<which>]    the bonus, paid for
//!   way:<0-2>[:less | :more | :dawn]   how it goes on, once it's asked (and that it comes to less than was paid, or more; on Last Light, that day breaks on its last spin;
//!        on Sticky Fingers  wall (he cleans one out);  on To the Moon  there | lost  for a flight, and  line | full | gold | times5 | nothing  for what floats;  on Rock Garden  flower | suns | most;  on Ember Dragon  nine | two (nines) | none (no number found) | most)
//!   wait:<seconds>   at:<seconds> (go on, whatever's happening, after so long)   rests (once it's all over)   shot:<name> (stills: a picture here)
//!        on Fortune of Asgard's bridge  way:0 takes it, way:<1-3>:holds | breaks  is a shield)
//!   bet:<chips>   kept:<n>   quick   hurry   mouse:<x>,<y>   press (the mouse, there)
//!   guests:<n> (Pyr Sevens: so many are at the table already)
//!   god:<0-2>   stones:<red>,<green>,<blue>   pots:<mini>,<major>,<grand> (Fortune of Asgard: who's called, what's in the shields, and how many spins since each jackpot was taken)
//!   candles:<n> (Last Light: so many are lit already)   jars:<a>,<b>,<c>,<d> (Double Trouble: so much in each)
//!   glass | dark (from here on its spins are played the second way, or not)
//!
//! The sounds go to <out>.txt, each with its time, for the track to be mixed from.

use std::io::Write;
use std::process::{Command, Stdio};

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, pos2, vec2};
use egui_wgpu::wgpu;
use pyr_poker::casino::remaster::Draw;
use pyr_poker::casino::show::{Beats, FIRST, MACHINES, asgard, bluff, candy, double, ember, fish, frost, garden, grind, high, light, lives, mole, moon, ronin, sticky, zeus, Stand};
use pyr_stage::{Film, House, Is, Sound};

/// Numbers from a seed (wyrand).
struct Quick(u64);
impl Draw for Quick {
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_add(0xa076_1d64_78bd_642f);
        let t = (self.0 as u128) * ((self.0 ^ 0xe703_7ed1_a0b4_28db) as u128);
        let v = ((t >> 64) as u64) ^ (t as u64);
        (((v >> 32) * n as u64) >> 32) as u32
    }
}

/// A film as Pyr plays it: H.264, the colours over how much of them there is.
struct H264 {
    units: Vec<Vec<u8>>,
    /// Those that are whole by themselves.
    whole: Vec<usize>,
    dec: openh264::decoder::Decoder,
    next: usize,
    size: [usize; 2],
    made: Option<(u64, Vec<u8>)>,
    want: Option<u64>,
}

impl H264 {
    fn open(path: &str) -> Option<H264> {
        let all = std::fs::read(path).ok()?;
        let mut units: Vec<Vec<u8>> = Vec::new();
        // (One picture is all its units up to the next picture's first.)
        let mut now: Vec<u8> = Vec::new();
        let mut whole = Vec::new();
        for n in openh264::nal_units(&all) {
            let at = if n[2] == 1 { 3 } else { 4 };
            let kind = n[at] & 31;
            now.extend_from_slice(n);
            if kind == 5 {
                whole.push(units.len());
            }
            if kind == 1 || kind == 5 {
                units.push(std::mem::take(&mut now));
            }
        }
        let mut f = H264 { units, whole, dec: openh264::decoder::Decoder::new().ok()?, next: 0, size: [0, 0], made: None, want: None };
        f.make(0);
        Some(f)
    }

    fn make(&mut self, n: u64) {
        use openh264::formats::YUVSource;
        let i = (n % self.units.len() as u64) as usize;
        let near = self.whole[self.whole.partition_point(|k| *k <= i) - 1];
        if i < self.next || near > self.next {
            self.dec = openh264::decoder::Decoder::new().unwrap();
            self.next = near;
        }
        let (from, start) = (self.next, std::time::Instant::now());
        while self.next <= i {
            let last = self.next == i;
            let yuv = self.dec.decode(&self.units[self.next]).ok().flatten();
            self.next += 1;
            let Some(yuv) = yuv.filter(|_| last) else { continue };
            let (w, h) = yuv.dimensions();
            let h2 = h / 2;
            self.size = [w, h2];
            let (sy, su, sv) = yuv.strides();
            let (y, u, v) = (yuv.y(), yuv.u(), yuv.v());
            let mut out = vec![0u8; w * h2 * 4];
            for j in 0..h2 {
                for i in 0..w {
                    // (All of the range, bt709: as it's written.)
                    let l = y[j * sy + i] as f32;
                    let (cb, cr) = (u[j / 2 * su + i / 2] as f32 - 128.0, v[j / 2 * sv + i / 2] as f32 - 128.0);
                    let a = y[(j + h2) * sy + i] as f32;
                    let o = &mut out[(j * w + i) * 4..][..4];
                    o[0] = (l + 1.5748 * cr).clamp(0.0, a) as u8;
                    o[1] = (l - 0.1873 * cb - 0.4681 * cr).clamp(0.0, a) as u8;
                    o[2] = (l + 1.8556 * cb).clamp(0.0, a) as u8;
                    o[3] = a as u8;
                }
            }
            if n < 3 && std::env::var("LAB_DUMP").is_ok() {
                println!("{w}x{h2}, strides {sy} {su}, y {}", y.len());
                image::RgbaImage::from_raw(w as u32, h2 as u32, out.clone()).unwrap().save(format!("dump-{n}.png")).unwrap();
            }
            self.made = Some((n, out));
        }
        if from > 0 && start.elapsed().as_millis() > 40 {
            println!("   the film: from {from} to {i}, {} ms", start.elapsed().as_millis());
        }
    }
}

impl Film for H264 {
    fn size(&self) -> [usize; 2] {
        self.size
    }
    fn pictures(&self) -> u64 {
        self.units.len() as u64
    }
    fn rate(&self) -> f64 {
        60.0
    }
    fn want(&mut self, n: u64) {
        if self.want != Some(n) {
            self.want = Some(n);
            self.make(n);
        }
    }
    fn take(&mut self, show: &mut dyn FnMut(&[u8])) -> Option<u64> {
        let (n, px) = self.made.take()?;
        show(&px);
        Some(n)
    }
}

struct Lab {
    films: String,
    /// Which machine's on: what it plays has to be there.
    on: u8,
    heard: Vec<(f64, String)>,
    now: f64,
}

impl House for Lab {
    fn film(&mut self, name: &'static str) -> Option<Box<dyn Film>> {
        H264::open(&format!("{}/{name}.h264", self.films)).map(|f| Box::new(f) as Box<dyn Film>)
    }
    fn sound(&mut self, s: Sound) {
        assert!(std::env::var("LAB_MUTE").is_ok() || pyr_stage::heard(self.on, s.name, s.cents).is_some(), "there's no {}", s.name);
        self.heard.push((self.now, format!("{} {} {} {}", s.name, s.loud, s.pan, s.cents)));
    }
    fn music(&mut self, name: Option<&'static str>) {
        self.heard.push((self.now, format!("music:{} 1 0 0", name.unwrap_or("none"))));
    }
    fn font(&self, size: f32, bold: bool) -> FontId {
        FontId::new(size, if bold { FontFamily::Name("bold".into()) } else { FontFamily::Proportional })
    }
}

fn fonts(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    let dir = std::env::var("LAB_FONTS").unwrap_or_else(|_| "crates/app/assets/fonts".into());
    let find = |want: &str| std::fs::read_dir(&dir).ok().and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with(want))).and_then(|p| std::fs::read(p).ok());
    for (name, file) in [("inter", "Inter-Regular"), ("bold", "Inter-Bold")] {
        if let Some(b) = find(file).or_else(|| find("Inter")) {
            f.font_data.insert(name.into(), FontData::from_owned(b).into());
        }
    }
    let has = f.font_data.contains_key("inter");
    if has {
        f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "inter".into());
    }
    let mut bold = f.families[&FontFamily::Proportional].clone();
    if has {
        bold.insert(0, "bold".into());
    }
    f.families.insert(FontFamily::Name("bold".into()), bold);
    ctx.set_fonts(f);
}

/// A round of the kind that's asked for, or of what goes on from it, as the lab needs it.
struct Round {
    beats: Beats,
    /// The source of numbers as it was left (what comes after goes on from there), what the bonus hangs on, and what's kept.
    numbers: u64,
    with: u32,
    kept: u64,
    /// Hundredths of the bet.
    paid: u64,
    /// And all of how it stands, where that's more than fits in the rest (To the Moon).
    stand: Option<Stand>,
}

/// `what`: a kind, what that hangs on, and a seed to look from.
fn look_for(on: &str, what: &str, seed: u64, kept: u64, glass: bool, god: u8) -> Round {
    let mut parts = what.split(':');
    let kind = parts.next().unwrap_or("any");
    // (A win they're glad of, that isn't celebrated yet: ten to fifteen times the bet.)
    let (kind, glad) = if kind == "glad" { ("win", true) } else { (kind, false) };
    let n: u32 = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let from: u64 = parts.next().and_then(|x| x.parse().ok()).unwrap_or(seed);
    for s in from..from + 40_000_000 {
        let mut d = Quick(s.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let r = match on {
            "candy" => of_candy(kind, n, kept as u32, &mut d),
            "mole" => of_mole(kind, n, kept, &mut d),
            "fish" => of_fish(kind, n, kept as u32, &mut d),
            "ronin" => of_ronin(kind, n, kept as u32, &mut d),
            "lives" => of_lives(kind, n, kept as u32, &mut d),
            "frost" => of_frost(kind, n, kept, &mut d),
            "light" => of_light(kind, n, kept, glass, &mut d),
            "double" => of_double(kind, n, kept, glass, &mut d),
            "moon" => of_moon(kind, n, kept, glass, &mut d),
            "high" => of_high(kind, n, kept, glass, &mut d),
            "grind" => of_grind(kind, n, kept, glass, &mut d),
            "sticky" => of_sticky(kind, n, kept, glass, &mut d),
            "asgard" => of_asgard(kind, n, kept, god, &mut d),
            "garden" => of_garden(kind, n, kept, glass, &mut d),
            "ember" => of_ember(kind, n, kept, glass, &mut d),
            "bluff" => of_bluff(kind, n, kept, glass, &mut d),
            _ => of_zeus(kind, n, kept as u32, &mut d),
        };
        if let Some(r) = r.filter(|r| !glad || (1_000..1_500).contains(&r.paid)) {
            println!("{what}: seed {s}, pays {:.2} times the bet", r.paid as f64 / 100.0);
            return r;
        }
    }
    panic!("no {what} to be found");
}

fn of_zeus(kind: &str, n: u32, grudge: u32, d: &mut Quick) -> Option<Round> {
    use zeus::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let r = zeus::play(&zeus::RULES, grudge, false, d, &mut tape);
    let bursts = tape.iter().filter(|b| matches!(b, Beat::Burst { .. })).count() as u32;
    let bolts = tape.iter().filter(|b| matches!(b, Beat::Bolts { .. })).count() as u32;
    let mult = tape.iter().find_map(|b| if let Beat::Over { won, mult, .. } = b { (*won > 0).then_some(*mult) } else { None }).unwrap_or(0);
    let fit = tape.iter().any(|b| matches!(b, Beat::Fit { .. }));
    let storm = tape.iter().any(|b| matches!(b, Beat::Storm { .. }));
    let thrones = tape.iter().find_map(|b| if let Beat::Drop { grid } = b { Some(grid.iter().filter(|x| **x == zeus::THRONE).count() as u32) } else { None }).unwrap_or(0);
    let ok = match kind {
        "none" => bursts == 0 && !fit && thrones < 2,
        "win" => bursts == 1 && bolts == 0 && !fit,
        "chain" => bursts == n && !fit && !r.seat,
        "bolt" => bursts <= 2 && bolts == 1 && !fit && !r.seat,
        "mult" => mult >= n && !fit && !r.seat,
        "fit" => fit && !r.seat,
        "storm" => storm && !r.seat,
        "tease" => thrones == 3 && bursts == 0 && !fit,
        "seat" => r.seat && thrones >= 4 && bursts <= 1,
        "party" => pyr_stage::zeus::party_level(r.paid) as u32 == n && !r.seat,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Zeus(tape), numbers: d.0, with: r.thrones, kept: 0, paid: r.paid, stand: None })
}

fn of_candy(kind: &str, n: u32, jar: u32, d: &mut Quick) -> Option<Round> {
    use candy::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let r = candy::play(&candy::RULES, jar, false, d, &mut tape);
    let bursts = tape.iter().filter(|b| matches!(b, Beat::Burst { .. })).count() as u32;
    let quakes = tape.iter().map(|b| if let Beat::Burst { quakes, .. } = b { quakes.len() as u32 } else { 0 }).sum::<u32>();
    let times = tape.iter().flat_map(|b| if let Beat::Burst { wins, .. } = b { wins.iter().map(|w| w.times).collect() } else { Vec::new() }).max().unwrap_or(0);
    let struck = tape.iter().any(|b| matches!(b, Beat::Strike { .. }));
    let machines = tape.iter().find_map(|b| if let Beat::Fresh { grid } = b { Some(grid.iter().filter(|x| **x == candy::MACHINE).count() as u32) } else { None }).unwrap_or(0);
    let shut = r.machines < 3;
    let ok = match kind {
        "none" => bursts == 0 && !struck && machines < 2,
        "win" => bursts == 1 && !struck && shut && quakes == 0,
        "chain" => bursts == n && !struck && shut,
        "quake" => quakes >= n.max(1) && !struck && shut,
        "times" => times >= n && !struck && shut,
        "strike" => struck && shut,
        "tease" => machines == 2 && bursts == 0 && !struck,
        "mine" => machines >= 3 && bursts <= 1,
        "party" => pyr_stage::kit::party_level(r.paid) as u32 == n && shut,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Candy(tape), numbers: d.0, with: r.machines, kept: r.jar as u64, paid: r.paid, stand: None })
}

fn of_mole(kind: &str, n: u32, kept: u64, d: &mut Quick) -> Option<Round> {
    use mole::{Beat, Step};
    let mut tape: Vec<Beat> = Vec::new();
    let r = mole::play(&mole::RULES, kept, false, d, &mut tape);
    let steps: Vec<Step> = tape.iter().flat_map(|b| match b { Beat::Dig { steps } | Beat::Blast { steps, .. } => steps.concat(), Beat::Drill { steps, .. } => steps.clone(), _ => Vec::new() }).collect();
    let best = steps.iter().filter_map(|s| if let Step::Opens { kind, .. } = s { Some(*kind as u32 + 1) } else { None }).max().unwrap_or(0);
    let has = |f: fn(&Beat) -> bool| tape.iter().any(f);
    let up = r.lamps < 3;
    let ok = match kind {
        "none" => r.paid == 0 && r.lamps == 0 && up,
        "win" => best == 0 && r.paid > 0 && up,
        "chest" => best == n + 1 && up,
        "blast" => has(|b| matches!(b, Beat::Blast { .. })) && up,
        "drill" => has(|b| matches!(b, Beat::Drill { .. })) && up,
        "sings" => has(|b| matches!(b, Beat::Sings)) && up,
        "tease" => r.lamps == 2,
        "lift" => !up,
        "party" => pyr_stage::kit::party_level(r.paid) as u32 == n && up,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Mole(tape), numbers: d.0, with: r.lamps, kept: r.kept, paid: r.paid, stand: None })
}

fn of_fish(kind: &str, n: u32, kept: u32, d: &mut Quick) -> Option<Round> {
    use fish::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let r = fish::play(&fish::RULES, kept, false, d, &mut tape);
    let ate = tape.iter().find_map(|b| if let Beat::Eats { fish, .. } = b { Some(fish.count_ones()) } else { None }).unwrap_or(0);
    let reels = tape.iter().find_map(|b| if let Beat::Wins { wins } = b { wins.iter().map(|w| w.reels).max() } else { None }).unwrap_or(0);
    let koi = tape.iter().any(|b| matches!(b, Beat::Stops { worth, .. } if worth.iter().any(|w| *w >= 2_500)));
    let shut = r.parcels < 3;
    let ok = match kind {
        "none" => r.paid == 0 && r.parcels < 2,
        "win" => reels > 0 && ate == 0 && shut,
        "ways" => reels == n && ate == 0 && shut,
        "eats" => ate >= n.max(1) && shut,
        "koi" => koi && shut,
        "tease" => r.parcels == 2 && r.paid == 0,
        "tide" => !shut,
        "party" => pyr_stage::kit::party_level(r.paid) as u32 == n && shut,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Fish(tape), numbers: d.0, with: r.parcels, kept: r.eaten as u64, paid: r.paid, stand: None })
}

fn of_ronin(kind: &str, n: u32, kept: u32, d: &mut Quick) -> Option<Round> {
    use ronin::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let r = ronin::play(&ronin::RULES, kept, false, d, &mut tape);
    let duels: Vec<(bool, u32)> = tape.iter().filter_map(|b| if let Beat::Duel { wins, now, .. } = b { Some((*wins, *now)) } else { None }).collect();
    let shut = r.gates < 3;
    let ok = match kind {
        "none" => r.paid == 0 && r.gates < 2,
        "win" => r.paid > 0 && duels.is_empty() && shut,
        "duel" => duels.len() as u32 == n.max(1) && duels.iter().all(|d| d.0) && shut,
        "loses" => duels.len() == 1 && !duels[0].0 && shut,
        "ko" => duels.iter().any(|d| d.0 && d.1 >= 25) && shut,
        "tease" => r.gates == 2 && r.paid == 0,
        "dojo" => !shut,
        "party" => pyr_stage::kit::party_level(r.paid) as u32 == n && shut,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Ronin(tape), numbers: d.0, with: r.gates, kept: r.run as u64, paid: r.paid, stand: None })
}

fn of_lives(kind: &str, n: u32, kept: u32, d: &mut Quick) -> Option<Round> {
    use lives::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let r = lives::play(&lives::RULES, kept, false, d, &mut tape);
    let wakes = tape.iter().any(|b| matches!(b, Beat::Wakes { .. }));
    let shut = r.books < 3;
    let ok = match kind {
        "none" => r.paid == 0 && r.books < 2,
        "win" => r.paid > 0 && !wakes && shut,
        "wakes" => wakes && shut,
        "tease" => r.books == 2 && r.paid == 0,
        "tomb" => !shut,
        "party" => pyr_stage::kit::party_level(r.paid) as u32 == n && shut,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Lives(tape), numbers: d.0, with: r.books, kept: r.gone as u64, paid: r.paid, stand: None })
}

fn of_frost(kind: &str, n: u32, kept: u64, d: &mut Quick) -> Option<Round> {
    use frost::Beat;
    // (Only what's kept has anything frozen in it: a few spins before it, then, so that there's something.)
    let mut kept = kept;
    let warm = match kind {
        "four" | "bridge" | "melts" => 60,
        _ => 0,
    };
    for _ in 0..warm {
        kept = frost::play(&frost::RULES, kept, false, d, &mut pyr_poker::casino::show::Silent).kept;
    }
    let mut tape: Vec<Beat> = Vec::new();
    let r = frost::play(&frost::RULES, kept, false, d, &mut tape);
    let lands = tape.iter().map(|b| if let Beat::Freezes { reels, .. } = b { reels.count_ones() } else { 0 }).sum::<u32>();
    let melts = tape.iter().any(|b| matches!(b, Beat::Over { melts, .. } if *melts != 0));
    let left = frost::unpack(r.kept).unwrap_or_default().iter().filter(|i| i.size > 0).count();
    let ok = match kind {
        "none" => r.paid == 0 && lands == 0,
        "win" => r.paid > 0 && !r.bridge,
        "freezes" => lands == n.max(1) && !r.bridge,
        "four" => left == 4,
        "melts" => melts && !r.bridge,
        "bridge" => r.bridge,
        "party" => pyr_stage::kit::party_level(r.paid) as u32 == n && !r.bridge,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Frost(tape), numbers: d.0, with: 1, kept: r.kept, paid: r.paid, stand: None })
}

fn of_light(kind: &str, n: u32, kept: u64, glass: bool, d: &mut Quick) -> Option<Round> {
    use light::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let r = light::play(&light::RULES, kept, glass, d, &mut tape);
    let bursts = tape.iter().filter(|b| matches!(b, Beat::Burst { .. })).count() as u32;
    let times = tape.iter().flat_map(|b| if let Beat::Burst { wins, .. } = b { wins.iter().map(|w| w.times).collect() } else { Vec::new() }).max().unwrap_or(0);
    let ran = tape.iter().any(|b| matches!(b, Beat::Lit { out: true, .. }));
    let one = tape.iter().any(|b| matches!(b, Beat::Lit { out: false, .. }));
    let wild = tape.iter().any(|b| matches!(b, Beat::Wildfire { .. }));
    let ok = match kind {
        "none" => r.paid == 0 && !ran && !wild && !r.night,
        "win" => bursts == 1 && !wild && !r.night,
        "chain" => bursts == n && !wild && !r.night,
        "lit" => one && !wild && !r.night,
        "out" => ran && !wild && !r.night,
        "under" => times > n && !wild && !r.night,
        "wildfire" => wild,
        "all" => r.night,
        "party" => pyr_stage::kit::party_level(r.paid) as u32 == n && !r.night,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Light(tape), numbers: d.0, with: 0, kept: light::pack(&r.lights), paid: r.paid, stand: None })
}

fn of_double(kind: &str, n: u32, kept: u64, pinch: bool, d: &mut Quick) -> Option<Round> {
    use double::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let r = double::play(&double::RULES, kept, pinch, d, &mut tape);
    let bursts = tape.iter().filter(|b| matches!(b, Beat::Burst { .. })).count() as u32;
    let poured: Vec<u8> = tape.iter().filter_map(|b| if let Beat::Pour { potion, .. } = b { Some(*potion) } else { None }).collect();
    let pours = |j: usize| poured.first() == Some(&(j as u8)) && poured.len() == 1 && r.pots < 2;
    let ok = match kind {
        "none" => bursts == 0 && r.pots == 0,
        "win" => bursts == 1 && poured.is_empty() && r.pots < 2,
        "chain" => bursts == n && poured.is_empty() && r.pots < 2,
        "red" => pours(double::RED),
        "green" => pours(double::GREEN),
        "blue" => pours(double::BLUE),
        "purple" => pours(double::PURPLE),
        "pours" => poured.len() as u32 == n && r.pots < 3,
        "tease" => matches!(&tape[0], Beat::Fresh { grid } if grid[..9].iter().filter(|s| **s == double::POT).count() == 2) && r.pots == 2,
        "pots" => r.pots == n.max(3),
        "party" => pyr_stage::kit::party_level(r.paid) as u32 == n && r.pots < 3,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Double(tape), numbers: d.0, with: 0, kept: double::pack(&r.jars), paid: r.paid, stand: None })
}

fn of_moon(kind: &str, n: u32, kept: u64, boosters: bool, d: &mut Quick) -> Option<Round> {
    use moon::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let s = moon::starts(&moon::RULES, usize::from(boosters), kept, d, &mut tape);
    let lines = tape.iter().map(|b| if let Beat::Wins { wins, .. } = b { wins.len() as u32 } else { 0 }).sum::<u32>();
    let fuel = tape.iter().map(|b| if let Beat::Fuel { at, .. } = b { at.count_ones() } else { 0 }).sum::<u32>();
    let lifts = tape.iter().map(|b| if let Beat::Lifts { at, .. } = b { at.count_ones() } else { 0 }).sum::<u32>();
    let red = tape.iter().any(|b| matches!(b, Beat::Red { .. }));
    let grid = tape.iter().find_map(|b| if let Beat::Reels { grid } = b { Some(*grid) } else { None })?;
    let moons = grid.iter().filter(|x| **x == moon::MOON).count() as u32;
    let rockets = grid.iter().filter(|x| **x == moon::ROCKET).count() as u32;
    let flies = red || lifts > 0;
    let ok = match kind {
        "none" => lines == 0 && rockets == 0 && moons < 2,
        "win" => (1..=2).contains(&lines) && rockets == 0 && moons < 2,
        "lines" => lines >= n && rockets == 0 && moons < 2,
        "fuel" => fuel >= n.max(1) && !flies && moons < 2,
        "lifts" => lifts == n.max(1) && !red && moons < 3,
        "red" => red && lifts == 0 && moons < 3,
        "both" => red && lifts > 0 && moons < 3,
        "tease" => moons == 2 && lines == 0 && grid[..3 * moon::ROWS].iter().filter(|x| **x == moon::MOON).count() == 2,
        "moons" => moons == n.max(3) && !flies,
        "moonlift" => moons >= 3 && flies,
        "party" => pyr_stage::kit::party_level(s.paid) as u32 == n && !flies && moons < 3,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Moon(tape), numbers: d.0, with: s.with, kept: s.kept, paid: s.paid, stand: Some(s) })
}

fn of_high(kind: &str, n: u32, kept: u64, front: bool, d: &mut Quick) -> Option<Round> {
    use high::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let s = high::starts(&high::RULES, usize::from(front), kept, d, &mut tape);
    let wins = tape.iter().filter(|b| matches!(b, Beat::Wins { .. })).count() as u32;
    let glasses = tape.iter().map(|b| if let Beat::Breaks { at, .. } = b { at.count_ones() } else { 0 }).sum::<u32>();
    let has = |f: &dyn Fn(&Beat) -> bool| tape.iter().any(f);
    let (mood, encore, gala) = (has(&|b| matches!(b, Beat::Mood { .. })), has(&|b| matches!(b, Beat::Encore { .. })), has(&|b| matches!(b, Beat::Gala { .. })));
    let (grid, open) = tape.iter().find_map(|b| if let Beat::Reels { grid, open } = b { Some((*grid, *open)) } else { None })?;
    let roses = |reels: usize| grid[..reels * high::ROWS].iter().filter(|x| **x == high::ROSE).count();
    let house = open.iter().all(|h| *h as usize == high::ROWS);
    let highc = has(&|b| matches!(b, Beat::Climbs { note, .. } if *note >= high::HIGH_C));
    let plain = !encore && !gala && !mood;
    let ok = match kind {
        "none" => wins == 0 && glasses == 0 && plain && roses(6) < 2 && !house,
        "win" => wins == 1 && glasses == 0 && plain && roses(6) < 2 && !house,
        "chain" => wins == n && glasses == 0 && plain && roses(6) < 2 && !house,
        "glass" => glasses == n.max(1) && plain && roses(6) < 2 && !house,
        "mood" => mood && !encore && !gala,
        "tease" => plain && wins == 0 && roses(5) == 2 && roses(3) == 2 && roses(6) == 2,
        "gala" => gala && !encore && wins == n,
        "encore" => encore && !gala && wins >= n,
        "house" => house && plain && wins >= n,
        "highc" => highc && plain,
        "party" => pyr_stage::kit::party_level(s.paid) as u32 == n && !encore && !gala,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::High(tape), numbers: d.0, with: s.with, kept: s.kept, paid: s.paid, stand: Some(s) })
}

fn of_grind(kind: &str, n: u32, kept: u64, twice: bool, d: &mut Quick) -> Option<Round> {
    use grind::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let s = grind::starts(&grind::RULES, usize::from(twice), kept, d, &mut tape);
    let makes: Vec<(u32, u32)> = tape.iter().filter_map(|b| if let Beat::Makes { at, size, .. } = b { Some((at.count_ones(), *size as u32)) } else { None }).collect();
    let pours = tape.iter().find_map(|b| if let Beat::Pours { at, .. } = b { Some(at.count_ones()) } else { None });
    let has = |f: &dyn Fn(&Beat) -> bool| tape.iter().any(f);
    let (calls, payday, golden) = (has(&|b| matches!(b, Beat::Calls { .. })), has(&|b| matches!(b, Beat::Payday { .. })), has(&|b| matches!(b, Beat::Golden { .. })));
    let ok = match kind {
        "none" => makes.is_empty() && pours.is_none() && !payday,
        "win" => makes.len() == 1 && makes[0].1 > 2 && pours.is_none() && !calls && !payday,
        "make" => makes.iter().any(|m| m.1 == n) && !payday && !calls,
        "chain" => makes.len() as u32 >= n && !calls && !payday,
        "triple" => makes.iter().any(|m| m.0 > 2 && m.1 >= n) && !calls && !payday,
        "pours" => pours.is_some_and(|k| k >= n) && !calls && !payday,
        "calls" => calls && makes.len() as u32 >= n && !payday,
        "payday" => payday && s.asks == 0,
        "friday" => s.asks > 0,
        "golden" => golden && !payday,
        "party" => pyr_stage::kit::party_level(s.paid) as u32 == n && s.asks == 0,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Grind(tape), numbers: d.0, with: s.with, kept: s.kept, paid: s.paid, stand: Some(s) })
}

fn of_sticky(kind: &str, n: u32, kept: u64, soup: bool, d: &mut Quick) -> Option<Round> {
    use sticky::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let s = sticky::starts(&sticky::RULES, usize::from(soup), kept, d, &mut tape);
    let first = tape.iter().find_map(|b| if let Beat::Opens { boxes, .. } = b { Some(*boxes) } else { None })?;
    let (mut grabs, mut soups, mut has, mut times, mut tears, mut dry, mut keys) = (0u32, 0u32, 0u32, 1u32, false, false, 0usize);
    for b in &tape {
        match b {
            Beat::Grabs { .. } => grabs += 1,
            Beat::Soup { .. } => (soups, dry) = (soups + 1, dry || grabs == 0),
            Beat::Pays { n, times: t, .. } => (has, times) = (has.max(*n), times.max(*t)),
            Beat::Tears { .. } => tears = true,
            Beat::Opens { boxes, .. } => keys = boxes.iter().filter(|x| **x == sticky::KEY).count(),
            _ => {}
        }
    }
    let plain = !tears && s.asks == 0;
    let ok = match kind {
        "none" => s.paid == 0 && soups == 0 && keys < 2,
        "win" => grabs == 1 && soups == 0 && times == 1 && keys < 2 && plain,
        "grabs" => grabs >= n && soups == 0 && plain,
        "has" => has >= n && plain,
        "raccoon" => times > n.max(1) && grabs > 1 && plain,
        "soup" => soups > 0 && !dry && grabs > 1 && plain,
        "dry" => dry && grabs > 0 && plain,
        "tease" => keys == 2 && plain && grabs == 0 && first[..3 * sticky::ROWS].iter().filter(|x| **x == sticky::KEY).count() == 2,
        "tears" => tears && s.asks == 0 && has >= n,
        "heist" => s.asks > 0 && !tears,
        "party" => pyr_stage::kit::party_level(s.paid) as u32 == n && plain,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Sticky(tape), numbers: d.0, with: s.with, kept: s.kept, paid: s.paid, stand: Some(s) })
}

fn of_asgard(kind: &str, n: u32, kept: u64, god: u8, d: &mut Quick) -> Option<Round> {
    use asgard::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let s = asgard::starts(&asgard::RULES, god as usize, kept, d, &mut tape);
    let (mut ways, mut strikes, mut steps, mut rides, mut won, mut horns, mut stone, mut spare) = (0u32, 0u32, 0u32, 0u32, false, 0u32, false, false);
    for b in &tape {
        match b {
            Beat::Steps { reels } => steps = *reels as u32,
            Beat::Reels { grid, of, .. } => (ways, horns) = (asgard::ways(of), asgard::places(grid, |x| x == asgard::HORN).count_ones()),
            Beat::Rides { places, .. } => rides = *places as u32 / asgard::ROWS as u32,
            Beat::Wins { .. } => won = true,
            Beat::Strikes { .. } => strikes += 1,
            Beat::Stone { spare: x, .. } => (stone, spare) = (*x == 0, *x > 0),
            _ => {}
        }
    }
    let plain = s.asks == 0;
    let ok = match kind {
        "none" => s.paid == 0 && horns < 2 && !stone && steps == 0 && rides == 0,
        "win" => won && strikes == 0 && steps == 0 && rides == 0 && !stone && !spare && plain,
        "ways" => won && ways >= n && plain,
        "strikes" => strikes >= n.max(1) && plain,
        "steps" => steps >= n.max(2) && won && plain,
        "rides" => rides >= n.max(1) && won && plain,
        "stone" => stone && plain,
        "spare" => spare && plain,
        "tease" => horns == 2 && tape.iter().any(|b| matches!(b, Beat::Reels { grid, .. } if grid[..4 * asgard::ROWS].iter().filter(|x| **x == asgard::HORN).count() == 2)) && plain,
        "horns" => horns >= n.max(3),
        "bridge" => tape.iter().any(|b| matches!(b, Beat::Bridge)),
        "party" => pyr_stage::kit::party_level(s.paid) as u32 == n && plain,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Asgard(tape), numbers: d.0, with: s.with, kept: s.kept, paid: s.paid, stand: Some(s) })
}

/// What's meant by a word for how a flight goes on, or for what floats.
fn of_garden(kind: &str, n: u32, kept: u64, rain: bool, d: &mut Quick) -> Option<Round> {
    use garden::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let s = garden::starts(&garden::RULES, usize::from(rain), kept, d, &mut tape);
    let (mut first, mut came, mut waters, mut won, mut has, mut kinds, mut flower) = (None, 0u32, false, 0u32, 0u32, 0u32, false);
    for b in &tape {
        match b {
            Beat::Reels { stones, .. } => {
                let there = stones.iter().filter(|x| **x != 0).count() as u32;
                first = first.or(Some(stones.iter().copied().max().unwrap_or(0)));
                came = came.max(there);
            }
            Beat::Waters { .. } => waters = true,
            Beat::Wins { wins, .. } => {
                won += 1;
                kinds = kinds.max(wins.len() as u32);
                has = has.max(wins.iter().map(|w| w.n).max().unwrap_or(0));
                flower |= wins.iter().any(|w| w.kind == garden::DAISY);
            }
            _ => {}
        }
    }
    let (stone, plain) = (first.unwrap_or(0) as u32, s.asks == 0);
    let ok = match kind {
        "none" => s.paid == 0 && stone == 0,
        "win" => won == 1 && kinds == 1 && stone == 0 && !waters,
        "has" => has >= n && stone == 0 && plain,
        "kinds" => kinds >= n && stone == 0 && plain,
        "stone" => stone == n.max(1) && came == 1 && won >= 2 && plain,
        "joins" => came >= 2 && plain,
        "waters" => waters && plain,
        "flower" => flower && plain,
        "spring" => s.asks > 0,
        "party" => pyr_stage::kit::party_level(s.paid) as u32 == n && plain,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Garden(tape), numbers: d.0, with: s.with, kept: s.kept, paid: s.paid, stand: Some(s) })
}

fn of_ember(kind: &str, n: u32, kept: u64, laid: bool, d: &mut Quick) -> Option<Round> {
    use ember::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let s = ember::starts(&ember::RULES, usize::from(laid), kept, d, &mut tape);
    let (mut found, mut won, mut bells, mut more) = (Vec::new(), 0u32, 0u32, 0u32);
    for b in &tape {
        match b {
            Beat::Reels { grid } => bells = bells.max(grid.iter().filter(|k| **k == ember::BELL).count() as u32),
            Beat::Counts { n, .. } => found.push(*n as u32),
            Beat::Wins { .. } => won += 1,
            Beat::Bells { more: m, .. } => more = *m,
            _ => {}
        }
    }
    let coals = tape.iter().any(|b| matches!(b, Beat::Wins { wins, .. } if wins.iter().any(|w| w.kind == ember::EMBER)));
    let plain = s.asks == 0;
    let ok = match kind {
        "none" => s.paid == 0 && found.is_empty() && bells < 2,
        "win" => won == 1 && found.is_empty() && bells < 2,
        "counts" => found.len() as u32 >= n.max(1) && plain && bells < 2,
        "finds" => found.contains(&n) && plain && bells < 2,
        "nine" => found.contains(&9) && plain,
        "tease" => bells == 2 && found.is_empty(),
        "bells" => !plain && found.is_empty(),
        "four" => !plain && more > 0,
        "coals" => coals && plain,
        "party" => pyr_stage::kit::party_level(s.paid) as u32 == n && plain,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Ember(tape), numbers: d.0, with: s.with, kept: s.kept, paid: s.paid, stand: Some(s) })
}

fn of_bluff(kind: &str, n: u32, kept: u64, plus: bool, d: &mut Quick) -> Option<Round> {
    use bluff::Beat;
    let mut tape: Vec<Beat> = Vec::new();
    let s = bluff::starts(&bluff::RULES, usize::from(plus), kept, d, &mut tape);
    let count = |f: fn(&Beat) -> bool| tape.iter().filter(|b| f(b)).count() as u32;
    let (nudged, held, caught, won, came) = (
        count(|b| matches!(b, Beat::Nudge { .. })),
        count(|b| matches!(b, Beat::Hold { .. })),
        count(|b| matches!(b, Beat::Bluff { .. })),
        count(|b| matches!(b, Beat::Pays { .. })),
        count(|b| matches!(b, Beat::Comes { .. })),
    );
    let first = tape.iter().find_map(|b| if let Beat::Reels { stops } = b { Some(bluff::on_line(*stops)) } else { None })?;
    let sevens = first.iter().filter(|k| **k == bluff::SEVEN).count() as u32;
    let (as_it_is, plain) = (nudged + held + caught == 0, s.asks == 0);
    let ok = match kind {
        "none" => as_it_is && won == 0 && came == 0,
        "win" => as_it_is && won == 1 && came == 0 && plain,
        "nudge" => nudged > 0 && came == 0,
        "hold" => held >= n.max(1) && nudged + caught == 0 && came == 0,
        "siren" => caught > 0 && plain,
        "sevens" => sevens == n && as_it_is && plain,
        "tease" => first[0] == bluff::SEVEN && first[1] == bluff::SEVEN && first[2] != bluff::SEVEN && plain,
        "comes" => came == n && plain,
        "everybody" => sevens == 3,
        "phoenix" => s.tale == 1,
        "party" if n == 0 => !plain && sevens < 3,
        "party" => pyr_stage::kit::party_level(s.paid) as u32 == n && plain,
        _ => true,
    };
    ok.then(|| Round { beats: Beats::Bluff(tape), numbers: d.0, with: s.with, kept: s.kept, paid: s.paid, stand: Some(s) })
}

fn moon_goes(what: &str, tape: &[moon::Beat]) -> bool {
    use moon::Beat;
    let has = |f: fn(&Beat) -> bool| tape.iter().any(f);
    match what {
        "there" => has(|b| matches!(b, Beat::There { .. })),
        "lost" => has(|b| matches!(b, Beat::Lost { .. })),
        "line" => has(|b| matches!(b, Beat::InLine { .. })),
        "full" => has(|b| matches!(b, Beat::Full { .. })),
        "gold" => has(|b| matches!(b, Beat::Drift { sky, .. } if sky.iter().any(|x| x.what == moon::GOLD))),
        "times5" => has(|b| matches!(b, Beat::Comet { times, .. } if *times >= 5)),
        "nothing" => !has(|b| matches!(b, Beat::Drift { came, .. } if *came != 0)),
        _ => true,
    }
}

/// The bonus, paid for: as it asks.
fn bought(on: &str, which: usize) -> (Beats, u32, u64) {
    let with = [3, 99][which.min(1)];
    if on == "mole" {
        return (Beats::Mole(vec![mole::Beat::Lift { times: mole::begins(with) }]), with, mole::PLAYS[2 + which.min(1)].price);
    }
    if on == "ronin" {
        return (Beats::Ronin(vec![ronin::Beat::Dojo { stand: ronin::begins(with) }]), with, ronin::PLAYS[2 + which.min(1)].price);
    }
    if on == "frost" {
        return (Beats::Frost(vec![frost::Beat::Night { frozen: frost::begins(with) }]), with, frost::PLAYS[2 + which.min(1)].price);
    }
    if on == "grind" {
        return (Beats::Grind(vec![grind::Beat::Friday { hot: which > 0 }]), which.min(1) as u32, grind::PLAYS[2 + which.min(1)].price);
    }
    if on == "light" {
        return (Beats::Light(vec![light::Beat::Bought { hot: which > 0 }]), 1 + which.min(1) as u32, light::PLAYS[2 + which.min(1)].price);
    }
    if on == "double" {
        return (Beats::Double(vec![double::Beat::Midnight { boiling: which > 0 }]), which.min(1) as u32, double::PLAYS[2 + which.min(1)].price);
    }
    if on == "lives" {
        return (Beats::Lives(vec![lives::Beat::Tomb { chosen: lives::begins(with) }]), with, lives::PLAYS[2 + which.min(1)].price);
    }
    if on == "fish" {
        return (Beats::Fish(vec![fish::Beat::Tide { times: fish::TIDE[fish::begins(with)] }]), with, fish::PLAYS[2 + which.min(1)].price);
    }
    if on == "candy" {
        return (Beats::Candy(vec![candy::Beat::Mine { hot: candy::tiles_hot(&candy::RULES, with) }]), with, candy::PLAYS[2 + which.min(1)].price);
    }
    (Beats::Zeus(vec![zeus::Beat::Seat { piles: zeus::piles(&zeus::RULES, 4) }]), 4, 5_000)
}

/// How it goes on, `way`, from what it's paid before: its beats, and what it's paid with that.
fn goes_on(on: &str, way: usize, with: u32, kept: u64, paid: u64, d: &mut Quick) -> (Beats, u64) {
    if on == "high" {
        let mut tape = Vec::new();
        let s = high::goes_on(&high::RULES, Stand { paid, with, kept, asks: 3, ..Default::default() }, way as u8, d, &mut tape);
        return (Beats::High(tape), s.paid);
    }
    if on == "garden" {
        let mut tape = Vec::new();
        let s = garden::goes_on(&garden::RULES, Stand { paid, with, kept, asks: 3, ..Default::default() }, way as u8, d, &mut tape);
        return (Beats::Garden(tape), s.paid);
    }
    if on == "ember" {
        let mut tape = Vec::new();
        let s = ember::goes_on(&ember::RULES, Stand { paid, with, kept, asks: 3, ..Default::default() }, way as u8, d, &mut tape);
        return (Beats::Ember(tape), s.paid);
    }
    if on == "bluff" {
        let mut tape = Vec::new();
        let s = bluff::goes_on(&bluff::RULES, Stand { paid, with, kept, asks: 3, ..Default::default() }, way as u8, d, &mut tape);
        return (Beats::Bluff(tape), s.paid);
    }
    if on == "sticky" {
        let mut tape = Vec::new();
        let s = sticky::goes_on(&sticky::RULES, Stand { paid, with, kept, asks: 3, ..Default::default() }, way as u8, d, &mut tape);
        return (Beats::Sticky(tape), s.paid);
    }
    if on == "grind" {
        let mut tape = Vec::new();
        let s = grind::goes_on(&grind::RULES, Stand { paid, with, kept, asks: 3, ..Default::default() }, way as u8, d, &mut tape);
        return (Beats::Grind(tape), s.paid);
    }
    if on == "light" {
        let mut tape = Vec::new();
        let lights = if with == 0 { std::array::from_fn(|i| (kept >> (2 * i) & 3) as u8) } else { light::bought(&light::RULES, with == 2, d) };
        let paid = light::inside(&light::RULES, way, &lights, with, paid, d, &mut tape);
        return (Beats::Light(tape), paid);
    }
    if on == "double" {
        let mut tape = Vec::new();
        let paid = double::midnight(&double::RULES, way, with == 1, paid, d, &mut tape);
        return (Beats::Double(tape), paid);
    }
    if on == "mole" {
        let mut tape = Vec::new();
        let paid = mole::down(&mole::RULES, way, with, paid, d, &mut tape);
        return (Beats::Mole(tape), paid);
    }
    if on == "ronin" {
        let mut tape = Vec::new();
        let paid = ronin::inside(&ronin::RULES, way, with, paid, d, &mut tape);
        return (Beats::Ronin(tape), paid);
    }
    if on == "frost" {
        let mut tape = Vec::new();
        let paid = frost::inside(&frost::RULES, way, with, paid, d, &mut tape);
        return (Beats::Frost(tape), paid);
    }
    if on == "lives" {
        let mut tape = Vec::new();
        let paid = lives::inside(&lives::RULES, way, with, paid, d, &mut tape);
        return (Beats::Lives(tape), paid);
    }
    if on == "fish" {
        let mut tape = Vec::new();
        let paid = fish::out(&fish::RULES, way, with, paid, d, &mut tape);
        return (Beats::Fish(tape), paid);
    }
    if on == "candy" {
        let mut tape = Vec::new();
        let paid = candy::down(&candy::RULES, way, with, paid, d, &mut tape);
        return (Beats::Candy(tape), paid);
    }
    let mut tape = Vec::new();
    let paid = zeus::sit(&zeus::RULES, way, with, paid, d, &mut tape);
    (Beats::Zeus(tape), paid)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (mode, out, films) = (a[0].as_str(), a[1].clone(), a[5].clone());
    let (w, h, dots): (u32, u32, f32) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let mut todo: std::collections::VecDeque<String> = a[6..].iter().cloned().collect();

    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let card = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("a graphics card");
    println!("{} ({:?})", card.get_info().name, card.get_info().backend);
    let limits = wgpu::Limits { max_texture_dimension_2d: 8192, ..Default::default() };
    let (device, queue) = pollster::block_on(card.request_device(&wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() })).expect("a device");
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let mut renderer = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let row = (w * 4).next_multiple_of(256);
    let back = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });

    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(dots);
    fonts(&ctx);
    let on = std::env::var("LAB_ON").unwrap_or_else(|_| "zeus".into());
    let which = MACHINES.iter().position(|m| m.id == on).expect("such a machine") as u8;
    let mut lab = Lab { films, on: FIRST + which, heard: Vec::new(), now: 0.0 };
    let mut game = pyr_stage::open(FIRST + which).expect("its stage");
    let (mut bet, mut kept, mut quick, mut glass) = (100u64, 0u64, false, false);
    let mut pipe = (mode == "film").then(|| {
        Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "bgra", "-s", &format!("{w}x{h}"), "-r", "60", "-i", "-", "-vf", "scale=out_color_matrix=bt709:flags=accurate_rnd+full_chroma_int,format=yuv420p", "-c:v", "libx264", "-preset", "medium", "-crf", "17", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-movflags", "+faststart", &out])
            .stdin(Stdio::piped())
            .spawn()
            .expect("ffmpeg")
    });
    let (mut t, mut frame) = (0.0f64, 0u64);
    let mut began = false;
    let mut hold_until = 0.0f64;
    let mut after: Option<f64> = None;
    let mut numbers = 0u64;
    let mut seed = 1u64;
    let mut with = 4;
    let mut price = 0u64;
    let mut stand: Option<Stand> = None;
    let mut mouse = Pos2::new(-100.0, -100.0);
    // (Fortune of Asgard: who's called; how many spins since each jackpot was taken, and which is about to be; and the mouse's button.)
    let (mut god, mut pots, mut taken, mut button) = (0u8, [0u64; 3], None::<usize>, 0u8);
    let mut slowest = 0.0f64;
    let clock: f64 = std::env::var("LAB_CLOCK").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let mut shot: Option<String> = None;
    let mut over_at: Option<f64> = None;
    loop {
        lab.now = t;
        if began {
            // What's next, once what was before it is over.
            while t >= hold_until && shot.is_none() {
                let Some(cmd) = todo.front().cloned() else { break };
                let (c, rest) = cmd.split_once(':').unwrap_or((cmd.as_str(), ""));
                let free = game.is() == Is::Still || after.is_some_and(|x| t >= x);
                match c {
                    "bet" => bet = rest.parse().unwrap(),
                    "kept" => kept = rest.parse().unwrap(),
                    "desk" => {
                        // (Row by row, as it's seen.)
                        let (cups, days) = rest.split_once(':').unwrap_or((rest, "0"));
                        let rows: Vec<u8> = cups.bytes().map(|b| b - b'0').collect();
                        let desk = std::array::from_fn(|i| rows[i % grind::SIDE * grind::SIDE + i / grind::SIDE]);
                        kept = grind::pack(&desk, days.parse().unwrap());
                    }
                    "candles" => {
                        // (Which, and how high: always the same.)
                        let mut all: Vec<u64> = (0..light::CELLS as u64).collect();
                        all.sort_by_key(|i| (i + 3).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40);
                        let mut l = [0u8; light::CELLS];
                        for (n, i) in all.into_iter().take(rest.parse().unwrap()).enumerate() {
                            l[i as usize] = [1, 2, 1, 3, 1, 2, 2, 1, 3][n % 9];
                        }
                        kept = light::pack(&l);
                    }
                    "jars" => {
                        let n: Vec<u32> = rest.split(',').map(|x| x.parse().unwrap()).collect();
                        kept = double::pack(&std::array::from_fn(|i| n[i]));
                    }
                    "god" => god = rest.parse().unwrap(),
                    "stones" => {
                        let n: Vec<u8> = rest.split(',').map(|x| x.parse().unwrap()).collect();
                        kept = asgard::pack(std::array::from_fn(|i| n[i]));
                    }
                    "pots" => {
                        let n: Vec<u64> = rest.split(',').map(|x| x.parse().unwrap()).collect();
                        pots = std::array::from_fn(|i| n[i]);
                    }
                    "guests" => {
                        // (Whoever they are, from the first seat on.)
                        let n: usize = rest.parse().unwrap();
                        kept = bluff::pack(std::array::from_fn(|i| if i < n { 1 + (i * 2 + n) as u8 % bluff::GUESTS[i] } else { 0 }));
                    }
                    "press" => button = 2,
                    "glass" => glass = true,
                    "dark" => glass = false,
                    "quick" => quick = true,
                    "slow" => quick = false,
                    "hurry" => game.hurries(),
                    "mouse" => {
                        let (x, y) = rest.split_once(',').unwrap();
                        mouse = pos2(x.parse().unwrap(), y.parse().unwrap());
                    }
                    "wait" => hold_until = t + rest.parse::<f64>().unwrap(),
                    // (Once it's all over: whatever's next from then on.)
                    "rests" if game.is() == Is::Still => after = Some(t),
                    "at" => {
                        // (Whatever's going on.)
                        after = Some(t);
                        hold_until = t + rest.parse::<f64>().unwrap();
                    }
                    "shot" => shot = Some(rest.into()),
                    "spin" if free => {
                        let r = look_for(&on, rest, seed, kept, glass, god);
                        game.sets(bet, kept, if on == "asgard" { god } else { u8::from(glass) }, quick);
                        pots = pots.map(|n| n + 1);
                        (numbers, seed, with, kept, stand) = (r.numbers, seed + 1_000_003, r.with, r.kept, r.stand);
                        game.spins(&mut lab);
                        game.comes(r.beats);
                        after = None;
                    }
                    "buy" if free && on == "moon" => {
                        let which = 2 + rest.parse().unwrap_or(0usize).min(2);
                        let mut tape = Vec::new();
                        let s = moon::starts(&moon::RULES, which, kept, &mut Quick(seed), &mut tape);
                        (seed, price, stand) = (seed + 1_000_003, moon::PLAYS[which].price, Some(s));
                        numbers = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                        game.sets(bet, kept, u8::from(glass), quick);
                        game.buys(price, &mut lab);
                        game.comes(Beats::Moon(tape));
                        after = None;
                    }
                    "buy" if free && on == "high" => {
                        // (An encore's all of it; the Galas ask.)
                        let which = 2 + rest.parse().unwrap_or(0usize).min(2);
                        let mut tape = Vec::new();
                        let s = high::starts(&high::RULES, which, kept, &mut Quick(seed), &mut tape);
                        (seed, price, with) = (seed + 1_000_003, high::PLAYS[which].price, s.with);
                        numbers = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                        game.sets(bet, kept, u8::from(glass), quick);
                        game.buys(price, &mut lab);
                        game.comes(Beats::High(tape));
                        after = None;
                    }
                    "buy" if free && on == "sticky" => {
                        // (A full sack's all of it; the heists ask.)
                        let which = 2 + rest.parse().unwrap_or(0usize).min(2);
                        let mut tape = Vec::new();
                        let s = sticky::starts(&sticky::RULES, which, kept, &mut Quick(seed), &mut tape);
                        (seed, price, with) = (seed + 1_000_003, sticky::PLAYS[which].price, s.with);
                        numbers = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                        game.sets(bet, kept, u8::from(glass), quick);
                        game.buys(price, &mut lab);
                        game.comes(Beats::Sticky(tape));
                        after = None;
                    }
                    "buy" if free && on == "garden" => {
                        // (A stone that's woken is all of it; spring asks.)
                        let which = 2 + rest.parse().unwrap_or(0usize).min(2);
                        let mut tape = Vec::new();
                        let s = garden::starts(&garden::RULES, which, kept, &mut Quick(seed), &mut tape);
                        (seed, price, with) = (seed + 1_000_003, garden::PLAYS[which].price, s.with);
                        numbers = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                        game.sets(bet, kept, u8::from(glass), quick);
                        game.buys(price, &mut lab);
                        game.comes(Beats::Garden(tape));
                        after = None;
                    }
                    "buy" if free && on == "ember" => {
                        // (Nine embers are all of it; feeding time and the middle of the night ask.)
                        let which = 2 + rest.parse().unwrap_or(0usize).min(2);
                        let mut tape = Vec::new();
                        let s = ember::starts(&ember::RULES, which, kept, &mut Quick(seed), &mut tape);
                        println!("bought: {:.2} times the bet so far", s.paid as f64 / 100.0);
                        (seed, price, with) = (seed + 1_000_003, ember::PLAYS[which].price, s.with);
                        numbers = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                        game.sets(bet, kept, u8::from(glass), quick);
                        game.buys(price, &mut lab);
                        game.comes(Beats::Ember(tape));
                        after = None;
                    }
                    "buy" if free && on == "bluff" => {
                        // (Caught bluffing is a spin; the parties ask.)
                        let which = 2 + rest.parse().unwrap_or(0usize).min(2);
                        let mut tape = Vec::new();
                        let s = bluff::starts(&bluff::RULES, which, kept, &mut Quick(seed), &mut tape);
                        println!("bought: {:.2} times the bet so far", s.paid as f64 / 100.0);
                        (seed, price, with) = (seed + 1_000_003, bluff::PLAYS[which].price, s.with);
                        numbers = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                        game.sets(bet, kept, u8::from(glass), quick);
                        game.buys(price, &mut lab);
                        game.comes(Beats::Bluff(tape));
                        after = None;
                    }
                    "buy" if free && on == "asgard" => {
                        let which = 3 + rest.parse().unwrap_or(0usize).min(1);
                        let mut tape = Vec::new();
                        let s = asgard::starts(&asgard::RULES, which, kept, &mut Quick(seed), &mut tape);
                        (seed, price, stand) = (seed + 1_000_003, asgard::PLAYS[which].price, Some(s));
                        numbers = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                        game.sets(bet, kept, god, quick);
                        game.buys(price, &mut lab);
                        game.comes(Beats::Asgard(tape));
                        after = None;
                    }
                    "buy" if free => {
                        let (beats, w, p) = bought(&on, rest.parse().unwrap_or(0));
                        (with, price) = (w, p);
                        game.sets(bet, kept, u8::from(glass), quick);
                        game.buys(price, &mut lab);
                        game.comes(beats);
                        after = None;
                    }
                    "way" if game.is() == Is::Asks && on == "asgard" => {
                        let (way, what) = rest.split_once(':').unwrap_or((rest, ""));
                        let way: usize = way.parse().unwrap();
                        game.picks(way, &mut lab);
                        let _ = game.said();
                        let was = stand.expect("something that goes on");
                        for n in 0..200_000u64 {
                            let mut d = Quick(numbers.wrapping_add(n.wrapping_mul(0x9e37_79b9_7f4a_7c15)));
                            let mut tape = Vec::new();
                            let s = asgard::goes_on(&asgard::RULES, was, way as u8, &mut d, &mut tape);
                            let falls = tape.iter().any(|b| matches!(b, asgard::Beat::Falls { .. }));
                            if match what { "less" => s.paid < price / 2, "more" => s.paid > price + 1_500, "holds" => !falls, "breaks" => falls, _ => true } || n == 199_999 {
                                println!("way {way} {what}: paid {:.2} times the bet, tale {}", s.paid as f64 / 100.0, s.tale);
                                taken = (1..=3).contains(&s.tale).then(|| s.tale as usize - 1).or(taken);
                                (stand, numbers, kept) = (Some(s), d.0, s.kept);
                                game.comes(Beats::Asgard(tape));
                                break;
                            }
                        }
                        after = None;
                    }
                    "way" if game.is() == Is::Asks && on == "moon" => {
                        let (way, what) = rest.split_once(':').unwrap_or((rest, ""));
                        let way: usize = way.parse().unwrap();
                        game.picks(way, &mut lab);
                        let _ = game.said();
                        let was = stand.expect("something that goes on");
                        for n in 0..200_000u64 {
                            let mut d = Quick(numbers.wrapping_add(n.wrapping_mul(0x9e37_79b9_7f4a_7c15)));
                            let mut tape = Vec::new();
                            let s = moon::goes_on(&moon::RULES, was, way as u8, &mut d, &mut tape);
                            if match what { "less" => s.paid < price / 2, "more" => s.paid > price + 1_500, w => moon_goes(w, &tape) } || n == 199_999 {
                                println!("way {way} {what}: paid {:.2} times the bet, {:.2} aboard", s.paid as f64 / 100.0, s.aboard as f64 / 100.0);
                                (stand, numbers, kept) = (Some(s), d.0, s.kept);
                                game.comes(Beats::Moon(tape));
                                break;
                            }
                        }
                        after = None;
                    }
                    "way" if game.is() == Is::Asks => {
                        let (way, what) = rest.split_once(':').unwrap_or((rest, ""));
                        let way: usize = way.parse().unwrap();
                        game.picks(way, &mut lab);
                        let _ = game.said();
                        let (mut beats, mut paid) = (Beats::Nothing, 0);
                        for n in 0..100_000u64 {
                            let mut d = Quick(numbers.wrapping_add(n.wrapping_mul(0x9e37_79b9_7f4a_7c15)));
                            (beats, paid) = goes_on(&on, way, with, kept, game.paid(), &mut d);
                            let dawns = || matches!(&beats, Beats::Light(b) if b.iter().any(|b| matches!(b, light::Beat::Dawn { .. })));
                            let cleans = || matches!(&beats, Beats::Sticky(b) if b.iter().any(|b| matches!(b, sticky::Beat::Cleaned { .. })));
                            let grows = |what: &str| matches!(&beats, Beats::Garden(b) if b.iter().any(|b| match b {
                                garden::Beat::Wins { wins, .. } => what == "flower" && wins.iter().any(|w| w.kind == garden::DAISY),
                                garden::Beat::Suns { .. } => what == "suns",
                                garden::Beat::Most => what == "most",
                                _ => false,
                            }));
                            let feeds = |what: &str| {
                                let Beats::Ember(b) = &beats else { return false };
                                let nines = b.iter().filter(|b| matches!(b, ember::Beat::Fills { .. })).count();
                                match what {
                                    "nine" => nines == 1,
                                    "two" => nines >= 2,
                                    "none" => !b.iter().any(|b| matches!(b, ember::Beat::Hops { .. })),
                                    _ => b.iter().any(|b| matches!(b, ember::Beat::Most)),
                                }
                            };
                            let folds = |what: &str| {
                                let Beats::Bluff(b) = &beats else { return false };
                                b.iter().any(|b| match b {
                                    bluff::Beat::Whole { .. } => what == "whole",
                                    bluff::Beat::Again { .. } => what == "again",
                                    bluff::Beat::Folds { caught, .. } => what == "siren" && *caught,
                                    bluff::Beat::Most => what == "most",
                                    _ => false,
                                })
                            };
                            if match what { "less" => paid > 1_500 && paid < price, "more" => paid > price + 1_500, "dawn" => paid > price && dawns(), "wall" => cleans(), "flower" | "suns" | "most" if on == "garden" => grows(what), "nine" | "two" | "none" | "most" if on == "ember" => feeds(what), "whole" | "again" | "siren" | "most" if on == "bluff" => folds(what), _ => true } {
                                break;
                            }
                        }
                        println!("the bonus ({way}): {:.2} times the bet", paid as f64 / 100.0);
                        game.comes(beats);
                        after = None;
                        if on == "light" && with == 0 {
                            kept = 0;
                        }
                    }
                    _ => break,
                }
                // (As the page does it, all the time: what's kept is seen before the first spin, too.)
                if ["bet", "kept", "guests", "desk", "candles", "jars", "glass", "dark", "quick", "slow", "god", "stones", "pots"].contains(&c) {
                    game.sets(bet, kept, if on == "asgard" { god } else { u8::from(glass) }, quick);
                }
                todo.pop_front();
            }
            if todo.is_empty() && shot.is_none() && (game.is() == Is::Still || after.is_some()) && t >= hold_until {
                if *over_at.get_or_insert(t) + 0.8 < t || mode == "stills" {
                    break;
                }
            } else {
                over_at = None;
            }
        }
        // (What's been taken is gone once it's all been seen; and whoever's called on the machine comes.)
        if game.is() == Is::Still {
            if let Some(j) = taken.take() {
                pots.iter_mut().take(j + 1).for_each(|n| *n = 0);
            }
        }
        game.pots(pots);
        if let Some(way) = game.calls() {
            god = way;
        }
        if on == "asgard" {
            game.sets(bet, kept, god, quick);
        }
        let click = |down: bool| egui::Event::PointerButton { pos: mouse, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() };
        let mut events = vec![egui::Event::PointerMoved(mouse)];
        if button > 0 {
            events.push(click(button == 2));
            button -= 1;
        }
        let start = std::time::Instant::now();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32 / dots, h as f32 / dots))),
            time: Some(clock + t),
            events,
            max_texture_side: Some(8192),
            ..Default::default()
        };
        let mut ready = false;
        let mut res = ctx.run(input, |ctx| {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ctx, |ui| {
                let all = ui.ctx().content_rect();
                let bar = 92.0f32.min(all.height() * 0.14);
                let area = Rect::from_min_max(all.min, pos2(all.right(), all.bottom() - bar));
                ready = game.show(ui, area, clock + t, &mut lab);
                ui.painter().rect_filled(Rect::from_min_max(pos2(all.left(), area.bottom()), all.max), 0.0, Color32::from_rgb(14, 14, 28));
                // (Where the app's button is, that stands up into the page.)
                let (c, r) = pyr_stage::button(area);
                ui.painter().circle(c, r, Color32::from_rgb(30, 30, 52), egui::Stroke::new(2.0f32, Color32::from_rgb(120, 90, 40)));
            });
        });
        for (id, delta) in std::mem::take(&mut res.textures_delta.set) {
            if std::env::var("LAB_DUMP").is_ok() && delta.image.height() > 1100 && delta.image.width() < 900 && frame < 2 {
                let egui::ImageData::Color(c) = &delta.image;
                println!("{id:?} {:?} at {:?} {:?}", c.size, delta.pos, delta.options);
                let px: Vec<u8> = c.pixels.iter().flat_map(|p| p.to_array()).collect();
                image::RgbaImage::from_raw(c.size[0] as u32, c.size[1] as u32, px).unwrap().save("dump2.png").unwrap();
            }
            renderer.update_texture(&device, &queue, id, &delta);
        }
        let prims = ctx.tessellate(res.shapes, dots);
        let cpu = start.elapsed().as_secs_f64();
        if !ready {
            // (Its pictures are being read: no time goes by.)
            std::thread::sleep(std::time::Duration::from_millis(15));
            continue;
        }
        if !began {
            began = true;
            lab.heard.push((0.0, format!("music:{} 1 0 0", game.music())));
        }
        if frame > 5 {
            slowest = slowest.max(cpu);
            if cpu > 0.040 {
                println!("{:.0} ms at {t:.2} s", cpu * 1000.0);
            }
        }
        if mode == "film" || shot.is_some() {
            let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: dots };
            let mut enc = device.create_command_encoder(&Default::default());
            let more = renderer.update_buffers(&device, &queue, &mut enc, &prims, &screen);
            {
                let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store }, depth_slice: None })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                renderer.render(&mut pass.forget_lifetime(), &prims, &screen);
            }
            enc.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &back, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            renderer.submit(&queue, more.into_iter().chain([enc.finish()]));
            let slice = back.slice(..);
            slice.map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            {
                let px = slice.get_mapped_range();
                let mut tight = Vec::with_capacity((w * h * 4) as usize);
                for y in 0..h {
                    tight.extend_from_slice(&px[(y * row) as usize..][..(w * 4) as usize]);
                }
                if let Some(p) = &mut pipe {
                    p.stdin.as_mut().unwrap().write_all(&tight).unwrap();
                }
                if let Some(name) = shot.take() {
                    for p in tight.chunks_exact_mut(4) {
                        p.swap(0, 2);
                        p[3] = 255;
                    }
                    std::fs::create_dir_all(if mode == "stills" { out.as_str() } else { "." }).ok();
                    let to = if mode == "stills" { format!("{out}/{name}.png") } else { format!("{out}-{name}.png") };
                    image::RgbaImage::from_raw(w, h, tight).unwrap().save(&to).unwrap();
                    println!("{to} at {t:.2} s");
                }
            }
            back.unmap();
        }
        for id in &res.textures_delta.free {
            renderer.free_texture(id);
        }
        t += 1.0 / 60.0;
        frame += 1;
        if t > 400.0 {
            println!("it went on for too long");
            break;
        }
    }
    if let Some(mut p) = pipe {
        drop(p.stdin.take());
        p.wait().unwrap();
        let list: String = lab.heard.iter().map(|(t, s)| format!("{t:.3} {s}\n")).collect();
        std::fs::write(format!("{out}.txt"), list).unwrap();
    }
    println!("{frame} pictures, {t:.1} s; at the most {:.1} ms of a frame's work", slowest * 1000.0);
}
