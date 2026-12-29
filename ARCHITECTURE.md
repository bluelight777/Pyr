# How Pyr works

```
              ┌──────────────── pyr.exe ─────────────────┐
              │ app (egui UI)                              │
              │   └─ engine: state, E2EE, audio, video     │
              └──────────────┬─────────────────────────────┘
                             │ one QUIC connection per server (UDP 7766)
                             │  • control stream: length-prefixed JSON
                             │  • audio: QUIC datagrams
                             │  • video: one unidirectional stream per frame
              ┌──────────────┴─────────────────────────────┐
              │ pyr-server                               │
              │   SQLite (members, channels, messages)     │
              │   SFU: forwards encrypted media, never     │
              │   decrypts it                              │
              └────────────────────────────────────────────┘
```

| Crate | What it holds |
|---|---|
| `crates/proto` | Wire types (`control.rs`), binary media headers (`media.rs`), identities and E2EE primitives (`crypto.rs`), invite links (`invite.rs`), QUIC endpoint helper with a plain-UDP fallback (`udp.rs`). |
| `crates/server` | `pyr-server`: TLS identity, SQLite storage, login, chat, roles, the media relay (`hub.rs`, `conn.rs`). |
| `crates/engine` | Everything the client does except drawing: connections and reconnects, state the UI reads, calls, E2EE key management, the audio engine, video capture/encode/decode, push-to-talk. |
| `crates/app` | The desktop UI (eframe/egui): server rail, channels, chat with markdown, call stage, dialogs, theme and icons. |
| `crates/directory` | `pyr-directory`: the invite directory behind short links, run on pyr.gg behind nginx (signed announcements in, lookups and invite pages out). |

## Transport

- **QUIC** (quinn 0.11, rustls + ring, TLS 1.3, its own ALPN, see below) on one UDP port. One
  connection per server carries text, voice and video, so there's a single port to forward
  and congestion control sees all traffic together.
- **Server identity without a CA.** The server makes a self-signed certificate on first
  run. Invite links carry its SHA-256 fingerprint
  (`pyr://host:port/CODE?fp=…`), and the client accepts that certificate only.
- **Control stream.** The client opens one bidirectional stream, writes the preamble
  `ING\x01`, then exchanges length-prefixed JSON frames: requests with ids, replies and
  pushed events (`Hello`, `Ready`, `MessageCreated`, `VoiceUpserted`, `E2eeKey`, …).
- **Audio** goes in QUIC datagrams (RFC 9221): never retransmitted, so a late packet never
  delays newer ones. 14-byte header: kind, track, flags, epoch, sequence, session.
- **Video** sends each encoded frame on its own unidirectional stream (22-byte header plus
  ciphertext), the approach of the RTP-over-QUIC and MoQ drafts: a lost packet only delays
  its own frame, and a frame that's too old is abandoned with a stream reset.
- **Fallback socket.** quinn turns on ECN and packet-info socket options. If the OS refuses
  (Wine does; some old stacks might), `proto::udp::bind_endpoint` retries with a plain UDP
  socket: same QUIC, minus ECN and batching.

## Identity and login

- Your identity is an Ed25519 key pair in `identity.key`. The base64 public key is your
  user id; there are no accounts, emails or passwords.
- Login: the server sends a random nonce in `Hello`. The client signs
  `login label ‖ nonce ‖ TLS exporter ‖ user id`. The TLS exporter ties the signature
  to this exact connection, so a login can't be replayed or relayed elsewhere.
- New people need an invite code (from the link) the first time; members can always log
  back in. Invites can be limited by uses and expiry. The owner link is a one-use invite
  that grants the owner role. Roles: owner, admin, member. Bans are by identity.
- **Short invite links** (`https://pyr.gg/<code>`, `proto/src/directory.rs`): a server lists
  the invites that open by their code alone at the invite directory on pyr.gg
  (`crates/directory`), in an announcement signed with its TLS key, so only that server can
  list or take back codes for itself (and an old announcement sent again is refused by its
  time). The whole list goes each time; codes are first come, first served, and go when they
  run out, when the server stops listing them, or a month after the directory last heard from
  the server. Looking a code up gives the full `pyr://` link, which is what joins: a short link
  trusts pyr.gg the way a discord.gg link trusts Discord, while the full link needs nobody.
  `https://pyr.gg/<code>` is pyr.gg's own page with the invite in it (and the server's name in
  the preview chat apps show). Invite codes are 8 characters from 31 (no look-alikes).
- The protocol's labels (the ALPN, the control preamble, the login label and the other
  signing and key-derivation contexts) keep the name Pyr had before 0.8.0, for good: changing
  them would cut Pyr off from older servers and apps, and void signatures already made. They,
  and everything else that keeps the old name so what's out there keeps working, are listed
  in one place: `proto/src/legacy.rs`.

## End-to-end encryption

The server relays media it cannot read. The design is a simplified cousin of
SFrame + MLS (Discord's DAVE and Signal's group calls do similar things):

1. On joining a voice channel, each participant makes a fresh X25519 **session key** and
   signs it, together with the channel id, with their identity key. Everyone checks these
   signatures, so the server can't swap in its own keys.
2. Each sender picks a random 32-byte **media secret** per epoch and sends it to each other
   participant, wrapped with X25519(session, session) → HKDF-SHA256 → ChaCha20-Poly1305.
3. **Rotation**: whenever someone joins or leaves, every sender starts a new epoch, after a
   300 ms delay so the new key arrives first. Old epochs stay valid for 6 seconds to
   cover packets in flight. People who left can't decrypt new media; newcomers can't
   decrypt old media. A sender doesn't transmit until its key has been distributed.
4. Each packet or frame is sealed with ChaCha20-Poly1305 under a key derived from
   (media secret, track), with the sequence number as nonce. The header's first 10 bytes
   are authenticated; the session field, written by the server, isn't (a wrong value just
   fails to decrypt).
5. The **call code** is a hash of everyone's identity and session keys. If everyone sees
   the same digits, nobody is in the middle.
6. Once you've **made sure** of everyone else in a call (below), the call code has nothing
   left to check: their session keys are signed with identities you checked, and media
   keys only go to peers whose signatures verify. The call header says so instead.

Not covered here: the server sees who talks to whom and when (metadata) and packet sizes.
Text is covered below.

## End-to-end encrypted messages (0.9)

Everything written in channels, direct messages and groups, and every picture sent with it,
is encrypted by the sender's Pyr and opened only by the Pyrs of people who can read there
(`pyr_proto::sealed`, `pyr_engine::sealed`). The server keeps ciphertext, and takes no
unencrypted message (`SEALED_FEATURE`); older Pyrs see a note to update.

1. **Message keys.** Each identity has a long-term X25519 key derived from its seed (the
   same on every PC with that identity), published signed by the identity
   (`PublishMessageKey`). The server can't swap in its own: the signature wouldn't verify.
2. **Conversation keys.** Each sender writes with a random 32-byte key of their own per
   conversation, made fresh each time their Pyr starts and whenever anyone it was given to
   can no longer read there (left, removed, lost the role). It's given to everyone who can
   read there, the sender's own identity included, wrapped for each with X25519 between the
   giver's and receiver's message keys → HKDF → ChaCha20-Poly1305 (`ShareKeys`). The server
   keeps these wrapped keys and passes them on (`KeyShares`); it can't open them.
3. **Messages.** The text and each picture's name, size and own key are encrypted with
   ChaCha20-Poly1305 under the sender's conversation key and signed by the sender's identity
   together with the conversation, the key's id and a commitment to the key. So the server
   can't read, change or move a message, and nobody can hand out a different key that opens
   it to something else. Pictures are encrypted with their own random key before upload
   (`FileKind::Sealed`); the receiving Pyr checks the result is a picture it shows.
4. **History.** Someone who can read a conversation but wasn't given a key (they joined
   later, or their Pyr was older) asks for it (`GetKeys`); the server passes the asking to a
   few Pyrs online that have it (`KeysWanted`, or when they're next here), and each gives it
   only if it agrees, from what it knows of the conversation, that the asker can read there
   (exactly the two people of a direct message, a group's members, a private channel's roles).
5. **Nothing readable on disk.** Keys stay in memory; a Pyr that starts again fetches the ones
   given to it from the server and opens them with its identity. Pictures that aren't wanted now
   are put by in a temporary file (0.16.24, `engine::files`), each encrypted with a key of its own
   that's only in memory, and the file goes when Pyr closes, however it closes.

What the server still sees: who wrote when and where, which message a reply answers,
reactions, how long messages and pictures are, and who can read where. It decides who can
read (as before), and whoever it lets in gets the keys: a server owner who adds a member, or
gives someone a role, lets them read what came before. Messages from before 0.9 stay as
they were stored (not encrypted). There's no forward secrecy against a stolen identity: with
someone's identity file, their history can be fetched and opened, as it could be read
before. Third parties: GIF links, YouTube links and pyr.gg invite cards in messages are fetched
by the reading Pyrs, as before, each only from its own site, and a YouTube video only once it's played.

**Links' cards** (0.16.25, `app::links`; gorpnostic's): what a page says of itself (its Open Graph and
Twitter tags) and its picture. The Pyr of whoever writes the link reads the page, starting as it's
pasted or finished; the message waits for it 2.5 s at the most, and what's written after it waits
with it (`Shared::leaving`), so nothing changes places. The card goes inside the message
(`sealed::LinkCard`), its picture (at most 200 KB, no bigger than it's shown) as one more of its
sealed attachments, named only in the card, so an older Pyr shows the link alone. Readers ask
nothing of the page: anyone can post a link, and asked by its readers a site would learn who they
are and when they looked. A reader shows what came as what someone wrote: each part on one line and
cut to length, only for a link that's in the message, and always with the link's real address. The
writer's Pyr asks no address on its own PC or network, at any step a page sends it on to
(`Outside`), reads 1 MB of a page and 8 MB of a picture at the most, and nothing's asked for what an
add-on sends. An edit keeps the cards of the links still in it.

**Forwarding** (0.16.26, `engine::forward`, `app::forward`). What a message has (its words, pictures,
files, and its links' cards with their pictures) is sent again by whoever forwards it, sealed anew for
each place under keys of its own, so no server can tell that two messages are the same one. Inside it
is a mark (`Body::forward`, `Forwarded`): when the first one was written, and the channel and message
it's from if that's on the same server and not a private conversation. Who wrote it isn't said: only
the forwarder signs it, so only they could be vouched for. A Pyr from before 0.16.26 shows an ordinary
message of the forwarder's. For another server, that one's own emoji go by name and its GIFs as
pictures. A file goes a part at a time from one conversation to the other (each opened and sealed
with the new file's key in memory), never whole. It pings nobody named in it, and can't be edited.

## Making sure it's them (0.7.6)

`proto::handshake`, `engine::verify`, `app::trust`. A server can show you someone else under
a friend's name (a different identity, same display name), so Pyr gives two ways to check
an identity that need no codes read out. Both run between the two Pyrs through a server
they share (`Request::Handshake` → `Event::Handshake`, relayed only to members who are
online there and not blocked; the server never reads them), and both take in each end's
view of who's at each end (both ids), so a server that showed either of them someone else
can't make them come out right.

- **Compare words**: a short authentication string after a commitment (like Matrix's emoji
  verification). The starter sends H(sid, its X25519 key); the other replies with its key;
  the starter reveals its key, which must match the commitment. Both show six words (48
  bits) from `SHA-512(sid, ids, keys, X25519 secret)`, each from Pyr's own list of 256
  (`proto::words`: easy to say, no two a sound apart, none that run together into another).
  Whoever is in the middle has to choose their keys before seeing the other's, so they get
  one try: 1 in 2^48. People say the words to each other (a call, the phone, in person).
  Each end says whether they matched (`WordsSaid`); if the other end says they didn't, a
  match said here doesn't count (and is taken back if it was said first, for 10 minutes).
- **Ask something only they'd know**: CPace over Ristretto255. The generator is hashed from
  (sid, ids, the question, the normalized answer); each side sends its half, the answerer
  proves the shared secret with a MAC, the asker confirms with another. Neither answer
  leaves its PC, the server learns nothing it could test guesses against, and an impostor
  gets one guess per question (and three failed questions an hour per person). The
  answerer only counts the asker as made sure of when they say only the asker could have
  known that answer.

What's made sure of is kept in `config.json` (`verified`: id, name then, how, when). Then:

- **Shields** by names: green (made sure of), outlined (vouched for), red (someone else under
  the name of a person you made sure of: names are compared folded, so look-alike letters,
  digits for letters, "rn" for "m" and so on count as the same).
- **Vouches** (`Vouch`, `SetVouches`, `GetVouches`): an Ed25519 signature over
  (voucher, vouchee). Each app keeps its vouches for the people it made sure of on the servers
  they share (off in Settings → My Account), and fetches the vouches of the people it made
  sure of (when connecting, after making sure of someone, and when a profile opens). A
  server stores and passes them on but can't make one up.

## Idle (0.7.6)

`engine::idle`: every 5 seconds the app works out whether you've been away five minutes:
Windows' `GetLastInputInfo`; on Linux the Wayland desktop's word (0.16.23: `ext-idle-notify`,
which Hyprland, KDE and Sway have and GNOME doesn't), else X11's screensaver extension; or
Pyr's own window where none says; and nothing said in a call. `SetIdle` tells each server; it shows a
member as idle (`Member::idle`, a moon) while every connection of theirs is idle, and tells
everyone (`MemberUpserted`) when that changes (at most one change in ten seconds a
connection, after six). "Idle" can also be set by hand from your name.

**The AFK key** (0.16.22, `engine::afk`): a shortcut that works anywhere (Settings → Voice &
Video, as the mute shortcut), pressed on walking away. `SayAfk` tells each server
(`AFK_KEY_FEATURE`; an older one is told idle meanwhile), which shows `Member::afk` (and idle,
for older apps) to everyone: an AFK tag by the name, a clock on the picture, the call's tile
darkened with AFK in its corner. It ends at the next key or mouse button pressed anywhere on
the PC (polled every 8 ms, only while it's on; on Hyprland told by its idle clock and where the
pointer is, `hotkey::presses`; in Pyr's window on other Wayland desktops), not at a moved
mouse, nor at what was held as it was set, nor at Win+L (the PC locked on the way out: nothing
counts for a second and a half after the Windows key goes down); from any of a person's PCs, on
all of them. It moves nobody to the AFK channel (that goes by being away) and lasts no longer
than Pyr's open.

**A custom status** (0.16.25, `app::custom_status`): words and emoji, and until when if a time was
picked. The app keeps it and says it to each server it connects to (`SetCustomStatus`,
`CUSTOM_STATUS_FEATURE`, a rate limit of its own); the server shows it as `Member::custom` while a
connection of theirs is up and they aren't invisible, the last one said when it's said from two
PCs, and it's gone from everyone's Pyr the moment its time is up, by their own clock as well as the
server's word.

**Shortcuts that work anywhere** (`engine::hotkey`): push-to-talk, the mute shortcut, the
soundboard's keys and the AFK key. On Windows and X11 the keys held are read every 8 to 12 ms,
and stay the game's too. A Wayland program is told of no keys but its own window's, so there:
push-to-talk is a global shortcut asked of the desktop (`hotkey::wayland`: Hyprland's own
protocol, or the portal's for KDE and GNOME), and on Hyprland so are the others (0.16.23,
`hotkey::anywhere`: a shortcut each, and a bind on its keys made through Hyprland's socket, gone
when Pyr is). Pyr's own window tells of its keys, and X11's reader hears the programs that run
through it; one press heard two ways goes off once (`LastPress`).

**The AFK channel** (Discord's; quiet since 0.16.23): a voice channel set as it in the server's
settings, where the server moves people who've been away long enough (`SetIdle::away`). Everyone
in it is muted by the server (`VoiceParticipant::afk`, with the `server_mute` older apps know),
their voice, cameras, screens and sounds not passed on, whatever their app does. What it does is the
server's to choose (0.16.24, `AfkDoes`: muted, muted and deafened, or neither), in the channel's own
settings or the server's: deafened there, nothing of the channel is passed on to them either
(`VoiceParticipant::afk_deaf`). Older apps show it as muted; older servers go on muting.

## Staying small (0.16.24)

Pyr sits beside a game all evening, so what it takes of the PC is held to (Blue: under 100 MB, and no
more of the processor than Discord's own).

- **The window's laid out when something changes, and painted when something moves**
  (`vendor/eframe/PYR.md`). A video's next frame, a GIF's, a voice meter: the triangles it was last
  painted with are painted again with the new picture on its texture. Minimized or in the tray nothing's
  painted at all, and the event loop sleeps between things to do.
- **The mouse going over the window** has it laid out sixty times a second at most, not for each move
  (`Redraws::pointed`, `vendor/egui/PYR.md`). A click, a drag, the wheel or an animation is seen to at once.
- **The graphics card.** On Windows, DirectX 12 alone, its memory asked for as it's needed
  (`app::graphics`); what's sent to it goes by way of a few buffers used again and again; a video's
  frames go as their decoder made them, and the card works out the picture (`vendor/egui-wgpu/PYR.md`,
  eframe's `video.rs` and, for OpenGL, `native/video_gl.rs`).
- **Files** (`engine::files`): the newest few megabytes in memory, the rest put by, encrypted, in a
  temporary file. Moving pictures keep their frames packed (`app::moving`), soundboard sounds and
  ringtones are their files, decoded when they play (`engine::soundboard::Cache`), and emoji are drawn
  from cells unpacked as they're first shown (`app::emoji`).
- **What's left over goes back** (`engine::rest`): a good deal of what opening Pyr takes is never looked
  at again (the graphics driver's start, shaders compiled, fonts read), and Windows leaves it in memory
  till something else wants the room. So once the window has settled, every five minutes after, and as a
  call's being joined, Pyr tells Windows it can have what isn't in use. Never during a call.

`examples/full_house.rs` fills a server as one is after some months, to measure in: an empty one says
little.

## Compact mode (0.16.28)

Pyr's window folded to a slim one, to keep beside a game (`app/src/compact.rs`). It's the same window and the
same app: `PyrApp::pages` draws the slim pages instead of the full ones, out of the same parts (the channel
list, a conversation, the member list, a call's tiles), so what's open stays open from one to the other and
nothing has to be fetched or joined again. The full window is how Pyr comes.

- **Pages.** The channels, with the call I'm in on a card of its own over them; conversations and friends; a
  chat; who's in it. A deeper one slides in over the one it was opened from. The call's buttons are along the
  bottom of all of them, and on any but the call's own page there's a strip over those with who's in it. While
  one slides off it's drawn as it was, not from what's been opened since, it hears neither the pointer nor the
  keyboard, and nobody's reading it (`compact_leaving`): a conversation nobody saw would be marked read, and a
  message being written would be gone with the key that sends it.
- **Folding and opening out** (`compact_step`, first thing each frame). The window's told a new least size,
  size and corner in one go; its top right corner stays put, so the button that did it stays under the pointer.
  Each of the two windows goes back to where it was, kept on a screen that's still there (`on_screen`): places
  are the screens' own pixels, since two screens' points can be of different sizes. Something over the whole
  screen, or a maximized window, is got out of first; one that takes no size meanwhile (Wayland) is told again.
  The change of size itself isn't seen: the window comes up out of the dark (`compact_light`).
- **Screens of different scales** (Windows). What a window's told is made pixels by the scale it has as it hears
  it, and it takes on a screen's scale as soon as most of it is there. So one that's to be bigger is moved first,
  one that's to be smaller is made smaller first, and it's told again while it isn't where it was told to be
  (`Due`). There's no such pair of screens to try it on here: the tests have a model of Windows' and winit's own
  way with it, which goes wrong as they did.
- **Hyprland** (Omarchy's desktop) gives every window its size and place itself, tiled or floating, whatever its
  program asks for, so it's asked, as `hyprctl` asks it (`pyr_engine::desk_window`, `desk_step`): the slim window
  off the tiles and floating where it was left, pinned over the others on every workspace if that's wanted, and
  back in its tile after, or floating as it was. Tried on Hyprland 0.57.2 itself; before 0.55 it's other words,
  which the tests' stand-in takes.
- **What has no room in it** (Settings, a server's settings, a picture to crop) opens the window out for as
  long as it's there, and it folds again after, to the page it was on (`aside`; `fits` lists what does have
  room). An app or the casino opens it out for good.
- **A YouTube video** out of its message's sight has a place of its own there, at the bottom of the page
  (`tube_docked`): there's no corner that nothing is in.
- **On top.** The pin keeps the slim window over the others. Wayland lets no program ask for that, or say where
  its window goes, so there neither is offered, but on Hyprland.
- **Kept in the settings:** whether it's folded, pinned, how big and where (`Settings::compact*`), once the
  window has been left alone for a moment.

## When the graphics card goes away (0.16.24)

Its driver is restarted or updated, a game takes the last of its memory, Windows takes it back: a graphics
card can go from under a window at any time, and a busy PC that's sharing its screen sees it most. Pyr used
to close and start again then, out of the call and back in. Now the window opens the card again itself, on
the same window (`vendor/eframe/PYR.md`), and `PyrApp::card_back` has every picture made again as it's next
shown: the fonts, the skin, emoji, chat pictures, the casino's, videos' next frames. A new cache of
textures has to be forgotten there too. The call and a screen share never notice: they're on threads of
their own, and the capture and its encoder look after their own graphics devices (`video::health`).
`examples/card_lost.rs` takes the card away for real and compares pictures of the window; in a development
build, `PYR_DEV_GPU_LOST=<seconds>` does it to all of Pyr every so often.

## The relay (SFU)

- **Voice**: datagrams fan out to everyone in the channel except the sender and deafened
  people. Muted people's packets are dropped. The server rewrites only the session field.
  A moderator's **server mute** and **server deafen** (`MUTE_MEMBERS`, `DEAFEN_MEMBERS`) are
  enforced here too, whatever the person's app does: a server muted person's packets are
  dropped (their stream's sound too), and a server deafened person is sent none and their
  microphone's packets are dropped too (like deafening yourself). Only someone ranked above them undoes it (a moderator can't undo their own;
  the owner can). Both are kept per member in the server's settings, so they last through
  rejoins and restarts.
- **Soundboard**: a sound played is a small control message (`PlaySound` → `SoundPlayed`
  to everyone in the channel), not audio: each app mixes the sound itself, from Pyr's own
  sounds (made by the app) or the Opus file the sound is on its server (cached). Rate-limited
  per person; server muted people's sounds don't play. How loud they are, or none at all, is each
  person's own (`soundboard_volume`, `soundboard_off`; the sounds already playing turn too).
- **Stream sound** (track 3) goes only to people watching that person's screen share.
- **Video**: people subscribe per track. Cameras are subscribed automatically; screen
  shares only when you click *Watch Stream*. Each (viewer, track) has its own queue: if
  the oldest unacknowledged frame is older than 350 ms + RTT, the server skips frames for
  that viewer until the next keyframe and asks the sender for one (rate-limited). So one
  slow viewer doesn't slow down everyone else's stream.
- Keyframe requests from viewers are passed to the sender, also rate-limited.

## Audio pipeline (client)

One real-time thread (MMCSS "Pro Audio" priority on Windows) runs in 10 ms steps:

```
mic (cpal) → resample to 48 kHz → AEC3 echo canceller → noise suppression
  (RNNoise "Strong" or WebRTC NS "Standard"; or "Voice isolation": DeepFilterNet3 cleans
  the sound, 30 ms behind, while RNNoise's speech detector on the raw mic decides when you
  talk; how far the voice stands out from the room, and its level, keep only the close voice) → AGC2 → level + voice detection
  → gate (voice activity with 400 ms hangover and 20 ms pre-roll, or push-to-talk)
  → Opus 20 ms, mono, VBR, in-band FEC, 64 kbps default → seal → datagram

datagram → open → per-person jitter buffer (adaptive target 40–200 ms, FEC recovery,
  packet-loss concealment, talkspurt re-buffering, latency trimming; after a stall or a
  long loss burst it jumps back to live instead of catching up) → Opus decode
  → stereo mixer (per-person and per-stream volume, soft clip) → speakers (cpal)
         └→ also fed to the echo canceller as the far-end signal
```

**Sound devices that stop.** Windows can stop calling a stream back without a word (a
virtual device such as NVIDIA Broadcast or a GoXLR restarting or changing format, a USB
hiccup), or report that the device went away. Each stream counts its callbacks; the audio
thread reopens a microphone or speakers that went a second without one (three for a new
stream) or reported they're gone, on a thread of its own, retrying after 0.5, 1, 2 and then
every 5 s. Meanwhile the mixer keeps running by the clock, so the speaking rings go on and
nothing piles up. After 1.5 s the call screen says so. If the device chosen stays away for
10 s, the default one stands in until it's back (checked every 5 s). Notification sounds
reopen stuck speakers the same way.

Libraries: `cpal` (WASAPI/ALSA/CoreAudio), `sonora` (pure-Rust port of WebRTC's audio
processing: AEC3, NS, AGC2, high-pass), `nnnoiseless` (RNNoise), `deep_filter` with `tract`
(DeepFilterNet3, its model built in), `opus` (libopus 1.6).

`sonora` is vendored (`vendor/sonora`, see its `PYR.md`) for one addition: AEC3's detailed
settings can be changed (`capture::tune_aec3`). With WebRTC's defaults the canceller first
takes the echo path to be as loud as the speakers, and with headphones (no echo at all) it
took every loud moment from them as echo and your voice out with it, 15 to 90 dB for 200 ms at
a time (0.11.0: `default_gain` 0.1, `default_len` 0.5, the HMM transparent mode;
`examples/aec_eval.rs` measures it, `PYR_AB=aectune` for the defaults). 0.12.0 takes out what's
left of the echo only where it's about as loud as your voice (WebRTC's own setting for while
you talk, used all along: `PYR_AB=aecmask` for the stricter one), and doesn't take a clipping
microphone to be all echo (`PYR_AB=aecsat`).

**Headphones or speakers** (0.12.0, `mic_echo`). Even tuned, AEC3 still turned your voice
down now and then with headphones, where there's nothing to cancel (bug reports 102 to 119).
So the processing runs twice, side by side: with AEC3 and without. Whether anything played
comes back into the microphone is measured the way `stream_echo` finds the call in a screen
share's sound: GCC-PHAT between what's played and the microphone, at 16 kHz, every 256 ms,
over the last 770 ms of what was played. The two are lined up by how far what's played usually
runs ahead of what the microphone hands over (followed over a couple of seconds: devices hand
their sound over in bursts, and speakers can take a moment to start), and lined up again when
the two devices' clocks have run 50 ms apart. Until 6 s of sound has been played with no sign of it
in the microphone, AEC3's sound goes out; then (headphones) the other's, until one look finds
it (the canceller's back within 10 ms) or the speakers change (`speakers_changed`). Sound
that comes back 45 dB weaker or more (open headphones turned up) counts as none. AEC3 holds
its sound back 8 ms, so the other is held as long, and the switch is a 100 ms crossfade.
Voice & Video says which it is. With the canceller on, a stretch the speakers' sound could
account for isn't counted as your voice going up and down (`swells`), and a report of it says
whether the speakers reach the microphone, how late and how much weaker. Measured on 308
stretches of your talking (`examples/aec_eval.rs`, 0.11.0 → 0.12.0, Pyr's own settings,
standard noise suppression, voice isolation): headphones with loud music and voices 11, 11, 12
→ 0, 0, 0; with others talking or music 1–2 → 0; speakers with others talking 2 → 0, turned
low 5 → 1–2, music 6–7 → 4–6; the echo let through within 3 dB of before. `PYR_AB=aecpath` for
AEC3's sound always.

Devices are looked up and opened from COM's multithreaded apartment (`device::com_mta`): cpal
makes a thread single-threaded otherwise, and Windows' default devices opened from such a
thread failed with "Cannot change thread mode after it is set". The default device is opened
as itself, not cpal's stand-in for "whatever's default", and `Link` switches when Windows'
default changes (checked every 2 s, off the audio thread).

**Stream sound** has its own thread: 48 kHz stereo capture, Opus 128 kbps stereo
(`Application::Audio`), paused during silence. On Windows it uses WASAPI *process
loopback*: whole-screen shares capture every process except Pyr's own process tree,
window shares capture just that window's process tree.

Some PCs play all their sound again from another process (Voicemeeter, SteelSeries Sonar,
NVIDIA Broadcast's speaker effects), which puts the call back into the stream where
process loopback can't leave it out. So the stream thread also gets a copy of what the call
plays (`PlayedTap`, filled only while a stream with sound runs) and `stream_echo` takes it
back out: GCC-PHAT between the two at 16 kHz finds a delayed copy of the call even under
loud game sound (a peak over 50 times the median, twice in a row at the same delay), then
the way back is learnt per channel as an H1 estimate (cross-spectra over 43 ms frames,
averaged over about 30 s of talk; the game averages away), turned into a 30 ms impulse
response that's shrunk tap by tap against the noise seen far out, and subtracted with a
partitioned overlap-save filter. Nothing is suppressed or ducked, so the game sounds the
same, it only subtracts while that makes the stream quieter, and until the call is found
the stream goes out bit for bit as captured. `examples/stream_echo_eval.rs` measures it:
31-37 dB of the call removed after a few seconds of talk (about 20 dB if the other program
compresses it).

## Noise around you (0.16.27)

Pyr starts without voice isolation, and many people never find it. So when there's noise around someone in a call,
Pyr says so, shows them, and offers it.

- **An ear of its own** (`engine::ear`). It opens the call's microphone a second time, as another program would, and
  only reads: nothing of the call's sound goes through it, and where a device is for one at a time (bare ALSA) there's
  no ear. It listens for the first three minutes of a call you're not muted in, on a thread that gives way to
  everything, for one or two percent of a core; muted, it's closed. What it hears stays in memory (the last 20
  seconds) and goes nowhere. A bot has none, nor has anyone with voice isolation on.
- **First, cheaply** (`engine::room`): RNNoise says what's speech, a level above the rumble (200 Hz) how loud, and you
  are the middle of the loudest speech there's been. What's left once your sentences are taken out, and whatever comes
  while someone in the call talks (out of speakers they'd be in the microphone too; not with headphones, which the
  call knows of), is the room: something that goes on and on within 23 dB of you, a sound a fifth of the time within
  22, or someone who talks whenever you stop.
- **Then voice isolation itself** (`room::Trial`) goes over those same 20 seconds, the very code a call has, with a
  few seconds of your own voice first to know you by. Only what it takes out is told of. That's what tells a TV
  (nothing's left of it) from you sat further back (it keeps you), and it's why nobody's advised something that
  wouldn't help them. It's two or three seconds of a core, once, and at most three times a call.
- **The card** (`app::noise_card`) stands on the voice panel. What moves in it is the microphone as it is now, on its
  way through a fire: what comes out on the right is what voice isolation would send of it, both from the trial, which
  goes on while the card's up. It's drawn afresh at each paint and nothing's laid out for it (`eframe::again`). Turned
  on, the fire sweeps back over all of it. It waits while Settings, a dialog or the soundboard is open, and for ten
  minutes where Pyr can't be seen.
- **How often** (`ear::Told`, in the settings file): once a call and once a day at most, not for a week after "Not
  now", and never after the second, or for someone who had voice isolation on and turned it off. Settings has a switch.
- **How well**, over the made-up call starts of `examples/room_eval.rs` (eleven people from 5 to 90 cm from the
  microphone, in a dry room and a live one; three minutes each; the rules were set with six of the voices and the
  other five kept for this): in a quiet room it speaks up in 3 calls of 313, all of them someone who moved a long way
  or whispered. A fan 23 dB under your voice or louder is told of in 97%, about 20 seconds in; a TV 18 dB under in
  three of four; typing 13 dB under always, 23 dB under never.

## Video pipeline (client)

```
capture → latest-frame slot (never queues stale frames) → encoder thread:
  scale (fast_image_resize) → RGB→I420 (yuv, BT.601) → OpenH264
  → seal → one QUIC stream per frame
```

- Capture: Windows Graphics Capture (monitors and windows, via `vendor/windows-capture`); X11
  `GetImage` on Linux; cameras via `nokhwa` (Media Foundation, V4L2, AVFoundation). Windows' capture
  has the desktop drawn once more for each frame, by the same card a game's keeping busy; when it
  misses most of what a whole screen shows, that's copied instead (0.16.24, `video/dupl.rs`: DXGI's
  desktop duplication, Pyr drawing the pointer). Few pictures are usually a still screen, so what the
  monitor shows is counted first (`health::Eyes`), and if the copy does no better it's Windows'
  capture again.
- OpenH264 runs in real-time mode (`CameraVideoRealTime` or `ScreenContentRealTime`),
  bitrate rate control with frame skipping, a keyframe every minute and on request. A picture's
  made in one piece until one processor core can't keep up with the frame rate; then in slices,
  each on a core of its own (`codec::slices_for`). Its x86 assembly goes in when NASM's there at
  build time, and it's three times slower without (`scripts/check-fast-video.sh`).
- On Windows a screen share's made on the graphics card (`video/hw.rs`): captured on the card its
  screen is plugged into, scaled and made NV12 there, and encoded by the card's own H.264 encoder
  through Media Foundation; only the H.264 comes back.
- **A share looks after itself** (0.16.23, `video/health.rs`). Each second the publisher counts the
  pictures captured, made and held back for the network; and the first ninety pictures of each way of
  encoding are played back on a thread of their own with the decoder everyone watching has. Too few
  coming out (fewer than seven in ten for three seconds, or four in ten for two), pictures that
  wouldn't play, or pictures too big for a road that's behind: the card's encoder is asked another way
  (`hw::Way`: AMD's *best*, everyone else's *steady*, then *plain*: Baseline, several pictures under
  way), and then the processor makes them, the card still scaling them and handing them over
  without anyone waiting for it. If the processor does worse than the card's best did, it goes back to
  that. NVIDIA's encoder is only given up on when it all but stops. `examples/share_card.rs` puts
  faults on to try it.
- What the road can't carry comes off the frame rate, never the size (`video/adapt.rs`): five
  sixths, two thirds, half. Something that moves keeps its frame rate first and gets a little softer
  (0.16.24: 30 a second at 1080p down to 1.4 Mbit/s, 60 down to 2.8); text stays sharp and gets fewer.
- **A share says how it's going** (0.16.24, `video/note.rs`): once a second its sender puts a few words
  in the video itself (an SEI message, which every decoder passes over), so they're encrypted with it:
  pictures captured, sent and asked for, the bitrate, what makes them, and why few go out when few do
  (little moves, the capture, the encoder, the sharer's road or a viewer's). The label on a share you're
  watching goes by it (`app::share_note`), and pointing at it says the rest.
- Backpressure: frames are held back while the road's more than 0.3 s behind; a static screen is
  re-sent at least every 500 ms, so a new viewer sees it.
- Receive: a frame that's missing is waited for (0.45 to 1.2 s, it's being sent again), then the
  decoder waits for the next keyframe and asks for one. Decoded frames land in a store that holds only
  the newest, as their decoder made them; the graphics card works out the picture.

## Films in a conversation (0.16.25)

An MP4 or a MOV sent as a file plays where it was sent (`engine::clip`; in the app, `films.rs`).
The server keeps it in parts of 8 MB, each sealed, so what's asked for is the part the next
picture's in: a two-hour film starts, and jumps to its middle, without the rest of it.

- **What's in it** (`clip::mp4`): only the boxes that say what's where are read, at the end of the
  file for a recording, at its start for one made for the web, or every few seconds for a fragmented
  one. The file's from someone else: every size and table in it is checked against what's there, and all it
  says it has can't come to more than there's room for in it. Till it's played only its card's worth is
  read: its start and its index, or the first fragment with a picture in it (the rest when Play's pressed).
- **Its pictures** are the system's own decoders' to make: Media Foundation on the graphics card on
  Windows, the PC's own ffmpeg on Linux (libavcodec, found as Pyr runs, versions 58 to 75, and tried
  with a picture before it's believed), so HEVC, AV1 and VP9 play where the PC has them; OpenH264
  otherwise, for H.264. Its sound is Symphonia's and Opus's, and 5.1 AAC Windows'.
- **In step** (`clip::player`): the sound card's clock leads, and each picture goes up as the sound
  gets to it (within 2 ms), on a stream of its own as notification sounds are: a call's sound has
  nothing to do with it. A sound card that takes sound faster than it's played isn't believed, and
  the PC's clock leads instead.
- **Before it's played**, only what its first picture takes is fetched (one or two parts), and in a
  call at 3 MB/s at the most. What's come is put by on the disk at once, encrypted again with a key
  that's only in memory. One that can't be played says why, and can be saved as before.
- **Left alone**, two seconds after its end or twenty paused, it lets go of its decoder, what's open of
  it and the speakers (a PC doesn't go to sleep while a sound stream's open); played on, it starts them
  again from the last whole picture, and nothing's shown twice or left out.

## Songs in a conversation (0.16.27)

A sound file sent as a file plays where it was sent too (`engine::songs`; in the app, `songs.rs`; gorpnostic's). It comes
as a film does (`clip::Sent`), whole: once here, all of it's decoded once, on a thread that gives way to everything
else, for its length and its 72 bars (not past twenty minutes). Up to 10 MB comes by itself, up to 50 MB outside a
call, and the rest when it's played, up to 100 MB. It plays on while the conversation's read, and stops where it is
when that's left; a song, a film and YouTube never play at once. Paused for twenty seconds it lets go of its file, its
decoder and the speakers. It's read from its parts as it plays, 8 MB of it open at a time.

**Nothing such a file says of itself is believed** (`songs::read`): it's somebody else's, and it's opened as soon as it's
on the window. Symphonia, which decodes them, sets memory aside by what a file claims to hold. An M4A of 15 KB that says
four thousand million pieces has it ask for 16 GB, and a program that can't have what it asks for is stopped there and
then, each time the conversation's opened. So Symphonia's own search for what a file is isn't used. MP3s go to its
reader without their tags, and FLACs after a start that's made here; M4As are read as films are (`clip::mp4`), and WAVs,
AACs and Oggs (Opus, Vorbis, FLAC) here, so its decoders get the pieces of sound and nothing else. The tables a Vorbis
file brings are measured before a decoder sees them. What comes to grief all the same is caught, and isn't reported as
Pyr's; a file that keeps its reader busy for ten seconds is let go of. `tests/song_files.rs` plays every kind, and
thousands of files broken in every way while it counts what they take: of 400,000, 4 MB at the most, and a fifth of a
second. (The soundboard still reads files by Symphonia's search: those are your own, or a skin's that's been looked at.)

## YouTube in the chat (0.16.26)

Play on a YouTube link's card, and YouTube's own player runs in the card (`app::tube`), with nothing of
Pyr's over it. It's YouTube's embedded player as any website has it, spoken to as its IFrame API does.

- **It has no window** (`app::webview`). On Windows the browser is WebView2, which comes with Windows and
  runs in processes of its own. A window laid over Pyr's wouldn't scroll with the chat, and Pyr's menus
  would be under it. So the page draws onto a visual that's on no screen, Windows.Graphics.Capture takes its
  pictures off that (as it does a window's for a share), and they're shown as any video in Pyr is: skins'
  corners fit it, menus go over it. The mouse goes to it as positions in its picture, and it says which
  cursor it'd have. It's as big as it's seen, up to 2560 by 1440.
- **On Linux** (0.16.27, `webview/linux.rs`) it's a browser the PC has that's made of Chromium: Chromium,
  Chrome, Brave, Edge or Vivaldi (not a snap: one's kept from what this takes). It's opened on the page by
  itself, as an ordinary window, with a folder of its own, so it has nothing to do with the one that's in use.
  - *Its window is on a screen of its own* (`webview/screen.rs`): a Wayland compositor in Pyr for that one
    program, which finds it by a socket it's given and can find no other. Its first window fills the screen; what
    it draws (in shared memory, by the processor) is copied out as pictures, up to 1920 by 1080, sixty a second
    at most; the mouse over the card is that screen's; and it says which cursor it wants by name. When nobody's
    looking it isn't told its pictures were shown, so it stops drawing them. Any other window it opens is never
    shown: that's a link, which opens in the browser that has windows.
  - *The page talks to Pyr through a door on this PC alone* (`webview/door.rs`), a port of 127.0.0.1 and a word
    of 128 bits made up each time.
  - Nothing steers that browser. The first try did, by its developers' tools and with no window at all, which is
    less work; but YouTube takes such a browser for a robot and stops the video after 45 seconds. It's also
    drawn better this way (nothing's packed as a JPEG), and full screen costs a third as much.
- **The page is Pyr's own**, given to the browser from inside Pyr at `https://pyr.gg/player` (Linux: at its door):
  nothing's asked of pyr.gg. YouTube wants to know who's showing a video, and won't play one for a page with no
  address.
  What goes in it is the video's ID (eleven letters, digits, `-` and `_`) and a number of seconds.
- **What it may do is play.** Private browsing, in a folder that's deleted when it's closed; no permissions,
  downloads, dialogs or developer tools; it can't leave its page, and a link in it opens in the browser.
  YouTube sees what it'd see from a browser that isn't signed in.
- **One at a time**, films included. With less than half of its card in sight it's drawn in a corner instead
  (the same picture, so it doesn't stop), over a program that's open in Pyr's window too. While nobody can
  see Pyr's window it plays on, but no pictures are taken. Its volume is the films' (`film_volume`).
- **The mini player** (0.16.28) is moved by its strip and pulled bigger or smaller by its edges and corners, and is kept
  by the edges of the window it was put by (`Settings::mini_player`: how wide, and how far from the left or right and the
  top or bottom). Over what fills the screen, and over a program, it has another place, which isn't kept.
- **What it costs**: Pyr's own memory hardly changes. WebView2's processes took 220 MB with a video playing on
  Blue's PC, and end when it's closed.
- **Without it** (a Linux with none of those browsers, a Windows with no WebView2, or the loader gone from
  beside pyr.exe), Play opens the browser. Pyr isn't linked to that loader, so it starts either way.

## Zooming in on a share (0.16.24)

The wheel over a share you're watching goes in where the pointer is, to eight times (`app::zoom`). It's this
window's alone: nothing's sent, and nobody else's view changes. A share's `Zoom` is how many times as big,
and which spot of the picture is in the middle, so it's the same place in it whatever size the share comes in
or is shown at, in its tile or full screen. What's drawn on it goes by where the whole picture would be
(`ShareInk::img`, past the tile's edges), so it lands on the same spot of the sharer's screen.

## Whiteboards (0.17.3)

Everyone in a call has a page the others can look at and draw on (`pyr_engine::whiteboard`; what's said:
`pyr_proto::whiteboard`; in the app, `whiteboard.rs`, with the pen's toolbar from `draw.rs`).

- **On the way.** What's done to a board goes as something an app says when playing together
  (`Request::Play`, `Word::Said`, under the name `pyr/whiteboard`): sealed with the call's key, to everyone in
  the call. A server that has `PLAY_FEATURE` passes it on as it does a game's, so none needs updating, and an
  older Pyr knows no app of that name and leaves it. The engine keeps under the server's limit for those
  (a line being drawn first, then the rest, pictures' parts last).
- **What's on it.** Things (`Item`): lines (shapes too), words and pictures, each with a place, a size and a
  stamp (a counter, and who). Of two changes to a thing the later stamp stands, so everyone ends up with the
  same whatever order they came in. Places are parts of the page, which is 16:9 everywhere.
- **Whose counts.** The owner's. They say every few seconds, and to whoever comes, what's on it in short
  (`Op::State`); a Pyr that has something else asks for all of it, and for pictures it's missing. What the owner
  says about the paper and who may draw is taken from them alone, and while it's locked they take nobody else's
  changes. Nobody's shown anything from someone they've blocked.
- **Pictures** are made small before they go (1280 across and 256 KB at most: `images::small_still`), named by
  their hash, checked against it when they've come, and read off the window's thread.
- **How long.** Leaving the call clears mine, and someone gone takes theirs. A lost connection that comes back
  to the same call keeps it.
- **Back and forth** is each person's own: steps (`Do::Step` begins one) of how things were before.
- **What it's made of** (`board_art.rs`). The page is in a slim frame with a ledge under it, both drawn: a white one's
  dark (papers 0 and 1), a blackboard's wooden (2 and 3), the same four papers as before on the wire. What lies on the
  ledge and an empty board's words are pictures (`tools/make-board-art.py`), made at the size they're shown, off the
  window's thread (`casino::sharp`). On the blackboard a line's chalk: the same line as ever with a grain in it that goes
  by the place on the board, so what's drawn costs what it did.
- **The toolbar** is the pen's on shares too, and it's plain: a colour is a flat square, all of them in one lighter box,
  and a thickness a flat round drop of ink, so neither's taken for the other. Ink as dark as the bar has a fine bright
  edge there. Each drop's line is twice as thick as the last's (`board_art::STOPS`); pulled along them it's any size
  there is, and the line itself is shown over it on a piece of the board's paper.

## Drawing on a screen share (0.16.22)

People watching a screen share draw on it (`pyr_engine::ink`; in the app, `draw.rs`). A line is
its points on the picture (0 to 1 across it and down it), a colour and a thickness (a part of
the picture's height), so it lands on the same spot, as thick in proportion, however big each
Pyr shows the share.

- **More than lines (0.17.3).** Any colour and size (`ink::Nib`), shapes, words, taking back. What a
  message says of those comes after its points, where a Pyr before 0.17.3 doesn't look: that one draws
  the line in the nearest of its five colours and three thicknesses. A shape (`ink::Shape`) is the
  points of a line, its corners there twice so `ink::smooth` leaves them sharp, so every Pyr that has
  drawing shows it. While it's still being pulled, and for words, all of it is sent each time as
  version 2 of the message, in place of what came before; an older Pyr leaves those, and gets the
  shape when it's let go. Words don't show there.
- **Words** are in the same letters everywhere (`ink_text`: Archivo Black, then Inter), whatever a
  skin's font is: the app writes them with egui, the sharer's own screen is painted by the engine,
  and a test holds the two to the same size.
- **One edge.** Lines of one colour drawn one after another have one dark edge round all of them
  (`ink::joins`), not one each across the others; round a dark colour it's light.

- **On the way.** The drawer sends a part of the line about every 25 ms
  (`proto::draw::DrawPart`), sealed with their call key under a track of its own
  (`track::DRAW`, a counter of its own for the nonce); whose share it's on is authenticated
  with it, so the server can't move it to another. `Request::Draw` → `Event::Drawn`, to the
  sharer and everyone else watching: the server reads none of it.
- **Who may.** Nobody, until the sharer says yes to them. Someone watching asks (`AskDraw`:
  passed to the sharer as `DrawAsked`, not again within 20 seconds, nor after two noes in the
  call), and the sharer answers (`AnswerDraw`: `DrawAnswered` tells the asker). The server
  keeps who's let draw with the sharer's voice session (`Voice::draw_ok`), shown on the share
  (`TrackInfo::draw_by`), so a yes is for that person and that call: either of them out of it,
  it's gone, and taken back it stops at once (what they drew goes from everyone's screen, and
  their pen's up: `ink::let_draw`). It passes on a drawing only from someone let draw who's
  watching, and not from someone a moderator muted (as with sounds); at most 60 parts a second a
  connection, the rest let go. Every Pyr checks again before it shows one (whoever drew it is in
  `draw_by`), and shows nothing from someone its person has blocked. Whether people may ask at
  all is the sharer's setting (`TrackInfo::draw`). Older servers and apps don't know drawings:
  the pen shows only where the server has `SCREEN_DRAW_FEATURE` and the share takes asking.
- **How long.** Everything on a share stays while anyone draws on it, and thins away six
  seconds after the last bit of drawing, at most 45 seconds after each line's end.
  Switching drawing off, or the share ending, clears it.
- **On the sharer's own screen** (Windows, `video::ink_overlay`): a see-through window over
  what's shared (on top of a whole screen; just above a shared window, under what covers it),
  that clicks pass through, only as big as what's drawn and gone while nothing is. It's kept
  out of the capture (`WDA_EXCLUDEFROMCAPTURE`): the viewers' Pyrs draw the lines themselves.
  On Linux (0.16.23, `video::ink_overlay_linux`): a surface over the monitor shared, above
  everything (`wlr-layer-shell`; Hyprland, Sway and the like), or on X11 a window over the whole
  screen that clicks pass through, made of the lines alone where no compositor runs. Neither
  keeps it out of the capture, so there the lines are in the picture too, under the viewers' own.

## Server storage

`pyr-data/pyr.db` (SQLite, WAL; a data folder from before 0.9.1 has its database renamed on
the first start): meta (the server's name and settings), users (id,
name, role, banned), roles and member_roles, channels, messages (with reply and edit time),
reactions, invites, files (attached pictures, profile pictures and emoji pictures, each
linked to its message; the bytes sit in `files/`), dms, groups and group_members, relations
(friends, requests, blocks), emojis and bug_reports. TLS key and certificate sit next to it. Voice state lives
only in memory. The data folder is made readable only by the server's own account (0700),
whichever command creates it first.

The owner's app backs all of it up every hour (see the README), into folders and files
readable only by them from the moment they're written. The server's private key goes into
the backup sealed to the owner (`server-key.der.sealed`: ChaCha20-Poly1305 with a key derived
by HKDF from the owner's identity), so a backup folder that leaks (a synced cloud folder,
say) can't be used to pass for the server; restoring with the server's identity takes the
owner's Pyr, or their `identity.key`.

Each member's row notes the invite they joined with: banning them deletes that invite, so
they can't walk back in through the same link with a new identity.

## Calls and groups

A direct message's call is a voice channel only the two people in it can see: the same
relay, the same end-to-end encryption and call code (`server/src/hub.rs` keeps each call's
*audience*, and tells nobody else it exists). Calling someone joins the call and sends
`Ring`; their apps ring (every device they're on) until one answers or declines, or it rings
out after 45 seconds and counts as missed (`engine/src/ring.rs`, on a thread of its own so it
rings with the window hidden). Moderators can't mute or move anyone in it, and blocking
someone ends it.

A group (up to 10 people, `GROUPS_FEATURE`) is a conversation of its own with a call of its
own, stored like a channel only its members can read. Adding people to a direct message's
call makes a group and moves the call there: the ring tells those who were in the first call
to follow (`moved_from`), so the call carries on without anyone answering again, and rings
everyone added. A group call rings for each person until they answer or say no, or it rings
out, whoever else has answered; the one calling sees those still ringing in the call as
*Calling…*. Apps say they understand
groups when they log in (`GROUPS_CAP`), and the server tells older apps nothing about them.

## Updates by what changed (0.16.26)

An update was the whole setup, 107 MB, though a new pyr.exe is nearly all of the old one: its code
moves along a little, and the addresses in it change by the same few numbers. So a release has its
files by themselves too (`crates/parts`):

- **The list.** `latest2.json` (signed) says where each system's list is and its SHA-256
  (`Manifest::parts`). The list has every file of Pyr's folder: its place, SHA-256 and size, the
  whole of it packed if it's small, and for the programs a patch from each of the last few versions'
  (by the old file's SHA-256, so nobody has to say which version they have). Pyrs before 0.16.26
  don't know of it and go on with the setup.
- **A patch** is bsdiff's idea in a format of Pyr's own (`patch.rs`): stretches of the old file with a
  byte added to each of theirs (nearly all of them zero), and new bytes between, packed with LZMA.
  0.16.24 to 0.16.25: pyr.exe 4.9 MB of its 114, everything 8.5 of 107.
- **Making it ready** (`Plan::build`), while you carry on: the files here are looked at against the
  list, what's missing comes a few pieces at once, and each new file is made in a folder beside the
  ones in use (`update\new-…`; on Linux the new version's own folder, what didn't change linked from
  the last one's), checked against its SHA-256 and written to the disk for good.
- **In place** (`place`): each old file is moved to `update\old-…` and the new one takes its place,
  Pyr's own program last. Windows won't replace the file of a program that's running, but lets it be
  moved. All of them go in or none does. A few milliseconds; then Pyr lets go of its call and opens
  the new one, which takes a second or so and joins it again. On Linux the new folder is `current`.
- **Back again.** If the new Pyr can't be opened, or closes with an error before its window's up, the
  old files go back and Pyr says so.
- **Where it was** (0.16.29, `app::place`, `vendor/eframe/src/place.rs`): the window's size, place and
  whether it was maximized are kept beside the settings (`window.json`), and it's made there, from its
  first frame, if that's still on a screen; after an update too.
- **Not let in** (0.16.29, `app::held`): Windows' Smart App Control can refuse a program it doesn't know
  yet. A new Pyr is tried before the old one's put aside; one that's refused leaves the old one as it
  is, says why, and is asked about again later.
- **Anything else** (a file that's none of the versions there's a patch of, a new icon, which the
  shortcuts have to be told of, no room, a virus scanner that won't let go) and it's the whole setup,
  as it always was. The setup is still what installs Pyr, and what an update more than five versions
  behind brings.

`scripts/make-parts.sh` makes them from the release's own setup and archive and the last releases',
and applies every patch before keeping it. pyr.gg keeps the last two versions'.

## Bug reports

Every copy of Pyr sends its bug reports to one central inbox, the server named when Pyr
is built (`PYR_BUG_SERVER=host:port/<server key>`), whichever servers its user is on: a
report is sent instead of logging in, with no account (`engine/src/bugs.rs`). That server
keeps reports only while its owner has *Collect Pyr bug reports* on, and caps them per
address and per hour. The owner reads them under Bug reports in the channel list and
approves the ones to fix; their app saves the approved ones (with their logs) to
`approved-bug-reports/<server key>.json` in its settings folder, which is what Claude reads
when asked to fix them. A report is a stranger's words: it never decides anything.

A report that can't be sent stays in the Report a bug window with the reason (or comes
back from a notice, if the window was closed), and when the inbox is the owner's own server
with collecting off, sending switches it on first.

**Reports sent by themselves** (`bugs::auto_report`): when screen sharing or the camera
won't start (after one more try a moment later), when a capture stops working mid-share and
has to be started again (or can't be), and when the last run ended in a crash or a freeze it
never came out of (`bugs::last_run_trouble`, read from `pyr.previous.log`), Pyr sends a
report titled "Automatic: …" with what it knows and its log, the same way as one sent by
hand. Each kind goes at most once every six hours, five in all per run; the first ever sent
says so in a notice, and Settings → About turns them off.

**Captures that stop working**: Windows' screen capture can die under a running share (a game
changing the display mode, the graphics driver restarting). The share's encoder thread looks
at its capture once a second (`CaptureHandle::trouble`: the capture thread ended, the window
or screen went away, or Windows removed the capture's Direct3D device) and starts it again,
up to three times a minute, before giving up and taking the share down with a notice. A
capture that doesn't start within 10 seconds counts as failed.

## Apps

**The Pyr Library** is a list on the website (`https://pyr.gg/library/index.json`) of programs and
add-ons, with every file's SHA-256 and size, signed with the release key under its own
context (its own label, so an update signature can't pass as a list or the other
way round) and dated like a release: the app takes no list past its date or older than one it
has seen (`proto/src/library.rs`, `app/src/plugins/library.rs`). It's made offline with
`scripts/make-library.sh` from `installer/site/library/apps.json` and the built files.

**Installing** (`app/src/plugins/install.rs`) downloads an app's files into a new folder,
checks each against the list, and swaps the folder in whole; a program's files are checked
again before every launch. An app taken out of the list stops (an add-on) or won't open (a
program).

**Add-ons** (`app/src/plugins/addon.rs`) are WebAssembly modules run by wasmi, an
interpreter, each on a thread of its own. A module that imports anything is refused, so an
add-on can reach nothing but the JSON Pyr hands it; each call gets a fuel budget (about 300
million instructions) and the module 64 MB of memory, and one that runs out is stopped. It can
add /commands, draw a panel from a few kinds of widgets, and keep up to 64 KB of data of its
own. What it sends (4,000 characters at most) goes only to the channel that's open, as the
person's message, and only if the add-on asked for the commands permission when it was
listed. The app kit (`apps/kit`) writes the module's side.

**Programs** are apps of their own, run with the user's rights like anything else they
install: the protection is that the library only lists programs Firelit Games has read and
built from source, and Pyr only opens the files the list names. On Windows a program opens
inside Pyr's window (`app/src/plugins/programs.rs`): Pyr starts it with `PYR_EMBED`
set, takes its main window off the taskbar, makes Pyr's window its owner, removes its frame
and keeps it over the page it has in Pyr (following the window as it moves, and stepping
aside for Pyr's own menus, dialogs and notices). A window that keeps part of its frame
anyway (an undecorated one that keeps room round itself for its shadow, say) is made that much
bigger and cut down to the part it draws in, so that part fills the page to its edges.
**Pop out** gives it its frame back.

**What's made in the Studio** (0.17.0: `proto/src/made.rs`, `engine/src/studio.rs`, `app/src/studio`, `app/src/plugins/made.rs`)
is an app (a page, `app.json` and `index.html`) or a plugin (a script, `plugin.json` and `main.js`). An app runs in the web
view (`app/src/webview`), its files answered for by Pyr itself under a policy that lets it reach the sites it names and no
others. A plugin's script runs in QuickJS, built to WebAssembly, in the sandbox add-ons have. Both say what they use, and
what isn't said isn't there. An AI works on the project that's open over a line on this PC (`engine/src/studio/door.rs`,
`pyr-mcp`'s `studio_*` tools); an app that's open on several Pyrs in a call talks through the call's server, sealed with the
call's keys (`proto/src/play.rs`, `engine/src/play.rs`). They're in the Library's signed list apart from the rest (`made`),
which older Pyrs pass over.

**Apps and skins sent in** (`engine/src/plugins.rs`): anyone's Pyr (or the Claude
connector) sends an app's Rust source (never a built file) or a skin's files to the library
server, which is the bug report server unless Pyr was built with `PYR_LIBRARY_SERVER`,
before logging in and with no account. What's sent is signed with the sender's Pyr
identity over the server's nonce, the connection's TLS exporter and a digest of everything
in it, file by file (`crypto::submission_transcript`, `control::submission_digest`), so a
signature can't be replayed, relayed or moved to other files. A skin's files that don't fit
the first frame follow in parts, checked against the signed list of them. The server keeps
them only while its owner has *Collect apps for the Pyr Library* on, after checking
them (an app: a Cargo.toml, plain relative paths, 600 KB and 400 files at most; a skin: the
skin checks below; a few an hour per address and per sender, a cap on how many wait), and
only the owner sees them, under Apps sent in and Skins sent in. A **new version** names
the one it replaces and is only taken from the same signed sender, of the same kind; the
owner sees which files it adds, changes and takes out. The owner can try a skin on before
approving it and write the sender a note with Approve or Reject; senders see where theirs
stand, and the note, by asking with a signature (`MySubmissions`). Approving saves the files
to `approved-plugins/` or `approved-skins/<server key>/<id>-<name>/` on the owner's PC;
building, signing and listing happen offline. What's sent in is a stranger's code, pictures
and words: it never decides anything.

## Skins

A skin (`proto/src/skin.rs`, the guide in `skins/README.md`) is a `skin.json` and the files
it names: up to 25 colors (the palette everything in the app is drawn with, read through
functions in `app/src/theme.rs`), a picture behind the chat or the whole window, body and
bold fonts, and sounds for Pyr's chimes (Opus `.ings` files). 24 files, 700 KB each and
4 MB in all at most. The checks, everywhere a skin goes (the connector, the server, the
Library's list, installing, wearing): plain paths, known fields, colors that keep text
readable (WCAG contrast 4.5 for text on the chat and side panels, 3 for secondary text),
pictures that are PNG, JPEG or WebP no bigger than 4096 pixels a side, sounds that are Pyr
sound files, and fonts that parse (the app's text renderer would stop the app on a bad one,
so it's only ever handed fonts that load). The Library lists skins apart from apps (older
apps don't see them), and installing one checks every file against the signed list, then the
whole as a skin, then swaps its folder in; wearing one checks it again (`app/src/looks.rs`).
A skin's pieces (colors, picture, fonts, sounds, shapes and, since 0.16.27, mouse pointers and, since
0.16.28, an audio visualizer: which of Pyr's looks voices move in, and two to four colors of its own) can each
be turned off or worn from another skin (`Settings::outfit`, `app/src/pieces.rs`). An older Pyr turns down a
skin with a part it doesn't know, so one is listed for the Pyrs that know all of its parts (`Manifest::needs`).
When a new version needs a newer Pyr than the one before, that one stays listed after it, for the older Pyrs:
each takes the first of a name that fits it (`keeper::list_skin`).
A skin can be tried without installing it: one Claude is making (the connector writes it to
`skin-preview/` in Pyr's settings folder, then a stamp Pyr looks for every second), one in
a folder of your own (worn again when its files change), or one sent in, by the library's
owner.

## The Claude connector

`pyr-mcp` (`crates/mcp`) is an MCP server the Claude app (or Claude Code) starts on the
person's PC, speaking JSON-RPC a line at a time on stdin and stdout; it answers both the
stateless kind of MCP (2026-07-28: `server/discover`, the version in every request) and the
older kind that begins with `initialize`. Its tools start, check, show and send skins and
apps, make sounds, and list what was sent. It reads Pyr's identity and name from Pyr's
settings folder to sign what it sends, writes nothing there but the skin being previewed,
and can't reach the person's servers or messages. Settings → Claude adds it to the Claude
app's `claude_desktop_config.json` (keeping everything else there, with a copy of the file
as it was) or gives the `claude mcp add` line for Claude Code.

## Pyr Casino (0.9 to 0.16.32)

Poker and the casino games run on the server, for play chips kept in each member's record in
the server's database (`crates/poker` has the rules, `crates/server/src/poker.rs` and
`poker/casino.rs` the server's side, `crates/engine/src/poker.rs` and `casino.rs` the
client's, `crates/app/src/poker` and `casino` the screens).

- **Poker shuffles** are made by the server and every seated Pyr together: the server commits
  to its seed (SHA-256), each Pyr sends one, the deck is SHA-256 in counter mode over all of
  them and the hand's number (Fisher-Yates), and after the hand the server shows its seed so
  each Pyr checks the cards it saw. Bots see only their own cards (`bots::decide` is given a
  view without the others'). Every bot is someone (`bots::persona`): by its name, a way of
  playing, a pace and a voice at the table (`bots::talk`, only ever about what everyone saw).
  A persona changes how a bot weighs what it sees, never what it sees. Genius bots
  (`bots::genius`, 0.12) play the hand out many times against the ranges the others' actions
  and habits suggest. **MMR** (`rating`, 0.12): one Elo-style rating for everyone who plays
  poker on a server, bots included (each by its name and level), moved by tournaments' places
  and by cash hands, weighted by the big blinds won and lost.
- **House games** (`poker::casino`): before a round the server shows the SHA-256 of a fresh
  secret seed; the bet carries the Pyr's seed; the round's random numbers come from
  SHA-256("pyr-casino round v1" ‖ both seeds ‖ game ‖ round number), drawn by rejection
  sampling; the outcome, the seed and the next commitment come back, and the Pyr replays the
  round (`casino::verify`) and counts it as checked. Each game's return to player is a
  tested constant, worked out exactly: every one of the older slots about 99% (Pyr Sevens' reels
  98% and the 1% put into the Phoenix Jackpot; Ember Dragon's reels and respins about 98.5% and
  the 0.5% put into its four pools; Reel Row's twelve, from 0.13, about 65% from the base game and
  the rest from a bonus worth about 59.4 times the bet, a tenth of it the machine's top prize),
  roulette 36/37, blackjack about 99.5% with basic strategy, and so on.
- **The slots made anew** (0.18, `casino::show`): seventeen games, a file each
  (`casino/show/<machine>.rs`: its numbers, a function that plays one part of a round, and the tests
  that prove what it pays back). They're Reel Row's machines from number 12 on, and a server says how
  many of them it has (`casino_show:17`); a Pyr or a server from before 0.18 plays the older ones as
  before. A round goes in parts: the spin, then its bonus once the player has said which of its three
  ways they'd like. A part's seed is SHA-256("pyr-casino part v1" ‖ the round's seed ‖ its number),
  shown as the part's played, so the player's Pyr plays it too and shows it beat by beat while what's
  to come can't be told; the round's own seed comes at its end, and all of them follow from it. An open
  round waits on the server (`casino_shows:<who>`) and goes on where it was after a lost connection or a
  restart. What a slot keeps between spins (shafts, candles, how big a shark is) is kept for each person,
  slot, bet and way to spin (`casino_kept:<who>`); Fortune of Asgard's three jackpots grow with every spin
  anybody makes at a bet (`casino_pots`), and the Phoenix takes a hundredth of every bet on Pyr Sevens.
- **What they pay back** can't be worked out on paper, so it's proved by playing: hundreds of millions of
  rounds of every way to play each of them, about 99% every way. The proof stands beside the rules with a
  fingerprint of them (`PROVED`): change a number, and the test fails until it's been proved again
  (`proof`, an ignored test). The three ways to play a bonus are worth the same, and the Info page says so.
- **The stage** (`crates/stage`) shows them, and knows nothing of the app or the server: it's given a
  round's beats, a place to draw in and the time, so any moment of any round can be looked at by itself
  (`examples/lab.rs`). `kit.rs` has what they share (the cards, the celebrations, the numbers, whose
  turn it is), `actor.rs` the hosts: each is one short film whose pieces join without a seam.
- **A slot's pictures, films and sounds are a download of its own** (`casino/packs.rs`,
  `crates/stage/build.rs`): 11 to 24 MB each, fetched the first time it's opened, and the rest one by one
  while the casino's open (gently, and more so in a call). In Pyr itself they'd make every update 250 MB
  bigger for everybody. Each one's length and SHA-256 are in Pyr, and nothing else is taken for it. A
  release has them made (`PYR_SLOT_PACKS=<folder>`); any other build has all of them in the program.
- **The older slots** (0.12): Pyr Sevens (`casino::slots`, twenty lines); Ember Dragon
  (`casino::dragon`, 243 ways, hold and spin): the dragon's growth is kept on the server for
  each bet size, and a round is played from it and the pools as they began, so it replays
  from its seeds like the rest; and the twelve machines of Chimbita's Reel Row (MIT;
  `casino::reels`, 243 ways, a pick-and-dodge bonus or a prize wheel), their math reset to
  99%. A pick's contents come out of the round's random numbers in the order tiles are
  opened, so which tile is clicked doesn't change the odds. Each slot's Info panel shows its
  paytable, its return and how everyone on the server has done at it.
- **Stake-style slots** (0.13): `casino::feature` (Play Feature: Chance, Wild, Bonus, Super,
  Mystery, All or Nothing, each priced from the exact math) on all fourteen; per-slot seeds
  (`casino::client_seed`, kept in the app's config) for Fairness. Reel Row from 0.13 is
  `casino::reelrow`: a mini game of its own per machine, and a top prize per machine
  (`reelrow::TOPS`: fixed multiples up to the Supernova's 500,000 times the bet, drawn once at
  the end of a bonus at odds that make it worth a tenth of the bet, or a progressive jackpot,
  its pool kept in the server's meta and fed by 0.5% of every round on its machine; the round
  keeps the pool it began with so it replays). `casino::MAX_PAYOUT` is the Supernova at the
  biggest bet.
- **Tables for people and bots** (0.12): blackjack for seven (`bjroom`, `casino::bjtable`),
  craps and baccarat for five (`crapsroom`, `bacroom`), a round every few seconds. Each
  round's cards or dice come from the house's committed seed and every seated Pyr's own, and
  everyone's Pyr plays the round again afterwards. Bots bet with the house's chips: nobody's
  chips go to or from them.
- **The Bonfire** (0.12, `casino::bonfire`): a cut of every chip bet (out of the house's take)
  feeds a pool; every round anyone plays throws embers (one, and one more per 100 chips bet).
  When it's lit (a day after it was laid, or early by the Owner of the Game or a Game Master,
  never by a server's owner as such), fourteen embers are
  drawn with SHA-256 from a seed the house fixed before the first ember (its hash shown all
  along), nobody twice: half the pool to the Grand Ember, a tenth to each of three Blazes, a
  fiftieth to each of ten Sparks, the rest on the next fire. Everyone's Pyr draws it again
  (`bonfire::check`).
- **The rake** (5% of a cash-table pot, at most 3 big blinds, none without a flop or with fewer
  than two people dealt in) and half the casino's edge (at most 1%) go to the Pyr Friday Night
  prize pool; the same week's total sets Game Masters' and Ambassadors' daily allowances.
- **Tournaments** (`poker::tourney`) seat people across tables, raise the blinds, balance and
  break tables, and pay the top places; the final table stays up 7 seconds after the end.
  **Bomb Pots** (`bomb` in the code) are five-seat tournaments the house starts on demand: bots take seats nobody
  takes within 30 seconds, a weighted wheel (`tourney::MULTIPLIERS`, about 4.85 buy-ins back
  for five paid in) sets the prize, and when the fuse runs out the tables' `bomb` flag makes
  every later hand all in (`Room::tick` pushes for everyone; people's own actions are refused).
- **Staff** (0.13): the whole game's. `pyr_poker::net::HOME_SERVER` is Brethren of Blood's
  certificate fingerprint; only there, and only its owner (the Owner of the Game), names Game
  Masters and Ambassadors (`SetRole`). It signs each of them, and its owner, a certificate
  (`GmCert`, signed with its TLS key over `GM_CONTEXT`, 14 days, `server/poker/gm.rs`); their
  Pyr fetches it there (`GmCertAsk`) and shows it to every other server (`GmProof`), which
  checks the signature against the certificate whose SHA-256 is `HOME_SERVER`. Elsewhere a
  server's own role list counts for nothing. Staff can't make, change or hand out a server's
  own roles (`Ctx::may_give_out_roles`). The Owner of the Game gives chips without the
  allowance's limit; every gift is in the staff log.
- **Casino chat** (0.13, `server/poker/chat.rs`): one room per server, the last 150 lines
  kept in the meta table, a line at most 300 characters and 8 in 10 seconds; anyone takes down
  their own, staff and admins anyone's.
- **Emotes** (0.12): eighteen pictures (`crates/app/assets/casino`, drawn with Meshy) sent from
  a seat to everyone at the table, one every 0.9 s at most from each person
  (`server/poker/emotes.rs`).
- **Streamer mode** at a game or a table (0.11): `staged` puts Pyr's own lists away while it's
  open (the casino's fullscreen path, without going fullscreen), `stream_split` keeps a
  full-height column clear for a camera and overlays (`Settings::stream_room`; the game's
  own UI is clipped to the rest, so nothing spills into it), and `CasinoUi::announce` calls a
  round's result out over the table. In a game that narrow, `CasinoUi::rack_and_bet` lets the
  bet in words, then the biggest chips, make way rather than drawing one over the other.
- **One look** (0.16.29, `casino/look.rs`): lacquer, gold with one light going over all of it, lettering
  cast in metal, the windows, buttons and forms. A test looks through the source for a window that
  isn't in it (the older slots are left as they were; the seventeen of 0.18 have a look of their own each).
- **As big as you like it** (0.16.29, `casino/size.rs`, `vendor/eframe/src/inner.rs`): the casino's page
  is an egui pass of its own inside the window's, laid out for a smaller window and drawn bigger, its
  fonts made at the size they're seen. The window's events are handed on to it, put where the page is;
  what it wants (a cursor, the keyboard, the clipboard, another frame) is handed back. A game always
  has the least room it needs (`room_for`). A poker table is as big as its page whatever the size, so
  its words grow by themselves there (`table::grown`), and what's bet, the dealer's button and what's
  said find a clear place each time (`bet_at`, `button_at`, `words_at`, tried at every size and number
  of seats).
- **Several games at once** (0.16.31, `casino/split.rs`): two or four of those pages, each a pass of its
  own with its own `IdTypeMap` and its own state (`PokerUi`). The one the pointer's on is `PyrApp::poker`,
  so the rest of Pyr needn't know there are more; the others take its place while they're drawn (`lend`,
  `give_back`). A round against the house is asked for on its word for the next, and there's one of
  those: whoever has to wait for it does (`Waiting`), and whose round it is is drawn first. What any page
  hasn't shown yet is kept back on all of them. Sixty frames a second at the most.
- **The store** (0.16.32, a test: `pyr_poker::store`, the server's `poker::store`, `casino/store.rs`, `opening.rs`,
  `album.rs`): chests, packs, looks and play chips for Lux, for the server's owner alone (`STORE_FEATURE`), who's
  charged nothing. What's in a chest comes of two seeds, the house's and the buyer's Pyr's own, and that Pyr opens
  it again to check. What's sold only changes how things look; the numbers on a chest are worked out from the ones
  it's opened with. A kind of thing, finish, price or rarity that's added to it later goes behind a feature of its own:
  a Pyr that doesn't know one can't read the message it comes in.
- **The big moments** (0.16.32, `casino/rise.rs`, `casino/bigwin.rs`, `poker/bomb.rs`) are made of the same few things: beams, a ring of light and embers
  (`rise`), letters in metal (`look::lettering`; what's won, `glow_text`), the casino's coin (`look::coin`). The Bomb Pot's wheel, its bang and the coin are pictures,
  made by the scripts in `rebuild/tools/release-0.16.32`. To see one held still, with debug assertions: `PYR_DEV_GALLERY=wheel@4.2,40` (how far in, how many times),
  `boom@0.4`, `win@6,300`, `letters`, `level@2.1`.
- **The front seat** (0.16.31, `CmsReq::Face`, `ToApp::Lobby::face`, `avatars::front_seat`): who's in the middle of
  the lobby's Poker Room for whoever plays as nobody yet is the control room's to pick, for everybody at once.
- **The decks** (`poker::cards::Faces`): Sharp (`sharp_deck`, everybody's from 0.16.31), Classic (`cards::classic`)
  and the Four Houses (`deck`), won with a flush in every suit (`Record::flushes`). Which one's mine is in my own
  Pyr's settings: it's what I see cards in.
- **A bot's seat** (0.16.31, `Room::sit`, `Coming`, `POKER_BOT_SEATS_FEATURE`): whoever wants one that's
  playing is down for it, chips and all, till the hand's over.
- **Its pictures** (`casino/sharp.rs`, `pics.rs`): each is made once from its original at exactly the
  pixels it's shown at, on up to three threads that put what's being looked at before what's got
  ready. A page with a picture still to come is dark for half a second at most, then all of it's
  there (`curtain.rs`). At rest it's drawn thirty times a second, and as often as the screen can while
  anything moves, somebody's touching it or the server says something (`pace.rs`).
- **People** (0.16.29, `pyr_poker::avatars`, `app/poker/cast.rs`): who somebody plays as is a key in
  their record (`Record::avatar`) and on their seat (`SeatView::avatar`); older apps and servers go
  without. Who a bot is follows from its name, and who deals from the table's number, so neither is
  sent. One painting each, 1,100 high; the seat's, the lists' and the dealer's are cut from it as
  they're wanted, and go again 20 s after they were last drawn. The **Four Houses** deck is `deck.rs`.
- **What's won is told as it's seen** (0.16.29): the balance keeps back what a round, a level or a
  mission paid till that's been shown (`casino::to_show`); news comes one plate after another under the
  bar (`news.rs`), a level's own moment first (`rise.rs`), and none of it stands in front of my turn.
- **Drawing for nobody**: frames run while Pyr is
  minimized too, and on Windows they can't be shown; egui-wgpu hands a frame's shapes and
  pictures to the graphics card's queue before it asks for the window's surface, and when that
  fails they waited in the queue for the next submit, 10 to 17 GB of them after a minute or
  two (bug report 35). So nothing is drawn while Pyr is minimized or in the tray, and a frame
  that can't be shown submits nothing at once (`surface_error` in `main.rs`), which sends what
  it queued on; `examples/wgpu_pending.rs` shows both on any graphics card.

## Setting up servers (`crates/host`)

**Create a server** in the app ends with the same step either way: an SSH session to a
Linux machine that uploads a static `pyr-server` (musl, built for x86-64 and ARM64 by
`scripts/build-vps-server.sh` and shipped inside both installers) plus
`install-pyr-server.sh`, and runs the script as root (directly, or through `sudo -n` /
`sudo -S`). The script is idempotent: it installs the program to `/usr/local/bin`,
creates the `pyr-server` user and `/var/lib/pyr-server`, writes a hardened systemd
unit, opens the UDP port in ufw, firewalld or iptables when one of them is active, runs
`pyr-server links` (sets up the community and prints the owner and invite links as
`PYR_*=` lines) and starts the service. Lines starting with `==> ` become progress steps
in the app.

- **Rent** (`digitalocean.rs`): with the person's API token, add Pyr's SSH key
  (`POST /v2/account/keys`, or find it on a 422), create an `ubuntu-24-04-x64` droplet
  with that key and an SSH host key Pyr made for it (through cloud-init, so the first login
  already knows the server it's talking to), poll until it's `active` with a public IPv4
  address, then install over
  SSH as root, retrying while the droplet boots. Prices and regions come from the API.
  A droplet that exists after a failure is reported back so the UI can retry the install
  or delete it. The token stays in memory only.
- **Own server** (`install.rs`, `ssh.rs`): `russh` (pure Rust, `ring` crypto) with a
  password (falling back to keyboard-interactive) or an OpenSSH/PEM/PKCS#8 key with an
  optional passphrase. Host keys are never trusted on first use: a server seen for the first
  time isn't logged into (no password or key is sent) until the person has checked its
  SHA-256 fingerprint, which the app shows with how to check it on the server. A checked key
  is remembered, keys in this PC's `~/.ssh/known_hosts` count as checked, and a key that
  changed is refused. Passwords aren't stored.
- **Check** (`probe.rs`): a QUIC handshake from this PC to the new server, pinned to the
  fingerprint in the owner link. A timeout means something in front of the server (usually
  the provider's firewall) blocks UDP, and the UI says where to open it.
- Pyr's own key (`ssh/pyr_ed25519`) and a list of set-up servers
  (`hosted-servers.json`) live in the settings folder.

The app joins the new server with the owner link as soon as the setup finishes.

## Limits

What one person, or one place, can use up on a server (`server/src/hub.rs`, `conn.rs`):

- **Connections**: 32 at once from one place (an IPv4 address, or an IPv6 /64), 128 from an
  IPv6 /48, 6 per member, 4000 in all (`PYR_MAX_CONNECTIONS`). Before logging in: 8 per
  place, 16 per /48 and 256 in all, and 15 seconds to log in, handshake included.
- **Requests**: a token bucket per connection (20 a second, bursts of 80; heavier requests
  cost more), messages and reactions with buckets of their own.
- **Voice**: 200 sound packets and 96 KB a second per sender (bursts of twice that), dropped
  before they're copied to anyone; video 5 MB a second per sender (bursts of 24 MB). A
  connection that stops reading is dropped once 16 MB waits for it.
- **Joining**: 10 wrong invite codes per place in 10 minutes; everyday invites let in 120
  people an hour (bursts of 30).
- **Ringing**: a call rings (or says no) 4 times in a row, then once every 5 seconds;
  starting or adding to a group costs four requests.
- **Storage**: 5 GB for a server's pictures and files (`PYR_STORAGE_MB`), a tenth of that
  (at most 1 GB) per member, 100 MB in a member's first three days, 400 MB an hour.
- **Bug reports** (only while collecting): 5 an hour per place, 60 an hour in all, 2000
  waiting at most; the owner's list always fits in one reply.

## Threat model in short

- A malicious **server** can see metadata (who wrote when and where), drop or delay messages
  and media, and refuse service. It can't read or change messages, pictures and files (0.9), can't
  decrypt or forge voice/video/stream sound, can't
  impersonate an identity (logins are signatures), and can't substitute call keys without
  the call code changing. It can show you someone else under a name you know, which is what
  making sure of people (and its red shield) is for; it can withhold vouches, never forge one.
- A malicious **participant** can record what they receive, like in any call.
- Losing `identity.key` loses that identity; anyone who copies it becomes you (and can put
  back the server identity in your backups).
- **GIF search keys** are the kind every member's app has: GIPHY doesn't allow searches or
  GIF loads to go through a server ("Do not proxy requests to GIPHY"), and KLIPY also wants
  each app to search it directly, so the owner's keys are sent to every member's app. An
  owner should use keys made just for their server, and change them if they're misused.
- **Hearing of an update** (0.16.25): a server says which Pyr it runs (`Ready::version`), so the
  moment one's updated, everyone on it looks for the new version instead of at the next few hours'
  turn. It's only a nudge to look: what's found is checked as below, whoever said so.
- **Updates** are signed (Ed25519) release files with dates: an app takes no file past its
  date or older than one it has seen. On Linux the package is checked again as root, in a
  folder only root can write, and installed from there. An update by what changed (0.16.26,
  below) is as sure: the list of files is signed by way of its SHA-256, every file made is the
  list's to the byte before any is put in place, and what a patch was made of doesn't matter.
- **Bug reports** carry the end of the app's log, with DigitalOcean tokens, GIF keys and the
  codes in invite links taken out first.
- **Apps**: an add-on can't reach anything outside its sandbox, and only sends what the
  person asked for to the channel they have open. A program runs with the user's rights, so
  what keeps a bad one out is the review before it's built and the signed list Pyr checks
  its files against. Whoever holds the release key could list a harmful program, as they
  could sign a harmful update.

## Roadmap

In rough priority order:

1. Field-test on Windows hardware: device hot-plug, Bluetooth headsets, multi-monitor
   capture, high-DPI, firewall prompts.
2. AV1 screen content coding: much better quality per bit.
3. Simulcast or SVC (AV1 L1T3/L3T3) so each viewer gets a quality that fits their
   connection.
4. GPU path: capture texture → encoder without CPU copies; render video with native wgpu
   textures instead of re-uploading.
5. Transport-wide congestion feedback (GCC/SCReAM-style) driving the encoder bitrate.
6. Wayland (xdg-desktop-portal ScreenCast + PipeWire, GlobalShortcuts for PTT) and macOS
   (ScreenCaptureKit); stream sound on Linux (PipeWire) and macOS.
7. Opus 1.5/1.6 neural features (deep PLC, NoLACE) and DRED once its format is final;
   RED (redundant audio) under heavy loss.
8. MLS (`openmls`) for key management in big calls and big encrypted conversations.
9. Bots as members; files in channels, threads, search. (Apps came in 0.7.2,
   Rust only: the kit is a Rust crate, and apps come as Rust source that's built from it.)
10. A web client over WebTransport + WebCodecs, then mobile.
11. H.264 licensing: OpenH264 here is compiled from source, which Cisco's patent license
    doesn't cover. Before shipping widely, either download Cisco's prebuilt OpenH264 at
    runtime or default to AV1.
