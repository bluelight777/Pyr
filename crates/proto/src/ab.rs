//! Side-by-side tests of how calls behave over slow or far-away networks: `PYR_AB` (a comma
//! list) puts back how some part of the media worked before 0.8.0, one at a time, so the old
//! and new ways can be measured back to back with only that one thing different. Nobody else
//! sets it; unset, everything works the new way.
//!
//! The parts: `jitter` (voice: pauses counted as jitter), `recv` (video: a missing frame waited
//! for 120 ms or 8 frames), `pace` (video: at most ~120 ms of frames in flight),
//! `adapt` (video: the preset's size, frame rate and bitrate, whatever the network),
//! `scenecut` (video: a keyframe at every big change), `fair` (QUIC: frames sent side by side),
//! `dgram` (QUIC: seconds of sound queued), `feedback` (server: no reports on viewers),
//! `shed` (server: a viewer counted as stuck after 350 ms plus a round trip), `isoref` (voice
//! isolation: your usual level followed louder moments quickly, before 0.9.1), `aectune` (echo
//! cancellation: WebRTC's own settings, before 0.11.0), `aecsat` (it took a microphone that
//! clipped to be all echo, before 0.12.0), `aecpath` (its sound went out even with headphones,
//! before 0.12.0), `aecmask` (it took out what was left of the echo wherever it was a third as
//! loud as your voice, before 0.12.0), `cabac` (screen shares in H.264's Baseline profile with
//! CAVLC, before 0.13.21), `sharp` (text made smaller with a bilinear filter, before 0.13.21),
//! `ladder` (a share sent smaller when the road can't carry it, before 0.13.22: since, it keeps
//! its size and lowers its frame rate), `tvgate` (voice isolation told you from a voice across
//! the room by level only, before 0.14.2), `isoecho` (it went by the microphone's whole level,
//! the speakers' sound in it too, before 0.15.1), `isostart` (every phrase after a pause
//! started strict, as if a TV were on, before 0.16.2), `isonoise` (it asked a near voice to dip
//! as deep in a room with a fan's noise as in a quiet one, before 0.16.11), `bothtalk` (echo
//! cancellation: AEC3's two filters as published, 52 ms long and compared a block at a time,
//! before 0.16.11), `startecho` (at a call's start, until its filter had learned the room, the
//! echo canceller took the speakers' sound to come back 20 dB weaker than it's played, and could
//! take it that none did while Pyr had found it in the microphone, before 0.16.12), `aecnone`
//! (with headphones, once Pyr's own detector had heard none of what's played come back, the echo
//! canceller still took it to come back 20 dB weaker than played: your voice turned down under
//! the others' in a call's first seconds, until the detector was sure, before 0.16.19),
//! `isosure` (voice isolation: a phrase that didn't sound near started as yours only within 3 dB
//! of your usual level, the speakers playing or not, so in a room with some noise only your
//! loudest words got through, before 0.16.19), `isonear` (voice isolation went by how loud a voice
//! was against your loudest, and by its dips: sat back from the microphone, or after one loud
//! hello, you were taken for someone across the room, before 0.16.23).
//!
//! `PYR_CC=cubic` puts back QUIC's CUBIC congestion control instead of BBR (see [`bbr`]).
//!
//! `PYR_FIX` (a comma list) is the other way round: fixes that are in the program but held back,
//! off unless named there, until they've been tried on a real PC against the release before
//! (see [`fix`]).

use std::sync::OnceLock;

/// Whether `part` works the way it did before (see the module's documentation).
pub fn old(part: &str) -> bool {
    static PARTS: OnceLock<Vec<String>> = OnceLock::new();
    PARTS
        .get_or_init(|| crate::env_var("AB").map(|v| v.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()).unwrap_or_default())
        .iter()
        .any(|p| p == part || p == "all")
}

/// Whether the held-back fix `part` is turned on (`PYR_FIX`, a comma list; unset, none is).
///
/// Voice and screen sharing work exactly as 0.13.28 did (Blue: "please make it identical to what
/// it is now"); a fix that would change what they do is kept in behind this until it's been
/// tried on a real PC, A/B against 0.13.28, and Blue asks for it. The fixes: `pcgate` (with
/// headphones, the PC's own sound isn't handed to the echo canceller: bug reports 657 to 675).
/// Two more were held back here and are everyone's since 0.16.11 (Blue, Nov 29: "if it doesn't
/// have the fix built in, fix it."; [`old`] puts back the way before): `isonoise` (0.16.9: voice
/// isolation allows for the room's noise in telling your voice from a voice across the room:
/// Blue, Nov 28, "I have to be really close to my mic") and `bothtalk` (0.16.10: on speakers,
/// the echo canceller keeps the room it has learned while both ends talk, and learns 100 ms of
/// it: Blue, Nov 28, "the echo is back mainly when Mag/Chimbita speaks or coughs"). Naming them
/// in `PYR_FIX` still does no harm.
pub fn fix(part: &str) -> bool {
    static PARTS: OnceLock<Vec<String>> = OnceLock::new();
    PARTS
        .get_or_init(|| crate::env_var("FIX").map(|v| v.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()).unwrap_or_default())
        .iter()
        .any(|p| p == part)
}

/// QUIC connections use BBR congestion control (0.8.0), unless `PYR_CC=cubic`.
///
/// CUBIC (QUIC's usual one) halves what it sends at every lost packet, so on a long road with
/// a little loss (Australia to a server in the US: a 200 ms round trip, a packet in a thousand
/// lost) it couldn't keep a 3 Mbit/s screen share going: frames piled up behind it and
/// arrived a second late. BBR goes by the bandwidth and round trip it measures instead.
/// Measured with the same share over that road, emulated, with only this different: 9
/// freezes in 50 s and the slowest 5% of frames 0.9 s late or more with CUBIC; none, and
/// 0.29 s, with BBR. On a short road (8 ms) it did as well or better.
pub fn bbr() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !crate::env_var("CC").is_some_and(|v| v.eq_ignore_ascii_case("cubic")))
}
