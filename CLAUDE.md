# Working on Pyr: read this first

## Never lose the work again

On November 10, 2026 the cloud workspace was wiped. It took the source of Pyr 0.13.1 to 0.13.28
and the release key with it: twelve days of Blue's work, because after 0.13.0 nothing had been
copied out of the workspace. A workspace can be wiped at any moment, without warning. So nothing
lives only in it, ever:

1. **First thing in every session, and in every new copy of the repository** (a restored
   workspace too): `.githooks/install`. It turns the hooks on (`core.hooksPath`) and starts the
   20-minute backups of uncommitted work. Check with `tail /tmp/pyr-backup.log`.
2. **After every commit** the post-commit hook writes the whole repository as a bundle to the
   session's outputs folder (`/mnt/user-data/outputs/pyr-source/pyr-rebuild.bundle`), which came
   through the wipe. Uncommitted work goes beside it every 20 minutes (`pyr-wip.tar.gz`).
3. **Commit often**: at least every hour of work, finished or not, and always before a long
   build or test. Everything on main; never other branches.
4. **After every piece of work, the bundle goes to Blue's PC**: SendUserFile the bundle, then
   device_commit_files it to `Downloads\pyr-source\pyr-rebuild.bundle` (force). His PC pushes it
   to GitHub (`bluelight777/Pyr`) every hour (`Downloads\pyr-source\push-pyr.ps1`, run by the
   scheduled task "Pyr backup to GitHub"; it only ever fast-forwards, and writes `push-pyr.log`).
   This session can't push to GitHub itself (the proxy refuses the repository), so **every
   time a bundle goes to his PC, give Blue the commands to push it** (his say, Nov 18:
   "always give me the command to push to github"), in PowerShell, no double quotes:
   `cd $HOME\Downloads\pyr-source\pyr-push`, then `git pull ..\pyr-rebuild.bundle main`,
   then `git push https://github.com/bluelight777/Pyr.git main`.
5. **Keys never in the repository, and never only in the workspace.** They live in
   `Downloads\pyr-keys` on Blue's PC (and the outputs folder). Use them by path; never print them.
   The pre-commit hook refuses anything that looks like a key.
6. **Anything else worth keeping** (tools, measurements, notes): in the repository, or zipped
   beside the bundle (`/home/claude/work/backup.sh` does the rebuild's notes and tools).

Starting again from nothing: clone `https://github.com/bluelight777/Pyr.git`, or
`git clone <bundle>` from the outputs folder or from Blue's PC, then step 1.

## The voice call is locked (Blue, Nov 29, on 0.16.12)

Blue: "the voice call is perfect, lock this in and don't ever change it." So nothing that makes
a call's sound changes: not to fix, tune, tidy or speed up anything, not for a bug report or a
lab measurement, not as a held-back or switched-off option. That is:
- `crates/engine/src/audio/` (the microphone, the echo canceller's tuning and the echo detector,
  noise suppression, voice isolation, the mixer, the jitter buffer, resampling, playback),
- `vendor/sonora/` and `vendor/sonora-aec3/` (the echo canceller itself),
- `vendor/cpal/` (0.16.19: cpal 0.18.2 with ALSA opening a sound server's device by name, so
  Linux lists and opens the server's microphones and speakers as Discord does; `PYR.md` there),
- `crates/engine/src/qos.rs` (voice first on the network), the voice parts of
  `crates/engine/src/call.rs`, and the A/B switches in `crates/proto/src/ab.rs`,
- the audio libraries' versions (cpal, opus, deep_filter and tract, nnnoiseless, rubato,
  realfft, rtrb, sonora) in `crates/engine/Cargo.toml`, the root `Cargo.toml` and `Cargo.lock`,
- and what any of it starts with in the settings.
It stays as 0.16.12 has it unless Blue himself asks, in his own words, for a change to the voice
call. The pre-commit hook refuses a commit that touches any of it; only then does
`PYR_VOICE_UNLOCK="<his words>" git commit ...` let it through, and the commit message quotes him.
(A video or chat change in call.rs: the same, saying in `PYR_VOICE_UNLOCK` that it isn't voice.)

## Nobody's real name (Blue, Dec 2)

Blue: "don't ever use a person's real name in Pyr. You can say Windowlicker's Skin or Maanix's
skin. But don't use our names please." People are named by the names they go by here (Maanix,
Windowlicker, Gonz...), never their real names: not in the Library's listings, a skin's skin.json
or pictures, the app, release notes, REBUILD.md or commit messages. A submission that gives one is
listed under the sender's Pyr name, its skin.json and pictures changed to match (as Gold Big Boy
1.0.1 was).

Blue, Dec 23: whoever sent pull requests #5 to #9 (link previews, songs, menus, skins' pieces and pointers) is
**gorpnostic**, his GitHub name, everywhere. `.githooks/names` has the SHA-256 of the names nobody's called here; a
commit with one in it, or in its words, is refused.

## The rebuild

`REBUILD.md`: what 0.13.1 to 0.13.28 did, what's rebuilt and checked against the real 0.13.28,
and the ground rules (talk to 0.13.28 as it did; voice and screen sharing identical to 0.13.28;
the echo test before anything that changes the echo canceller ships).

## Building and testing here

- Build the app and the server each by itself (`cargo build -p pyr`, `cargo build -p
  pyr-server`), always the same way: built together, Cargo picks the dependencies' features
  differently and rebuilds most of them (twenty minutes on this machine, and gigabytes).
- Disk is tight: delete films and captures once they're looked at; never sweep /tmp.
- A Pyr window on a casino game page draws all the time (most of a core, here): park test
  apps on a text channel when they're not being filmed.
- `vendor/smithay-clipboard` (0.16.18) is egui's Wayland clipboard (crates.io's 0.7.3) with files
  dropped on Pyr's window added (`src/dnd.rs`): winit 0.30 takes no drops on Wayland, and a
  compositor sends drags to a program's first data device (Hyprland to that one alone), which is
  this clipboard's, so they're heard there. Keep it at the version egui-winit takes (the patch in
  `Cargo.toml` does nothing otherwise, and drops stop working on Wayland). Tried on a headless sway
  with `rebuild/tools/release-0.16.18/wayland/wl.sh` (vdrag drags files, wl-copy and wtype paste).
