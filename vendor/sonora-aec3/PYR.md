# sonora-aec3 0.2.0, as Pyr uses it

A copy of [sonora-aec3](https://crates.io/crates/sonora-aec3) 0.2.0 (BSD-3-Clause, see
`LICENSE`), the Rust port of WebRTC's echo canceller (AEC3), with one addition in two
settings: `filter.comparison` (`config::FilterComparison`), how the canceller's two adaptive
filters are told apart, and `filter.clock_drift_length_blocks`, what becomes of them while
the microphone's and the speakers' clocks run apart. Unset, which is how it starts, every
comparison and length is WebRTC's own and so is the sound: the published crate's, byte for
byte (twelve five-minute scenes through both: speech and music; rooms dry and ringing, the
speakers quiet and loud; the room and the volume changing; the clocks 20 and 100 parts in a
million apart). The rest is as published (its `Cargo.lock` left out).

## Why

AEC3 learns the path from the speakers to the microphone with two filters: a fast, coarse one,
and a careful, refined one whose output is what goes on. It compares them a block (4 ms) at a
time. Wherever the coarse filter's error is the smaller in a band, the refined filter is taken
to have lost the echo path there and is let adapt fast; and whenever the coarse filter's error
is a tenth smaller over a block, its output goes on in place of the refined one's.

That's right when the room has changed. But while someone talks at the microphone as well
(both ends talking), the coarse filter's error is often the smaller for no better reason than
that it adapts fast enough to take some of the talker's own voice out with whatever the
speakers happen to be playing. The refined filter then unlearns the room, in about half the
bands at any moment, and for one block in six what goes on is the coarse filter's: less of the
talker, more of the others' echo. Blue, Nov 28 2026, on speakers with friends on speakers:
"the echo is back mainly when Mag/Chimbita speaks or coughs, I can hear myself when speaking."

## What's set

- `smoothing`: the two filters' errors (each band's, and over all), the microphone's power and
  the filters' echo estimate are kept from block to block, so what's compared is the last ten
  blocks or so, not one.
- `nearend_ratio`: while the microphone's power is over this many times the echo estimate, the
  near end is taken to be active, and only then:
  - `diverged_margin`: a band of the refined filter has lost the path only where the coarse
    filter's error is this many times smaller;
  - `coarse_output_margin`: the coarse filter's output goes on only when its error is under
    this share of the refined one's;
  - `refined_off_margin`: or, its error being the smaller at all, when the microphone's own
    power is under this share of the refined filter's error (the refined filter adds more
    than it takes out).

  With only echo at the microphone the margins are WebRTC's (any smaller, a tenth, any), so a
  room that changes is followed as before.
- `clock_drift_length_blocks`: an echo path that never stops moving (a USB microphone and
  the PC's speakers, each on its own clock) is one that a longer filter, or one held to what
  it has learned, falls behind. AEC3 tells for itself when the clocks run apart (its delay
  estimates stepping one way: found within half a minute at 20 and at 100 parts in a
  million, and not once in the rooms without). While it does, and for five minutes after, the
  two filters are this long at most and compared as WebRTC compares them, whatever
  `comparison` says: AEC3 as published, from then on.

Pyr sets them, with filters of 25 blocks (100 ms) in place of 13, and 13 while the clocks run
apart, behind `PYR_FIX=bothtalk` (`crates/engine/src/audio/capture.rs`,
`tune_aec3_both_talk`, with what it measured).

## And at a call's start (Pyr 0.16.12)

Until its own filter can be used (its delay found, or the filter seen to converge), AEC3 takes
what's left of the echo to be what's played times `ep_strength.default_gain` squared; Pyr's
`default_gain` is 0.1, and the echo got through for the first second or so of a call (Blue,
Nov 29: "it seems to happen at the beginning, then the echo goes away"). Two more additions:
`ep_strength.initial_gain` (the gain taken until the linear estimate has first been usable;
None, as published, by default), and `set_echo_present` (through `BlockProcessor`,
`EchoRemover`, `AecState`): what the caller's own detector knows of the echo. `Some(true)`, the
speakers are in the microphone: transparent mode is held off. `Some(false)`, they're not, or too
faintly to hear: the initial gain isn't taken. `None` (never called): as published. In
`config.rs`, `residual_echo_estimator.rs`, `aec_state.rs`, `echo_remover.rs`,
`block_processor.rs`; one more test.

## And with nothing coming back (Pyr 0.16.19)

With `Some(false)` from the caller (headphones, or what's played too faint to hear) and its
filter not usable (there's nothing for it to learn), AEC3 still took what's left of the echo to
be what's played times `default_gain` squared: Pyr's 0.1, 20 dB under the speakers' sound.
Under the others' talking that was over your own voice in places, and your voice went down 20 to
40 dB there, for the first seconds of a call, until Pyr's detector was sure (Blue, Dec 9: "the
mic doesn't pick up my voice sometimes, this usually happens initially the louder I talk and
the more I talk it seems to get better"). One more setting: `ep_strength.absent_gain`, the gain
taken while the caller says there's no echo to hear (None, as published, by default: then
`default_gain`, as before). Pyr sets AEC3's own transparent-mode gain, 0.01. In
`config.rs` and `residual_echo_estimator.rs`; one more test.

## Where

Five files, each change marked "Pyr's addition": `config.rs` (the settings and their limits),
`subtractor_output.rs` (`Compared`, `smoothed`), `subtractor.rs` (`compare`: what's kept, and
whether the near end is active; `set_clock_drift`, `lengths`), `refined_filter_update_gain.rs`
(each band's errors, and the margin), `echo_remover.rs` (`use_refined_filter_output`, and
telling the subtractor of the clocks). Eight tests with them; the crate's own
174 pass as before (run in a copy outside Pyr's workspace, with the published `Cargo.lock`:
its test dependencies aren't Pyr's).
