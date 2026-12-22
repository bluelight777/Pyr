//! Microphone processing: echo cancellation, noise suppression, gain control,
//! voice activity / push-to-talk gating, and Opus encoding.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use pyr_proto::media::{flags, track};
use sonora::config::{AdaptiveDigital, EchoCanceller, GainController2, HighPassFilter, NoiseSuppressionLevel};

use super::Controls;
use crate::config::{InputMode, NoiseSuppression, Settings};

pub type PacketSink<'a> = &'a mut dyn FnMut(u8, u8, &[u8]);

pub struct CapturePipeline {
    apm: sonora::AudioProcessing,
    /// The same processing without echo cancellation, and whether what's played comes back
    /// into the microphone (see `mic_echo`): when nothing does (headphones), the echo
    /// canceller only gets in the way, and this goes out instead.
    plain: Option<sonora::AudioProcessing>,
    echo: Option<super::mic_echo::MicEcho>,
    plain_out: Vec<f32>,
    /// The plain processing's sound, held back as long as the echo canceller holds its own
    /// (`AEC_LATENCY`), so the two line up while one takes over from the other.
    plain_line: std::collections::VecDeque<f32>,
    /// How much of what goes out is the echo canceller's (1) rather than the plain
    /// processing's (0): it moves over in 100 ms, so the switch can't be heard.
    aec_share: f32,
    /// Whether the speakers' sound could account for much of this 10 ms the microphone heard.
    far: bool,
    /// Something's been playing from the speakers in the last moment (voice isolation doesn't
    /// learn your level then).
    playing: bool,
    /// ... and whether it's not known yet if the speakers can be heard in the microphone (see
    /// `mic_echo`): till it is, what they account for can't be taken off.
    echo_unknown: bool,
    /// What Voice & Video was last told about the echo canceller (see `Controls::echo`).
    told_echo: Option<(u8, bool)>,
    /// The PC's own sound for the frame `render` hands the echo canceller next (see `pc_sound`),
    /// whether there is one, and whether it was last handed over (for the log).
    pc_frame: Vec<f32>,
    pc_waiting: bool,
    pc_handed: Option<bool>,
    /// For the log, each minute (see `process`): 10 ms frames since the last line, and those
    /// of them the speakers played something in.
    told_frames: u32,
    told_played: u32,
    denoise: Option<Box<nnnoiseless::DenoiseState<'static>>>,
    /// Voice isolation's noise remover (DeepFilterNet3). RNNoise then only tells when there's
    /// speech; its own cleaned audio isn't used.
    dfn: Option<super::dfn::Dfn>,
    /// The frame as it was before DeepFilterNet (for speech detection on it).
    pre: Vec<f32>,
    /// DeepFilterNet's estimate of the speech-to-noise ratio in the latest frame (dB).
    lsnr: f32,
    /// Voice isolation: detect speech in the cleaned sound (true) or in the microphone's
    /// own (false), and how many 10 ms frames ahead it hears.
    iso_vad_on_clean: bool,
    /// Voice isolation: speech only *starts* when DeepFilterNet also hears the voice standing
    /// out from the noise by this much (dB). RNNoise alone takes some ticks and clacks for
    /// speech; DeepFilterNet doesn't.
    iso_start_lsnr: f32,
    /// (0.16.19) Whether DeepFilterNet has heard a voice stand well out from the noise since the
    /// sound started (`COLD_WARM_LSNR`): till then it's cold, and speech may start on RNNoise's
    /// surest alone (see `track_speech`).
    dfn_warm: bool,
    /// (0.16.19) When the call's start is over for that, warm or not (`COLD_MAX_MS`).
    cold_until: Instant,
    /// (0.16.19) While DeepFilterNet is cold: 10 ms frames in a row RNNoise has been sure of
    /// speech in (`COLD_START_PROB`).
    cold_run: u8,
    /// (0.16.19) RNNoise's cleaned sound, held back as long as DeepFilterNet's is behind its
    /// own (`COLD_LINE`), to go out in its place while it's cold.
    cold_line: std::collections::VecDeque<f32>,
    encoder: opus::Encoder,
    acc: Vec<f32>,
    prev: Vec<f32>,
    scratch: Vec<f32>,
    rn_in: Vec<f32>,
    rn_out: Vec<f32>,
    mono_render: Vec<f32>,
    gate_open: bool,
    hang_until: Instant,
    ptt_until: Instant,
    level_db: f32,
    voice_prob: f32,
    /// Speech is going on (RNNoise is confident, or was in the last moment): held through
    /// the quiet parts of words, so nothing is cut in the middle of one.
    speech_until: Instant,
    /// (0.16.19) Speech as it started before the cold start (`COLD_WARM_LSNR`): what voice
    /// isolation's learning goes by (your level, the dips, a voice across the room), so that
    /// stays as it was and only your first words go out sooner.
    warm_speech_until: Instant,
    /// Loudness envelope (dB): jumps up at once, falls slowly, so the quiet parts of a word
    /// (s, f, t, its end) count as loud as the word.
    env_db: f32,
    /// The same envelope of what the microphone picked up, before automatic gain (which
    /// lifts a far voice once you stop talking, so only the raw level says how close it is).
    raw_env_db: f32,
    /// The microphone's level over the last 50 ms (before automatic gain): a voice's
    /// syllable-to-syllable loudness, which tells near from far better than its peaks.
    raw_recent: [f32; 5],
    raw_recent_at: usize,
    /// Over the same 50 ms: how loud the speakers' sound could be in the microphone, once
    /// it's known that it comes back and how much weaker (see `isolate`); and this frame's.
    echo_recent: [f32; 5],
    could: f32,
    /// Voice isolation hears 30 ms ahead: the sound waits here while its fate is decided, so
    /// the start of your first word isn't clipped while it's being recognized.
    iso_delay: std::collections::VecDeque<f32>,
    /// Voice isolation: how loud your own voice usually is at the mic (dB), the gain being
    /// applied, and until when the voice going on is yours (close to the mic, and speech).
    iso_ref_db: f32,
    /// How loud your confident speech has been (see `isolate`).
    iso_levels: Levels,
    /// Confident speech much quieter than your level, in a row (10 ms frames).
    iso_below: u32,
    iso_gain: f32,
    mine_until: Instant,
    /// Voice isolation: the microphone's own level, 10 ms at a time, while speech went on in
    /// the last second (NaN where it didn't), and whether it has a near voice's deep dips
    /// between syllables (see `NEAR_DIPS_DB`).
    raw_hist: [f32; 100],
    raw_hist_at: usize,
    near_like: bool,
    /// The same, after echo cancellation (see `SPEECH_HIST`); whether `near_like` was told
    /// by the speech going on now (rather than by the speech before a pause); and the last 3 s
    /// of speech heard, after echo cancellation, however long ago (not what the speakers
    /// account for), with how many there are.
    aec_hist: [f32; 100],
    near_fresh: bool,
    speech_hist: Vec<f32>,
    /// (And each one's level at the microphone, before echo cancellation and the automatic
    /// gain: as your level is learned; and whether each was taken as yours.)
    speech_raw: Vec<f32>,
    speech_mine: Vec<bool>,
    speech_at: usize,
    speech_n: usize,
    /// When a voice across the room (a TV) was last heard (see `FAR_VOICE_MS`), and its
    /// loudest then (as `speech_raw`; see `FAR_LEARN_DB`).
    far_voice_at: Option<Instant>,
    far_voice_db: f32,
    /// (The dips' depth itself, dB, for measuring tools.)
    dips_db: f32,
    /// The room's noise at the microphone, and how much echo cancellation and the automatic gain
    /// lift your speech (dB): how deep a near voice can dip here (see `NEAR_NOISE_MARGIN_DB`).
    noise: Noise,
    speech_lift_db: f32,
    /// (And whether the room is often quiet between speech: see `Quiet`.)
    quiet: Quiet,
    /// (0.16.23) How far the voice stood out in each of the last five 10 ms (DeepFilterNet's
    /// speech-to-noise, dB; -100 where RNNoise wasn't sure of speech): see `NEAR_STANDS_DB`.
    stands: [f32; 5],
    stands_at: usize,
    /// (0.16.23) Whether there's another voice in the room (see `Others`).
    others: Others,
    /// (0.16.23) Nothing that's played can be in the microphone (headphones, once `mic_echo` is
    /// sure of it): what the others say then doesn't make voice isolation strict with you.
    headphones: bool,
    /// When speech last came as loud as yours (or close-sounding and nearly as loud): the
    /// quieter parts of your sentences stay yours only for a while after (see `ISO_ALIVE_MS`).
    iso_sure_at: Option<Instant>,
    settings: Settings,
    pub stream_delay_ms: i32,
    pub sent: u64,
    encoded: Vec<u8>,
    /// What my voice sounds like as it goes out, band by band (for my voice meter).
    analyzer: super::spectrum::Analyzer,
    /// When my voice last went out (to start the bands afresh after a silence).
    went_out: Option<Instant>,
    /// Watching for my voice going up and down for the others (see `swells`).
    swells: super::swells::Swells,
    /// This frame's level after echo cancellation and automatic gain.
    apm_db: f32,
    /// The last frame's levels: coming in, after echo cancellation and automatic gain, after
    /// noise suppression, going out (for measuring tools).
    stages: [f32; 4],
}

/// How long speech counts as going on after RNNoise last heard it (bridges the quiet parts of
/// words and the gaps between them).
const SPEECH_HOLD_MS: u64 = 350;
/// Voice isolation: speech must be within this many dB of your usual level to be taken as
/// you, and once it is, stays you down to this many dB (people trail off within sentences).
const ISO_START_DB: f32 = 12.0;
const ISO_KEEP_DB: f32 = 20.0;
/// Voice isolation: after this much confident speech (10 ms frames) all much quieter than
/// your level, it's taken as your level now.
const ISO_RELEARN_FRAMES: u32 = 3000;
/// Voice isolation: whether speech is detected in DeepFilterNet's cleaned sound, and the
/// look-ahead in 10 ms frames (see `tune_isolation`). Detecting it in the microphone's own
/// sound needs no look-ahead of its own: DeepFilterNet's output is 30 ms behind its input, so
/// the decision is already that far ahead of the sound it applies to. (Measured on speech
/// over 10 kinds of mechanical noise: same quality either way, 30 ms less delay this way.)
const ISO_DEFAULT_TUNING: (bool, usize) = (false, 0);
/// See `iso_start_lsnr`.
const ISO_START_LSNR: f32 = 3.0;
/// (0.16.19, Blue, Dec 10: "make the voice changes necessary for my mic to work every time,
/// right now it cuts off at the beginning of the conversation.") At a call's start DeepFilterNet
/// is cold: with a quiet microphone, before the automatic gain has brought it up, its
/// speech-to-noise stays at its floor (-15 dB) through your first words, and speech waited for it
/// (`ISO_START_LSNR`): 210 ms of the first phrase lost at -40 dBFS, a quarter of its loud moments
/// (`onset_eval`, phrases from the call's first second). Till DeepFilterNet has once heard a
/// voice stand this far out (dB), it's cold, and speech may start on RNNoise alone, when it's this
/// sure (`COLD_START_PROB`) two 10 ms frames running (a tick or a clack isn't, for that long).
/// `PYR_AB=coldstart`: as before.
const COLD_WARM_LSNR: f32 = 10.0;
const COLD_START_PROB: f32 = 0.8;
/// RNNoise's cleaned sound is this much (samples) less behind than DeepFilterNet's (the cloud's
/// isowarm, Dec 9).
const COLD_LINE: usize = 960;
/// The cold start is the call's start only: after this long (ms) it's over, DeepFilterNet warm
/// or not. A call where nothing's been said by then (a cough now and then) went on taking
/// RNNoise's surest for speech, and 3 coughs in 86 opened the microphone (`onset_eval --coughs`).
const COLD_MAX_MS: u64 = 15_000;
/// The echo canceller's sound comes out this much later (samples, 8 ms) than the same
/// processing's without it: the plain sound is held back as long (measured, see
/// `the_plain_and_echo_cancelled_sound_line_up`).
const AEC_LATENCY: usize = 384;
/// Voice isolation: how much is let through of other people's voices, and of other sounds.
const ISO_OTHER_VOICE: f32 = 0.05;
const ISO_FLOOR: f32 = 0.03;
/// Voice isolation and a TV (Blue, Nov 17: "I don't want to hear Mag's mother's TV coming
/// through his mic", with voice isolation on): a TV across the room talking the whole time, 15
/// dB under your voice at the mic, went out for 217 of 289 s while you were quiet
/// (`examples/tv_eval.rs`): its louder syllables came within `ISO_START_DB` of your level,
/// started "yours" and stayed yours (`ISO_KEEP_DB`) as long as it talked, and isolation learned
/// its level as yours. A voice at the microphone dips 30 to 45 dB between syllables, loud or
/// quiet; one across a room only 13 to 19 (the room's echo fills the gaps). So now: speech
/// starts as yours when it's within `ISO_SURE_DB` of your level, or within `ISO_START_DB` and
/// sounding near; its quieter parts stay yours only within `ISO_ALIVE_MS` of the last such
/// moment; your level is learned from speech within `ISO_LEARN_DB` of it, or within
/// `ISO_START_DB` and sounding near (before it's known, from near-sounding speech only); only
/// near-sounding speech counts toward taking a quieter
/// voice as yours now; and before your level is known, any speech goes through, as before.
/// Measured, as before -> now: the TV 15 dB under you went out 217 -> 15 s of 289 (10 dB under:
/// 252 -> 21; 20 dB under: 2 -> 0); your talking turned down 10 dB or more with nothing else
/// going on, in four long scenes (louder moments, a loud voice from a speaker, you 12 dB
/// quieter, someone across the room): 0 -> 0, 0 -> 0, 0 -> 6 and 0 -> 0 of 542, 542, 381 and 188
/// stretches of 200 ms; with the TV going on under you, 30 -> 42 of 243 (15 dB under) and 37 ->
/// 54 of 255 (10 dB under): your softer words, nearly as quiet as the TV, go with it. Echo:
/// `aec_eval`'s scenes with isolation the same. (`PYR_AB=tvgate`: as before.)
/// (0.16.19, Blue, Dec 9: "So the mic doesn't pick up my voice sometimes, this usually happens
/// initially the louder I talk and the more I talk it seems to get better, but I don't want my
/// voice blocked out like it does sometimes. Fix the voice so it picks up every word of mine.")
/// Your usual level is the loudest quarter of your speech, and a phrase within 3 dB of it was all
/// that started as yours where it didn't sound near: in a room with some noise (a fan, a PC's fans
/// 15 dB under you) nothing does, so only your loudest words got through, and talking louder or
/// longer helped. 6 dB now; as before (`ISO_SURE_STRICT_DB`) while the speakers play, so what
/// comes back of the others' voices is held back as it was, and while a voice across the room (a
/// TV) has been heard in the last minute (`FAR_VOICE_MS`), so its louder syllables aren't taken
/// for yours (Blue, Nov 24, Mag's mother's TV: `a_tv_heard_lately_doesn_t_teach_isolation_your_level`). `onset_eval`'s dense phrases, your loud
/// moments lost: a fan 45 dB down 18.2 -> 8.7%, a fan 50 dB down with you at -38 38.1 -> 33.3%,
/// you at -40 6.1 -> 5.9%, at -45 7.3 -> 6.9%, on speakers with them talking and you at -40
/// 45.1 -> 39.1%; `onset_eval`'s own phrases with a fan 40 dB down 13.0 -> 12.0%; `tv_eval` with a
/// TV 10 dB under you, your talking the same (24 of 165 turned down), the TV heard 92 -> 100 of
/// 289 s; `mag_eval` (speakers and a TV), the others' voices coming back 39 -> 42 of 196 s, the TV
/// alone 25 -> 28 of 89 s, your talking the same; the start of a call's echo, `aec_eval` and
/// `iso_ref_eval` the same. (6 and 9 dB everywhere, and 6 or 9 kept at 3 while the speakers play,
/// tried too: 6 everywhere halved your talking turned down with the TV on, but let half as much
/// again of the TV and of the others' voices out; rebuild/tools/release-0.16.19/ab/sure.)
/// `PYR_AB=isosure`: 3 dB always, as before.
const ISO_SURE_DB: f32 = 6.0;
const ISO_SURE_STRICT_DB: f32 = 3.0;
const ISO_LEARN_DB: f32 = 6.0;
const ISO_ALIVE_MS: u64 = 2000;
/// A near voice's dips between syllables: the microphone's level over the speech in the last
/// second, its 90th and 10th percentiles at least this far apart (dB). (Measured on the
/// microphone's own sound: DeepFilterNet takes a room's echo out of a far voice too, and the TV
/// cleaned dipped as deep as you.)
const NEAR_DIPS_DB: f32 = 25.0;
/// Voice isolation in a room with some noise (Blue, Nov 28: "Pyr is not always picking up my
/// voice, I have to be really close to my mic, please fix this. My mic isn't registering when I
/// speak half the time"). A near voice's dips between syllables go down to the room's noise and
/// no further: with a fan or a PC's fans 15 dB under your voice, yours can't dip 25 dB
/// (`NEAR_DIPS_DB`), so it sounds far. Then a phrase starts as yours only within `ISO_SURE_DB`
/// of your usual level (most of your phrases are softer than that), your softer phrases count as
/// a voice across the room (`FAR_VOICE_MS`), and while one has been heard only speech louder
/// than it is learned (`FAR_LEARN_DB`): your level creeps up, and less and less of what you say
/// goes out unless you lean into the microphone.
///
/// The fix (0.16.9, held back as `PYR_FIX=isonoise` for Blue to try: "ok it's picking up my voice
/// nicely now"; everyone's since 0.16.11, `PYR_AB=isonoise` for the way before): the dips asked
/// for are as deep as a near voice at your level can dip over the room's steady noise (`Noise`),
/// less this
/// much, never under `NEAR_DIPS_MIN_DB` nor over `NEAR_DIPS_DB` (a quiet room asks what it always
/// did); before your level is known, by the loudest of the speech heard lately, if it's well
/// over the noise. A voice across the room is quieter than yours, so it dips less still. Only in
/// a room that's often quiet between speech (`Quiet`): a TV 10 dB under you, 10 dB over a fan's
/// noise, dips as deep as you do there, and went out as you (onset_eval: 1 -> 43 of 61 s of
/// your pauses).
///
/// Measured with `examples/onset_eval.rs` (phrases with pauses, five minutes, two speakers),
/// before -> with it, back to back: a fan 20, 15 and 12 dB under your voice, your loud moments
/// lost 24.9% -> 8.0%, 38.8% -> 10.3%, 25.0% -> 12.0% (the other speaker 37.0% -> 6.5%, 48.7%
/// -> 19.5%, 48.2% -> 20.1%), and phrases the meter stayed still for 1 -> 0, 16 -> 0, 4 -> 0 of
/// 31 (7 -> 0, 18 -> 2, 20 -> 2 of 26); the fan 15 dB under you and the others talking in your
/// pauses, in headphones 38.8% -> 10.4%, out of speakers 10 dB down 38.8% -> 10.6% (the meter
/// still 16 -> 0 either way; the other speaker, the fan 20 dB under: 37.0% -> 8.0%). A quiet
/// room; a TV on from the start 10 or 15 dB under you, with a fan's noise or without; the others
/// talking in your pauses out of speakers in a quiet room; `tv_eval`, `tv_drift`, `mag_eval`,
/// `iso_ref_eval` and `aec_eval`: the same.
///
/// Not mended here (0.16.8 too): a TV turned on in the middle of a call, once your level is
/// known, goes out as you (10 dB under you, from the second minute: 39 of 61 s of your pauses,
/// against 6 with it on from the start). Its loudest moments are as loud as your usual level,
/// so it's taken as you at each of them and held on, and so never heard as a voice across the
/// room (`FAR_VOICE_UNDER_DB`; and its loudest there is after the automatic gain, 6 dB lifted).
/// In a fan's noise 0.16.8 kept it out only because there your level was learned late and too
/// high (and lost 27% of your loud moments); with the fix it goes out as in a quiet room.
const NEAR_NOISE_MARGIN_DB: f32 = 6.0;
const NEAR_DIPS_MIN_DB: f32 = 12.0;
/// Voice isolation and your words' beginnings (Blue, Nov 19, on 0.16.1: "It seems like it's
/// cutting off the beginning of each of my words and sometimes I don't see the voice visualizer
/// moving when I speak", and "it's also cutting off the beginning of some of Mag's words too").
/// Since 0.14.2, speech that wasn't quite as loud as your usual level started as yours only
/// once it sounded near (`NEAR_DIPS_DB`), and that takes 300 ms of speech in the last second
/// to tell: every phrase after a pause started strict, and a soft one or the softer start of
/// one waited, or never went out (the meter, which moves only while the microphone is open,
/// stayed still). Measured with `examples/onset_eval.rs`, phrases of unscripted speech with
/// pauses between them (`tools/make-talk.py`), 30 of them, 0.13.28's isolation against 0.16.1's:
/// a quiet room, phrases never sent 0 -> 2, starts cut by more than 100 ms 1 -> 10; others
/// talking in headphones 0 -> 2 and 2 -> 10; out of speakers 0 -> 1 and 8 -> 15; a fan 25 dB
/// under your voice 0 -> 3 and 1 -> 11. Now:
///
/// - When a phrase starts after a pause, whether it sounds near goes by how the last 3 s of
///   speech heard sounded, however long ago (`SPEECH_HIST`): the voice heard last. Yours, in a
///   room with nobody else talking: a phrase of yours starts as 0.13.28's did, within
///   `ISO_START_DB` of your level.
/// - The dips are measured after echo cancellation (the speakers' sound in the microphone made
///   your speech's dips shallow while others talked), and what the speakers account for isn't
///   in the 3 s.
/// - A voice across the room (a TV), heard in the last minute (`FAR_VOICE_MS`), puts it all
///   back as 0.14.2 and 0.15.1 had it: new speech starts as yours only nearly as loud as you,
///   or sounding near. Measured: with a TV 15 dB under your voice talking all along, as
///   0.16.1 (5 of 99 s of it went out while you were quiet; carrying on from the voice heard
///   last there let 14 s out).
///
/// (`PYR_AB=isostart`: always as 0.16.1.)
const SPEECH_HIST: usize = 300;
const FAR_VOICE_MS: u64 = 60_000;
/// A voice across the room: its loudest (the 90th percentile of the last 3 s of speech, after
/// echo cancellation) this much under your level at least, and at most (one further under
/// than that never comes near starting as you).
const FAR_VOICE_UNDER_DB: (f32, f32) = (4.0, 18.0);
/// Voice isolation over a long call with a TV on (Blue, Nov 24: "Chimbita/Maggpul aka Mag's mic
/// allows his mother's TV to bleed through the mic, but when he goes and reselects the input and
/// output it seems to fix it"). Your level was learned from any speech within `ISO_LEARN_DB` of
/// it, the TV's louder syllables too. Over a call where you mostly listen, they came to outnumber
/// your own speech in what was learned, and your level crept down toward the TV's; the TV went
/// out more and more, and once your level was within a few dB of it, it wasn't heard as a voice
/// across the room any more (`FAR_VOICE_UNDER_DB`) and went out most of the time. Choosing the
/// microphone again started it all afresh, which is why that seemed to fix it. Now, while a
/// voice across the room has been heard lately (`FAR_VOICE_MS`), only speech this much louder
/// than its loudest (`far_voice_db`, as the microphone hears it), or that sounds near, is learned
/// from: isolation stays as it is after choosing the microphone again, all call long.
///
/// Measured, as before -> now (`PYR_AB=tvlearn`: as before). `examples/tv_drift.rs`, you talking
/// 30 s and then 10 s every five minutes for twenty minutes, a TV talking all along; seconds of
/// it that went out while you were quiet, of 1,129: 10 dB under you 524 -> 82 (4 s a minute all
/// along; before, from the eighth minute on, 22 to 48), 6 dB under 905 -> 762, 15 dB under 61 ->
/// 61; your talking turned down 10 dB or more 30 -> 31 of 247, 38 -> 39 of 254, 28 -> 28 of 234.
/// Another TV (fifteen minutes of other talk, louder and quieter) 15 and 20 dB under, and the
/// PC's own sound out of speakers: the same either way. `examples/onset_eval.rs` (phrases with
/// pauses, five minutes, the TV on all along) with the TV 10 dB under: it went out 42 -> 6 of 61
/// s of your pauses (another voice: 58 -> 5 of 87), and your softer phrases, as quiet as its
/// louder words, now wait as they're meant to while a TV is heard (`SPEECH_HIST`): phrases never
/// sent 0 -> 3 of 31 (0 -> 6 of 26), loud moments lost 14% -> 33% (16% -> 36%); 15 dB under: the
/// TV 5 -> 2 of 61 s, phrases never sent 1 -> 1, loud moments lost 16% -> 23%; a quiet room the
/// same. `tv_eval`, `iso_ref_eval`, `mag_eval` and `aec_eval`: the same.
const FAR_LEARN_DB: f32 = 6.0;

/// Voice isolation goes by how far a voice stands out (0.16.23, Blue, Dec 22: "sometimes I have to
/// get very close to my mic for Pyr to pick up my voice. I can even see with the voice visualizer
/// that my voice isn't registering. please solve this").
///
/// What was wrong, found with people sat at a microphone in a room, 8 to 90 cm from it (the phrases
/// measured with before were all said 5 cm from one, in a room with no echo at all):
///
/// - Your usual level is your loudest quarter, and a phrase started as yours within 6 dB of it, or
///   within 12 if it sounded near. One loud hello as a call starts, or a minute leaned in, set the
///   level there, and your ordinary voice, sat back, was too quiet to be you from then on: close
///   for 45 s and then 45 cm away, 62% of the phrases after never registered.
/// - Sounding near, by its dips between syllables (`NEAR_DIPS_DB`), is only what's said right into
///   the microphone: a second of talk dips that deep 23% of the time from 5 cm, 3% from 45 cm, and
///   1% for a TV across the room. To it you, sat back, and a TV are the same.
/// - So speech of yours that was refused was then heard as a voice across the room, which asks
///   still more (`ISO_SURE_STRICT_DB`) for a minute, and each phrase refused started that minute
///   again. Only talking as loud as ever, or leaning in, got through it.
///
/// Now it goes by DeepFilterNet's own estimate of how far the speech stands out from everything
/// else (`lsnr`), which takes a room's echo for noise, so a voice from across the room hardly does,
/// music under it or not: the middle half of sure speech is at 25 to 34 dB from 12 cm, 13 to 22
/// from 45 cm, 9 to 17 from 45 cm in a room that rings, -12 to 4 for a TV across the room and -7
/// to 7 for someone talking there.
///
/// - With nobody else heard in the room (`Others`), speech RNNoise is sure of that stands out as far
///   as speech must to start at all (`ISO_START_LSNR`), in two of the last three 10 ms, is yours,
///   down to `NEAR_UNDER_DB` under your level; and your level's learned from it, so it goes with
///   you as you sit back.
/// - With another voice there it's strict: a voice starts as yours if it stands out this far
///   (`NEAR_STANDS_DB`) in four of the last five 10 ms, or as before by its level or its dips, but
///   then standing out too (`LOUD_STANDS_DB`, two of the last three). Its quieter parts after stay
///   yours for a second, not two (`STRICT_ALIVE_MS`), and nothing's learned from standing out: a TV
///   1.75 m off in a dry room stands out as you do from 90 cm, and over a long call your level
///   crept down to it.
/// - None of this while the speakers play, where it could be the others' voices coming back; but
///   with headphones nothing does, and what they say makes it no stricter with you (`headphones`).
///
/// Measured with phrases of 11 voices sat at a cardioid microphone 8 to 90 cm away in a room (4.2
/// by 3.4 m, 60 dB down in 0.35 or 0.6 s), as before -> now: phrases the voice meter stayed still
/// for, and seconds of someone else's voice going out while you were quiet.
///
/// | you alone, a quiet room                | 22.6% -> 1.0%  |                       |
/// | ... lips on it, then 60 cm away        | 81.2% -> 0.6%  |                       |
/// | you alone, a fan 30 to 18 dB under you | 29.9% -> 0.2%  |                       |
/// | ... a loud one, 23 to 7 dB under you   | 39.1% -> 2.3%  |                       |
/// | ... a quiet microphone                 | 29.8% -> 3.1%  |                       |
/// | a video out of the PC's speakers       | 17.3% -> 0%    | 0 -> 7 of 1,137 s     |
/// | a TV 24 dB under you, across the room  | 24.3% -> 0.1%  | 3 -> 11 of 3,941 s    |
/// | a TV 18 and 14 dB under you            | 18.2% -> 0.1%  | 18 -> 15 of 1,689 s   |
/// | a clear TV, 1.75 m off, 10 to 20 under | 23.2% -> 3.1%  | 464 -> 719 of 2,888 s |
/// | ... over calls of twenty minutes       |                | 688 -> 537 of 2,258 s |
/// | someone talking across the room        | 14.5% -> 0%    | 15 -> 26 of 2,815 s   |
/// | the others in your headphones          | 13.1% -> 0%    |                       |
/// | the others out of speakers             | 11.1% -> 0.3%  | none either way       |
/// | your own coughs, sneezes and sips      | 40.8% -> 0%    | 48 -> 235 of 1,760 s  |
/// | your own laughs and breaths            | 50.5% -> 0.3%  | 19 -> 58 of 1,408 s   |
///
/// The start of a call's echo (`start_eval`) is the same to the last figure, and what comes back of
/// the others under your talking within a dB (`onset_eval`, `aec_eval`, `mag_eval`). The cost: your
/// own coughs, laughs and sips go out more than they did (typing, clicks, fans and knocks no more
/// than before: none), and someone else's voice with none of the room in it (`iso_ref_eval`'s, dry,
/// 17 dB under yours) is taken for you sat back.
///
/// `PYR_AB=isonear`: as before.
const NEAR_STANDS_DB: f32 = 15.0;
const LOUD_STANDS_DB: f32 = 10.0;
const NEAR_UNDER_DB: f32 = 25.0;
const STRICT_ALIVE_MS: u64 = 1000;

/// Whether there's another voice in the room, a TV or someone across it (0.16.23): a second in the
/// last minute the room could be heard in (the speakers not playing) of what RNNoise is sure is
/// speech and DeepFilterNet hears standing out not at all (under `OTHERS_DB`), with nothing clear
/// (`OTHERS_CLEAR_DB`) in the 300 ms before it. Your own
/// voice has quiet moments that don't stand out either, sat back above all, but among clear ones;
/// a TV's words come a stretch at a time with nothing clear about them. Told so with only you there
/// 0.7% of the time (0.1% with a loud fan or a quiet microphone); with a TV on 78% of it, a clear
/// one 88%, over a long call 96%. (Before: a stretch of speech under your level that didn't sound
/// near, which your own voice was as soon as you sat back: see `NEAR_STANDS_DB`.)
#[derive(Default)]
struct Others {
    ring: Vec<bool>,
    at: usize,
    count: usize,
    /// 10 ms since something clear was heard (`None`: nothing yet).
    since_clear: Option<u32>,
}

/// See `Others`.
const OTHERS_DB: f32 = 0.0;
const OTHERS_CLEAR_DB: f32 = 12.0;
const OTHERS_GAP: u32 = 30;
const OTHERS_LEAST: usize = 100;
/// ... and only what's this much (dB) over the room's steady noise, where it's known (`Noise`): over
/// a loud fan your own voice stands out little.
const OTHERS_OVER_NOISE_DB: f32 = 18.0;

impl Others {
    const FRAMES: usize = 6000;

    /// The next 10 ms the room could be heard in: how sure RNNoise is there's speech, how far it
    /// stands out (dB), and whether it's loud enough over the noise to be another voice.
    fn hear(&mut self, prob: f32, lsnr: f32, could: bool) {
        self.since_clear = if prob > 0.5 && lsnr > OTHERS_CLEAR_DB { Some(0) } else { self.since_clear.map(|n| n.saturating_add(1)) };
        let far_from_clear = self.since_clear.is_none_or(|n| n > OTHERS_GAP);
        self.add(could && far_from_clear && prob > 0.8 && lsnr < OTHERS_DB);
    }

    fn add(&mut self, it: bool) {
        if self.ring.len() < Self::FRAMES {
            self.ring.push(it);
        } else {
            self.count -= self.ring[self.at] as usize;
            self.ring[self.at] = it;
        }
        self.count += it as usize;
        self.at = (self.at + 1) % Self::FRAMES;
    }

    fn heard(&self) -> bool {
        self.count >= OTHERS_LEAST
    }
}

/// Speech levels heard (NaN: none): how many, their spread (the 90th percentile less the 10th,
/// dB) and their 90th percentile.
fn spread(levels: &[f32]) -> (usize, f32, f32) {
    let mut heard: Vec<f32> = levels.iter().copied().filter(|v| !v.is_nan()).collect();
    let n = heard.len();
    if n == 0 {
        return (0, 0.0, -100.0);
    }
    heard.sort_unstable_by(|a, b| a.total_cmp(b));
    let at = |q: f32| heard[((n - 1) as f32 * q).round() as usize];
    (n, at(0.9) - at(0.1), at(0.9))
}

fn rms_db(x: &[f32]) -> f32 {
    let s = x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32;
    if s > 1e-10 { 10.0 * s.log10() } else { -100.0 }
}

/// Levels heard (1 dB steps from -80 dBFS), what's older counting less: half as much after
/// every 30 seconds of what's counted.
#[derive(Default)]
struct Levels {
    bins: Vec<f32>,
    total: f32,
}

impl Levels {
    const FADE: f32 = 0.999_769; // 0.5^(1/3000): half-life of 3000 frames of 10 ms
    /// Enough to go by: half a second.
    const ENOUGH: f32 = 50.0;

    fn add(&mut self, db: f32) {
        if self.bins.is_empty() {
            self.bins = vec![0.0; 80];
        }
        self.bins.iter_mut().for_each(|b| *b *= Self::FADE);
        self.total *= Self::FADE;
        let i = ((db + 80.0).floor().max(0.0) as usize).min(79);
        self.bins[i] += 1.0;
        self.total += 1.0;
    }

    /// The usual level (dBFS): what three quarters of it is at or under, once there's enough.
    fn usual(&self) -> Option<f32> {
        if self.total < Self::ENOUGH {
            return None;
        }
        let mut seen = 0.0;
        for (i, b) in self.bins.iter().enumerate() {
            seen += b;
            if seen >= self.total * 0.75 {
                return Some(i as f32 - 80.0 + 0.5);
            }
        }
        None
    }
}

/// How deep a near voice at `you` (dBFS) can dip between syllables in a room whose noise is at
/// `noise`, less `NEAR_NOISE_MARGIN_DB`, within `NEAR_DIPS_MIN_DB` and `NEAR_DIPS_DB` (see
/// `NEAR_NOISE_MARGIN_DB`); `NEAR_DIPS_DB` till the noise is known.
fn near_dips_in_noise(you: f32, noise: Option<f32>) -> f32 {
    match noise {
        Some(n) => (you - n - NEAR_NOISE_MARGIN_DB).clamp(NEAR_DIPS_MIN_DB, NEAR_DIPS_DB),
        None => NEAR_DIPS_DB,
    }
}

/// The room's noise at the microphone: the quietest tenth of the last 8 s of what it heard
/// without speech and with nothing played from the speakers (10 ms at a time), once there are
/// 2 s of it. (Not the middle: a TV across the room talking on has quieter moments that aren't
/// speech, and they aren't the room's noise. With them in, `tv_drift`'s TV 10 dB under you in a
/// quiet room went out 82 -> 234 of 1,129 s.) And only steady noise counts (a fan's, a PC's:
/// its 90th percentile within `NOISE_STEADY_DB` of its 10th), not what a TV plays between its
/// words, which comes and goes.
#[derive(Default)]
struct Noise {
    /// The microphone's level, and the level after echo cancellation and automatic gain less
    /// it, 10 ms at a time.
    ring: Vec<(f32, f32)>,
    at: usize,
    level: Option<f32>,
    after_db: f32,
}

/// See `Noise`.
const NOISE_STEADY_DB: f32 = 6.0;

impl Noise {
    const FRAMES: usize = 800;
    const ENOUGH: usize = 200;

    fn add(&mut self, raw_db: f32, apm_db: f32) {
        let v = (raw_db, apm_db - raw_db);
        if self.ring.len() < Self::FRAMES {
            self.ring.push(v);
        } else {
            self.ring[self.at] = v;
        }
        self.at = (self.at + 1) % Self::FRAMES;
        // (Worked out again every quarter of a second.)
        if self.ring.len() >= Self::ENOUGH && self.at % 25 == 0 {
            let mut v: Vec<f32> = self.ring.iter().map(|r| r.0).collect();
            v.sort_unstable_by(|a, b| a.total_cmp(b));
            let (low, high) = (v[v.len() / 10], v[v.len() * 9 / 10]);
            self.level = (high - low <= NOISE_STEADY_DB).then_some(low);
            let mut d: Vec<f32> = self.ring.iter().map(|r| r.1).collect();
            d.sort_unstable_by(|a, b| a.total_cmp(b));
            self.after_db = d[d.len() / 2];
        }
    }

    /// The noise as heard on the microphone's own sound, or (`apm`) after echo cancellation
    /// and automatic gain: there, the microphone's noise moved by how much those usually move
    /// it (the middle of it). (Not the noise as heard there itself: while the others talk, even
    /// in headphones, the echo canceller takes a few dB more or less out of it, now and then,
    /// and it was never steady in a call.)
    fn heard(&self, apm: bool) -> Option<f32> {
        self.level.map(|n| if apm { n + self.after_db } else { n })
    }
}

/// How much of the last 30 s had no speech heard in it (after echo cancellation: the others
/// talking out of your speakers, taken out, leave it quiet): in a call you pause, and listen; a
/// TV or someone across the room talking on leaves little. Known once there are 10 s of it.
#[derive(Default)]
struct Quiet {
    ring: Vec<bool>,
    at: usize,
    quiet: usize,
}

/// See `Quiet` and `NEAR_NOISE_MARGIN_DB`.
const QUIET_SHARE_LEAST: f32 = 0.2;

impl Quiet {
    const FRAMES: usize = 3000;
    const ENOUGH: usize = 1000;

    /// The next 10 ms, with speech heard in it or not.
    fn add(&mut self, quiet: bool) {
        if self.ring.len() < Self::FRAMES {
            self.ring.push(quiet);
        } else {
            self.quiet -= self.ring[self.at] as usize;
            self.ring[self.at] = quiet;
        }
        self.quiet += quiet as usize;
        self.at = (self.at + 1) % Self::FRAMES;
    }

    /// Whether the room is often quiet between speech (`QUIET_SHARE_LEAST`).
    fn often(&self) -> bool {
        self.ring.len() >= Self::ENOUGH && self.quiet as f32 >= self.ring.len() as f32 * QUIET_SHARE_LEAST
    }
}

/// AEC3's own settings, changed from WebRTC's defaults (see vendor/sonora/PYR.md). With the
/// defaults, while others talked or music played, your voice was turned down 15 to 90 dB for
/// a moment, three to six times a minute, headphones or not (bug reports 27 and 32 to 41).
///
/// The echo path is first taken to be 20 dB weaker than the speakers (`default_gain`, 1.0
/// before): with headphones there's none, and until the canceller had learned that it took
/// every loud moment from the speakers to be coming back into the microphone, and took your
/// voice out with it. Its tail is taken to die away sooner (`default_len`, 0.83 before): the
/// canceller's own filter learns the room as it is. Telling whether there's any echo at all
/// uses the newer of the two ways (transparent mode, `Hmm`). `PYR_AB=aectune` for the defaults
/// (0.11.0).
///
/// 0.12.0 (bug reports 102 to 119): a microphone that clips isn't taken to be all echo
/// (`echo_can_saturate`, `PYR_AB=aecsat`); what's left of the echo after the canceller's filter
/// is only taken out where it's about as loud as your voice (`PYR_AB=aecmask`); and with
/// headphones the canceller stands aside altogether (see `mic_echo`, `PYR_AB=aecpath`).
/// Measured with `examples/aec_eval.rs` (your talking, 200 ms at a time, turned down 10 dB or
/// more, of 308, with Pyr's own settings, standard noise suppression and voice isolation; and
/// the echo that got through), 0.11.0 against 0.12.0:
///
/// |                                     | 0.11.0                | 0.12.0                |
/// |-------------------------------------|-----------------------|-----------------------|
/// | headphones, others talking          | 1, 1, 2 (-87 dB)      | 0, 0, 0 (-86 dB)      |
/// | headphones, music playing           | 1, 2, 1 (-87 dB)      | 0, 0, 0 (-85 dB)      |
/// | headphones, loud music and voices   | 11, 11, 12 (-97 dB)   | 0, 0, 0 (-95 dB)      |
/// | speakers, others talking            | 2, 2, 2 (-87 dB)      | 0, 0, 0 (-86 dB)      |
/// | speakers, music playing             | 6, 6, 7 (-77 dB)      | 4, 5, 6 (-77 dB)      |
/// | speakers turned low, music playing  | 5, 5, 5 (-77 dB)      | 1, 2, 1 (-75 dB)      |
/// | speakers, clocks 100 ppm apart      | 4, 5, 6 (-53 dB)      | 3, 2, 3 (-48 dB)      |
///
/// With the microphone open all along (push to talk held), what's left of the echo went from
/// -65 to -77 dB to at most 3 dB more.
///
/// 0.13.19: while both ends talk (on speakers, answering someone as they finish, or talking
/// over them), the high bands' gain isn't capped at the lower bands' any more
/// (`high_frequency_suppression.bands_in_limiting_gain`, 0): the canceller takes out only their
/// echo there, instead of dulling everything high in your voice along with it. `PYR_AB=aechfcap`
/// for the cap. (The rebuild's: read off 0.13.28's own `tune_aec3`, the same five changes in
/// the same order, the field by its place in the config, `offset_of!` 0x1c4.)
fn tune_aec3(c: &mut sonora::config::EchoCanceller3Config) {
    if !pyr_proto::ab::old("aecsat") {
        c.ep_strength.echo_can_saturate = false;
    }
    if pyr_proto::ab::old("aectune") {
        return;
    }
    c.ep_strength.default_gain = 0.1;
    c.ep_strength.default_len = 0.5;
    c.ep_strength.nearend_len = 0.5;
    // (0.12.0) What's left of the echo is only taken out where it's as loud as your voice
    // (WebRTC's own setting for while you're talking, used all the time: its stricter one cut
    // your voice at the start of what you said while the speakers played). `PYR_AB=aecmask`
    // for the stricter one.
    if !pyr_proto::ab::old("aecmask") {
        c.suppressor.normal_tuning = c.suppressor.nearend_tuning.clone();
    }
    if !pyr_proto::ab::old("aechfcap") {
        c.suppressor.high_frequency_suppression.bands_in_limiting_gain = 0;
    }
    if !pyr_proto::ab::old("bothtalk") {
        tune_aec3_both_talk(c);
    }
    // (0.16.12) At a call's start, until its own filter has learned the room, the canceller takes
    // the echo to be as loud as what's played (WebRTC's own setting), not 20 dB weaker: see
    // `startecho`. `PYR_AB=startecho` for 0.16.11's way.
    if !pyr_proto::ab::old("startecho") {
        c.ep_strength.initial_gain = Some(1.0);
    }
    // (0.16.19) Once Pyr's own echo detector has heard none of what's played come back
    // (headphones, or too faint to hear), what's left of the echo is taken to be 40 dB weaker
    // than what's played (AEC3's own gain for when it takes it there's no echo), not 20 dB: see
    // `aecnone`. `PYR_AB=aecnone` for 0.16.12's way.
    if !pyr_proto::ab::old("aecnone") {
        c.ep_strength.absent_gain = Some(0.01);
    }
}

/// On speakers, the echo canceller keeps the room it has learned while both ends talk. Blue,
/// Nov 28, everyone in his calls on speakers: "the echo is back mainly when Mag/Chimbita speaks
/// or coughs, I can hear myself when speaking." (0.16.10 had it held back, `PYR_FIX=bothtalk`,
/// for the echo test on real PCs. Blue, Nov 29, shown the commands that turned it on: "Does the
/// new version of Pyr have the fix or not? if it doesn't have the fix built in, fix it." So
/// since 0.16.11 it's everyone's, tried in the lab only; `PYR_AB=bothtalk` puts back AEC3 as
/// published, as up to 0.16.9.)
///
/// What's left of the others' voices under your own is what the canceller's filter leaves: the
/// rest of the canceller only takes out what's as loud as your voice (see above), and neither
/// noise suppression takes one voice out from under another. And under your talking the filter
/// left most of it: by itself, in a dry room, it took 6 dB off their echo against 15 while
/// you're quiet. AEC3 keeps two filters, a fast, coarse one and the careful, refined one
/// whose output goes on, and compares them 4 ms at a time: where the coarse one's error is the
/// smaller in a band the refined one is let adapt fast, and when it's a tenth smaller over all
/// the coarse one's output goes on instead. While you talk, the coarse filter's error is often
/// the smaller only because it's fast enough to take some of your own voice out: the refined
/// filter kept unlearning the room, a band here and a band there, and one block in six went
/// out through the coarse one, with less of you and more of them. And its 52 ms is the direct
/// sound and the first reflections: a room rings on for a few hundred.
///
/// So (`vendor/sonora-aec3`, Pyr's addition there): the two are compared over the last ten
/// blocks; while the microphone holds twice the filters' echo estimate or more (your voice, a
/// cough), the coarse one's error has to be half the refined one's, in a band for that band to
/// be let go, over all for its own output to go on; and both are 100 ms long. With only echo at
/// the microphone the comparisons are AEC3's own, so a room that changes is followed as
/// before. And while AEC3 finds the microphone's and the speakers' clocks running apart (a USB
/// microphone and the PC's speakers: an echo path that never stops moving, which a longer
/// filter, or one held to what it has learned, falls behind), and for five minutes after, it's
/// AEC3 as published: 52 ms, its own comparisons.
///
/// Measured with `examples/onset_eval.rs`, back to back, without -> with: the others talking all
/// along out of speakers, you over them (130 s of talking in four minutes; 105 for the other
/// talker); their voices in what
/// went out against yours (dB, the middle phrase), the seconds of your talking they were loud
/// in it (over -45 dBFS), and how much of your own loud moments didn't go out.
///
/// | voice isolation                                   | under you  | loud          | yours lost     |
/// |---------------------------------------------------|------------|---------------|----------------|
/// | a dry room, the speakers 18 dB down at the mic    | -31 -> -36 | 5.7 -> 0.8 s  | 12.0 -> 11.5%  |
/// | ringing 0.4 s, its tail 6 dB under, 10 dB down    | -26 -> -28 | 13.7 -> 7.8 s | 28.7 -> 21.7%  |
/// | the same, another talker                          | -27 -> -29 | 6.3 -> 3.5 s  | 38.5 -> 33.1%  |
/// | the same, you 10 dB quieter                       | -26 -> -27 | 8.3 -> 6.0 s  | 54.8 -> 48.4%  |
/// | the same, a fan 21 dB under you (with `isonoise`) | -27 -> -31 | 5.0 -> 1.1 s  | 19.8 -> 17.6%  |
/// | its tail as loud as the direct sound              | -25 -> -26 | 12.4 -> 13.0 s| 41.7 -> 29.0%  |
/// | louder: 5 dB down, the tail 3 dB under            | -26 -> -26 | 9.8 -> 11.2 s | 50.1 -> 38.4%  |
/// | as loud as they play (0 dB down)                  | -26 -> -26 | 6.7 -> 8.5 s  | 57.9 -> 54.4%  |
///
/// With Pyr's own noise suppression (Strong), which lets what's left of them through in your
/// pauses too: the dry room -31 -> -36 dB, 5.6 -> 1.0 s; the ringing one -24 -> -28 dB, 21.2 ->
/// 8.2 s, and while you're quiet something went out in 26 -> 2 of 61 s; coughing instead of
/// talking there, their voices under your coughs for 10.7 -> 7.6 of 19.5 s (loud 1.8 -> 0.4 s),
/// and between them in 85 -> 5 of 153 s. Music out of the speakers instead of voices: the dry
/// room -22 -> -27 dB, 25.1 -> 11.2 s; the ringing one -23 -> -25 dB, 7.2 -> 4.4 s (Strong: -21
/// -> -23 dB, 19.6 -> 15.0 s). Where the room is as loud as you or louder the fix lets more of
/// your own voice out and their echo with it: no less echo, less of you lost.
///
/// The same with it as without: nothing reaching the microphone, headphones, nobody else
/// talking, the others talking only in your pauses (nothing of them went out either way),
/// `tv_eval`, `iso_ref_eval`; and `aec_eval`'s 39 scenes have your talking turned down as often
/// or less in 37 (one more 200 ms stretch in two: leaky headphones, music), what comes back
/// while you're quiet within 2 dB (REBUILD.md has the rest). With the clocks apart, about the same (20, 50 and 100 parts in a
/// million: under you -24/-25/-21 dB either way, loud 16.1 -> 19.1, 21.1 -> 22.8, 20.4 -> 20.6
/// s; Strong at 20 and 100: -21 -> -20 and -14 dB either way, and something out in 45 -> 47
/// and 49 -> 51 of 61 s of your pauses: on two clocks the echo is as bad as it gets, with the
/// fix or without). Worse with it: a whole new room every 20 s (-24 -> -21 dB, 17.5 -> 23.0
/// s; a longer filter takes longer to learn one), the speakers 6 dB up and down every 20 s
/// (-25 -> -24 dB, 14.8 -> 17.8 s), and `mag_eval` (a TV across the room: the others' voices
/// while you're quiet in 18 -> 21 of 196 s; there it's the TV's talk that holds the microphone
/// open). The canceller takes the processor as long as before (30 ms
/// for a second of sound, either way).
fn tune_aec3_both_talk(c: &mut sonora::config::EchoCanceller3Config) {
    c.filter.refined.length_blocks = 25;
    c.filter.coarse.length_blocks = 25;
    let cmp = &mut c.filter.comparison;
    cmp.smoothing = 0.9;
    cmp.nearend_ratio = 2.0;
    cmp.diverged_margin = 2.0;
    cmp.coarse_output_margin = 0.5;
    cmp.refined_off_margin = 0.8;
    c.filter.clock_drift_length_blocks = 13;
}

/// The microphone's processing: high-pass filter, echo cancellation (if `echo`), noise
/// suppression (Standard), automatic gain.
fn processing(settings: &Settings, echo: bool) -> sonora::AudioProcessing {
    let config = sonora::Config {
        echo_canceller: echo.then(|| EchoCanceller {
            transparent_mode: if pyr_proto::ab::old("aectune") { Default::default() } else { sonora::config::TransparentModeType::Hmm },
            tune: Some(sonora::config::Aec3Tuning(tune_aec3)),
            ..Default::default()
        }),
        noise_suppression: (settings.noise_suppression == NoiseSuppression::Standard).then(|| {
            sonora::config::NoiseSuppression { level: NoiseSuppressionLevel::High, ..Default::default() }
        }),
        gain_controller2: settings.auto_gain.then(|| GainController2 {
            adaptive_digital: Some(AdaptiveDigital::default()),
            ..Default::default()
        }),
        high_pass_filter: Some(HighPassFilter::default()),
        ..Default::default()
    };
    sonora::AudioProcessing::builder()
        .config(config)
        .capture_config(sonora::StreamConfig::new(48_000, 1))
        .render_config(sonora::StreamConfig::new(48_000, 1))
        .build()
}

impl CapturePipeline {
    pub fn new(settings: &Settings) -> anyhow::Result<CapturePipeline> {
        let apm = processing(settings, settings.echo_cancellation);
        // (`PYR_AB=aecpath`: the echo canceller's sound always, as before 0.12.0.)
        let both = settings.echo_cancellation && !pyr_proto::ab::old("aecpath");
        let plain = both.then(|| processing(settings, false));
        let echo = both.then(super::mic_echo::MicEcho::new);
        let mut encoder = opus::Encoder::new(48_000, opus::Channels::Mono, opus::Application::Voip)?;
        encoder.set_bitrate(opus::Bitrate::Bits((settings.voice_bitrate_kbps.clamp(16, 256) * 1000) as i32))?;
        encoder.set_vbr(true)?;
        encoder.set_inband_fec(true)?;
        encoder.set_packet_loss_perc(10)?;
        encoder.set_complexity(10)?;
        let denoise = matches!(settings.noise_suppression, NoiseSuppression::Strong | NoiseSuppression::Isolation)
            .then(nnnoiseless::DenoiseState::new);
        let dfn = if settings.noise_suppression == NoiseSuppression::Isolation {
            match super::dfn::Dfn::new() {
                Ok(d) => Some(d),
                Err(e) => {
                    // Still isolates voices, with RNNoise's cleaning instead.
                    tracing::warn!("voice isolation without DeepFilterNet: {e}");
                    None
                }
            }
        } else {
            None
        };
        let (iso_vad_on_clean, iso_lookahead) = ISO_DEFAULT_TUNING;
        let now = Instant::now();
        Ok(CapturePipeline {
            apm,
            plain,
            echo,
            plain_out: vec![0.0; 480],
            plain_line: std::iter::repeat_n(0.0, AEC_LATENCY).collect(),
            aec_share: 1.0,
            pc_frame: vec![0.0; 480],
            pc_waiting: false,
            pc_handed: None,
            told_frames: 0,
            told_played: 0,
            far: false,
            playing: false,
            echo_unknown: false,
            told_echo: None,
            denoise,
            dfn,
            pre: vec![0.0; 480],
            lsnr: 0.0,
            iso_vad_on_clean,
            iso_start_lsnr: ISO_START_LSNR,
            dfn_warm: false,
            cold_until: now + Duration::from_millis(COLD_MAX_MS),
            cold_run: 0,
            cold_line: std::iter::repeat_n(0.0, COLD_LINE).collect(),
            encoder,
            acc: Vec::with_capacity(960),
            prev: vec![0.0; 960],
            scratch: vec![0.0; 480],
            rn_in: vec![0.0; 480],
            rn_out: vec![0.0; 480],
            mono_render: vec![0.0; 480],
            gate_open: false,
            hang_until: now,
            ptt_until: now,
            level_db: -100.0,
            voice_prob: 0.0,
            speech_until: now,
            warm_speech_until: now,
            env_db: -100.0,
            raw_env_db: -100.0,
            raw_recent: [0.0; 5],
            raw_recent_at: 0,
            echo_recent: [0.0; 5],
            could: 0.0,
            iso_delay: std::iter::repeat_n(0.0, iso_lookahead * 480).collect(),
            iso_ref_db: -100.0,
            iso_levels: Levels::default(),
            iso_below: 0,
            iso_gain: 1.0,
            mine_until: now,
            raw_hist: [f32::NAN; 100],
            raw_hist_at: 0,
            near_like: false,
            noise: Noise::default(),
            speech_lift_db: 0.0,
            quiet: Quiet::default(),
            stands: [-100.0; 5],
            stands_at: 0,
            others: Others::default(),
            headphones: false,
            aec_hist: [f32::NAN; 100],
            near_fresh: false,
            speech_hist: vec![0.0; SPEECH_HIST],
            speech_raw: vec![0.0; SPEECH_HIST],
            speech_mine: vec![false; SPEECH_HIST],
            speech_at: 0,
            speech_n: 0,
            far_voice_at: None,
            far_voice_db: -100.0,
            dips_db: 0.0,
            iso_sure_at: None,
            settings: settings.clone(),
            stream_delay_ms: 60,
            sent: 0,
            encoded: vec![0u8; 1500],
            analyzer: super::spectrum::Analyzer::new(),
            went_out: None,
            swells: Default::default(),
            apm_db: -100.0,
            stages: [-100.0; 4],
        })
    }

    /// For measuring tools: voice isolation's speech detection on the cleaned sound or the
    /// microphone's own, and its look-ahead in 10 ms frames.
    #[doc(hidden)]
    pub fn tune_isolation(&mut self, vad_on_clean: bool, lookahead_frames: usize, start_lsnr: f32) {
        self.iso_vad_on_clean = vad_on_clean;
        self.iso_start_lsnr = start_lsnr;
        self.iso_delay = std::iter::repeat_n(0.0, lookahead_frames * 480).collect();
    }

    /// For measuring tools: voice isolation's view of the voice going on: how deep its dips
    /// between syllables are (dB; 0 until there's enough speech), your usual level, and
    /// whether it's taken as yours.
    pub fn isolation_view(&self, now: Instant) -> (f32, f32, bool) {
        (self.dips_db, self.iso_ref_db, now < self.mine_until)
    }

    /// For measuring tools: whether voice isolation has heard a voice across the room lately
    /// (see `FAR_VOICE_MS`).
    #[doc(hidden)]
    pub fn far_voice_heard(&self, now: Instant) -> bool {
        self.far_voice(now)
    }

    /// For measuring tools: voice isolation as it was before DeepFilterNet.
    #[doc(hidden)]
    pub fn without_dfn(&mut self) {
        self.dfn = None;
    }

    /// Whether voice isolation runs DeepFilterNet (it falls back to RNNoise if the model
    /// couldn't load).
    pub fn has_dfn(&self) -> bool {
        self.dfn.is_some()
    }

    /// For measuring tools: speech probability, raw envelope, learned level of your voice,
    /// isolation gain.
    pub fn debug_state(&self) -> (f32, f32, f32, f32) {
        (self.voice_prob, self.raw_env_db, self.iso_ref_db, self.iso_gain)
    }

    /// For measuring tools: the last 10 ms's levels (dBFS) coming in, after echo cancellation
    /// and automatic gain, after noise suppression, and going out.
    #[doc(hidden)]
    pub fn stage_levels(&self) -> [f32; 4] {
        self.stages
    }

    /// For measuring tools: the last 10 ms as it went into voice isolation's noise remover
    /// (after echo cancellation and automatic gain).
    #[doc(hidden)]
    pub fn before_dfn(&self) -> &[f32] {
        &self.pre
    }

    /// For measuring tools: DeepFilterNet's speech-to-noise estimate (dB).
    #[doc(hidden)]
    pub fn debug_lsnr(&self) -> f32 {
        self.lsnr
    }

    pub fn level_db(&self) -> f32 {
        self.level_db
    }

    /// Feed what the speakers are about to play (stereo, 480 frames) for echo cancellation.
    /// The echo canceller's own figures (for evaluations): echo return loss, its enhancement,
    /// the delay it found, and how sure the residual echo detector is there's echo.
    pub fn echo_stats(&self) -> String {
        let s = self.apm.statistics();
        format!(
            "erl {:?} erle {:?} delay {:?} divergent {:?}; {}",
            s.echo_return_loss.map(|v| v.round()),
            s.echo_return_loss_enhancement.map(|v| v.round()),
            s.delay_ms,
            s.divergent_filter_fraction.map(|v| (v * 100.0).round()),
            self.echo_words()
        )
    }

    /// What's known about the speakers' sound coming back into the microphone, in words.
    pub fn echo_words(&self) -> String {
        match (&self.echo, self.settings.echo_cancellation) {
            (_, false) => "echo cancellation off".into(),
            (None, true) => "echo cancellation always on".into(),
            (Some(e), true) => Self::echo_words_of(e),
        }
    }

    fn echo_words_of(e: &super::mic_echo::MicEcho) -> String {
        use super::mic_echo::Echo;
        match e.state() {
            Echo::Unknown => "not yet known whether the speakers' sound reaches the microphone (echo cancellation on)".into(),
            Echo::Found(ms) => {
                let weaker = e
                    .coupling_db()
                    .map(|db| match db {
                        db if db < -1.0 => format!(", {:.0} dB weaker", -db),
                        db if db > 1.0 => format!(", {db:.0} dB louder"),
                        _ => ", about as loud".to_string(),
                    })
                    .unwrap_or_default();
                if e.faint() {
                    format!("the speakers' sound reaches the microphone {ms:.0} ms later{weaker}: faintly (echo cancellation on all the same)")
                } else {
                    format!("the speakers' sound reaches the microphone {ms:.0} ms later{weaker} (echo cancellation on)")
                }
            }
            Echo::None => "the speakers' sound doesn't reach the microphone (headphones: echo cancellation stands aside)".into(),
        }
    }

    /// For measuring tools: the speakers-in-the-microphone detector's insides.
    #[doc(hidden)]
    pub fn echo_debug(&self) -> String {
        self.echo.as_ref().map(|e| e.debug()).unwrap_or_else(|| "no detector".into())
    }

    /// For measuring tools: whether the speakers' sound has been found in the microphone.
    pub fn echo_state(&self) -> Option<super::mic_echo::Echo> {
        self.echo.as_ref().map(|e| e.state())
    }

    /// The speakers changed (or came back): whatever came back into the microphone before
    /// may not now, and what does may come back differently.
    pub fn speakers_changed(&mut self) {
        if let Some(e) = self.echo.as_mut()
            && e.restart()
        {
            tracing::info!("speakers changed: echo cancellation on until it's known whether their sound reaches the microphone");
        }
    }

    pub fn render(&mut self, stereo: &[f32]) {
        if !self.settings.echo_cancellation {
            return;
        }
        for i in 0..480 {
            self.mono_render[i] = 0.5 * (stereo[2 * i] + stereo[2 * i + 1]);
        }
        let mut src = self.mono_render.clone();
        if let Some(e) = self.echo.as_mut() {
            e.played(&src);
        }
        // The PC's own sound, with the call's, while it can come back into the microphone.
        if std::mem::take(&mut self.pc_waiting) {
            let hand = self.pc_sound_can_come_back();
            if self.pc_handed != Some(hand) {
                self.pc_handed = Some(hand);
                if hand {
                    tracing::info!("the PC's own sound goes to the echo canceller with the call's");
                } else {
                    tracing::info!("the PC's own sound can't reach the microphone (headphones): the echo canceller isn't handed it");
                }
            }
            if hand {
                for (r, p) in src.iter_mut().zip(&self.pc_frame) {
                    *r += p;
                }
            }
        }
        if rms_db(&src) > -50.0 {
            self.told_played += 1;
        }
        let _ = self.apm.process_render_f32(&[&src], &mut [&mut self.mono_render]);
    }

    /// The PC's own sound (everything it plays but Pyr: see `pc_sound`) for the frame `render`
    /// is about to hand the echo canceller: 10 ms, mono.
    pub fn pc_sound(&mut self, mono: &[f32]) {
        self.pc_frame.copy_from_slice(&mono[..480]);
        self.pc_waiting = true;
    }

    /// Whether the echo canceller is handed the PC's own sound: always, as 0.13.2 to 0.13.28 did
    /// (voice works as 0.13.28's does). The fix for bug reports 657 to 675 is held back
    /// (`PYR_FIX=pcgate`, see `pyr_proto::ab::fix`): with it, only while the PC's own sound can
    /// come back into the microphone, the speakers being heard there or that not known yet
    /// (`mic_echo`). With headphones it can't, and handing it over anyway turned the voice down
    /// for the others while a game played. It waits for Pyr's own echo test on a real PC, A/B
    /// against 0.13.28. (`PYR_AB=pcgate`: always, whatever `PYR_FIX` says.)
    fn pc_sound_can_come_back(&self) -> bool {
        !pyr_proto::ab::fix("pcgate") || pyr_proto::ab::old("pcgate") || self.echo.as_ref().is_none_or(|e| !matches!(e.state(), super::mic_echo::Echo::None))
    }

    fn gate(&mut self, now: Instant, ctl: &Controls) -> bool {
        // (Deafening yourself sets `muted` too; a moderator's deafen leaves you able to talk.)
        if ctl.muted.load(Ordering::Relaxed) {
            return false;
        }
        match self.settings.input_mode {
            InputMode::PushToTalk => {
                if ctl.ptt_down.load(Ordering::Relaxed) {
                    self.ptt_until = now + Duration::from_millis(self.settings.ptt_release_ms as u64);
                }
                now < self.ptt_until
            }
            InputMode::VoiceActivity => {
                let voice = if self.settings.vad_auto {
                    if self.settings.noise_suppression == NoiseSuppression::Isolation {
                        // Your voice (see `isolate`), already held through your words.
                        now < self.mine_until
                    } else if self.denoise.is_some() {
                        // RNNoise's speech detection, held through words (see `track_speech`).
                        now < self.speech_until && self.env_db > -60.0
                    } else {
                        self.level_db > -48.0
                    }
                } else {
                    self.level_db > self.settings.vad_threshold_db
                };
                if voice {
                    self.hang_until = now + Duration::from_millis(400);
                }
                now < self.hang_until
            }
        }
    }

    /// After RNNoise: follow the loudness envelope and whether speech is going on. RNNoise's
    /// speech probability is per 10 ms and dips inside words (on consonants, at their ends),
    /// so it starts speech only when confident and then a lower bar keeps it going, with a
    /// hold that bridges the dips; the envelope jumps up at once and falls slowly
    /// (about 6 dB per 100 ms) for the same reason.
    fn track_speech(&mut self, now: Instant, db: f32, raw_db: f32) {
        self.env_db = if db > self.env_db { db } else { (self.env_db - 0.6).max(db) };
        self.raw_env_db = if raw_db > self.raw_env_db { raw_db } else { (self.raw_env_db - 0.6).max(raw_db) };
        self.raw_recent[self.raw_recent_at] = 10f32.powf(raw_db / 10.0);
        self.echo_recent[self.raw_recent_at] = self.could;
        self.raw_recent_at = (self.raw_recent_at + 1) % self.raw_recent.len();
        let going = now < self.speech_until;
        // (0.16.19) DeepFilterNet cold at the call's start: RNNoise's surest may start speech
        // (see `COLD_WARM_LSNR`), unless the speakers' sound could be in the microphone.
        let cold = self.dfn.is_some() && !self.dfn_warm && now < self.cold_until && !self.far && !pyr_proto::ab::old("coldstart");
        self.cold_run = if cold && self.voice_prob > COLD_START_PROB { self.cold_run.saturating_add(1) } else { 0 };
        let starts = self.voice_prob > 0.6 && (self.dfn.is_none() || self.lsnr > self.iso_start_lsnr || self.cold_run >= 2);
        if starts || (going && self.voice_prob > 0.2) {
            self.speech_until = now + Duration::from_millis(SPEECH_HOLD_MS);
        }
        // (0.16.19) And as speech started before the cold start: what the learning goes by (see
        // `warm_speech_until`). With `PYR_AB=coldstart` it's the same as `speech_until`.
        let warm_starts = self.voice_prob > 0.6 && (self.dfn.is_none() || self.lsnr > self.iso_start_lsnr);
        if warm_starts || (now < self.warm_speech_until && self.voice_prob > 0.2) {
            self.warm_speech_until = now + Duration::from_millis(SPEECH_HOLD_MS);
        }
        // Voice isolation: how deep the microphone's dips between syllables are, over the
        // speech (and the gaps the hold bridges) in the last second; the silence before speech
        // starts doesn't count (it would make anything look near). Known from 300 ms of speech.
        if self.dfn.is_some() {
            let going = now < self.warm_speech_until;
            // The room's noise (nothing playing from the speakers then: what they play, echo
            // cancelled or not, isn't the room), and how much the echo canceller and the
            // automatic gain lift your speech (see `NEAR_NOISE_MARGIN_DB`).
            let quiet = !going && self.voice_prob < 0.2;
            if quiet && !self.far && !self.playing {
                self.noise.add(raw_db, self.apm_db);
            }
            self.quiet.add(quiet);
            if going && !self.far && self.voice_prob > 0.8 && now < self.mine_until {
                self.speech_lift_db += (self.apm_db - raw_db - self.speech_lift_db) * 0.01;
            }
            let (near_raw, near_apm) = (self.near_dips_db(false), self.near_dips_db(true));
            self.raw_hist[self.raw_hist_at] = if going { raw_db } else { f32::NAN };
            self.aec_hist[self.raw_hist_at] = if going { self.apm_db } else { f32::NAN };
            self.raw_hist_at = (self.raw_hist_at + 1) % self.raw_hist.len();
            // (What the speakers account for isn't anyone in the room.)
            if going && !self.far {
                self.speech_hist[self.speech_at] = self.apm_db;
                self.speech_raw[self.speech_at] = raw_db;
                self.speech_mine[self.speech_at] = now < self.mine_until;
                self.speech_at = (self.speech_at + 1) % SPEECH_HIST;
                self.speech_n = (self.speech_n + 1).min(SPEECH_HIST);
            }
            // (While the speakers play and it isn't known yet whether they're heard in the
            // microphone, nothing of theirs can be taken off what it hears: as 0.16.1 too.)
            if self.far_voice(now) || (self.playing && self.echo_unknown) {
                // A voice across the room lately: as 0.14.2 and 0.15.1 had it (see `FAR_VOICE_MS`).
                let (n, dips, _) = spread(&self.raw_hist);
                self.dips_db = if n >= 30 { dips } else { 0.0 };
                self.near_like = self.dips_db >= near_raw;
                self.near_fresh = n >= 30;
            } else {
                let (n, dips, _) = spread(&self.aec_hist);
                if n >= 30 && self.voice_prob > 0.5 {
                    self.dips_db = dips;
                    self.near_like = dips >= near_apm;
                    self.near_fresh = true;
                } else if n < 30 {
                    // After a pause: the voice heard last, as its last 3 s of speech sounded
                    // (see `SPEECH_HIST`).
                    let (m, dips, _) = spread(&self.speech_hist[..self.speech_n]);
                    self.dips_db = if m >= 30 { dips } else { 0.0 };
                    self.near_like = m >= 30 && dips >= near_apm;
                    self.near_fresh = false;
                } else {
                    // (Between syllables: as it was.)
                    self.near_fresh = false;
                }
            }
            // A voice across the room: the last 3 s of speech sound far, are quieter than yours
            // but not by much (see `FAR_VOICE_UNDER_DB`), and weren't taken as yours (a fan's
            // hum makes yours sound far too).
            if self.by_stands() {
                // (0.16.23: see `Others`.)
                let was = self.others.heard();
                // (While the speakers play, who's in the room can't be told, and its minute stands
                // still: a TV isn't forgotten while the others talk.)
                if !self.far && (!self.playing || self.headphones) {
                    let over_noise = self.noise.heard(false).is_none_or(|n| raw_db > n + OTHERS_OVER_NOISE_DB);
                    self.others.hear(self.voice_prob, self.lsnr, over_noise);
                }
                if self.others.heard() {
                    if !was && self.far_voice_at.is_none_or(|t| now.saturating_duration_since(t) > Duration::from_millis(FAR_VOICE_MS)) {
                        tracing::info!("voice isolation hears another voice in the room (a TV, say): quieter speech is yours only if it stands out as near");
                    }
                    self.far_voice_at = Some(now);
                    // (Its loudest, from speech that isn't yours: see `FAR_LEARN_DB`.)
                    if going && !self.far && self.speech_n >= 100 && self.far_test().2 * 5 >= self.speech_n * 4 {
                        self.far_voice_db = spread(&self.speech_raw[..self.speech_n]).2;
                    }
                }
            } else if going && self.voice_prob > 0.5 && !self.far && self.iso_ref_db > -90.0 && self.speech_n >= 100 {
                let (dips, top, others) = self.far_test();
                if dips < near_apm && top <= self.iso_ref_db - FAR_VOICE_UNDER_DB.0 && top >= self.iso_ref_db - FAR_VOICE_UNDER_DB.1 && others * 5 >= self.speech_n * 4 {
                    if !self.far_voice(now) {
                        tracing::info!(level_db = top - self.iso_ref_db, "voice isolation hears a voice across the room (a TV, say): new voices start as yours only nearly as loud as you");
                    }
                    self.far_voice_at = Some(now);
                    // (Its loudest as the microphone hears it, as your level is learned: see
                    // `FAR_LEARN_DB`.)
                    self.far_voice_db = spread(&self.speech_raw[..self.speech_n]).2;
                }
            }
        }
    }

    /// How deep a voice's dips between syllables must go for it to sound near: as deep as the
    /// room's noise lets a near voice dip (0.16.9, see `NEAR_NOISE_MARGIN_DB`; `NEAR_DIPS_DB` in
    /// a quiet room, and always with `PYR_AB=isonoise`); on the microphone's own sound, or
    /// (`apm`) after echo cancellation and automatic gain.
    fn near_dips_db(&self, apm: bool) -> f32 {
        // (Nor in a room that's seldom quiet between speech: a TV or someone across the room
        // talking on, nearly as loud as you, dips as deep as you in a fan's noise. See `Quiet`.)
        if pyr_proto::ab::old("isonoise") || !self.quiet.often() {
            return NEAR_DIPS_DB;
        }
        // Your level; or, before it's known (it's learned only from near-sounding speech), the
        // speech heard lately, its loudest: a noisy room otherwise kept it from ever being
        // learned, and then one loud moment set it far over your voice. (But only speech well
        // over the noise, `NEAR_DIPS_MIN_DB` and the margin: a TV talking before you'd said a
        // word, nearer the noise than you are, was learned as you, and then went out as you.)
        let known = self.iso_ref_db > -90.0;
        let you = if known {
            self.iso_ref_db
        } else {
            let (n, _, top) = spread(&self.speech_raw[..self.speech_n]);
            if n < 30 {
                return NEAR_DIPS_DB;
            }
            top
        };
        let (noise, you) = (self.noise.heard(apm), if apm { you + self.speech_lift_db } else { you });
        if !known && noise.is_some_and(|n| you - n - NEAR_NOISE_MARGIN_DB < NEAR_DIPS_MIN_DB) {
            return NEAR_DIPS_DB;
        }
        near_dips_in_noise(you, noise)
    }

    /// For measuring tools: the dips asked for, on the microphone's own sound and after echo
    /// cancellation (see `near_dips_db`).
    #[doc(hidden)]
    pub fn near_dips_view(&self) -> (f32, f32) {
        (self.near_dips_db(false), self.near_dips_db(true))
    }

    /// For measuring tools: the room's noise as heard (`None`: not known, or not steady), on the
    /// microphone's own sound and after echo cancellation; how much the latter lift speech; and
    /// whether the room is often quiet between speech (see `Quiet`).
    #[doc(hidden)]
    pub fn noise_view(&self) -> (Option<f32>, Option<f32>, f32, bool) {
        (self.noise.heard(false), self.noise.heard(true), self.speech_lift_db, self.quiet.often())
    }

    /// For measuring tools: the last 3 s of speech as the test for a voice across the room sees
    /// them (see `FAR_VOICE_UNDER_DB`): their dips, their loudest, the share not taken as yours.
    #[doc(hidden)]
    pub fn far_test_view(&self) -> (f32, f32, f32) {
        let (dips, top, others) = self.far_test();
        (dips, top, others as f32 / self.speech_n.max(1) as f32)
    }

    /// The last 3 s of speech as the test for a voice across the room sees them (see
    /// `FAR_VOICE_UNDER_DB`): their dips and their loudest after echo cancellation, and how many
    /// of them weren't taken as yours.
    fn far_test(&self) -> (f32, f32, usize) {
        let (_, dips, top) = spread(&self.speech_hist[..self.speech_n]);
        (dips, top, self.speech_mine[..self.speech_n].iter().filter(|m| !**m).count())
    }

    /// Voice isolation goes by how far a voice stands out (0.16.23, see `NEAR_STANDS_DB`): with
    /// DeepFilterNet there to tell, unless `PYR_AB=isonear`.
    fn by_stands(&self) -> bool {
        self.dfn.is_some() && !pyr_proto::ab::old("isonear")
    }

    /// The voice going on stood out by this much (dB) in `least` of the last `of` 10 ms.
    fn stood_out(&self, db: f32, least: usize, of: usize) -> bool {
        let n = self.stands.len();
        (1..=of).filter(|i| self.stands[(self.stands_at + n - i) % n] > db).count() >= least
    }

    /// The voice going on stands out as one near the microphone does (see `NEAR_STANDS_DB`).
    fn stands_near(&self) -> bool {
        if self.others.heard() { self.stood_out(NEAR_STANDS_DB, 4, 5) } else { self.stood_out(self.iso_start_lsnr, 2, 3) }
    }

    /// Another voice in the room (a TV) heard lately (0.16.23: see `Others`; before, a voice
    /// that seemed across it, see `FAR_VOICE_MS`), or `PYR_AB=isostart`.
    fn far_voice(&self, now: Instant) -> bool {
        if self.by_stands() && !pyr_proto::ab::old("isostart") {
            return self.others.heard();
        }
        pyr_proto::ab::old("isostart") || self.far_voice_at.is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(FAR_VOICE_MS))
    }

    /// Voice isolation: keep your voice and turn everything else far down. A voice across the
    /// room or on a TV hardly stands out from the room's own echo, and yours does (0.16.23, see
    /// `NEAR_STANDS_DB`); it reaches your mic 15+ dB quieter than yours too, so its level helps
    /// tell them apart. RNNoise's speech detection tells speech from other sounds. Decided per stretch
    /// of speech (held, see `track_speech`), never per slice of a word, so your words come
    /// through whole.
    fn isolate(&mut self, now: Instant, frame: &mut [f32]) {
        let speech = now < self.speech_until;
        let tv_old = pyr_proto::ab::old("tvgate");
        let e = self.raw_recent.iter().sum::<f32>() / self.raw_recent.len() as f32;
        let level = if e > 1e-10 { 10.0 * e.log10() } else { -100.0 };
        // What's taken as you goes by how loud the microphone's sound is less what the speakers
        // account for (Blue, Nov 18, on 0.15.0: "Mag doesn't sound very clear, and I can hear
        // myself echo through his mic"). The others' voices out of speakers by the microphone
        // are as loud there as you are, and with a TV talking on behind you (so there's
        // speech in what the echo canceller leaves) each of their louder syllables started
        // "yours": the microphone opened on the TV, and on what was left of their own voices.
        // `examples/mag_eval.rs`, the TV 10 dB under you, speakers 10 dB down at the
        // microphone, seconds something went out while they talked and you were quiet: 78 of
        // 196 -> 18 (the TV alone: 9 of 89 either way; isolation as 0.13.28's: 156); your own
        // talking the same (11 of 159 stretches turned down, over them 13 -> 14 of 55). Twice
        // the speakers' part taken off: 10 of 196, and 16 of 55 of your talking over them.
        // Your level is learned as before (never while the speakers play). `PYR_AB=isoecho`:
        // the microphone's whole level, as before.
        let own = if pyr_proto::ab::old("isoecho") {
            level
        } else {
            let c = self.echo_recent.iter().sum::<f32>() / self.echo_recent.len() as f32;
            let e = (e - c).max(e * 1e-3);
            if e > 1e-10 { 10.0 * e.log10() } else { -100.0 }
        };
        // (0.16.23) A voice that stands out is near, so yours (see `NEAR_STANDS_DB`): not while
        // the speakers play, unless they're headphones.
        self.stands[self.stands_at] = if self.voice_prob > 0.8 { self.lsnr } else { -100.0 };
        self.stands_at = (self.stands_at + 1) % self.stands.len();
        let plays = self.playing && !(self.by_stands() && self.headphones);
        let by_stands = self.by_stands() && !tv_old && !self.far && !plays;
        let near_out = by_stands && self.stands_near();
        let strict = self.by_stands() && self.others.heard();
        // Learn your level from confident speech: the level three quarters of your speech is
        // at or under (recent speech counting most). A laugh, a shout or a loud moment from a
        // game or a speaker doesn't move it: those used to raise it quickly and for good, and
        // then your normal voice was turned down as if it were someone else's, in and out, for
        // as long as Pyr was open. A voice much quieter than yours (across the room) isn't
        // counted, unless for half a minute of speech there's nothing else.
        if self.voice_prob > 0.8 && level > -70.0 && pyr_proto::ab::old("isoref") {
            // (Before 0.9.1: rose quickly toward louder speech, sank only slowly.)
            if level > self.iso_ref_db {
                self.iso_ref_db += (level - self.iso_ref_db) * if self.iso_ref_db < -90.0 { 1.0 } else { 0.05 };
            } else if level > self.iso_ref_db - 8.0 {
                self.iso_ref_db += (level - self.iso_ref_db) * 0.01;
            }
        } else if self.voice_prob > 0.8 && level > -70.0 && now < self.warm_speech_until && !self.far && !self.playing {
            // (0.16.19: speech as it started before the cold start, `warm_speech_until`, so your
            // level's learned as it was: the cloud's isowarm, Dec 9, learned it sooner and higher,
            // and turned more of your quiet syllables down with a TV on.)
            // (Never from what the speakers could account for: someone else's voice coming
            // back from them, quieter than yours, was taken for yours after half a minute of
            // you listening, and went out at full strength, lifted by the automatic gain, till
            // echo cancellation was switched off and on: Chimbita's echo, 0.13.0.)
            // (Nor from a voice across the room: a TV's, see `ISO_SURE_DB`.)
            let near_now = self.near_like && self.near_fresh;
            let learn = if tv_old {
                self.iso_ref_db < -90.0 || level > self.iso_ref_db - ISO_START_DB
            } else if near_out && !strict && level > self.iso_ref_db - NEAR_UNDER_DB {
                // (0.16.23: near, so you, however quiet: your level goes with you as you sit back.)
                true
            } else if self.iso_ref_db < -90.0 {
                near_now
            } else if self.far_voice(now) && !pyr_proto::ab::old("tvlearn") {
                // (A voice across the room lately: only speech clearly louder than it, or that
                // sounds near. See `FAR_LEARN_DB`.)
                (level > self.iso_ref_db - ISO_LEARN_DB && level > self.far_voice_db + FAR_LEARN_DB) || (near_now && level > self.iso_ref_db - ISO_START_DB)
            } else {
                level > self.iso_ref_db - ISO_LEARN_DB || (near_now && level > self.iso_ref_db - ISO_START_DB)
            };
            if learn {
                self.iso_levels.add(level);
                self.iso_below = 0;
                match self.iso_levels.usual() {
                    Some(r) => self.iso_ref_db = r,
                    // (Not enough yet: the loudest so far, as a start.)
                    None => self.iso_ref_db = self.iso_ref_db.max(level),
                }
            } else if tv_old || near_now {
                // Only quieter speech for a long while: that's you now (further from the
                // microphone, or it was turned down), not someone across the room. (Only
                // speech that sounds near counts: a TV talking on for half a minute isn't you.)
                self.iso_below += 1;
                if self.iso_below >= ISO_RELEARN_FRAMES {
                    self.iso_levels = Levels::default();
                    self.iso_ref_db = level;
                    self.iso_below = 0;
                }
            }
        }
        // Becoming "you" takes speech nearly as loud as you; staying "you" through the softer
        // parts of your sentences takes much less (and the hold bridges the gaps).
        let mine = now < self.mine_until;
        if tv_old {
            let near = own > self.iso_ref_db - if mine { ISO_KEEP_DB } else { ISO_START_DB };
            if speech && near && (self.voice_prob > 0.5 || mine) {
                self.mine_until = now + Duration::from_millis(SPEECH_HOLD_MS);
            }
        } else {
            // As loud as you, nearly; or quieter but sounding near. (Before your level is known,
            // any speech, as before: while the others' sound plays on, it isn't learned, and
            // asking for near-sounding speech then cut a quiet microphone's words.)
            let known = self.iso_ref_db > -90.0;
            let sure_db = if self.far || plays || self.far_voice(now) || pyr_proto::ab::old("isosure") { ISO_SURE_STRICT_DB } else { ISO_SURE_DB };
            // (With another voice there, a TV's loudest is as loud as you now and then.)
            let clear = !strict || !by_stands || self.stood_out(LOUD_STANDS_DB, 2, 3);
            let sure = !known
                || (clear && own > self.iso_ref_db - sure_db)
                || (clear && self.near_like && own > self.iso_ref_db - ISO_START_DB)
                || (near_out && own > self.iso_ref_db - NEAR_UNDER_DB);
            let keep_db = if by_stands && !strict { NEAR_UNDER_DB } else { ISO_KEEP_DB };
            let alive_ms = if strict { STRICT_ALIVE_MS } else { ISO_ALIVE_MS };
            let alive = self.iso_sure_at.is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(alive_ms));
            if speech && sure && (self.voice_prob > 0.5 || mine) {
                self.iso_sure_at = Some(now);
                self.mine_until = now + Duration::from_millis(SPEECH_HOLD_MS);
            } else if speech && mine && alive && own > self.iso_ref_db - keep_db {
                self.mine_until = now + Duration::from_millis(SPEECH_HOLD_MS);
            }
        }
        let target: f32 = if now < self.mine_until {
            1.0
        } else if speech {
            ISO_OTHER_VOICE
        } else {
            ISO_FLOOR
        };
        // The decision applies to the sound from 30 ms ago (see `iso_delay`).
        self.iso_delay.extend(frame.iter().copied());
        for v in frame.iter_mut() {
            *v = self.iso_delay.pop_front().unwrap_or(0.0);
        }
        // Open at once (within these 10 ms, so it doesn't click); close over about 120 ms.
        let start = self.iso_gain;
        let end = if target >= start { target } else { (start * 0.7).max(target) };
        let n = frame.len() as f32;
        for (i, v) in frame.iter_mut().enumerate() {
            *v *= start + (end - start) * (i as f32 / n);
        }
        self.iso_gain = end;
    }

    /// The voice settings that can change while the sound flows (see `Controls::retune`); the
    /// rest (devices, noise suppression, echo cancellation, gain control) start the sound again.
    pub fn retune(&mut self, s: &Settings) {
        if s.voice_bitrate_kbps != self.settings.voice_bitrate_kbps {
            if let Err(e) = self.encoder.set_bitrate(opus::Bitrate::Bits((s.voice_bitrate_kbps.clamp(16, 256) * 1000) as i32)) {
                tracing::warn!("voice quality not changed: {e}");
            }
        }
        self.settings.voice_bitrate_kbps = s.voice_bitrate_kbps;
        self.settings.input_mode = s.input_mode;
        self.settings.vad_auto = s.vad_auto;
        self.settings.vad_threshold_db = s.vad_threshold_db;
        self.settings.ptt_key = s.ptt_key.clone();
        self.settings.ptt_release_ms = s.ptt_release_ms;
    }

    /// Process 10 ms of 48 kHz mono microphone audio.
    pub fn process(&mut self, frame: &mut [f32], ctl: &Controls, now: Instant, sink: PacketSink<'_>) {
        // Voice settings changed just now (the sensitivity let go of, say).
        if let Some(s) = ctl.retune.try_lock().and_then(|mut r| r.take()) {
            self.retune(&s);
        }
        // (As it is now: it can be dragged while I talk, see the call's mixer.)
        let gain = ctl.input_gain.get();
        if (gain - 1.0).abs() > 1e-3 {
            for v in frame.iter_mut() {
                *v *= gain;
            }
        }
        if self.settings.echo_cancellation {
            let _ = self.apm.set_stream_delay_ms(self.stream_delay_ms);
        }
        let raw_db = rms_db(&frame[..480]);
        self.scratch.copy_from_slice(&frame[..480]);
        let _ = self.apm.process_capture_f32(&[&self.scratch], &mut [&mut frame[..480]]);
        // (0.16.10) Each minute the speakers played for ten seconds or more, the echo
        // canceller's own figures go in the log, so a log tells what it has to work with: how
        // much weaker the speakers' sound comes back (erl), how much of that its filter takes
        // out (erle: a few dB is a filter that can't keep up), how late (delay), and how far
        // what's played runs ahead of the microphone (ahead: one that creeps from minute to
        // minute is the speakers' clock and the microphone's running apart).
        self.told_frames += 1;
        if self.told_frames >= 6000 {
            if self.settings.echo_cancellation && self.told_played >= 1000 {
                let s = self.apm.statistics();
                tracing::info!(
                    erl_db = ?s.echo_return_loss.map(|v| v.round()),
                    erle_db = ?s.echo_return_loss_enhancement.map(|v| v.round()),
                    delay_ms = ?s.delay_ms,
                    ahead_ms = ?self.echo.as_ref().and_then(|e| e.ahead_ms()).map(|v| (v * 10.0).round() / 10.0),
                    "the echo canceller, this last minute"
                );
            }
            self.told_frames = 0;
            self.told_played = 0;
        }
        self.far = false;
        self.playing = false;
        self.echo_unknown = false;
        self.could = 0.0;
        if let (Some(plain), Some(echo)) = (self.plain.as_mut(), self.echo.as_mut()) {
            use super::mic_echo::Echo;
            let _ = plain.process_capture_f32(&[&self.scratch], &mut [&mut self.plain_out]);
            self.plain_line.extend(self.plain_out.iter().copied());
            for v in self.plain_out.iter_mut() {
                *v = self.plain_line.pop_front().unwrap_or(0.0);
            }
            let needed = echo.needs_canceller();
            // (0.16.12) What's known of the echo, for the canceller: while the speakers are known
            // to be in the microphone it never takes it that there's no echo, and once they're
            // known not to be (or too faintly to hear) it doesn't take them to be as loud as
            // they play (see `startecho`).
            if !pyr_proto::ab::old("startecho") {
                self.apm.set_echo_present(echo.present());
            }
            if let Some(now) = echo.heard(&self.scratch) {
                match now {
                    Echo::None => tracing::info!("the speakers' sound doesn't reach the microphone (headphones): echo cancellation stands aside"),
                    Echo::Found(ms) => tracing::info!(delay_ms = ms, "the speakers' sound reaches the microphone"),
                    Echo::Unknown => tracing::info!("the speakers' sound may reach the microphone: echo cancellation on until it's known"),
                }
            }
            if echo.needs_canceller() != needed && matches!(echo.state(), Echo::Found(_)) {
                tracing::info!("{}", Self::echo_words_of(echo));
            }
            let heard = 10f32.powf(raw_db / 10.0);
            let could = echo.could_be_echo();
            // Over to the echo canceller's sound at once (within these 10 ms); away from it
            // over 100 ms.
            let from = self.aec_share;
            // (Voice isolation: the echo canceller's sound always, as before 0.12.0. Without it,
            // what came back from the speakers is a voice, and isolation and the automatic gain
            // sent it on: in 0.12.0 everyone on voice isolation echoed.)
            let iso = self.settings.noise_suppression == NoiseSuppression::Isolation;
            let to = if iso || echo.needs_canceller() { 1.0 } else { (from - 0.1).max(0.0) };
            if from < 1.0 || to < 1.0 {
                for (i, (v, p)) in frame[..480].iter_mut().zip(&self.plain_out).enumerate() {
                    let share = from + (to - from) * (i as f32 + 1.0) / 480.0;
                    *v = *v * share + p * (1.0 - share);
                }
            }
            self.aec_share = to;
            // (Echo the processing took out isn't my voice turned down.)
            self.far = could * 10.0 > heard;
            self.playing = echo.playing();
            self.echo_unknown = matches!(echo.state(), Echo::Unknown);
            self.headphones = matches!(echo.state(), Echo::None);
            // (Voice isolation: what the speakers account for of the microphone's level, once
            // it's known how much weaker they come back. Not before: till then "could" is
            // everything played, and with headphones none of it is in the microphone.)
            if matches!(echo.state(), Echo::Found(_)) {
                self.could = could;
            }
            // Voice & Video says what's going on.
            let now_told = (match echo.state() {
                Echo::Unknown => 0,
                Echo::Found(_) => 1,
                Echo::None => 2,
            }, iso || echo.needs_canceller());
            if self.told_echo != Some(now_told) {
                self.told_echo = Some(now_told);
                *ctl.echo.lock() = Some(
                    match now_told {
                        (0, _) => "Listening for your speakers in your microphone; until it's known, echo cancellation is on.",
                        (1, _) => "Your speakers can be heard in your microphone, so echo cancellation is on.",
                        (2, true) => "Voice isolation keeps echo cancellation on, headphones or not.",
                        _ => "Your speakers can't be heard in your microphone (headphones), so echo cancellation stands aside: it would only get in your voice's way.",
                    }
                    .to_string(),
                );
            }
        }
        self.apm_db = rms_db(&frame[..480]);

        if let Some(d) = self.dfn.as_mut() {
            // Voice isolation: DeepFilterNet cleans; RNNoise only listens for speech.
            self.pre.copy_from_slice(&frame[..480]);
            self.lsnr = d.process(&mut frame[..480]);
            let src: &[f32] = if self.iso_vad_on_clean { &frame[..480] } else { &self.pre };
            if let Some(dn) = self.denoise.as_mut() {
                for i in 0..480 {
                    self.rn_in[i] = src[i] * 32768.0;
                }
                self.voice_prob = dn.process_frame(&mut self.rn_out, &self.rn_in);
            }
            // (0.16.19) Cold, DeepFilterNet's sound is near silence for a quiet microphone's first
            // words even once they start (40 dB under what went in): RNNoise's cleaning goes out
            // in its place, as late as DeepFilterNet's would, till it's warm (`COLD_WARM_LSNR`).
            // Not while what the speakers play could be what the microphone hears (`far`): there,
            // cold, it takes the others' voices for noise too, and keeps them from going back
            // (the cloud's isowarm, Dec 9: speakers 5 dB down, 0.5 s of them over -45 dBFS in a
            // call's first 2 s, 1.0 with RNNoise's sound out).
            if self.lsnr > COLD_WARM_LSNR {
                self.dfn_warm = true;
            }
            let cold = !self.dfn_warm && now < self.cold_until && !pyr_proto::ab::old("coldstart");
            if cold && self.denoise.is_some() && !self.iso_vad_on_clean {
                self.cold_line.extend(self.rn_out.iter().map(|v| v / 32768.0));
                let rn: Vec<f32> = self.cold_line.drain(..480).collect();
                if !self.far {
                    frame[..480].copy_from_slice(&rn);
                }
            }
        } else if let Some(dn) = self.denoise.as_mut() {
            for i in 0..480 {
                self.rn_in[i] = frame[i] * 32768.0;
            }
            self.voice_prob = dn.process_frame(&mut self.rn_out, &self.rn_in);
            for i in 0..480 {
                frame[i] = self.rn_out[i] / 32768.0;
            }
        }
        let db = rms_db(&frame[..480]);
        if self.denoise.is_some() {
            self.track_speech(now, db, raw_db);
        }
        if self.settings.noise_suppression == NoiseSuppression::Isolation {
            self.isolate(now, &mut frame[..480]);
        }
        // Fast attack, slower release, for a pleasant meter.
        self.level_db = if db > self.level_db { db } else { self.level_db * 0.85 + db * 0.15 };
        ctl.mic_level.store(self.level_db.to_bits(), Ordering::Relaxed);

        let open = self.gate(now, ctl);
        self.stages = [raw_db, self.apm_db, db, rms_db(&frame[..480])];
        // (In the log, for a report someone sends about what they heard, and for the measuring
        // tools: Pyr no longer sends it as a bug report by itself. Blue, Nov 17: "If I can hear a
        // problem, don't report it as a voice bug.")
        if let Some(what) = self.swells.feed(self.stages, open, self.far) {
            let what = format!("{what} ({})", self.echo_words());
            tracing::warn!("{what}");
            *ctl.swelled.lock() = Some(what);
        }
        ctl.transmitting.store(open, Ordering::Relaxed);
        // My voice meter: what goes out, while it does (unless voice meters are off).
        if open && !ctl.meters_off.load(Ordering::Relaxed) {
            if !self.went_out.is_some_and(|t| now.saturating_duration_since(t) < super::METER_FRESH) {
                self.analyzer.clear();
            }
            let bands = self.analyzer.feed(&frame[..480]);
            ctl.mic_meter.set(super::Meter { db: self.level_db, bands }, now);
            self.went_out = Some(now);
        }
        // Something said (not just an open microphone in a quiet room): I'm here.
        if open && self.level_db > -50.0 {
            ctl.last_spoke_ms.store(pyr_proto::now_ms(), Ordering::Relaxed);
        }
        self.acc.extend_from_slice(&frame[..480]);
        if self.acc.len() < 960 {
            return;
        }
        let pcm = std::mem::take(&mut self.acc);
        if open {
            let mut f = 0u8;
            if !self.gate_open {
                // Start of a talkspurt: send the previous 20 ms too so first syllables aren't clipped.
                let prev = self.prev.clone();
                if let Ok(n) = self.encoder.encode_float(&prev, &mut self.encoded) {
                    sink(track::MIC, flags::TALKSPURT, &self.encoded[..n]);
                    self.sent += 1;
                }
                f = 0;
            }
            if let Ok(n) = self.encoder.encode_float(&pcm, &mut self.encoded) {
                sink(track::MIC, f, &self.encoded[..n]);
                self.sent += 1;
            }
        }
        self.gate_open = open;
        self.prev.copy_from_slice(&pcm);
        self.acc = pcm;
        self.acc.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Voice isolation in a noisy room (0.16.9): the dips a near voice must show are as deep as
    /// the room lets it dip, less a margin; a quiet room asks what it always did.
    #[test]
    fn a_near_voice_is_asked_to_dip_only_as_deep_as_the_room_lets_it() {
        assert_eq!(near_dips_in_noise(-22.0, None), NEAR_DIPS_DB);
        assert_eq!(near_dips_in_noise(-22.0, Some(-75.0)), NEAR_DIPS_DB, "a quiet room");
        assert_eq!(near_dips_in_noise(-22.0, Some(-42.0)), 14.0, "a fan 20 dB under you");
        assert_eq!(near_dips_in_noise(-22.0, Some(-36.0)), NEAR_DIPS_MIN_DB, "never under the least");
        // The noise: the quietest tenth of what's heard without speech, once there are 2 s of
        // it (a TV's quieter moments over it don't lift it).
        // After echo cancellation: moved by the middle of what it does to it (here 2 dB down,
        // and now and then 8, as while the others talk).
        let mut n = Noise::default();
        for i in 0..199 {
            let raw = -40.0 + (i % 3) as f32;
            n.add(raw, raw - if i % 4 == 0 { 8.0 } else { 2.0 });
        }
        assert!(n.level.is_none());
        n.add(-40.0, -42.0);
        assert_eq!((n.heard(false), n.heard(true)), (Some(-40.0), Some(-42.0)));
        // What comes and goes (a TV between its words) isn't the room's steady noise.
        let mut tv = Noise::default();
        for i in 0..400 {
            let raw = if i % 3 == 0 { -30.0 } else { -45.0 };
            tv.add(raw, raw);
        }
        assert!(tv.level.is_none() && tv.heard(true).is_none());
        // A call: you pause, and listen; known once there are 10 s.
        let mut call = Quiet::default();
        for i in 0..999 {
            call.add(i % 2 == 0);
        }
        assert!(!call.often(), "not yet: under 10 s");
        call.add(true);
        assert!(call.often());
        // A TV talking on: seldom quiet, and the last 30 s are what count.
        for i in 0..3000 {
            call.add(i % 10 == 0);
        }
        assert!(!call.often(), "a tenth of the time quiet");
        for i in 0..3000 {
            call.add(i % 4 == 0);
        }
        assert!(call.often(), "a quarter");
    }

    /// The echo canceller is tuned as 0.13.28 tuned it (read off its own `tune_aec3`), and since
    /// 0.16.11 for both ends talking (its two filters: `tune_aec3_both_talk`): nothing more,
    /// nothing less.
    #[test]
    fn the_echo_canceller_is_tuned_as_0_13_28_tuned_it_and_for_both_ends_talking() {
        let mut c = sonora::config::EchoCanceller3Config::default();
        let d = c.clone();
        tune_aec3(&mut c);
        // (Both ends talking: the filters, and only them. The test below has what they're set to.)
        let mut both = d.clone();
        tune_aec3_both_talk(&mut both);
        assert_eq!(format!("{:?}", c.filter), format!("{:?}", both.filter));
        assert_ne!(format!("{:?}", c.filter), format!("{:?}", d.filter));
        c.filter = d.filter.clone();
        assert!(!c.ep_strength.echo_can_saturate);
        assert_eq!((c.ep_strength.default_gain, c.ep_strength.default_len, c.ep_strength.nearend_len), (0.1, 0.5, 0.5));
        // (0.16.12, `startecho`) At a call's start, until its filter can be used, it takes the
        // echo to be as loud as what's played (WebRTC's own default_gain), not 20 dB weaker.
        assert_eq!((c.ep_strength.initial_gain, d.ep_strength.initial_gain), (Some(1.0), None));
        // (0.16.19, `aecnone`) With none of it heard coming back, 40 dB weaker than played.
        assert_eq!((c.ep_strength.absent_gain, d.ep_strength.absent_gain), (Some(0.01), None));
        assert_eq!(format!("{:?}", c.suppressor.normal_tuning), format!("{:?}", d.suppressor.nearend_tuning));
        assert_eq!(c.suppressor.high_frequency_suppression.bands_in_limiting_gain, 0);
        // And nothing else.
        let mut back = c.clone();
        back.ep_strength = d.ep_strength.clone();
        back.suppressor.normal_tuning = d.suppressor.normal_tuning.clone();
        back.suppressor.high_frequency_suppression.bands_in_limiting_gain = d.suppressor.high_frequency_suppression.bands_in_limiting_gain;
        assert_eq!(format!("{back:?}"), format!("{d:?}"));
    }

    /// The fix for both ends talking (0.16.10) sets the two filters' length and how they're
    /// compared, settings AEC3's own check passes, and nothing else.
    #[test]
    fn the_both_talk_fix_sets_the_filters_length_and_how_they_are_compared() {
        let mut c = sonora::config::EchoCanceller3Config::default();
        let d = c.clone();
        tune_aec3_both_talk(&mut c);
        assert_eq!((c.filter.refined.length_blocks, c.filter.coarse.length_blocks), (25, 25));
        let cmp = &c.filter.comparison;
        assert_eq!((cmp.smoothing, cmp.nearend_ratio, cmp.diverged_margin, cmp.coarse_output_margin, cmp.refined_off_margin), (0.9, 2.0, 2.0, 0.5, 0.8));
        // (Clocks found to run apart: WebRTC's own length, 13 blocks, and comparisons.)
        assert_eq!((c.filter.clock_drift_length_blocks, d.filter.clock_drift_length_blocks, d.filter.refined.length_blocks), (13, 0, 13));
        assert!(c.clone().validate(), "settings AEC3 would change");
        let mut back = c.clone();
        back.filter = d.filter.clone();
        assert_eq!(format!("{back:?}"), format!("{d:?}"));
        // (And unset, the comparison is WebRTC's own: a block at a time, any smaller, a tenth.)
        let cmp = &d.filter.comparison;
        assert_eq!((cmp.smoothing, cmp.nearend_ratio, cmp.diverged_margin, cmp.coarse_output_margin, cmp.refined_off_margin), (0.0, 0.0, 1.0, 0.9, 1.0));
    }

    /// Feeds `ms` of steady noise at about -25 dBFS: the sizes of the packets sent, and whether
    /// the microphone is open at the end.
    fn feed(cap: &mut CapturePipeline, ctl: &Controls, now: &mut Instant, seed: &mut u32, ms: u64) -> (Vec<usize>, bool) {
        let mut sizes = Vec::new();
        for _ in 0..ms / 10 {
            let mut frame: Vec<f32> = (0..480)
                .map(|_| {
                    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (*seed >> 8) as f32 / (1u32 << 24) as f32 * 0.2 - 0.1
                })
                .collect();
            cap.process(&mut frame, ctl, *now, &mut |_, _, p: &[u8]| sizes.push(p.len()));
            *now += Duration::from_millis(10);
        }
        (sizes, ctl.transmitting.load(Ordering::Relaxed))
    }

    #[test]
    fn voice_settings_change_while_the_sound_flows() {
        let base = Settings {
            noise_suppression: NoiseSuppression::Off,
            echo_cancellation: false,
            auto_gain: false,
            vad_auto: false,
            vad_threshold_db: -40.0,
            voice_bitrate_kbps: 24,
            ..Settings::default()
        };
        let mut cap = CapturePipeline::new(&base).unwrap();
        let ctl = Controls::default();
        let (mut now, mut seed) = (Instant::now(), 7u32);
        let (sent, open) = feed(&mut cap, &ctl, &mut now, &mut seed, 600);
        assert!(open && sent.len() > 20, "louder than the sensitivity: heard ({} packets)", sent.len());
        let small = sent[5..].iter().sum::<usize>() as f32 / (sent.len() - 5) as f32;

        // The sensitivity let go of above the noise: it stops getting through (after the
        // usual 400 ms for the ends of words), with nothing started again.
        *ctl.retune.lock() = Some(Settings { vad_threshold_db: -15.0, ..base.clone() });
        let (_, open) = feed(&mut cap, &ctl, &mut now, &mut seed, 600);
        assert!(!open, "quieter than the new sensitivity");
        assert!(ctl.retune.lock().is_none(), "taken up");
        let (sent, _) = feed(&mut cap, &ctl, &mut now, &mut seed, 300);
        assert!(sent.is_empty(), "nothing sent");

        // Better voice quality: bigger packets straight away.
        *ctl.retune.lock() = Some(Settings { voice_bitrate_kbps: 128, ..base.clone() });
        let (sent, open) = feed(&mut cap, &ctl, &mut now, &mut seed, 600);
        assert!(open, "heard again");
        let big = sent[5..].iter().sum::<usize>() as f32 / (sent.len() - 5) as f32;
        assert!(big > small * 2.0, "{small} bytes a packet at 24 kbps, {big} at 128 kbps");

        // Push to talk, with the key up: quiet once its release delay is over.
        *ctl.retune.lock() = Some(Settings { input_mode: InputMode::PushToTalk, ptt_release_ms: 100, ..base.clone() });
        let (_, open) = feed(&mut cap, &ctl, &mut now, &mut seed, 200);
        assert!(!open, "push to talk, key not held");
        ctl.ptt_down.store(true, Ordering::Relaxed);
        let (_, open) = feed(&mut cap, &ctl, &mut now, &mut seed, 100);
        assert!(open, "key held");
    }

    /// With headphones (nothing played comes back), echo cancellation stands aside, except
    /// with voice isolation, which keeps it on: 0.12.0 let it stand aside there too, and
    /// everyone on voice isolation echoed.
    #[test]
    fn voice_isolation_keeps_echo_cancellation_on() {
        for (ns, stays_on) in [(NoiseSuppression::Isolation, true), (NoiseSuppression::Standard, false)] {
            let settings = Settings { noise_suppression: ns, ..Settings::default() };
            let mut cap = CapturePipeline::new(&settings).unwrap();
            let ctl = Controls::default();
            let mut now = Instant::now();
            let (mut a, mut b) = (1u32, 99u32);
            let mut noise = |x: &mut u32, amp: f32| {
                *x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (*x >> 8) as f32 / (1u32 << 24) as f32 * 2.0 * amp - amp
            };
            for _ in 0..1_500 {
                let played: Vec<f32> = (0..960).map(|_| noise(&mut a, 0.1)).collect();
                cap.render(&played);
                let mut frame: Vec<f32> = (0..480).map(|_| noise(&mut b, 0.05)).collect();
                cap.process(&mut frame, &ctl, now, &mut |_, _, _: &[u8]| {});
                now += Duration::from_millis(10);
            }
            assert_eq!(cap.echo_state(), Some(super::super::mic_echo::Echo::None), "{ns:?}: headphones");
            assert_eq!(cap.aec_share == 1.0, stays_on, "{ns:?}: {}", cap.aec_share);
        }
    }

    /// Voice isolation learns your level from your speech, never from what the speakers could
    /// account for: half a minute of someone else's voice coming back from them, quieter than
    /// yours, doesn't make it "you" (it did: their own voice went back to them as an echo).
    /// Nor from a voice across the room (a TV: it doesn't dip between syllables as one at the
    /// microphone does). A quieter voice that sounds near, with nothing playing, still does
    /// (you moved away from the microphone).
    #[test]
    fn isolation_never_takes_the_speakers_or_a_tv_for_you() {
        let settings = Settings { noise_suppression: NoiseSuppression::Isolation, ..Settings::default() };
        for (far, near, relearns) in [(true, true, false), (false, true, true), (false, false, false)] {
            let mut cap = CapturePipeline::new(&settings).unwrap();
            let now = Instant::now();
            cap.iso_ref_db = -25.0;
            cap.iso_levels = Levels::default();
            // Speech 20 dB under yours, for 40 s.
            cap.raw_recent = [10f32.powf(-4.5); 5];
            cap.voice_prob = 0.95;
            cap.speech_until = now + Duration::from_secs(3600);
            cap.warm_speech_until = cap.speech_until;
            cap.far = far;
            cap.playing = far;
            // (Told by the speech going on: see `track_speech`.)
            cap.near_like = near;
            cap.near_fresh = near;
            let mut frame = vec![0.01f32; 480];
            for _ in 0..4_000 {
                cap.isolate(now, &mut frame);
            }
            if relearns {
                assert!((cap.iso_ref_db + 45.0).abs() < 1.0, "a quieter voice that sounds near, nothing playing: you, now ({})", cap.iso_ref_db);
            } else {
                assert_eq!(cap.iso_ref_db, -25.0, "what the speakers could account for, or a voice across the room, isn't you (far {far}, near {near})");
                // (And it isn't let through as yours meanwhile.)
                assert!(cap.iso_gain < 0.1, "turned far down ({})", cap.iso_gain);
            }
        }
    }

    /// A long call with a TV on (Blue, Nov 24: Mag's mother's TV came through more and more,
    /// till he chose his microphone again): while a voice across the room has been heard lately,
    /// speech a few dB under your level, sounding far and no louder than that voice (the TV's
    /// louder syllables), teaches nothing about your level. It used to, and your level crept
    /// down to the TV's. Speech that close to your level and clearly louder than the TV still
    /// does (you, a little quieter), as with no voice across the room heard.
    #[test]
    fn a_tv_heard_lately_doesn_t_teach_isolation_your_level() {
        let settings = Settings { noise_suppression: NoiseSuppression::Isolation, ..Settings::default() };
        // (The voice across the room's loudest, if one was heard lately; whether it's learned.)
        for (tv_db, learned) in [(Some(-28.5f32), false), (Some(-37.0), true), (None, true)] {
            let mut cap = CapturePipeline::new(&settings).unwrap();
            let now = Instant::now();
            cap.iso_ref_db = -25.0;
            cap.iso_levels = Levels::default();
            if let Some(d) = tv_db {
                another_voice(&mut cap);
                cap.far_voice_at = Some(now);
                cap.far_voice_db = d;
            }
            // Speech 3.5 dB under yours, sounding far, for 40 s.
            cap.raw_recent = [10f32.powf(-2.85); 5];
            cap.voice_prob = 0.95;
            cap.speech_until = now + Duration::from_secs(3600);
            cap.warm_speech_until = cap.speech_until;
            cap.near_like = false;
            cap.near_fresh = false;
            let mut frame = vec![0.01f32; 480];
            for _ in 0..4_000 {
                cap.isolate(now, &mut frame);
            }
            if learned {
                assert!((cap.iso_ref_db + 28.5).abs() < 1.0, "you, a little quieter (a TV's loudest {tv_db:?}): {}", cap.iso_ref_db);
            } else {
                assert_eq!(cap.iso_ref_db, -25.0, "a TV heard lately: its louder syllables aren't your level");
                assert!(cap.iso_gain < 0.1, "nor let through as yours ({})", cap.iso_gain);
            }
        }
    }

    /// A phrase after a pause, a little softer than your usual, starts as yours at once when the
    /// voice heard last was yours, as 0.13.28's did (Blue, Nov 19: "it's cutting off the
    /// beginning of each of my words"); with another voice in the room (a TV) it waits, as 0.16.1
    /// did, to be nearly as loud as you or to sound near, or (0.16.23) to stand out as near.
    #[test]
    fn a_phrase_after_a_pause_starts_as_yours_unless_a_tv_was_heard() {
        let settings = Settings { noise_suppression: NoiseSuppression::Isolation, ..Settings::default() };
        // (Whether a TV's on, and how far the phrase stands out: a TV's own words, 8 dB; you, 20.)
        for (tv, lsnr) in [(false, 8.0), (true, 8.0), (true, 20.0)] {
            let mut cap = CapturePipeline::new(&settings).unwrap();
            assert!(cap.has_dfn(), "voice isolation's noise remover");
            let t0 = Instant::now();
            cap.iso_ref_db = -25.0;
            // The last 3 s of speech heard: yours, syllables at -22 dBFS and the gaps at -60.
            for i in 0..SPEECH_HIST {
                cap.speech_hist[i] = if i % 3 == 0 { -60.0 } else { -22.0 };
                cap.speech_mine[i] = true;
            }
            cap.speech_n = SPEECH_HIST;
            if tv {
                another_voice(&mut cap);
            }
            // Five seconds' pause, then a phrase 8 dB under your usual level.
            let mut started = None;
            for k in 0..30u64 {
                let now = t0 + Duration::from_secs(5) + Duration::from_millis(10 * k);
                cap.voice_prob = 0.95;
                cap.lsnr = lsnr;
                cap.apm_db = -33.0;
                cap.track_speech(now, -33.0, -33.0);
                let mut frame = vec![0.01f32; 480];
                cap.isolate(now, &mut frame);
                if started.is_none() && now < cap.mine_until {
                    started = Some(k);
                }
            }
            if tv && lsnr < 10.0 {
                assert_eq!(started, None, "a TV in the room: a softer phrase that doesn't stand out waits");
            } else {
                assert!(started.is_some_and(|k| k <= 3), "yours at once, as its 50 ms level comes within 12 dB of yours (a TV {tv}: {started:?})");
            }
        }
    }

    /// Puts another voice in the room (a TV), as `track_speech` hears one: see `Others`.
    fn another_voice(cap: &mut CapturePipeline) {
        for _ in 0..OTHERS_LEAST {
            cap.others.add(true);
        }
        assert!(cap.others.heard());
    }

    /// Speech at the microphone: `secs` of syllables (200 ms at `db`, 60 ms 13 dB down: a room's
    /// dips, not a near voice's) that stands out by `lsnr` dB. How much of it went out as yours.
    fn say(cap: &mut CapturePipeline, now: &mut Instant, secs: f32, db: f32, lsnr: f32) -> f32 {
        let n = (secs * 100.0) as usize;
        let mut yours = 0;
        for i in 0..n {
            let db = if i % 26 < 20 { db } else { db - 13.0 };
            cap.voice_prob = 0.95;
            cap.lsnr = lsnr;
            cap.apm_db = db;
            cap.track_speech(*now, db, db);
            cap.isolate(*now, &mut [0.01f32; 480]);
            yours += (*now < cap.mine_until) as usize;
            *now += Duration::from_millis(10);
        }
        yours as f32 / n as f32
    }

    /// A pause: only the room's hiss.
    fn hush(cap: &mut CapturePipeline, now: &mut Instant, secs: f32, db: f32) {
        for _ in 0..(secs * 100.0) as usize {
            cap.voice_prob = 0.02;
            cap.lsnr = -15.0;
            cap.apm_db = db;
            cap.track_speech(*now, db, db);
            cap.isolate(*now, &mut [0.0001f32; 480]);
            *now += Duration::from_millis(10);
        }
    }

    /// Blue, Dec 22: "sometimes I have to get very close to my mic for Pyr to pick up my voice. I
    /// can even see with the voice visualizer that my voice isn't registering." Close to the
    /// microphone as the call starts (a loud hello, too), then sat back, 15 dB quieter and
    /// sounding as far as a TV does by its dips: every phrase goes out, and nobody's own voice is
    /// ever heard as a TV. (Before, not one of them did: too quiet to be you, and then a voice
    /// across the room, which each phrase refused went on being.)
    #[test]
    fn your_voice_registers_when_you_sit_back_from_the_microphone() {
        let settings = Settings { noise_suppression: NoiseSuppression::Isolation, ..Settings::default() };
        let mut cap = CapturePipeline::new(&settings).unwrap();
        assert!(cap.has_dfn(), "voice isolation's noise remover");
        let mut now = Instant::now();
        // (Close, it dips as a near voice does: your level's learned.)
        cap.dfn_warm = true;
        for _ in 0..4 {
            for _ in 0..12 {
                say(&mut cap, &mut now, 0.2, -18.0, 30.0);
                say(&mut cap, &mut now, 0.06, -50.0, 30.0);
            }
            hush(&mut cap, &mut now, 2.0, -62.0);
        }
        assert!((cap.iso_ref_db + 18.0).abs() < 2.0, "your level, close: {}", cap.iso_ref_db);
        for phrase in 0..12 {
            let went = say(&mut cap, &mut now, 3.0, -33.0, 16.0);
            assert!(went > 0.98, "phrase {phrase} from further back: {:.0}% of it went out (your level then {:.0})", went * 100.0, cap.iso_ref_db);
            assert!(!cap.others.heard() && !cap.far_voice_heard(now), "your own voice isn't a TV");
            hush(&mut cap, &mut now, 2.0, -62.0);
        }
        // (And your level went with you.)
        assert!((cap.iso_ref_db + 33.0).abs() < 2.0, "your level, sat back: {}", cap.iso_ref_db);
    }

    /// The other way round: a TV across the room, as loud as you are from where you sit back
    /// (12 dB under you, close), doesn't stand out, and stays in, before and after it's known for a
    /// TV. Your own voice over it, sat back or not, goes out.
    #[test]
    fn a_tv_across_the_room_doesn_t_stand_out_and_you_do() {
        let settings = Settings { noise_suppression: NoiseSuppression::Isolation, ..Settings::default() };
        let mut cap = CapturePipeline::new(&settings).unwrap();
        let mut now = Instant::now();
        cap.dfn_warm = true;
        cap.iso_ref_db = -21.0;
        for _ in 0..300 {
            cap.iso_levels.add(-21.0);
        }
        // The TV's words: mostly standing out not at all, now and then a little.
        let mut out = 0.0;
        for i in 0..60 {
            out += say(&mut cap, &mut now, 0.5, -33.0, if i % 5 == 0 { 9.0 } else { -12.0 });
        }
        assert!(cap.others.heard(), "another voice in the room");
        assert!(out / 60.0 < 0.1, "the TV went out for {:.0}% of it", out / 60.0 * 100.0);
        // You, from 45 cm: as loud as the TV is, standing out.
        let went = say(&mut cap, &mut now, 3.0, -31.0, 19.0);
        assert!(went > 0.95, "you over the TV: {:.0}% went out", went * 100.0);
        // A minute after it's off, it's forgotten.
        hush(&mut cap, &mut now, 61.0, -62.0);
        assert!(!cap.others.heard(), "the TV's been off a minute");
    }

    /// What counts as another voice in the room: sure to be speech and not standing out at all,
    /// a second of it in a minute; but not what's hardly over a fan's noise (your own voice, sat
    /// back in a loud room, stands out little there), nor what the speakers could be playing.
    #[test]
    fn another_voice_in_the_room_is_told_by_itself() {
        let settings = Settings { noise_suppression: NoiseSuppression::Isolation, ..Settings::default() };
        for (what, noise, far, heard) in [("a quiet room", -62.0, false, true), ("a loud fan", -42.0, false, false), ("the speakers playing", -62.0, true, false)] {
            let mut cap = CapturePipeline::new(&settings).unwrap();
            let mut now = Instant::now();
            hush(&mut cap, &mut now, 5.0, noise);
            cap.far = far;
            cap.playing = far;
            // (Two seconds of faint talk, all of it speech to RNNoise.)
            say(&mut cap, &mut now, 0.1, -33.0, 5.0);
            say(&mut cap, &mut now, 2.0, -33.0, -12.0);
            assert_eq!(cap.others.heard(), heard, "{what}");
        }
        // The others talking out of the speakers for two minutes doesn't make it forget a TV.
        let mut cap = CapturePipeline::new(&settings).unwrap();
        let mut now = Instant::now();
        say(&mut cap, &mut now, 2.0, -33.0, -12.0);
        assert!(cap.others.heard());
        (cap.far, cap.playing) = (true, true);
        say(&mut cap, &mut now, 120.0, -25.0, 15.0);
        assert!(cap.others.heard(), "the TV's still there after them");
        // Your own quiet moments, with something clear in the 300 ms before them, aren't.
        let mut you = Others::default();
        for i in 0..6000 {
            you.hear(0.95, if i % 30 == 0 { 20.0 } else { -10.0 }, true);
        }
        assert_eq!(you.count, 0);
        // A second of it in a minute is enough; and only the last minute counts.
        let mut o = Others::default();
        for i in 0..6000 {
            o.hear(if i < 99 { 0.95 } else { 0.1 }, -10.0, true);
        }
        assert!(!o.heard(), "99 of the 100");
        for _ in 0..98 {
            o.hear(0.1, -10.0, true);
        }
        for _ in 0..98 {
            o.hear(0.95, -10.0, true);
        }
        assert_eq!(o.count, 98, "the first of them are a minute old by now");
        o.hear(0.95, -10.0, true);
        o.hear(0.95, -10.0, true);
        assert!(o.heard());
    }

    /// With headphones nothing the others say can come back, so their talking doesn't make voice
    /// isolation strict with you (0.16.23); out of speakers it does, as before.
    #[test]
    fn the_others_talking_in_your_headphones_doesn_t_make_it_strict_with_you() {
        let settings = Settings { noise_suppression: NoiseSuppression::Isolation, ..Settings::default() };
        for headphones in [true, false] {
            let mut cap = CapturePipeline::new(&settings).unwrap();
            let mut now = Instant::now();
            cap.dfn_warm = true;
            cap.iso_ref_db = -21.0;
            cap.playing = true;
            cap.headphones = headphones;
            // Ten dB under your level, over them, sounding no nearer than a room lets it.
            let went = say(&mut cap, &mut now, 3.0, -31.0, 18.0);
            if headphones {
                assert!(went > 0.95, "headphones: {:.0}% went out", went * 100.0);
            } else {
                assert!(went < 0.05, "speakers: it could be them coming back ({:.0}%)", went * 100.0);
            }
        }
    }

    /// The others' voices out of loud speakers by the microphone are as loud there as you are:
    /// that doesn't make the sound going on yours (0.15.0: with a TV on behind you, each of
    /// their louder syllables opened the microphone on the TV and on what was left of them).
    /// Your own voice over them still does.
    #[test]
    fn isolation_goes_by_what_the_speakers_don_t_account_for() {
        let settings = Settings { noise_suppression: NoiseSuppression::Isolation, ..Settings::default() };
        // (How loud the speakers could be in the microphone, dBFS; whether what's heard is you.)
        for (speakers_db, yours) in [(-25.5f32, false), (-30.0, true), (-100.0, true)] {
            let mut cap = CapturePipeline::new(&settings).unwrap();
            let now = Instant::now();
            cap.iso_ref_db = -25.0;
            // As loud as you at the microphone, and speech (the TV's, say).
            cap.raw_recent = [10f32.powf(-2.5); 5];
            cap.echo_recent = [10f32.powf(speakers_db / 10.0); 5];
            cap.voice_prob = 0.95;
            cap.speech_until = now + Duration::from_secs(3600);
            cap.warm_speech_until = cap.speech_until;
            cap.far = speakers_db > -90.0;
            cap.playing = cap.far;
            let mut frame = vec![0.01f32; 480];
            for _ in 0..200 {
                cap.isolate(now, &mut frame);
            }
            if yours {
                assert_eq!(cap.iso_gain, 1.0, "you, over speakers at {speakers_db} dBFS in the microphone");
            } else {
                assert!(cap.iso_gain < 0.1, "the speakers alone at {speakers_db} dBFS aren't you ({})", cap.iso_gain);
            }
            // (And what the speakers play teaches nothing about your level.)
            if cap.far {
                assert_eq!(cap.iso_ref_db, -25.0);
            }
        }
    }

    /// Switching between the echo canceller's sound and the plain processing's mixes the two
    /// for 100 ms: they must line up, or the voice would sound hollow while it does.
    #[test]
    fn the_plain_and_echo_cancelled_sound_line_up() {
        for settings in [
            Settings::default(),
            Settings { noise_suppression: NoiseSuppression::Standard, ..Settings::default() },
            Settings { auto_gain: false, ..Settings::default() },
            Settings { noise_suppression: NoiseSuppression::Standard, auto_gain: false, ..Settings::default() },
            Settings { noise_suppression: NoiseSuppression::Off, auto_gain: false, ..Settings::default() },
        ] {
            let mut aec = processing(&settings, true);
            let mut plain = processing(&settings, false);
            let mut seed = 11u32;
            let (mut a_out, mut p_out) = (Vec::new(), Vec::new());
            let silence = vec![0f32; 480];
            let mut lp = 0f32;
            for k in 0..300 {
                // Talking-like bursts of colored noise.
                let frame: Vec<f32> = (0..480)
                    .map(|i| {
                        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        lp += 0.3 * ((seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0 - lp);
                        let t = (k * 480 + i) as f32 / 48_000.0;
                        if (t * 1.3).fract() < 0.6 { 0.2 * lp } else { 0.0 }
                    })
                    .collect();
                let mut out = vec![0f32; 480];
                let _ = aec.process_render_f32(&[&silence], &mut [&mut vec![0f32; 480]]);
                let _ = aec.process_capture_f32(&[&frame], &mut [&mut out]);
                a_out.extend_from_slice(&out);
                let _ = plain.process_capture_f32(&[&frame], &mut [&mut out]);
                p_out.extend_from_slice(&out);
            }
            // (Held back as `process` holds it.)
            let p_out: Vec<f32> = std::iter::repeat_n(0.0, AEC_LATENCY).chain(p_out).take(a_out.len()).collect();
            // From 1 s on: how alike they are, a few samples either way.
            let alike = |lag: i64| -> f64 {
                let (mut ab, mut aa, mut bb) = (0f64, 0f64, 0f64);
                for i in 48_000..a_out.len() - 500 {
                    let a = a_out[i] as f64;
                    let b = p_out[(i as i64 + lag) as usize] as f64;
                    ab += a * b;
                    aa += a * a;
                    bb += b * b;
                }
                ab / (aa * bb).sqrt().max(1e-20)
            };
            let best = (-480..=480).max_by(|a, b| alike(*a).total_cmp(&alike(*b))).unwrap();
            assert_eq!(best, 0, "{:?}: the plain sound is {best} samples off", settings.noise_suppression);
            assert!(alike(0) > 0.99, "not alike: {:.3}", alike(0));
        }
    }
}
