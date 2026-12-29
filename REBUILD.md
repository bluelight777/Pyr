# Rebuilding Pyr 0.13.1 to 0.13.28

On November 10, 2026 the cloud workspace that held Pyr's only copy of the source from after 0.13.0
was wiped, with the release key. This repository starts again from 0.13.0 (GitHub,
`bluelight777/pyr`, tag v0.13.0) and rebuilds what 0.13.1 to 0.13.28 did, then adds what's new.
Nothing is released until the rebuild does everything 0.13.28 did: everyone installs the first
rebuilt version by hand once (it carries a new release key), and nobody should lose a feature.

## What we go by

- Every release's notes: `rebuild/notes-0.13.x.txt` (from each release's `latest.json`).
- The 0.13.28 programs (the Linux `.deb`: `pyr`, `pyr-server`, `pyr-mcp`, `pyr-bot`): run them
  beside the rebuild and compare screens and messages; their strings give the exact wording and
  the protocol's names (`rebuild/strings-*.txt`).
- The art: embedded in the 0.13.28 app (carved out into `rebuild/assets-0.13.28/`), and Blue's
  `meshy-mcp\pyr-casino` folder.
- The sounds: all 213 of 0.13.28's (INGS files: the soundboard redrawn, the ten ringtones, the
  casino's `c_*`, and each slot machine's band `s_<machine>_*`), carved out of the app into
  `rebuild/sounds-0.13.28/` and named from the app's own tables (the pointer next to each).
- The plugin kit and Library as 0.13.28 published them (`pyr-upload-0.13.28`).
- This session's transcript for 0.13.27 (programs update in one click) and 0.13.28 (AFK).

## Ground rules

- **The voice call is locked, as 0.16.12 has it** (Blue, Nov 29: "the voice call is perfect,
  lock this in and don't ever change it"). Above every rule below: nothing that makes a call's
  sound changes unless he asks for a change to it in his own words (CLAUDE.md says what that
  covers; the pre-commit hook refuses the rest).
- **Talk to 0.13.28 as it did.** Same feature names, message names and fields, so a rebuilt app
  works with a 0.13.28 server and the other way round. Check against the 0.13.28 binaries.
- **The echo.** Voice isolation and echo cancellation stay as 0.13.23 / 0.13.25 had them: with
  isolation, echo cancellation stays on, headphones or not. Twice a fix for "my voice went up and
  down" (0.13.11, 0.13.24) let the others' voices back through for people on speakers. Nothing
  ships that changes what the echo canceller does without Pyr's own echo test, speakers into the
  microphone, A/B against 0.13.28.
- **Voice and screen sharing: identical to 0.13.28** (Blue, while the rebuild was under way:
  "please make it identical to what it is now"). What the released rebuild does by itself in a
  call and in a share is what 0.13.28 does: its numbers and settings read out of its program,
  calls tried both ways (rebuilt with 0.13.28). A fix that changes the voice path (the
  headphones one for reports 657 to 675, say) stays in behind a switch and off, until Blue asks
  for it after the echo test. What can't be shown in the container (real speakers into a real
  microphone, a graphics card's encoder) is tried on Blue's PC, A/B against 0.13.28, before
  release; whatever can't be shown to match is said, not shipped.
- **Back up every session:** a git bundle to `Downloads\pyr-source` on Blue's PC and to the
  outputs folder. Keys live in `Downloads\pyr-keys` (never in the repository).

## The key change

- New release key (`pyr-release-key-2.txt`). 0.13.28 apps keep reading `latest.json` and
  `library/index3.json` (old key, can't change); rebuilt apps read new names signed with the new
  key (`latest2.json`, `library/index4.json`). The Keeper keeps its key; the new release key
  certifies the same one, and the Keeper writes both lists.
- The rebuilt server tells apps older than the rebuild, once, that a new Pyr is out and where
  to get it (pyr.gg), since their Update button can't offer it.

Done (2026-11-14): the app's `RELEASE_KEY` is the new key's public half and it reads
`latest2.json` and `library/index4.json` (`index2.json` before the Keeper's is up); it says
`release_key_2` in its login, and a server tells an app without it, three seconds after it logs
in, "There's a new Pyr, and this one can't update to it by itself: get it from pyr.gg." (an
error with no request: shown as a refusal, never reported). The Keeper, given `release_key2`
and `cert2_file`, keeps a second list (`library2` in its state, beside 0.13.28's) and puts up
`index4.json` with it: the same add-ons and skins, and programs as the new key endorses them;
`index3.json` goes on as 0.13.28's apps believe it (programs as the key before endorsed them;
the new key's are left out of it). Lists signed with either key are taken in. Run end to end
with test keys (the Keeper binary, the library tool, a 0.13.28 Keeper's state). The release
scripts write `latest2.json` (never `latest.json` again) and the page and `publish.ps1` read it.
The notice seen on a 0.13.28 app (Olive, on the rebuilt server): its error card, "Something
went wrong" over the words, with Copy and Dismiss, until dismissed; again at its next login.
Still to do: the swap itself.

On the day (keys by path, never printed): `KEY=pyr-release-key-2.txt KEEPER_PUB=<the "key" in
the VPS's /etc/pyr-keeper/keeper-cert.json> LIVE=<https://pyr.gg/library/index3.json, saved>
scripts/make-keeper.sh` makes the new key's certificate for the same Keeper key
(`keeper-cert-2.json`) and the live list with its programs endorsed again by the new key
(`index4-signed.json`); the release carries them, and `setup-keeper.sh` on the VPS keeps the
key before's certificate and key for `index3.json`, adds the new ones (`release_key2`,
`cert2_file`) and takes the list in once (`index4.json` goes up). The Keeper's key never leaves
the VPS. Once the key before's certificate runs out (it can't be renewed), `index3.json` stays
as it last went up and `index4.json` goes on. `installer/site/library/plugins.json` loses
Dominó Cubano's program.

## Moving the VPS's server to the rebuild (nothing lost)

The rebuilt server opens the VPS's own database, written by 0.13.28. Whatever 0.13.28 kept
that the rebuild doesn't know yet must come through untouched:
- [x] A casino record: all 34 of 0.13.28's fields known now (and anything else kept in `extra`); one
      this Pyr can't read is never written over (it plays with a new one meanwhile, said in the
      log); one from before levels keeps its level on the new curve.
- [x] Every other JSON the server keeps carries what it doesn't know along (`#[serde(flatten)]
      extra`), so writing it back loses nothing: the casino chat's lines, each game's numbers by
      the hour, day and all time, the big wins, the staff log, the Bonfire (the fire burning
      and its draws), the bots' ratings (a bot rated again keeps what was kept with it). Stored
      JSON this Pyr can't read at all is never written over: it's kept as it was under
      `unread:<key>` in the meta table (said in the log, once), and that one starts afresh.
- [x] Before the swap, every name 0.13.28 stores is one the rebuild knows (from its server's
      serde lists, `rebuild/tools/fields.py`, read again off its binary on 2026-11-14): bot
      levels `rookie regular hard shark genius`, games `slots blackjack roulette baccarat craps
      dice keno reels dragon plinko domino`, Bonfire prizes `grand blaze spark`, staff
      `game_master ambassador`: each read and written back the same, in 0.13.28's order (a
      test). A list holding a name this Pyr can't read is still kept whole under `unread:`.
- [x] Tables 0.13.28 added: none. Its schema is 0.13.0's, every table and index (compared in
      the test copy); the rebuild adds its props tables, which 0.13.28 leaves alone.
- [x] Tried: a copy of the 0.13.28 test server's database (seven casino records with 0.13.28's
      34 fields, 27 meta keys: the Bonfire, the staff log, who's let in the control room, the
      Friday pool, Plinko's numbers...) run by the rebuilt server, 0.13.28's app on it: the card,
      missions, Ember Back, Bonfire and jackpot as they were; daily chips claimed, dice and Plinko
      played (every round checked by 0.13.28's app). Then 0.13.28's server on what the rebuilt
      one wrote, 0.13.28's app on it: everything as left (103,676 chips, 2 XP to level 2, the
      dice mission at 6 of 40, the Bonfire at 1,000,930 with Carol's 42 embers), and played
      again. No meta key, record, field, table or index lost either way (`work/ui/swap.sh`,
      `dbdump.py`, `dbdiff.py`).
- [x] Short links keep working through the swap: Brethren of Blood's own code
      (`https://pyr.gg/brethren`, open on November 11, 2026) and its listed invites stay at
      pyr.gg. The rebuilt server announces with the same protocol as 0.13.28's (`pyr directory
      announce v1`, `api/v1/announce`, signed with the server's own TLS key, which the swap
      keeps; the release key plays no part) and keeps the community's code from 0.13.28's
      database. pyr.gg itself (0.13.28's directory and site) stays as it is. Tried with a
      local directory (`pyr-directory`) and a copy of the 0.13.28 test server listed there:
      its owner gave it its own code (`campfire`) and Carol made an invite, both listed by
      0.13.28's server; the rebuilt server swapped in on the same data announced the same
      two codes (same certificate, host and port), and someone new joined it with
      `campfire`.

## Releasing the rebuild (what's left, in order)

1. On Blue's PC, side by side with 0.13.28 (`Downloads\pyr-test`, README.txt there): programs
   inside Pyr (Torch & Conquer, Pyropoly on the NVIDIA card, Chimbrowser); the echo test with
   speakers; a screen share's encoder. What differs gets fixed or said before going on. The
   test copy is built with the `test-old-library` feature (`build-windows.sh -p pyr --features
   test-old-library`), so it reads the Library 0.13.28 reads (`index3.json`, the key before):
   without it, it reads only the new key's lists, which aren't up before the release ("the
   plugin list isn't signed by Firelit Games", Nov 16). `installer/windows/build.sh` refuses a
   pyr.exe built with it.
2. Blue's say (Nov 16): the version is **0.14.0**. The release notes say what's new and how to
   get it (install this one by hand once from pyr.gg, everything comes with them); they don't
   mention the wipe or the rebuild. What's new: prop bets in chat, the Updating screen, Reel
   Row Remastered on the rebuild's own numbers, the fixes found on the way. Still his: whether
   the voice fix for headphones, `PYR_FIX=pcgate`, goes in after the echo test.
3. The builds (keys by path): Windows (`scripts/build-windows.sh`, then
   `installer/windows/build.sh`: makensis is here), Linux (.deb), the VPS's server for x86-64
   and ARM64 (`scripts/build-vps-server.sh`, with cargo-zigbuild and Zig installed here and the
   Rust source in /home/claude/rustsrc for -Zbuild-std: both built and the x86-64 one run),
   the Keeper (`make-keeper.sh` with KEEPER_PUB and LIVE, above), `make-release.sh`. Since
   Prop Bets (0.14.2 on): `-p prop-bets` among the packages in the Windows and Linux builds,
   and `make-prop-bets.sh` after `make-keeper.sh`. Since 0.15.0: `make-props-feed.sh` after
   that (the props feed's maker for the VPS).
4. The swap, Blue at the VPS: the rebuilt server onto 0.13.28's data (backed up first), the
   Keeper's second certificate and list (`setup-keeper.sh`, run by the release), then
   `publish.ps1` from Blue's PC. 0.13.28's apps are told to get the new Pyr as they log in.

Where it stands (Nov 16): 0.14.0 built and checked (`latest2.json`, `index4-signed.json` and
`keeper-cert-2.json` verified against the new key, the programs' endorsements too; the
installers' hashes), and on Blue's PC in `Downloads\pyr-release-0.14.0`, published with
`publish.cmd`. Blue's say on the rest: the voice stays 0.13.28's ("the voice is working good in
0.13.28, don't worry about the voice bugs, just ship it": `pcgate` stays off, so this release
changes nothing the echo test covers); the GPU encoder goes in, on by default, falling back to
the processor's (not tried on a real card); the programs-inside-Pyr test skipped. `releases.txt`
is 0.13.28's `released` list (from its `latest.json`) and 0.14.0. Left as 0.13.28's on the VPS,
not in the release: the invite directory (`pyr-directory`: 0.13.18's game invites,
`pyr.gg/<game>/<ROOM>`, aren't in the rebuild's), its nginx settings (v6: `install-site.sh`
leaves v5 to v9 as they are), and the game relays. Rebuilding those comes next.

Published (Nov 17, 01:07 UTC), checked on the live site from Blue's Chrome: `latest2.json` says
0.14.0, signed with the new key; `latest.json` is still 0.13.28's (the key before; it runs out
2027-05-09, after which 0.13.28's update check finds it stale); the Keeper (the rebuild's) put
up `index4.json` (its certificate from the new key, its programs endorsed by the new key) and
signed `index3.json` again for 0.13.28 (the key before's certificate, until 2027-12-15, its
programs as the key before endorsed them): the same 4 plugins and 21 skins in both; the
downloads are the release's (both names, both sizes). Blue's 0.13.28 showed the new server's
notice ("There's a new Pyr…") as its red error card. Blue asked (Nov 17) for 0.13.28 to update
by itself: it can't (only the lost key's signature makes it install anything); the way over is
a link in chat (`https://pyr.gg/Pyr-Setup.exe`, `https://pyr.gg/pyr_amd64.deb`).

0.14.1 (built Nov 17, Blue's notes approved): no more automatic voice reports, approved bug
reports always in the owner's list, pyr.gg's page and the invite directory with games' invites
(the directory ships again: the rebuild's, answer for answer 0.13.28's) and settings v7, Pyr no
longer freezing as a program opens, and bug reports sent again (the address fixed). Checked:
`latest2.json` signed with the new key, both downloads' hashes, the page 0.13.28's with 0.14.1
filled in, the address in both programs, the Linux build starting on a test screen. On Blue's
PC in `Downloads\pyr-release-0.14.1`; he publishes it with `publish.cmd`.

0.14.2 (built Nov 17): Prop Bets in the Pyr Library with Pyr's side of it, voice isolation
keeping a TV across the room out (Mag's mother's TV), Linux's "closed by mistake", and all of
0.14.1 (which wasn't published: 0.14.2's notes carry its lines too). Checked: `latest2.json`
signed with the new key (0.14.1 and 0.14.2 in its released list), both downloads' hashes, the
page with 0.14.2, the bug server's address in both programs, the Linux build starting on a test
screen, Prop Bets' release builds (its listing signed and endorsed, its files' hashes; the
Linux one tried with a stand-in for Pyr). On Blue's PC in `Downloads\pyr-release-0.14.2`; he
publishes it with `publish.cmd`. Not tried: Prop Bets inside Pyr's window on Windows, and
isolation with a real TV.

0.15.0 (Nov 17): Prop Bets for everything (the checklist's "Prop Bets for everything, by
itself", `docs/PROPS.md`). New in a release: `pyr-props` among the VPS builds
(`build-vps-server.sh`), `KEY=… PROPS_KEY=… scripts/make-props-feed.sh` after
`make-prop-bets.sh` (the feed key made the first time, kept with the other keys; it goes up
once, then lives on the VPS: later releases take `PROPS_PUB` instead and bring only a fresh
certificate), and `setup-props.sh` on the VPS, which `install-site.sh` runs: the service
`pyr-props` as a user of its own, shut in, writing `<the website>/pyr/props/`. pyr.gg's nginx
settings serve that folder as they are (v7: a file with a dot in its name is the site's own;
checked against the invite patterns). Prop Bets in the Library is 0.2.0 (its listing and
`make-prop-bets.sh` take the version from `crates/prop-bets/Cargo.toml`).

0.15.0 as built (Nov 17, 23:15 UTC) and checked. The tests first, each package the way it's
built: the app and the window (148 and 7), the server (99), `pyr-props` (42), the protocol
(65), poker (182), the directory (16 and 2). Then the release itself, against the release key
Pyr is built with (31 checks; the scripts are kept with the rebuild's notes and tools, in
`rebuild/tools/release-0.15.0`): `latest2.json` signed, 0.15.0, its released list ending
0.14.1, 0.14.2, 0.15.0, its notes, both downloads the files it describes (the Windows setup
104,896,829 bytes, the .deb 106,179,952); the page; the VPS's programs there, its x86-64 server
and `pyr-props` running here and saying 0.15.0; the Keeper's certificate (for the Keeper on the
VPS, until 2027-12-22); Prop Bets' listing signed and endorsed, 0.2.0, its two programs and its
icon in `library.tar` as listed; the feed key's certificate (the release key's, for the feed
key in the keys folder, until 2027-12-22), and `pyr-props verify` taking the key and
certificate that go up. The chain of keys with the release's own programs: the VPS's
`pyr-props` made a feed with the real feed key (one round of its Gallery Draw alone, which asks
nothing of the network the first time), and the VPS's `pyr-server`, believing only the release
key it's built with, followed it ("followed the props feed opened=2"). The Linux release (Pyr,
its server, Prop Bets' window) started on a test screen. On Blue's PC in
`Downloads\pyr-release-0.15.0`: 51 files, read back from his PC and compared byte for byte with
the release made here; he publishes it with `publish.cmd`. The folder holds the feed key this
once (`upload\props\feed-key.txt`): the set-up moves it to `/etc/pyr-props` on the VPS and
removes what came up; the spare is with the other keys.

`setup-props.sh` dry-run here (`rebuild/tools/release-0.15.0/dryprops`, its two logs beside
it), as the VPS runs it but in a place of its own: a private mount namespace with no network
at all, its own `/etc`, `/usr/local/bin` and `/var/lib`, a made-up website, stand-ins for
nginx, curl and systemctl, and the real useradd, runuser and setfacl with the release's own
`pyr-props`, key and certificate. The stand-in systemctl starts the unit's ExecStart as its
user with everything read-only but the unit's two ReadWritePaths. The first time (the key
installed, closed to everyone else and gone from what came up; the service up as `pyr-props`;
the feed written, readable by the web server's user and signed down from the release key; the
status printed with 14 sources not reading, as they can't there), a second time (the key and
the state kept, the program before kept beside), a certificate for another key (it stops and
says so; the good one and the service untouched), and no key at all (it says so): all as
meant, with the website open and with it under a folder only the web server may enter (it's
let through that folder and no more).

What a full feed asks, tried here (Nov 18, no network; `rebuild/tools/release-0.15.0/load`).
The real feed runs to several hundred props (the leagues' most a day, the cities, the coins);
the made-up one here had 1,500 (`demo_feed --many`), the most a server lists to an app. The
Linux release of `pyr-server`: the first follow, every prop opened, took 0.2 s (the casino
waits that long, the once, when its props are turned on); standing still, a quarter of a
second of processor in 150 s; a round with results 0.13 s; after a restart, every prop looked
at again, 0.03 s; 16 to 26 MB. Prop Bets' window (the release's, with a frame timer added for
the measuring and taken out again: the rebuild came out bit for bit the shipped one), its own
work a frame: 2.5 ms on its busiest board with 600 props, 5.5 ms (10.6 at worst) with 1,500,
which is a board of 375; under 2 ms on its other pages; all 1,500 told to it in one line of
1.2 MB. The whole line at that size (that server, Pyr's Linux release, the window inside it):
1,483 open props on the front page, the board of 375, a bet placed and paid for. A board with
a game under way draws some twenty times a second for its LIVE dot: most of a core with this
machine's software drawing, little with a graphics card's.

0.15.0 changed before it was published (Nov 18, Blue's two asks; `docs/PROPS.md`, "The games'
sites"). Prop Bets in the Library says "by Maanix" (its listing's author; its review line
"Built by Firelit Games from Pyr's own source"). And the games no longer come from ESPN, whose
terms forbid it: Blue chose, of what was put to him, three free sites with a key each:
balldontlie (NFL, NBA, MLB), CollegeFootballData with its CollegeBasketballData (the two
college sports), The Odds API (NHL). Each is a `Scoreboard` written from its documentation
(none answers without a key), asked at the pace its free plan allows, its calls counted out
over the month. The keys are Blue's to get and to give, on the VPS, with `pyr-props-key <site>`
(asked for unseen, kept in `/etc/pyr-props/keys`); until a site has its key its leagues open
nothing and say so, and the rest of the feed doesn't care. What that changed in the release:
`pyr-props` for the VPS (both), `setup-props.sh`, `pyr-props-key` beside it, Prop Bets' window
(the NFL's and the NHL's words: no spread from these sites, no overtime prop for hockey; a
total against what's usual in a league where there's no bookmaker's line) and so its listing
and `library.tar`; the certificates and the signed lists were made again with it (until
2027-12-23). Pyr itself, its setups and the server are byte for byte what they were (built
again, they came out the same). On Blue's PC the ten files that changed were put in
`Downloads\pyr-release-0.15.0` (52 files now) and read back the same. Checked again: the tests
(`pyr-props` 53, the window 7, the app 148), the release's 35 checks, and the set-up's dry run
in both cases with the key helper added: a key given through it lands in its own closed file,
the maker starts again and says which sites have their keys, and the key is in nothing else
that's written or said. A night of hockey as the maker would run it, a look every five minutes
for twelve hours: the scores asked for twice, each game once it should be over, and settled as
it's seen (where a scoreboard only says how games ended there's no five-minute wait; the first
pace tried asked five times, and its test found a final game's wait being forgotten between
looks, which would have left it unsettled for good). A line score that comes after the score is
waited for three hours before the halftime leader is called off for want of it.

Not tried, and only the VPS can say: every source from the VPS's address; the three games'
sites at all (no answer of theirs has been read: whether balldontlie's free key reads all
three of its leagues, how soon CollegeFootballData calls a game completed, which way
CollegeBasketballData's spread is signed); api.weather.gov's forecast, Steam's and NASA's
picture API (written from their documented shapes); `setup-props.sh` on the real machine (the
real nginx and website folders, and the service's limits as systemd itself applies them: the
address families, the memory cap); Prop Bets 0.2 inside Pyr's window on Windows and the
Windows setup; and many members betting at once. The first round asks its sources one at a
time, 1.2 seconds apart to each host: a few minutes with all of them answering, and the
set-up waits five for the first feed before it says there's none yet (the release is
published all the same; the feed comes by itself). The set-up prints each source's state as
it ends, and which sites wait for their keys; `https://pyr.gg/props/status.json` has it
after, and `pyr-props-key` says what a site's leagues read the moment its key is given.

0.15.0 published (Nov 18, Blue with `publish.cmd`; read from the live site at about 01:50
UTC): `latest2.json` says 0.15.0 (released: 0.14.1, 0.14.2, 0.15.0), and the props feed's
maker is up on the VPS as `setup-props.sh` set it (its first time on the real machine):
`https://pyr.gg/props/status.json` made by pyr-props 0.15.0, twelve sources reading well
from the VPS's address (asteroids, crypto, gallery, launches, money, orders, picture, quakes,
steam, sun, treasury, weather: the Weather Service's forecast, Steam and NASA's picture among
them, which had never been read for real), and the six leagues each saying it has no key yet,
as they should until Blue gives the three sites' keys with `pyr-props-key`.

The three games' sites, read for real (Nov 18, 02:02 UTC, once Blue had given the three keys
with `pyr-props-key`): all six leagues read at the first try, with nothing they couldn't read.
From the feed itself, read in Blue's Chrome: 359 props, every one well formed (questions and
outcomes within their lengths, chances adding up, a source and rules on each). The NFL: 14
games (Colts at Texans on Thursday night to Packers at Rams the Wednesday after), each with
its winner, total against 44.5, margin and halftime leader. The NBA: 13 games, winner, total
and first-quarter leader. The NHL: 5 games (the ones The Odds API lists so far), winner and
total, "Golden Knights", "Red Wings" and "Montréal Canadiens" named right. MLB: reads, no
games (November). College football: 25 games with the bookmakers' spreads and totals. College
basketball: 15 games, 27 of the two sports' with a ranked team ("UNLV vs #11 Kansas", "#3
UConn at #12 Arizona"), Kansas favored by 16.5 as it should be (the spread's sign is as
football's). So balldontlie's free key does read all three of its leagues. One thing wrong:
"#8 Houston vs TBD", a tournament game whose other side wasn't decided, was opened with "TBD"
for an outcome. A game with a side that isn't a team yet is no longer opened, and one that
was is called off (`sports::unnamed`). That fix goes up by itself, without a Pyr release:
`scripts/make-props-upload.sh` makes `dist/props-upload` (the maker, the set-up, a fresh
certificate, no key), and `publish-props.cmd` on Blue's PC puts it on the VPS. Not seen yet:
a game of any of them settling (tonight's are the first), and how soon CollegeFootballData
calls one completed.

The first night (read from the live feed in Blue's Chrome, Nov 18, 07:50 UTC; all eighteen
sources well, nothing they couldn't read). Blue had run `publish-props.cmd` (its first time on
Windows): the three "Houston vs TBD" props stood called off, "one of its teams wasn't known
yet". Games settled from all three sites, 26 props in all. The NBA from balldontlie, its
quarters too: "Jazz 132, Clippers 107", "UTA 35, LAC 29 after one", "239 in all". The NHL from
The Odds API: "Stars 4, Golden Knights 3: 7 in all", "Flames 5, Sharks 2". College basketball
from CollegeBasketballData, four games with their halves, spreads and totals: "UNLV 35, Kansas
55 at the half", "Kansas -16.5", "Stanford 65, UC Irvine 61: 126 in all", "Seattle U 83,
California Baptist 54" (Blue's own bet, paid). One thing wrong: "West Virginia vs Auburn" came
with a start of 04:59 UTC, a minute before midnight Eastern and "startTimeTbd" false; it was
opened, closed at that minute and shown "Under way · West Virginia 0, Auburn 0" with the game
hours off. A start a minute before the hour is now a day with no time yet (not opened; one
opened already says "Start time to be announced" and takes bets again once its time is set).
Not seen yet: the NFL (Thursday), college football (the week's first games), the weather's
first highs (16 props waiting for theirs).

0.15.1 (Nov 18), what Blue found on 0.15.0's first night:
- "why this number?": a bet of 100,000,000 on a 76% favourite, in a market a million deep,
  read "worth 18,446,744,073,709,551,615 now". Its chance was nearer 1 than a number can say,
  the sum for selling shares back (`pyr_poker::props::proceeds_for`) lost what was left of the
  other side and came out infinite: the largest number there is on the page, and on the
  server a cash-out that took one chip and the whole bet (he had no chip left, so his was
  refused). The sum is worked out in logarithms from how the other outcomes stand against the
  one sold (exact however far a market is pushed: his bet sells back for 100,000,000 to the
  chip), and the server refuses a cash-out whose sum isn't between nothing and a chip a share.
- "Mag doesn't sound very clear, and I can hear myself echo through his mic": in the lab
  (`examples/mag_eval.rs`: voice isolation, a TV across the room 10 dB under you, the others
  out of speakers 10 dB down at the microphone), while the others talked and you were quiet
  something went out in 78 of 196 s on 0.15.0 (the TV alone: 9 of 89 s; 0.13.28's isolation:
  156 and 79). Isolation took the microphone's whole level for "as loud as you", the speakers'
  sound in it too: with a TV talking on (so there's speech in what the echo canceller
  leaves) each of the others' louder syllables opened the microphone, on the TV and on what
  was left of their own voices. Isolation now goes by the level less what the speakers
  account for (`mic_echo`'s estimate, once it's known that they come back): 18 of 196 s, your
  own talking as it was (11 of 159 stretches turned down, over the others 13 -> 14 of 55),
  and `aec_eval`'s thirteen isolation scenes the same line for line (echo the same or 3 dB
  better). The echo canceller itself isn't touched, and the microphone can only open less
  than before. A louder TV (5 dB under you) still comes through, either way (72 of 89 s): by
  level and by its dips it's you. Not tried: a real room (Mag's). `PYR_AB=isoecho` puts it
  back. "Not very clear" couldn't be measured here: his talking comes out the same in every
  scene; what's left is the TV coming and going with his words, which isolation can't take
  out from under a voice.
- Prop Bets is Pyr Prop Bets (Blue: "rename it to Pyr Prop Bets"): the listing's name, the
  window's title and headings, Pyr's own words for it. Its id stays `prop-bets`, so installed
  copies update in place (0.2.1).
- A house prop a manager calls off, nobody having bet on it, was forgotten after two days and
  opened again by the feed: it's remembered until its betting would have closed.
- The feed maker: college basketball's props say CollegeBasketballData (they said
  CollegeFootballData), the placeholder start above, and its status file says when the maker
  was built (`built`: an update between releases keeps its version).
Built, packed and checked (35 checks, all good; app 148 and window 7, server 101, props feed
56, proto 65, engine audio 44 tests), and the VPS's set-up run dry as it will really go: a
machine set up by 0.15.0, then this release over it, whose props folder has no key in it
(`rebuild/tools/release-0.15.1/dryprops`: 45 and 46 checks, an open and a closed website
folder; the key from before stays, the new certificate is for it, the maker is the new one and
started again with what it had opened). On Blue's PC as `Downloads\pyr-release-0.15.1` (51
files, read back and compared; `publish.cmd` there). Not tried: Windows, and Mag's room.
Blue published it the same morning (pyr.gg's latest2.json and the props maker's status both
said 0.15.1 by 10:50 UTC, every source reading).

0.16.0 (Nov 18), asked the same night: parlays ("add the ability to parlay into and rename it
to Pyr Prop Bets"). What they are, how they were checked and what the runs on the test screen
turned up is in the list below ("Parlays, and the name Pyr Prop Bets") and in `docs/PROPS.md`.
Built, packed and checked (35 checks, all good; app 148 and window 9, server 111, props feed
56, proto 65, poker 188, engine audio and casino 48 tests), twice: the first set of release
builds, tried on the test screen, said "1 legs of your parlay are in", and the second has
that right ("One leg of your parlay is in", "both legs won"; seen on the screen with the
release builds themselves, gold falling). The VPS's set-up run dry over an earlier release's
(45 and 46 checks). On Blue's PC as `Downloads\pyr-release-0.16.0` (51 files, read back and
compared; `publish.cmd` there). Its notes carry 0.15.1's lines after its own, for copies that
come to it from 0.15.0 or before. Not tried: Windows; more than one person's parlays on the
same props at once; Mag's real room (0.15.1's isolation).
Published the same day (Blue, with `publish.cmd`; read from the live site at 18:30 UTC):
`latest2.json` says 0.16.0 with the parlays' notes (released: 0.15.0, 0.15.1, 0.16.0); the
props maker on the VPS is 0.16.0 and all 18 of its sources read, with no trouble (Steam's
props are there now: 6); the Library's `index4.json` lists Pyr Prop Bets 0.3.0, its Linux
file the size of the build that was tried on the test screen. The weather's first props (20,
Wednesday's) were closed and waiting, as they should be: a day's betting closes at its
midnight there and its report comes an hour or two after the day ends.

0.16.1 (Nov 19): Blue, with two pictures of his Pyr: "it seems that bugs are not being reported
anymore. It says there is one bug, but when I look I don't see any to approve." The channel
list said 1; the Bug reports window said New (0), Approved (16). Reports were arriving: one was
waiting on the server. The window's list had no room for it. Since 0.14.1 the owner's list was
the approved reports first, whole, then what's waiting, in one reply of 700 KB; his sixteen
approved ones (733 to 748, Nov 15 to 17, all sent by 0.13.28 by itself: fifteen "my voice went
up and down for the others" with logs of 47 KB, one "Pyr stopped responding for a while") came
to 685,990 of its 716,800 bytes, so a new report with a log of its own was cut off the end,
while the count beside the channel list, which is the server's own, counted it. (The same
failure as Nov 17's the other way round: then it was the new ones that hid the approved.) What
it is now (`Db::bug_list`, `fit_logs`):
- Both kinds are always in the list, the approved ones first. What gives way is the logs: the
  approved ones' logs come first, then the waiting ones' in what's left; logs that don't fit
  are cut to their ends (where what went wrong is), one length for all, the short ones whole,
  from the start of a line. A log that's cut or left out says so in its first line, with what
  brings the rest, and its report says how long it was (`BugEntry::log_whole`, new; older Pyrs
  don't read it).
- Reports are counted as they're sent (JSON: a quote, a backslash and a line's end are two
  bytes each), which the list never did: seven hundred kilobytes of reports made of quotes
  would be sent as 1.4 MB, over the megabyte one message may be, and the list wouldn't load at
  all ("That reply was too big to send"). Counted that way the reply can be 900 KB, so his
  seventeen come whole.
- Each kind is read from the database by itself (the newest 300), and when there are more than
  even their words fit, each is sure of its share: the waiting ones of a quarter of the reply,
  the ones done with of a sixteenth, the approved ones' logs of half.
- The owner's window: when the server counts more waiting than the list has (a report came in
  while it's open), it asks for the list again by itself; if the list still hasn't got them,
  it says how many didn't fit and what makes room. A change of status brings the list again
  when it wasn't whole.
- Pyr Prop Bets stays 0.3.0 and isn't built again for the Library: the Keeper never takes the
  same version twice, so the release carries the files and the signed listing 0.16.0 published,
  byte for byte (`make-prop-bets.sh` now refuses to remake a version that's up). Its listing in
  the repository says "Parlays need Pyr 0.16.0 or newer" outright.
Until 0.16.1 is on the VPS: marking one of the old approved reports with a long log fixed or
rejected makes the room (Blue was told; the sixteen are his to close, not Claude's).
And the same day, while it was building: "In a message from Gonz, I tried to react to an image.
It worked the first time. I removed it and tried to re-add it it won't allow me to add an emote
as a reaction to his image." Found on the test screen (a second member, the bot as Gonz,
posting pictures; two emoji of the server's own put in its data): for a message low in the
window the reactions' picker is moved up to fit, and a press on the part of it above where it
would have started (the search box, the server's own emoji, sometimes Frequently used) closed
the picker and added nothing; further down it worked. The picker closes on a press outside it,
and asked egui whether the pointer was in its `Area`; egui notes an `Area` that's given a place
(`fixed_pos`) and kept inside the window (`constrain`) at the place it was given, not where it
ended up. A click whose press and release come in one frame got through (the test screen's
clicks, at first: which is why it took a press, a wait and a release to see it every time); a
person's never do. Taking the reaction off makes the last message shorter and so lower, and
the strip bigger: the same emoji that worked is then in it. Now the three pickers that closed
that way (reactions, and the emoji and GIF pickers by the message box, which are moved down in
a short window) go by where the pop-up is (`chat::pressed_outside`), as the others already did;
and they're asked for where they fit (`chat::kept_inside`, from the size they had the frame
before), so egui's note of them is right too and nothing under the part that would have been
moved can be pressed through its gaps. (The app's other pop-ups that are given a place and
kept inside the window close by where they are already; egui's note of them can still be off
while they're moved in.)
Built, packed and checked (37 checks, all good; app 150 and window 9, server 114, props feed
56, proto 65, poker 188, engine audio, casino and bug reports 50, and a bug report sent from
one Pyr to the owner's, end to end), the whole line twice: the second time with the pickers'
fix in. Seen on the test screen with the release builds (`rebuild/tools/release-0.16.1`):
- The list. A server holding sixteen approved reports with logs the sizes Blue's were and one
  new one. 0.16.0's server and Pyr: the count 1, and New (0), Approved (16), as on his. Only
  the server changed to 0.16.1: New (1). Both 0.16.1: New (1); approved, the PC's file has all
  seventeen whole. 0.16.0's server with 0.16.1's Pyr: after a few seconds "1 more report
  waiting on the server didn't fit in this list...", and marking a long approved one fixed
  brought the list, and the new report, by itself. A report sent while the window was open
  (`examples/send_report`) was in it six seconds later with nothing pressed. With twenty-four
  approved (more than fit) each long log came as its last 39 KB, saying so, the new report's
  log left out, saying so; approved, its last 37 KB came by itself. (On 0.16.0, marking one
  long approved report fixed and pressing Refresh shows the new one: what Blue was told.)
- Reactions. A press, a moment, a release on one of the server's own emoji in the picker's
  top row, the picker moved up for the last message: with the published 0.16.0 Pyr (out of
  its .deb) not added and the picker shut, three times of three; with 0.16.1 added, three of
  three. The search box in that part takes a click and typing; a press outside still shuts
  the picker; the picker by the message box in a window 420 high still picks.
  (Twice early on, once with each build, a press on the reaction button just after a reaction
  had been taken off left no picker showing a second and a half later. Twelve tries to see it
  again, eight of them in a row with 0.16.1 (`e2e/smile-loop.sh`), all showed it. Not
  explained; Blue was told.)
The VPS's set-up run dry over an earlier release's (45 and 46 checks); Pyr Prop Bets' listing
and files are 0.16.0's, byte for byte (the Keeper takes a listing in only when its version is
newer, so the same again changes nothing). On Blue's PC as `Downloads\pyr-release-0.16.1` (51
files, read back and compared; `publish.cmd` there). Not tried: Windows.

0.16.2 (Nov 19), asked the same night, 0.16.1 being live: "It seems like it's cutting off the
beginning of each of my words and sometimes I don't see the voice visualizer moving when I
speak", then "it's also cutting off the beginning of some of Mag's words too" (both on voice
isolation), and "Pyr Prop bets is just frozen, please fix for next version" (a picture: its
page drawn, a black strip along its bottom, Pyr 0.16.1).
- The words' beginnings were 0.14.2's (the TV across the room): speech not quite as loud as
  your usual level started as yours only once it sounded near, which takes 300 ms of speech in
  the last second to tell, so every phrase after a pause started strict. A soft one, or the
  softer start of one, waited for a louder syllable or never went out (the voice meter moves
  only while the microphone is open). The voice going in and coming out was never touched:
  nothing on the hearing side has changed since 0.13.28. Measured with `examples/onset_eval.rs`
  (new): unscripted speech, phrases with pauses between them (EARS, 48 kHz, two speakers,
  `tools/make-talk.py`), through the whole of the microphone's processing; a phrase's start is
  lost until its loud moments go out near full. Thirty phrases, quiet room, 0.13.28's isolation
  (`PYR_AB=tvgate,isoecho`) / 0.16.1's (`PYR_AB=isostart`) / now: starts cut by more than
  100 ms 1 / 10 / 1, never sent 0 / 2 / 0, loud moments lost 2.0 / 13.2 / 2.4%. Others in
  headphones 2 / 10 / 2; out of speakers by the microphone 8 / 15 / 8 (0 / 1 / 0 never sent); a
  fan 25 dB under your voice 1 / 11 / 6 (never sent 0 / 3 / 1), 20 dB under 1 / 10 / 8 (never
  sent 0 / 8 / 1): noise still makes a voice's dips shallow, better than 0.16.1, not 0.13.28.
  The second speaker the same way (quiet 2 / 8 / 2). Now (`capture::track_speech`): a phrase
  after a pause goes by the voice heard last (the last 3 s of speech, however long ago); dips
  are measured after echo cancellation, and what the speakers account for isn't in the 3 s;
  a voice across the room heard in the last minute (its 3 s far-sounding, 4 to 18 dB under
  yours, not taken as yours) puts 0.16.1's rules back (`FAR_VOICE_MS`), and so does the
  speakers playing while it isn't known yet whether they're heard in the microphone (the
  others' first words came out for 2 s in the Mag room without a TV until that was there).
  The TV and echo the same as 0.16.1: `tv_eval` (the TV 10 and 15 dB under you) identical;
  `mag_eval`, speakers 10 dB down: no TV, the others' voices back 0 of 196 s either way; with
  the TV 10 dB under, 18 either way, the TV alone 9 -> 12 of 89 s (the first time it's heard
  after you've talked, before it counts as a voice across the room: seconds 20 to 22, the rest
  the same seconds); `aec_eval`'s isolation scenes: your talking turned down as much or less in
  every one, the echo that got through within 2 dB of 0.16.1's (all under -70 dB) and lower in
  one (speakers, others talking, a game on: -68 -> -80 dB).
  With a TV on (Mag's), new phrases start as 0.16.1's did: his starts are clipped about as much
  as before, which can only be traded against letting the TV through (Blue was told).
- Prop Bets frozen: not seen here (the release build on a test screen with 449 props like his
  server's, two changes a second from a stand-in for Pyr, every page, hidden and shown, resized:
  it kept drawing). Found meanwhile: when a frame can't be shown (a game full screen over Pyr,
  the screen off), egui's frame has already been handed to the graphics card's queue and waits
  there for the next frame that can; Pyr's own window piled up gigabytes of them that way (bug
  report 35) and has sent them on since 0.11.0, but Prop Bets (0.14.2) never got that. 0.3.1
  sends them on (`surface_error`, as Pyr's) and says so on its errors. Whether that was his
  freeze isn't known. Pyr now says in pyr.log when a program's window stops responding and
  starts again, with the program's memory and the PC's (a big number would say it was this),
  puts the first twenty lines a minute a program writes to its errors in pyr.log, and in the
  program's bar says "isn't responding · Close ends it": Close on a frozen program ends it
  (before, Close asked it to close, which a frozen program can't hear, and nothing happened).
  Windows only, and not tried there. pyr.log also says when a program keeps putting its frame
  back (Pyr takes it off each step, and the program waits on Pyr each time).
- And at midnight, with a picture of the casino's Games menu open at the right of his window
  and an arrow from the Games button to it: "this menu needs to come off the games button,
  right now it's not connected." 0.13.28 put the panel 16 in from the bar's right; his window
  is 2576 wide, so it hung far to the right of the button, its caret outside it. Now it hangs
  from the button (its left 24 left of the button's), moved left only as far as the bar's right
  needs. Seen on a test screen 2560 wide, 0.16.1 then 0.16.2 (`release-0.16.2/shots`), and at
  1100 wide (the panel across the window, as before, the caret under the Games icon).
Built, packed and checked (44 checks, all good: among them Pyr Prop Bets 0.3.1's listing signed
and endorsed, its two programs in library.tar with the frame fix in them, 0.3.0 the one up now
so the Keeper takes 0.3.1, both Pyrs with this release's changes in them); every test (app 150
and window 9, again after the Games menu; server 114, props feed 56, proto 65, poker 188,
engine audio, casino and bug reports 51 with the new phrase-start test, which fails on 0.16.1's
rules, and a bug report end to end). Prop Bets 0.3.1's release build on a test screen with the
stand-in for Pyr: drawing and answering. The VPS's set-up wasn't run dry again: nothing it runs
changed since 0.16.1 but versions. On Blue's PC as `Downloads\pyr-release-0.16.2` (51 files,
read back and compared; `publish.cmd` there). Not tried: Windows (the programs' new handling is
Windows only), voice in a real call.

Pyropoly 0.2.5 (Nov 20, a Library-only update, between releases): the Free Parking pot Blue
asked for ("all fees paid go towards the middle pot, and when someone hits free parking they
collect all the fees that people have paid, along with drawing a card which they normally would
have drawn"), a Linux build, and 0.2.1 to 0.2.4 again on 0.2.0's source (the wipe took theirs;
its own repository and PLAN.md say how). A Library-only update since the rebuild goes through the
Keeper as a release's Pyr Prop Bets does: `scripts/make-library-upload.sh` (KEY, LIST: one
program's listing, FILES) signs it with the release key, the program endorsed, and makes
`dist/library-upload/` (library.tar with only its files, keeper/add/<id>.json, the new
`installer/site/install-library.sh`, which puts the files up first and then has the Keeper take the
listing in, and publish-library.cmd/.ps1, which says what index4.json lists after). The library
tool kept only a file's name as its path in the program's folder: a program's files now keep their
places (what follows <id>/<version>/<system>/: Pyropoly's assets/...), as 0.2.4's listing had them;
Pyr Prop Bets' listing comes out the same. Checked: the listing opens, is endorsed, 78 files each
for Windows and Linux as library.tar has them, the Linux program runnable. The Keeper's import of
it wasn't run here (it's the code every release's Prop Bets goes through).

A Library update (Nov 30), with 0.16.13: Static's skin. Blue: "add Static's skin under his
submitted skin, and put it in the next version of Pyr", "can you roll out a Pyr update with
Static's skin real quickly for me?" Static sent it in from his Pyr (submission 8, "Static's first
AI picture" 1.0: skin.json and background.webp, no fonts or sounds); Blue approved it, which saved
it in approved-skins in Pyr's settings folder, and copied that folder to his Downloads
(`pyr-approved-skins`). It's in `skins/statics-first-ai-picture/` byte for byte, listed in
`installer/site/library/plugins.json` under Static's name (as its skin.json says: the library
tool refuses a skin listed under anyone else's), so every release's lists have it from now on.
It goes up now without a release: `scripts/make-library-upload.sh` takes one skin as well as one
program (LIST `{"plugins": [], "skins": [it]}`, its folder from `skins/`), the Keeper takes skins
in as it does add-ons (`merge_into`), and publish-library.ps1 says how many skins the list has
after. Checked: `check_skin` (ready), its picture looked at (test bars and static, nothing of
anyone else's), the signed listing opens with the release key, its two files in library.tar by
their SHA-256. On Blue's PC in `Downloads\pyr-source\pyr-library-static-skin`; his to publish
(publish-library.cmd). Then Mark listed on his submission in Pyr, so the Keeper reviews his next
version itself.

0.16.13 (Nov 30), 0.16.12 on Blue's PC. Blue, with Hearthbound open inside Pyr: "I cannot resize
the window from the bottom or most of the right side. At the very top-right it allows resizing,
but I want to be able to resize Pyr/Hearthbound from any side." The notes: "Pyr can be resized from
any side while a program from the Library is open in it. The program used to cover the window's
bottom and right edges, so it could only be resized from the top."
- Why: Pyr draws its own frame on Windows, and egui's resize grips are the window's outer 5 points
  (`titlebar::GRIP`); a Library program shown inside Pyr is a window of its own (owned, top level)
  laid over `ui.program_area`, which ran to the window's bottom and right edges, so the mouse
  there was over the program and Pyr never saw it.
- The fix: `titlebar::clear_of_edges` keeps the program's area 6 points (`GRIP + 1`) inside the
  window's edges while Pyr has its own frame and isn't maximized or full screen (nothing to
  resize then, so it fills the window as before); `plugins/ui.rs` sets `program_area` through it.
  Nothing else moves: the voice call untouched (locked).
- Tests in release mode with the release settings (`PYR_BUG_SERVER=off`): engine 146, app 165 (the
  new one, `a_program_leaves_the_edges_to_resize_from`: the area kept clear of each edge, and the
  same rectangle when maximized or full screen). Built, packed and checked (74 checks, all good:
  the notes, the version everywhere, the VPS's programs 0.16.4's byte for byte, no key in the
  release). On Blue's PC in `Downloads\pyr-release-0.16.13`, all 54 files read back by their
  SHA-256. (`rebuild/tools/release-0.16.13`.) Not tried: the release on a PC; the edges with a
  program really embedded (no Windows here), only the area's rectangle in the test.

0.16.14 (Dec 1), 0.16.13 on Blue's PC. Gonz, through Blue: "Something is causing the update for
HearthBound to be slower than most other updates. Maybe ask AI why this might be happening? There
may be a bottleneck somewhere. You might even be building files into the game that are never
used." Blue: "both" (fix Pyr's installer, and pack Hearthbound's files). The notes: "Programs from
the Library install and update much faster: an update downloads only the files that changed since
the version you have, and the rest come several at a time over the same connection, instead of
every file again, one after another."
- Why: `plugins/install.rs` fetched every file of a program again for every version, one at a
  time, each with a new ureq agent (a new connection and TLS handshake each): Hearthbound's 734
  files spent minutes on handshakes before a byte of picture came down.
- The fix: one shared agent (per-request receive timeouts); a file the installed version already
  has, the same to the byte (its size and the signed list's SHA-256), is kept; the rest come four
  at once (`AT_ONCE`, `std::thread::scope`), the first error stopping the others; a kept file
  damaged since is fetched again. Skins share one agent too. (Hearthbound 0.10.1 packs its
  pictures into about twenty files besides.) The voice call untouched (locked).
- Tests in release mode with the release settings (`PYR_BUG_SERVER=off`): engine 146, app 166 (the
  new one, `updates_fetch_only_what_changed`: thirteen files served and counted, then an update
  asking only for the changed program, then only for a damaged pack). Built, packed and checked
  (74 checks, all good). The disk filled twice on the way (makensis died with a bus error at 141 MB
  free; the release copied its installer, .deb and .tar.gz twice over): make-release.sh hard-links
  those copies now. On Blue's PC in `Downloads\pyr-release-0.16.14`, all 54 files read back by
  their SHA-256. (`rebuild/tools/release-0.16.14`.) Not tried: an update through the Library on a
  PC (the test serves and counts the files here).

A Library update (Dec 2): Maanix's skin, Gold Big Boy. Blue: "add Maanix's Gold big boy skin to
Pyr". Submission 3, "Gold Big Boy" 1.0, sent from Pyr 0.11.0 (Blue had approved it, so it was in
his `Downloads\pyr-approved-skins` copy of approved-skins): skin.json, background.webp (the Pyr and
Firelit Games card backs and two gold "I will have it by Friday" chips on an indigo sunburst),
preview.webp, and Cinzel Bold with its OFL. It's in `skins/gold-big-boy/`, listed in
`installer/site/library/plugins.json`, so every release's lists have it from now on. Checked:
`check_skin` (ready), its pictures looked at (Pyr's and Firelit's own marks, an original cartoon of
their friends' joke, nothing of anyone else's), the signed listing opens with the release key, its
five files in library.tar and as listed by their SHA-256.
- It went up first as 1.0 under the name its skin.json gave, someone's real name. Blue, seeing it in
  the Library: "don't ever use a person's real name in Pyr. You can say Windowlicker's Skin or
  Maanix's skin. But don't use our names please." So nobody's real name goes
  in anything of Pyr's (the Library, the app, its pictures, these notes, the commits): people by
  the names they go by here. 1.0.1 (the same day): skin.json and the listing say Maanix (the library
  tool takes a skin only under its own skin.json's author; the new version makes installed copies
  update), and preview.webp's pretend chat, which named him, says Maanix: the name painted out
  (OpenCV's inpainting under its letters) and drawn again in the skin's own Cinzel Bold at 21.5 px
  in its gold, where the name was; nothing else in the picture changed (1,068 pixels, all in the
  name's place). The commit that brought it in was written again before it ever left this workspace,
  so the name isn't in the history either. On Blue's PC in
  `Downloads\pyr-source\pyr-library-gold-big-boy-1.0.1`; his to publish (publish-library.cmd).
- Later the same day (Blue: "don't forget to remove [the name] from Pyr skins"): the 1.0 upload on
  his PC (`Downloads\pyr-source\pyr-library-gold-big-boy`), which still named him, holds 1.0.1 now
  too (read back by its SHA-256), so whichever is run, the name doesn't go up again; 1.0.1 takes
  1.0's place in the Library when it's published. Pyr's own source never had it after 1.0.1.

A Library update (Dec 11): FDis, Prog's skin. Blue, with a picture of a chat in near-black olive
and lime: "please make a skin that makes Pyr look like this. Call it FDis by Prog". Made here with
the connector (`Documents\Pyr Skins\fdis` on Blue's PC), previewed on his Pyr ("preview"), then
"ship the Fdis skin". It's in `skins/fdis/` byte for byte (the connector's GUIDE.md left out: its
guide, not the skin's), listed in `installer/site/library/plugins.json` under Prog's name, as its
skin.json says. Flat and square: near-black olive panels, lime for buttons, links and highlights,
salmon and cream beside them, square corners and pictures, an outline around what's open, thin
outlines, a faint dotted grid behind the whole window, and Liberation Sans (under the SIL Open
Font License, `fonts/OFL.txt`). Checked: `check_skin` and the library tool's `check-skin` (ready,
six files, 958 KB); its pictures looked at (Pyr's own window on a test server, Blue and Prog by
their Pyr names; the grid), nothing of anyone else's; `scripts/make-library-upload.sh` with its
listing alone, then `pyr-lab\release-tools\check-library-fdis.py` (19 checks, all good: the
listing signed by the release key, FDis alone in it under Prog's name, its six files in
library.tar by their SHA-256 and each the repository's byte for byte, nothing else in it, the
scripts that put it up the repository's). On Blue's PC in
`Downloads\pyr-source\pyr-library-fdis`, read back by SHA-256; his to publish
(publish-library.cmd). A release doesn't undo it: setup-keeper.sh takes a release's own list in
only the first time, and adds to the Keeper's list after.

0.18.0 (begun Dec 26, 2026, on a copy of its own beside 0.17.x; Blue: "remake all Pyr Casino's slots so they are massively improved", "Each game should be unique and have different mechanics", "make it
super fun and addictive", "Keep the rtp to about 99%"):
- **Seventeen slots made anew**, each a game of its own: Zeus on Tilt, Candy Quake, Mole Money, Fish & Chips, Neon Ronin, Nine Lives, Frostbeard, Last Light (from a design Blue sent), Double Trouble, To
  the Moon, High Note, The Daily Grind, Sticky Fingers, Fortune of Asgard, Rock Garden, Ember Dragon and Pyr Sevens. A server says how many of them it plays (`casino_show:N`, `SHOW_FEATURE`); one from before
  has the old ones, and where a machine was made anew the old one isn't shown beside it (`Machine::was`).
- **The rules** are in `crates/poker/src/casino/show/`, a file a machine: `RULES` (its numbers), `PLAYS` (its ways to spin and what can be bought), `part` (plays it on from what was picked last), and a list
  of beats that says all that happens. The house plays a round part by part (`net.rs`: `CASINO_SHOW` 140): each part has a seed of its own, promised beforehand, so a choice in a bonus can't be known ahead,
  and everybody's Pyr plays it again to be sure. A round that waits for a choice is kept by the house, till next week if need be.
- **99 of every 100 comes back**, however it's played and whatever's chosen: every choice is worth the same, and the game never says otherwise. It's measured, not reckoned: `lab.rs` plays hundreds of
  millions of rounds (the ignored test `proof`; `tunes` and `turns` find the numbers), and what came of that is held in `PROVED` with a mark over all the numbers. Change one and
  `it_pays_back_what_it_says` fails until it's been proved again. Nothing's rigged, no near miss is made up, and a win smaller than the bet isn't celebrated.
- **Fortune of Asgard has three jackpots** (Mini, Major, Grand) and Pyr Sevens has the Phoenix: they grow with everybody's bets, and what they pay is in the 99.
- **The stage** is `crates/stage` (it knows nothing of the app: `House` is all it has of it): `kit.rs` (what all of them have: the board, the cards, the meters, the celebrations; `Scene` is what each does by
  itself), `actor.rs` (the host: a film of pieces with ways home from every picture, so he can turn to the next thing at any moment without a jump), `fx.rs`, `brush.rs`, `num.rs` and `slab.rs` (words cut
  into a plate), `put.rs` (tests that look at a page as a person does: everybody's whole in the picture, everything that's written can be read, at nine sizes of window). `examples/lab.rs` draws any moment
  of any round to a picture or a film without a window.
- **Each machine's pictures, films and sounds are a pack of its own**, fetched as it's first opened (`crates/stage/build.rs`, `files.rs`; the app's `casino/packs.rs`): all of them are 250 MB. As a rule
  they're all in the program (tests, the lab, quick builds). For a release both systems are built with `PYR_SLOT_PACKS=<folder>`: the packs go there and the program has only their names, lengths and
  SHA-256; `make-release.sh` sees that both systems' are the same and uploads those pyr.gg hasn't got (`/library/slots/`). With the casino open the rest come by themselves, one at a time and gently
  (1 MB/s in a call). They're kept in `slots` beside the Library's folder; the uninstaller takes them away.
- **What Blue said of the look, held by tests or by rule in every machine:** what lies in a cell is whole inside it and centred; words on a plate stand on the plate; a logo is polished, whole and easily
  read; no rainbow in Asgard; no rune or sign that hate groups use, anywhere; no "Don't" on Zeus's; hosts move without a skip (`they_go_no_faster_than_can_be_seen`).
- **Every word says what does happen** (Blue, Dec 28: "take out the word Nothing, use a different word", "don't use words like this"): no "no", "not", "nothing", "never" or "n't" on a plate, a sign, a card, an
  Info page or in what a host says. `no_machine_says_no` (the stage) and `no_slot_says_no` (the app) read them all.
- **Every bonus has a painted scene of its own**, and a slot goes home by itself once its last card's gone (`Scene::homes`): its own place, its board lit and whole.

0.17.3 (begun Dec 27, 2026):
- **A menu stays with whoever it was opened on** (`menu::own`, `stage::on_the_page`; Blue, Dec 27, with a picture of a tile's menu in a call: "when Prog tries to adjust Chimbita's volume it's
  not working", "on Windows"). What a menu opens on went by the order it's drawn in, which is how egui names whatever isn't given a name. On the call's page the big spot goes to whoever talks
  and is drawn first, so a menu that was open on somebody was somebody else's a moment after another began to talk: the slider that was pulled moved their volume, and Mute, Server Mute and
  Server Deafen were theirs too.
  - Seen in Pyr itself with three in a call before anything was changed: Mara's menu became Theo's, and he was the one turned down to 13%. Since: hers stays hers with Theo talking in the big
    spot, she's 13% and 16 dB quieter in what's heard, and he's as he was. The same with her share watched big and the menu opened on her small tile (the picture's own arrangement), where 100%,
    13% and 200% are heard at what they say.
  - The volume was right all along, from the slider to the ear: `a_persons_volume_is_heard_at_once_and_stays_theirs` (three engines and a real server: moved while they talk, after they've been
    away, after my own sound began anew). Nothing of the call was touched.
  - It was so wherever a list turns under an open menu: the servers and unread conversations down the side, channels, the member list, friends and their buttons, private chats, who's in a group,
    the Library's own rows, compact mode's, the soundboard's, the casino's chat.
  - In the chat it could have been: a message far off the page is only the room it takes, so in a long conversation one more coming in may leave out another further up, and everything below was
    named anew. It wasn't seen going wrong there (twice tried with the chat as it was: 30 messages, and 75 of which a start loads the last page). Every message has an identity of its own now, and
    with it the menu on a name, a film's slider that's in hand and the box a message is being changed in. It looks as it did, to the pixel.
  - `what_opens_a_menu_has_a_name` goes through the source: what a menu opens on is named by what it is, or it's one of a kind and on the test's list, with why.
- **There's one sign for something waiting to be read** (`trail.rs`, `unread.rs`; Blue, Dec 27, with a picture of the channel list: "why do we have two different symbols? shouldn't these be
  consolidated if they both indicate a message is waiting?", and "I like the orange one better as far as it's design, if you could make that one orange or red it would be cool"). The pill with
  the speech bubble and the number, orange for what's new and red for what's to me (a mention, a direct message, a missed call, a friend request): channels, servers, private chats, groups, the
  home button, tabs, compact mode, the call's buttons. The red pill and the red discs are gone, and `no_second_sign` reads the source for one coming back. (Updates to installed apps keep their
  green disc: that's no message.)
  - On the taskbar's button and the icon by the clock there's no room for a number beside the bubble, so there it's the bubble itself, in that color, with the number in it in white (three dots
    by the clock). First it was the disc with a white bubble and in that the number; Blue: "these look like pool balls like an 8 ball". Its tail points at the campfire ("the red speech bubble
    should point toward Pyr logo"): Windows lays 24 dots of sign over the icon's upper right corner, 21 from its left and 9 above it, measured on his own picture.
- **Everyone in a call has a whiteboard** (gorpnostic's pull request #14, with #13, which it stands on: any color and size, shapes, arrows, words and undo when drawing on a share).
  `whiteboard.rs`, `draw.rs`; its own page in ARCHITECTURE.md. What was changed here before it went in, all of it Blue's to pick from pictures:
  - How thick it draws was a slider with the number of dots on it ("this doesn't look good. fix this particular button"). Three flat drawings of others: "I don't like any of these". Then
    three finished ones: "I like the drops of ink the best, but it looks very similar to the color choices, maybe you could put the color choices in a box?" So it's five drops of the ink that's
    in hand, a dot of it on the board as one's pointed at, and the colors are squares in a box.
  - They were painted tins first, and one of them a white dish: "I don't like that this is all dark, but white where I select the line size", and then "I like how simplified the original looks,
    the boxes with different colors have so much going on, can you keep the second design but make it more simplified like the first". Everything on the bar's flat now, and the board's frame and
    ledge are drawn, slim, in one tone each (`board_art.rs`); `the_toolbar_stays_plain` holds it there. "better."
  - From him to anything like it: a toolbar's plain and flat, two controls beside each other don't share a shape, and nothing in a dark set is bright white.
  - What two outside readers of it found, mended before it went out: pasted twice in a row, the second picture never came; a board was offered on whoever's Pyr is too old to have any, and
    nobody knew (each says it has them now, and an open board names who can't see it); a full board began anew for a newcomer at every stroke, and never got there; writing pulled bigger had
    every size of every letter kept on the graphics card (six sizes are, and the rest is made of those: `draw::words`); a changed Pyr could put any board out of reach with a number from far
    ahead, or fill it. `nobody_can_spoil_a_board`, `a_full_board_gets_there`, `its_known_whose_pyr_has_them`, `whoevers_muted_cant_draw`, `words_of_any_size_take_little_room`.
  - A touchpad's tap can be down and up again between two frames; the pen, the words and the rubber heard nothing of one that short, here or on a share (`draw::pressed_on`, `a_tap_is_a_press`).
  - And what a third reader found, of the mends themselves: words that end in a V, ended with Enter while it's still down, and the picture copied last was on the board in front of everyone (a V let
    go of is a paste only with Ctrl: `a_v_thats_typed_is_no_paste`; the chat's box asks the same); whoever came while a board's owner was muted by a moderator saw it empty
    (`a_muted_ones_board_is_there_for_whoever_comes`); one changed Pyr could keep a picture from ever arriving (parts are put together by who sends them: `a_picture_comes_a_part_at_a_time`); two
    pictures pasted in one place looked like one (`two_pictures_are_two_to_be_seen`).
- **Escape gets me out of the share I'm watching** (`esc.rs`; Blue, Dec 27: "when I am in someone's screenshare I want to be able to hit escape to get out of the screen share"). From the full
  screen it's in the window again, as before; in the window the next press stops watching, and the call goes on. One step a press, however long it's held; whatever's open over it goes first (a
  menu, a card, a picker, a dialog, the pen), and so does a message that's being typed. Whatever closes on Escape takes the key (`esc::pressed`), which a test reads the source for.
- **"Stop sharing" is in every menu that's about me** (`app::stop_sharing`; Blue, Dec 27, with two pictures from gorpnostic's Pyr: "when he right clicks on himself, he cannot unshare his
  screen. when he right clicks on his name in the Tavern, same thing"): my tile in the call and my share's, my name in the voice channel (compact mode's too), in the member list and over what
  I wrote, and the share button's own menu, at its end (what was first there still is). Only while I share; the call goes on. `every_menu_of_mine_can_end_my_share` holds it there.
- **Pyr goes on under a menu of Windows' own, and push to talk's key stays out of it** (`goes_on.rs`, `eframe::again::look`; Blue, Dec 27: "when someone right clicks on Pyr in the taskbar they
  cannot hit push to talk while in that menu"). Tried on a real Windows 11 with a real Pyr in a call and somebody there who writes down how loud they hear it (`demo ears`):
  - The voice went out a tenth of a second after the key with every menu open, as ever (V under each of them; under the taskbar button's own also `, Caps Lock, both Ctrls and Shifts, Space, Tab,
    B, T, F8, Left Alt and the mouse's two side buttons). But with the menu of Pyr's icon by the clock open, not one dot of Pyr's window changed: Windows runs that menu in a loop on the window's
    own thread, and nothing woke the window when its next picture was due. No ring, no bars: nothing to say that the key was down. And the key went to the menu as well, which does with it what
    menus do (Alt closes it, a letter picks what begins with it, any other rings Windows' bell).
  - A timer of Windows' own has the window look at what's due meanwhile, and what a menu's told goes by a listener first that keeps the talk key from it. The same under the window's own menu
    (Alt + Space, Shift + right-click on the taskbar). The taskbar button's own menu is the taskbar's: Pyr went on under that already.
  - Nothing of the call was touched. `the_talk_key_is_nothing_to_a_menu`, `pyr_goes_on_under_each_of_them` (on Windows).
- **In compact mode a share comes out into a window of its own** (`popped.rs`; Blue, Dec 27: "In compact mode when someone is screen sharing I want it to have a popout mode with magnetic
  snapping and the ability to resize the screen being shared, make it look amazing"). "Pop out" in the middle of the picture (or by Watch, or in its menu) lifts it off, right where it is, and it
  goes to where the last one was: beside Pyr's window, the first time. It's nothing but the picture, in the share's own shape, till it's pointed at (`popped/look.rs`): whose it is and how it's
  going, its sound, on top or not, back into Pyr, the whole screen, stop; the pen and the zoom are there as they are in Pyr. A line in Pyr's own window stands for it meanwhile. The next share I
  watch comes out too, till I put one back.
  - **It's magnetic** (`popped/magnet.rs`: sums alone, in the screens' own pixels; `popped/hands.rs`: who moves the windows): 20 points from an edge of the screen (or of the taskbar), from
    Pyr's own window or another share it's caught, 30 and it's let go, with a light along the side that has it, and one that comes up as it's drawn near. Up against Pyr's window it's stuck
    there and goes where that goes, on its other side where there's no room for it. Pulled by its edges it's caught the same way, and stays in its shape.
  - **And so is Pyr's own window in compact mode** ("Pyr compact mode should be magnetic too"): by the same hand, with what's stuck to it. The full window is Windows' to drag, as ever.
  - Windows' own dragging has a window be half the screen at its edges, so a thread of Pyr's moves these, once for each time the screen's drawn. On Linux a program can't put its windows where it
    likes: the desktop drags them there, and there's no magnet.
  - A click on it leaves the game in front (it takes the keyboard only for the pen, and over the whole screen). It isn't on the taskbar.
  - With the last one left out, the next goes straight out: Pyr's own window only has the line for it (`There`). Put back, its place in there is made first, it flies to it, and its window only
    goes once Pyr has drawn the picture under it.
  - Drawn small, letters stay letters: the card makes the picture just as small as it's shown first, out of all of it (`eframe::video::Texture::shown`, `vendor/egui-wgpu/PYR.md`). Drawn straight
    from 1080p at a quarter of its size, half of every letter was left out. The same for a share in the slim window itself; in the full one, and for cameras, it's drawn as it was.
  - Pyr's own window isn't painted for its pictures, nor it for Pyr's: `App::paint_again` is asked for each window by itself (`vendor/eframe/PYR.md`).
  - What the readers found of this: with a program that's run as administrator in front it couldn't be dragged (Windows says no button's down; its own window hears of it: `hands::holds`); two
    that came out together lay on each other (one goes after the other: `next_out`); words written on it set off shortcuts that are one key (`Engine::set_typing_aside`); a light at the slim
    window's edge that nobody put out (`goes_out`, `nothing_stays_lit`); out of full screen to a screen that's been unplugged (`before`); not to be seen for a while after a small update that
    didn't go in (`popped_close`); the strip held still for a while before it's dragged lost the magnet (`drags`); minimized with everything else (Win+M) it couldn't be had back, and "Back into
    Pyr" with Pyr minimized put it where nobody looks (`hands::front`, `tray::unhide`).
- **Only the Pyr that's installed opens with Windows** (`autostart::does`). A copy that was being tried on Blue's PC had put itself there when a setting was changed in it (its own settings live in a
  folder of its own, but that value is one for all of Windows' user), and after the PC was started again on Dec 28 Windows opened that one as Blue's. One with a folder of its own (`PYR_HOME`) and any
  development build leave it alone now; `only_the_installed_one_opens_with_windows`.
- **The casino's pages keep up with its server** (`casino::to_open`, `ServerView::logins`; found while a jackpot was filmed over a server's restart). What a page asks for once (the casino's
  state, the jackpot) it asks for again each time I've come in there anew: one that stood open while its server was started again went on showing the old jackpot, and heard of nobody's big wins,
  till the lobby had been opened.
  - And a line that's lost for a moment is nobody's no: it said "THE HOUSE SAYS NO: connection lost". Now it's "Lost touch with the casino: getting you back in. Your chips are where you left
    them." (`casino::news::of_no`, `server::only_lost`; `a_lost_connection_is_nobodys_no`.)
- Development builds: `PYR_DEV_HEARS=<file>` writes down how loud the call is (twice a second, nothing's played), and `PYR_DEV_SHARE=test:pattern` shares that picture as soon as the picker's
  asked for, which never opens: a trial has no business with the PC's real screens. With `RUST_LOG=…,pyr_engine=debug` the log says when push to talk's key is held and let go.

0.17.2 (begun Dec 26, 2026; the slots made anew, 0.18.0, are on a copy of their own till they're all there):
- **The mouse going over the window doesn't have it drawn over and over** (gorpnostic's pull request #12: `Redraws::pointed` in `vendor/eframe`, `vendor/egui`, `eguis_rest.rs`): egui drew
  twice more at once after each move, and by then the mouse had moved again. Sixty times a second at most now; a click, a drag, the wheel or what's animated is seen to at once.
  - Measured here before it was merged, on Windows at 120 Hz with a mouse of 1,000 moves a second: over a chat 120 pictures a second came down to 70 and 30% of a processor to 17%, over the
    channels 27% to 17%. (On the desktop nobody sees, Windows says after every move that the mouse has left, and each of those has the window drawn: both builds were measured with that left out.)
  - Its egui is crates.io's 0.33.3, checked file by file against the crate's own archive, but for the two places its `PYR.md` names.
- **What's unread is a speech bubble on embers on the taskbar's button** (`unread::news_pixels`; Blue, Dec 26, with a picture of it: "this white icon looks lousy, fix it please"): it was an
  empty white circle with a black rim over the icon's corner. As big as the red number, and with no rim either. The icon by the clock keeps its light dot: there it lies on the fire, and
  embers on fire can't be told from it.
- **And from there on it leads to the message** (`trail.rs`; Blue, Dec 26, with a picture of his whole screen and an arrow at the mark: "what does this even mean? when I have Pyr fully open I
  don't know where to go, this indicator doesn't indicate much"). What was new was in the chat of the voice channel he was in, and all that said so was a white dash and two white dots, four
  points across. It's the taskbar's mark all the way now, whatever skin's on: on the server's icon (right on the mark, a click goes to what's new), at the end of the channel's row with how
  many are new, on the button that opens the call's chat ("1 new message"), on the card by a server's icon, and in compact mode.
  - They light up (two rings go out from each) as Pyr's brought to the front with something waiting, and as something comes; at rest nothing's drawn for them.
  - What's new and out of sight, the list being longer than the window, is said at that end of it ("New in general"): a click goes there.
  - The window's title says where, over its little picture on the taskbar and in Alt+Tab: "New in The Tavern · Pyr", "(2) Mara and 1 more · Pyr" (it was "• Pyr", "(2) Pyr"). With streamer
    mode on it names nobody, as before.
  - How many: the engine keeps which messages those are (`state::Fresh`), by what `judge` says of each, live or gone through after the line was down. Where some came that it never went
    through, more than a hundred at once say, there's the mark and no number. One that's taken back isn't new any more, and with the last of them the mark goes.
  - A click on the mark of the voice channel I'm in opens its chat beside the call (it left the call's page), where the window has room for both.
- **A game's left alone by what Pyr has to say** (`game_notice.rs`, `plugins::programs::Hole`; Blue, Dec 26: "sometimes when hearthbound opens or someone messages me Hearthbound cuts off the
  bottom to show me some message, this looks terrible, please fix it"). A game's window is over Pyr's, so for anything Pyr drew over it the game was made smaller, its page's whole width.
  Measured on 0.17.1, a message over Hearthbound: 1,383 pixels high, 645 for 50 ms (egui measures a new card before it places it), 1,168 for six seconds, 1,383 again; and the game lays
  itself out anew each time. It's 1,383 all along now.
  - What's said in passing is in the bar over the game, which is Pyr's own: one line, with whose it is; a click goes to the message. Nothing of the game's covered.
  - What waits for an answer (a friend request, a call, an invite, something that went wrong) is a card, and the game's window has a hole the shape of it (its region: Windows' own way, used
    since 0.16 for frames that won't come off). They're under the bar, at the top: at the foot of a game's page is what it's played with. YouTube's little player is seen the same way.
  - So are tips and the card by a server's icon, which were behind the game.
  - A notice of a message is a button everywhere now, with the mark on it.
- **Push to talk on Windows says who has its key** (`hotkey::win_keys`; Blue, Dec 26: "Prog's push to talk didn't work for a moment there, it seems to be working now. can you find any
  complication that is preventing him from being able to successfully use push to talk every time?" and "this issue is on Windows").
  - With a program in front that runs as administrator (Task Manager, an installer, some games, a terminal opened so) Windows says no key's held, to every program that isn't one itself
    (GetAsyncKeyState's own page: "UIPI"; Discord's the same). There's no way round it that's fit for a chat app: `Keeper` looks at the program in front four times a second, and once it's
    been there for a second, in a call, unmuted, Pyr says so on the desktop and in its window, once for each program; the call's panel says it for as long as it lasts, and so does pyr.log.
    In compact mode there's less room for it, and it's the program's name that has to be read: "Key not heard" there, wherever the longer title would have cut that short.
  - The thread that looked at the key took its turn with everything else: with two processors kept busy by threads a step above normal it waited up to 254 and 316 ms between two looks. It
    goes first now: 9 ms (`a_busy_pc_doesnt_hold_the_key_up`, `--ignored`).
  - The ` key's number goes by the language of the program in front (Alt + Shift pressed by mistake): it's asked about by its place too, left of 1 (`win_keys::talks`). It's the only one of
    push to talk's keys that does. Its number's asked about as well, wherever a language has that: British and German keyboards have it on another key, and that's been push to talk's there.
  - Which of these it was for him can't be told from here. Nothing of how a voice sounds was touched.
- **And on Hyprland** it's got back whenever it's lost (`hotkey::wayland`, `anywhere`): its connection gone was the end of it till Pyr was opened again, and so was a bind that a script took
  away. Asked for again every second, looked for every 15; an update's old Pyr lets go before the new one opens; X11 is asked beside the rest, so an X server that doesn't answer holds nothing
  up. Tried on 0.57.2, headless (`pyr-lab/trail/hypr.sh`): two Pyrs at once, its config read again, the bind taken off by a script (heard again within 15 s; before, not at all).
  (The commit that brought this in, 921cd1c, says Hyprland ends the connection of whoever asks for a shortcut that somebody has. 0.57.2 doesn't: both have it.)

- **Two outside readers** of 71e03f4, and what they found (all of it followed through the code before it was changed, each with its test where there can be one):
  - Setting the shape of a game's window waits for the game. With its tip over a game that had stopped, the mouse on Close stopped Pyr's window too: it's set only where the game answers now
    (`veil::answers`), and at a later step if it doesn't.
  - A card that was up as a game opened (YouTube's little player, an invite) had the game cut at once, before its picture was over it, and then the opening made it whole again, card and all:
    till it's up that's the opening's to say (`veil::Coming`).
  - Every key was asked about by its place, worked out in the language of the thread that asks, which has none of its own: with German as Windows' default and English being typed, ` wasn't
    heard and ; opened the microphone. (In 921cd1c, never out.)
  - A notice in Pyr's window had a private message's words in it on a stream and on a shared screen: it says what the desktop's say there (`game_notice::Tells`).
  - What I'd answered on another PC of mine while this one's line was down stayed new here, and so did messages that had been taken back meanwhile ("3 new messages" that weren't there).
  - Muted, a channel kept its mark on the server, the title and the taskbar; a conversation that's muted by itself still made a notice for every message, and a number on the home button.
  - Who's in front was looked up before the key's release was passed on. A program that runs under another account's password was never named. The noise card stood on the foot of the game and
    a ringing call lay across the bar: both are under it. A tip over a game had Pyr draw twenty times a second. Hyprland was asked for all its binds once for each shortcut.

0.17.1 (begun Dec 26, 2026, while 0.17.0 was in its last tests; published the same day, 9:08 PM, built from 980a348, and all pyr.gg serves of it checked):
- **Pretend friends in the Studio** (`studio::friends`, `door`'s `friends`, `pyr-mcp`'s `studio_friends`): a game for a call tried by one person. The first real AI in the Studio
  put four of them into the game it was making, to see that everybody saw the same, and wrote down what it missed most: "no way to try `together` alone" (`ai-try-170.md`).
  - Up to three have the app open too, each on a page of their own (`Running::quiet`: without a sound, and nothing it saves is kept) beside the person's, all with the same files.
    What one says the others hear 80 ms later, in order; nothing of it leaves this PC, and nobody who's really in the call is in it meanwhile.
  - Whoever's had it open longest is the host, as over a call. One that closes it and opens it again (the arrow over each) is away for a second, and last then: that's how a host is lost.
  - An app that only looks at who's in the call has them in the call, and no pages.
  - Those the person had join stay till they leave; an AI's are gone once it's done, as what it tried is. It looks, presses and types `as` one of them; `all` is a picture of each, of
    the same moment. What goes wrong in one is told as theirs ("As Mara: ...").
  - A page is laid out in 640 x 400 at the least, however small it's shown: that's what the guide asks an app to work in.
  - A connector that knows of them at a Pyr that doesn't says so, and never that what it did in the person's own was somebody else's.
- **A sixth real AI**, the first with pretend friends (Dec 26, 12:09 PM, `ai-real/brief6.txt`): "A drawing game for my call. One of us draws a word, the others guess it in the chat of the
  game. Whoever guesses first gets points, then it is the next one who draws." It ran after 13:30, and was played by three of them half a minute later: one drew, one guessed "house" and was
  told that's close, one got it.
  - It had nothing to draw with: `studio_press` goes through a `path` now, held down, in steps as a hand's (`running::between`).
  - For thirteen minutes the person saw file names and "Hello, Blue": an AI's told to have something small running within a minute or two, and to build on that.
  - Most of its 42 pictures were looked at for a word or a score. A press says what was pressed ("button "Start""), and with each picture goes what the page reads and how
    many sounds it's begun: it can't hear (`page.js`'s `called`, `reads`, `hears_sounds`, there only once they're asked for). `no_picture` leaves the picture out; `see` shows whose is
    wanted after a press in somebody else's; and `on` presses what has those words on it, with no picture measured first.
  - "house Enter" was typed as that, and "Typed." was all it was told of it: words go in `text`, keys in `keys`, and what was done is said. A wait may be 40 seconds, and not ten.
  - Somebody goes by name (`leaves`). Several files that need each other are written with `more`, and begin it once (`Stage::more_comes`).
  - It's told when the person has heard nothing from it for four minutes (`mcp::studio::waited`), what they'd typed before it came, and only the guide of what's open.
- **Undo asks** which saves they want, where they'd used what's undone for a while: what's saved stays as it is, and what was saved back then can be had back with a press, as often as
  they like (`Now::then`, `Project::saved_then`). Only they know which.
- An app that's being made can have the Studio's whole page (`Studio::big`, the corners over it): played by three, side by side, there was little left of it.
- **One click brings an AI in** (`studio::ais`, `terminal`). Blue, Dec 26, with a picture of two rows that said "Ready" and did nothing: "I want to be able to click on either claude code to
  connect via mcp in one click".
  - Claude Code is opened in a window of its own, told "Work with me in Pyr's Studio." as it starts (`claude "..."`), with Pyr's connector for that once (`--mcp-config`, in `<settings>/studio/_ai`,
    a folder with nothing else in it: never the project's, which somebody else may have begun) and none of its own tools. The connector has the Studio's tools alone (`--studio`), so it
    needn't ask about any. Nothing's put in Claude Code's own settings. The first time it asks whether its folder's to be trusted, and that's the person's to say; after that its window opens small.
  - The Claude app gets Pyr in its settings, as before, and is opened with the words typed in (`claude://claude.ai/new?q=`): no app sends what a link says.
  - A hidden `claude -p` was left out on purpose: Anthropic doesn't let an app send requests on a person's own plan for them. This is their own Claude Code, in its own window.
  - A real one, Dec 26, 3:52 PM: one click, and a reaction game made of one sentence three minutes later (and at 4:56 PM with the Studio's tools alone: in by itself, and the button gold as it was asked). The first tries found that it asks about its Chrome extension too (`--no-chrome`), and that
    the choice it offers first is "No, exit".
- **A server's joined by the end of its link** (`proto::directory::typed`, `invites`): "brethren", "/brethren" and "pyr.gg/brethren" do what "https://pyr.gg/brethren" does. What isn't an invite says so, and
  can be changed.
- **The slim window**: the soundboard fits it (`soundboard::Sized`), and every button's tip is a small card over it (`tips`), never off the window's edge.
- **A game opens in one move** (`plugins::veil`, `plugins::opening`). Blue: "it pops out of pyr then snaps in, the whole transition is terrible and not seamless, fix it." Looked at a thousand times a second
  (Dec 26), Pyr Prop Bets' window was shown empty, then with its title bar for a tenth of a second, then without and twice another size; and Pyr's own window stood still for 0.8 s, for Torch & Conquer
  1.4 s: whatever's asked of a window waits for its program, and that was loading.
  - Its window's veiled as soon as there is one (`SetWindowRgn`, a region with nothing in it), on a thread that does all that waits for it. It's taken in, framed, unframed and put in its place unseen.
    `Opens` says when it's drawn: it showed itself, or put its frame back (what's made with eframe does that as it shows itself), or Pyr showed it and it's been at its window since.
  - Its cover comes off its card to the middle of the page. Then that page is photographed, the picture's put over the program's window in a window of its own (`Curtain`), the program's is made whole
    under it, and the picture fades. The program's own window is never touched for that: a look laid over it (`WS_EX_LAYERED`) is gone the moment a program sets its styles anew.
  - A window's cut down by its own program, as all that's asked of a window is, and one that's loading gets to that only once it's shown itself: Hearthbound's was there for 52 ms, in the
    middle of the screen with its frame round it, and Chimbrowser's for 84. So Pyr stays in front of it till nothing's seen of it (`stays_in_front`): on top, but under whatever others keep on
    top (the taskbar, a film in a corner), only while Pyr's what they're at, and after the window they go to if they go to one. Logged again with a window as wide as his: all four came up with
    nothing seen of them before.
  - Its files are looked at on a thread, four at a time (Hearthbound's half a gigabyte held the window for most of a second); while they are, `Plugins::is_beginning`.
- **The Library looks by itself**: as it's opened, and every minute while it's up, asking only whether there's anything new (`If-None-Match`). It was ten minutes, and only as it was opened.
- **A button in the Library says all it has to say** (`shelf::grown`, `whole`; his picture of Dec 26, 4:30 PM: "Update to 0…"): it's as wide as its words, and where there isn't the room it says less, never half.
- **What each game is, in one breath** (Blue: "these descriptions stink. Create better descriptions with your marketing genius skills in game dev"): 110 letters at most, which is what a card has room for
  (`examples/library.rs`, `CARD`). `scripts/make-words.sh` changes what's said of a game that's listed already, and the Keeper takes the words when the files are the same (`same_files`).
- The twelfth reader's (`reader-170l.md`): what's saved is kept aside where a version begins that nobody can go back from; ten minutes are counted by what they do and by no clock; Undo leaves what's saved
  alone where nothing of it's gone (`ways::fits`: no list shorter, no number lower), and the version that was on it is the one that goes on in one's own Pyr, there and
  back (`the_version_that_was_on_it_goes_on`).
- **A message that pings is always told of** (`engine::notes`, `Shared::rings`, `Shared::reads`; `tests/notes.rs`). Blue, Dec 26: "when someone gets a message it doesn't always give a
  notification in Pyr". Every way one can come in was gone through:
  - The conversation that had been open last counted as open for as long as nothing said otherwise, and the Library, the Studio, every game that's played in Pyr, a film, a video or a share that
    fills the screen never did: what came to it then went as read, with no sound, no dot and no badge. It's the other way round now: a conversation's open while it's drawn (`UiState::reads`), and
    with Settings over it it isn't.
  - Nor is it read with nobody there (five minutes without a key or the mouse, or the AFK key: `AppState::at_the_pc`), or scrolled up to what's older (`Shared::reading_older`): there's a button for
    what's come in below (`chat::new_below`).
  - What it does here goes by what's in it, and that's seen in one place (`engine::judge`). The keys are in memory alone, so the first thing a friend writes after each start of Pyr comes sealed, with its key a
    moment after: it had been taken for one with nothing in it by then. In a server that's muted, or that pings for mentions alone, one with my name in it did nothing at all; anywhere else it was "New
    message.", with no red mark. It waits for its key now, two seconds at most, and what comes after it in that conversation waits behind it (`ServerView::unjudged`).
  - What came while the connection was down (a server that starts again for its update, a line that drops, a laptop that sleeps), or with no Pyr open, is gone through once it's there, each as if it had just
    come (`ServerView::caught_up`, `behind`, `judge::catches_up`): the newest hundred in each of sixteen conversations, those to me first, no faster than the server lets one ask. What came while the line was
    down pings once, all of it: one that's by itself in its own words, more by whose they are and where. What came with Pyr closed shows its red marks and that's all. (Only what was newest in each was
    known, and who wrote that: a mention in a muted server left nothing, nor did a friend's message with one after it by somebody blocked.)
  - What I've answered on another PC of mine is read on this one too.
  - With Pyr's window behind another, minimized or by the clock there was the sound and nothing to see. The desktop says who, where and what now: from the icon by the clock on Windows (a click goes
    there; the taskbar button flashes for a direct message or a mention), by the desktop's own notices on Linux. Settings → Notifications has the switches. Not in Do Not Disturb or streamer mode,
    and without the words while my screen's shared.
  - On Linux a window on another workspace is drawn no more, so it never heard that it had lost the keyboard, and what came was read: it's asked of the system's own word (`eframe::focus`).
- **The card that asks whether to join a server** is a welcome (`join_card`). Blue, of the one that said the server would see their IP address, and to join only people they trust: "this is a scary message,
  Discord doesn't tell people this when they connect to a server"; "rework it". The server's picture by a campfire, its name, who invited them, who's online, one wide button (Enter joins too). Whose server it is, where, and
  that it sees where they come from as any website does is behind the little i in its corner: true, and there to be asked for. A server nobody's told the name of is "a Pyr server", never a number.
- **The window's dragged smoothly** (gorpnostic's pull request #11, `Redraws::moved` in vendor/eframe): a move alone draws nothing, and the app's run once it rests. A game that's open in it goes along by a hook of its own
  (`programs::moved`), and is no reason to draw anything either (`WENT_ALONG`): each step had been one.
  Tried on two screens: from one to the other and back, over a chat, in a call (five hundred steps a second, half a millisecond each) and with Hearthbound open in it (a picture behind while it goes, and in
  its place as it rests). Both screens had the same scale.
- **What two outside readers found** of 0.17.1 (Dec 26, `reader-171a.md`, `reader-171b.md`), each followed through the code first, with a test where it could have one. Of how things open: several at
  once, closed, popped out, or Pyr quit while one opens (it's ended, whichever; `programs::own_again`), and one that takes longer than three minutes. Of the Studio:
  - Undo threw away the one copy of what they'd saved where the new version had put something else of the same kind in its place ("Write here" over their notes). What isn't the very same is put aside, it's
    said that it's there till it's wanted (`Project::then`), and of twenty copies those go first that say no more than what's saved now.
  - Pressed the moment the new one had emptied their list, Undo looked before that was on the disk: what runs is held first now. Reminders it had called off come back too. 0.17.0's own notes are read.
  - An older Claude Code, which can't be kept to Pyr's tools, was opened with all its own: it's told to be updated. "It comes in by itself" is said for as long as that's likely, and that its
    window has closed when it has. Another Claude Code of theirs isn't taken for it. Two Claude apps on one PC both get the connector.
  - An AI could take out a file that no way back could hold, for good: it's put beside the project, and that's said to both.
- **A third outside reader** (`reader-171c.md`) read what came after those two. Its first, third, fourth and thirteenth are `engine::judge`, above: six of the eight tests in `tests/notes.rs` fail on what was there
  before. Besides:
  - An app's ping had its words on the desktop while the screen's shared (`Note::of_an_app`), and a server's own emoji and GIFs were codes there (`notes::words`). A direct message's notice could be lost to a
    channel's that came right after it. A Linux desktop that reads no markup had it to see. Being let into an old group was news.
  - Undo offered an older copy of what's saved right after it had brought that back. (And a copy's offered for two weeks, not for ever.)
  - A game that was opened and closed twice over while its files were looked at opened after all, and one that was started in the very moment Pyr quit was left running (`programs::win::begun`).
  - One of an AI's own commands that never answers is ended with all it had started, npm's `claude.cmd` too (`ais::Together`). On Linux a terminal that hands its window over took longer than a second for that on a
    slow start, and the window was said to have closed (`terminal::HANDED_OVER`).

0.17.0 (the Library and the Studio; begun Dec 23, 2026, on a copy of its own beside everything since 0.16.28; published Dec 26, 2026, 3:13 PM, built from c00414e, and all pyr.gg serves of it checked):
- **The Studio** (`app::studio`, `engine::studio`, `proto::made`): apps, plugins and skins made inside Pyr. Blue: "We want people to be able to make an app within
  Pyr, we also want plugins that change the way Pyr functions. please show me a comp of what it could look like"; "make it make sense"; of the pictures,
  "show me studio", "build it"; and "allow connect via mcp in the Studio". What people read is in `apps/STUDIO.md`.
  - A project is a folder of text, pictures and sounds, with a file that says what it is and what it uses (`uses`). Nothing's downloaded to make one and nothing's
    built: it runs as it's saved, beside its code (`desk`, `stage`).
  - **An app** is a page (`index.html`) in the web view YouTube's videos have (`webview`: WebView2 on Windows, the PC's own Chromium on a screen of its own on
    Linux). Pyr answers for its files; it has no internet but the sites it names, no files, no messages. What it gets is `pyr` in the page
    (`studio/page.js`, `running`).
  - **A plugin** is a script (`main.js`) run by QuickJS (quickjs-ng 0.18.0, built to WebAssembly by `plugins/script/build.sh`) inside the sandbox add-ons
    have (`wasmi`): no way out but what Pyr asks it and what it answers. Buttons by the message box, lines in a message's menu, commands, a panel, the pings
    (`plugins::places`, `plugins::scripts`). A call into it runs in slices and is stopped by the clock: fuel tells nothing true of an engine in an engine.
  - **An AI of one's own comes in by one click** (`studio::ais`, `engine::studio::door`, `pyr-mcp`'s `studio_*` tools): a line on this PC alone, open while a
    project is and the person has said so; that's the light. It works on the project that's open and has no way to name another. What a thing may
    use it can only ask for; the person says yes, and the button to say it with wakes up only once the question's been seen. What's typed in the Studio comes to it
    (`studio_listen`), it sees the app running (`studio_look`), and each change it makes has a way back.
  - **Played together** (`proto::play`, `engine::play`, `PLAY_FEATURE`): the same app open on the Pyrs of people in a call. What it says goes with the call's
    own keys, on a track of its own (`track::PLAY`): the server passes it on and can't read which app it is. Whoever's had it open longest is the host.
  - **Try it with friends** (`studio::share`): what's being made, handed over as a file in a direct message; on their side a card that says what it can do and
    that nobody has looked it over. Gone when it's closed.
- **The Library** (`plugins::shelf`): Apps, Plugins, Installed, Studio, as Blue picked them from pictures. Apps on cards with their covers; plugins with a switch each,
  what of Pyr they change lit up, and what they can and can't do beside them.
  - What's made is a list of its own in the Library's (`Library::made`, in `index4.json`): a Pyr from before reads the rest as it did. The Keeper on pyr.gg signs
    lists again, so **it has to be the new one first**, or it drops what it doesn't know of. Sent in, read by Firelit Games and listed as skins are.
- **A poll in the chat** (`polls.rs`) is drawn as one, as the comp had it: a message that goes `📊 **question**`, then an answer a line after its number. Its votes
  are the message's own reactions with those numbers, so an older Pyr shows the words with the numbers to press. The plugin presses all of them for whoever asked:
  that's nobody's vote (theirs is when it's one alone).
- The first things in it were made there: Trivia Night (played together in a call; its 112 questions were read through one by one), Polls, Remind me, Quiet
  hours, Scoreboard and Event board (the last two on Dec 26, from the comp: one at the side, one over the channels). (Trivia Night by the Studio's own tools for an AI, with me at the AI's end of the line, by hand.)
- What a critical reading of it found (Dec 24), each with a test where it could have one: a file called `App.json` gave an app the internet (Windows takes it for the same
  file: `made::windows_takes`); the AI could swap its question as the person was about to say yes; a page could fill the memory by talking, put anything
  in what's copied, open links by itself or write to the disk without end; `pyr.say` wrote in the real channel from an app still being made; a plugin
  could ping, or wake itself, without end.
- What two outside readers found (Dec 25), each followed through the code first:
  - Ways in: what an app may not do is held to by Pyr, not by its page; what's sent in, tried or got is looked over by the same rules everywhere (`made::check`).
  - What didn't work for people as they are. "Try it" on a friend's file froze Pyr for good (a second lock of the state from the drawing); plugins did nothing in a
    Pyr that began hidden or compact; what was sent in stayed a "Draft"; whoever had a game open longest took it over as they came into the call; what's typed
    and couldn't be written was thrown away, and a Pyr that's quit from its tray icon, or updated, saved nothing of what was open (`studio::last`).
  - A plugin's timer is off the disk once it's been answered, a late answer is heard, and what a script asks for as it starts is done (`AddOn::first`).
  - The Keeper tries again what couldn't be put up for no fault of its own (`Itself`), keeps the version older Pyrs have beside the newest, and a Pyr that doesn't
    know a kind of thing leaves that one out and reads the rest of the list.
  - **`prelude.js` is inside the engine** (`script-runner.wasm.gz`, built apart): changed without that, nothing changed. A test holds the two together, and Remind me and
    Quiet hours are tested as they're sent in.
- What looking at it on Windows found (Dec 26): the right answer was the dimmest on the screen to whoever had picked another; keys did nothing in a game till it was clicked;
  the rows of Installed weren't alike; a plugin's row of boxes grew its window till it was twice as wide, and its emoji were black and white; "Try it with friends" had
  nobody in it for somebody who's never added a friend (it's whoever's in the call first now, with their faces: `who_to`).
- The whole road was walked with two Pyrs, a server and a Keeper on one PC: made, handed over, tried, played together, the one who began it leaving and coming back, sent
  in, sent back with a note (it's over the project now), sent again, approved, listed.
- What a third outside reader found (Dec 26, of the mends themselves), each followed through the code first, with a test where it could have one:
  - The window stood still for up to half of every second while an AI listened, on Windows: whether it's still on the line was asked with the words held that the window looks
    at in every frame, by a wait of a millisecond, which is half a second there. Nothing's held for that now, and nothing's waited for (`stage::hear`, `door::on_the_line`).
  - Something sent in after a try that failed was never noted: it stayed a draft, and its next version was refused as somebody else's. It goes by the project that was sent
    (`Sending`, `Studio::came`), one at a time.
  - A file put in the folder by hand with a name or of a kind it can't have stopped the project, and couldn't be taken out: what's in the folder is read, kept, put back and
    taken out as it is; the rules are for what's written in, and for what's looked over (`Project::there`, `under`, `just`).
  - Typed and taken out again, the text that was left "for when Pyr goes" was written over what an AI had made of the file since (`last::written`).
  - "Not now" to a new version left no way into the one that's there. "Sent back" and the reason for it turned to "In review" whenever asking again failed. What was said to an AI
    before there was one was lost with the project's page. A name somebody else has sent something in under couldn't publish: it's sent under the name in `app.json`.
  - A link in an app on Linux did nothing, or took the app's place: its page says where it leads itself (`page.js`). Keys went to the game under a box of Pyr's.
  - The Keeper could send back an update that was up. Pings waited for a plugin that was slow over messages.
- What a fourth outside reader found (Dec 26), each followed through the code first:
  - An AI's work on one project could be written over another that had been opened meanwhile: every request says which project it's for, by the one the AI was last told of
    (`door::describe`'s `id`), and anything else is refused with words that say so. Its first change is kept a way back from, also when nobody asked for it in the Studio.
  - An app that loads itself again ("Play again") began from the saves it had when it was opened, and wrote them over what had been saved since: `page.js` keeps them in the
    page's session as they change, and Pyr tells each new page who's there as it is now.
  - The Keeper had an update read again at every pass for as long as there was anything left to pay for it: when Claude has no verdict on one three times over it's a person's
    (`review::NoVerdict`, `Keeper::tries`), a version or a file's name with ".." in it is sent back at once, and what the owner has decided meanwhile isn't written over.
  - An app in a loop that never ends couldn't be mended, since beginning again was asked of the page that was stuck (`running::STUCK`: a new browser after 8 seconds). An error in
    a page was told a hundred lines too far down. `{word}` in an app's own page became the line's secret, on Linux. What's said to an AI whose request was called off went to it.
- What a fifth outside reader found (Dec 26, of all the mends together), each followed through the code first:
  - One message from an app somebody sent could stop the window: an error's `where` with a million lines, each looked up in the page's text (`running::first_place`, 50 lines).
  - An update the Keeper couldn't put up for a reason of its own (a full disk, a key's certificate that's run out) was read by Claude, and paid for, again every minute. A verdict
    is kept and asked for once (`Keeper::said`), and after ten passes that failed its owner's told (`FAILING`, `Trouble::PutUp`). The list's length is measured on the text that goes up:
    Pyr reads 4 MB at most, and it was half as long again as what was measured. "The credits ran out" goes by the answer's code, and no longer by "402" anywhere in it.
  - Half an emoji (`name.slice(0, 12)`) made all that an app saved from then on be thrown away without a word, and stopped our own Event board and Scoreboard: it's a U+FFFD now
    (`whole`, in both preludes), and what can't be saved is said, with why.
  - A panel is drawn again as time goes by if it says so (`pyr.panel(where, draws, { every })`): Event board's times to go were those of when it was last drawn, and an event picked
    after midnight went to today. Panels at the side are windows of their own where Pyr's too narrow for the column (`plugin_column_hidden`).
  - An app that hangs as it starts is said to, with what's known of why; two conversations on one connector each say which project they're at (`project`, with every tool).
  - A message with a server's GIF and a number after it was half a poll. A cover stayed the old one after an update. "Start it again" lost the last half second of what was saved.
- **An AI that had never seen the Studio made a game in it** (Dec 26, 6:09 AM, through the connector for Windows, told only what Pyr tells it): "Make me a snake game. I steer with
  the arrow keys. Keep my best score." was done in 5:54; "Now make it for everyone in my call: each of us steers our own snake on the same board, and the last one alive wins. With
  sounds." in 12:27, and two Pyrs in a call played it the first time they tried. What it was missing, and has now:
  - It was let go of whenever it thought for more than five seconds, on Windows: there each copy of a socket has time limits of its own (`door::serve`, `from.get_ref()`).
  - What's new comes at the end of every answer (`News`): what went wrong since, what the page wrote, that the person has said something, that they're playing just now.
  - What it tries is apart from what the person has: it begins with nothing saved, and nothing it saves is kept (`Stage::apart`). The best score it tried with was the person's.
  - Several pictures in a row (`pictures`, `every`), waits between keys ("Enter wait:500 ArrowUp"), another size than the person's (`width`, `height`).
  - Eight files were eight starts before the person's eyes: it starts once an AI has written nothing for 1.2 seconds (`stage::AN_AIS`), and says "working" with how long.
  - Told "thank you, that's all", it was told to go on with the tools: it says goodbye now. And what `apps/STUDIO.md` left open is in there: who `host` and `from` are, what's sent
    and lost, versions beside each other, the theme's colors by name.
  - Not there yet: pretend people to try a game for a call with (it wrote its own, four boards on one page), and any way to hear what it made.
- **A second AI that had never seen it made a plugin** (Dec 26, 7:05 AM): "Count down to New Year over my channels" was there in two minutes; "at midnight I want it to celebrate" it
  rehearsed, and nothing happened: neither timers nor `every` ran in the little Pyr a plugin's tried in. They do now (`little::rings`), and:
  - An AI sees a plugin or a skin as an app: a picture of the project's place in the window and of nothing over it (`desk::stage_photo`), with what it's had the plugin do in it (`Now::tries`).
  - `studio_try` takes a `now` ("2026-12-31 23:59:50": half of what it wrote was clocks of its own to see midnight with), and says what's drawn in the names `pyr` has for it.
  - `pyr.say` with nobody having pressed anything says in the console that it wasn't sent (`addon::UNASKED`). What the window has a plugin do comes to the AI as well (`Trying::fresh`).
- **Whoever makes one uses it** (Dec 26, seen as a maker of each of the three would): "On in your Pyr", over a plugin that's being made, has it at work in the maker's own Pyr as one from
  the Library would be, after each change, with the Studio closed, and the next time (`plugins::OWN`, `studio/_on.json`; what it saves there is its own). A skin that's being made is
  worn by all of Pyr meanwhile (`Trial::Studio`), its picture and its 25 colors are picked beside a little Pyr with a bit of everything in it (`studio::skins`), the rest can be matched
  to one color, and a big picture is made to fit. "Add to my skins" puts it among the installed ones (`plugins::skins::OWN`), to be worn for good. Its page had said "Its colors are in
  skin.json, under Code", and that was all there was of it. A new one begins with the colors that are worn.
- What a sixth outside reader found (Dec 26), each followed through the code first:
  - An AI's tries could still reach what the person had saved: `apart` ended under it, did nothing for a plugin, and lasted for good once the AI had gone. All an AI writes and tries is
    apart now, always, till it listens, says it's done (`done` with `studio_say`), goes, or has asked for nothing for four minutes; and what was saved goes back with Undo, if the
    new version's only just become the person's (`Project::back(saves)`).
  - Its goodbye left it "working" for hours, without Undo (`Guest::busy`, `last`, `AT_REST`).
  - What a plugin answers in its own panel was gone again in a frame or two ("Give it a name."): that panel isn't asked for anew right after (`Scripts::answered`).
  - The Keeper: what's held is forgotten to have been asked about only once it's written down; it tells its owner of two troubles at once, once each, also when the disk's too full to
    note that it did, and when its certificate is near its end; what's taken off the list while Claude reads stays off; a list longer than Pyr reads never goes up.
  - An app that empties its tab's store went back to what it had saved an hour before; one whose saves couldn't be read for a moment began with nothing, and saved that over them
    (`running::Saves`); one that loads itself again was said to be in a loop; its console was full after 200 lines, for good.
- What a seventh outside reader found (Dec 26, 8:53 AM, of whoever makes one using it), each followed through the code first:
  - **Undo** (`Project::keep`, `back`, `on`; `stage`: `way`, `handed`, `kept`): each piece of an AI's work has a way back of its own, and so has what the person changes between two of them.
    What they had saved comes back with a step only where that step's version has run on it, in the last ten minutes: also what the plugin that's on in their own Pyr has, with its timers.
    What's undone saves nothing more (`Running::hold`, `AddOn::hold`), and an Undo that can't be done leaves all of it going on.
  - An AI's press right after it had written was in the person's own app, which ran on till the new one had begun, and was saved (`Stage::put_apart` waits; `Through::does` refuses).
  - The version that's on in one's own Pyr is put by as it starts (`own.version.json`) and goes on at Pyr's next start, whatever half of the next is in the project; the newest one is on
    after each change, the first start after opening too (`studio::begun`), and once (`own_turns`, `only_one`).
  - The Keeper told a full disk from what doesn't build by the words, the compiler's too: `compile_error!("no space left")` was built every minute (`build::Machines`).
- What's typed in a file that's open was replaced by what had been read of it before that was written, now and then (its test failed one time in fifteen, on Windows alone; `Studio::writes`).
- **A third AI that had never seen it made a skin** (Dec 26, 8:50 AM): "A night in the mountains, dark blue, with a green glow." It painted a mountain range under northern lights with a
  program of its own, and then "a little cabin in the valley, with a warm light in its window". What it was missing, and has now:
  - A picture had to be typed, 220,000 letters of base64. `studio_write` takes `svg` (`studio/draw.rs`: a sealed page of Pyr's draws it, with blurs and turbulence and all that a browser
    can, so an AI with nothing but words can make one too), or `file`, what a program of the AI's has left in `<project>.in` (`Project::handed_in`; nothing else of the PC's is read).
  - What can hardly be read over a skin's picture is said, on the desk too (`skins::over_its_picture`): the colors were only judged against the chat's own.
  - The guide to skins says what's different in the Studio, how a picture is fitted and mixed; each file that's written is said to have been looked over; an empty wait says whether the
    person has the Studio before them (`Now::seen`); and `studio_open` says what was said last.
  - Not there: a close-up, the visualizer in the little Pyr, a color for code.
- What an eighth outside reader found (Dec 26, 10:00 AM, of the mends before it), each followed through the code first:
  - **Undo is anew** (`crates/engine/src/studio/ways.rs`): it was a mend on a mend, and could still lose a version or what had been saved in six ways. Back and on are two piles of one kind now, and
    what a step leaves goes on the other. What the person had saved goes with a way at the moment the next version begins on it (`begins`; `begins_here` for the one that's on in their own Pyr,
    which may be later or never), and not when an AI began to write that. It comes back with the step for ten minutes, by a clock on the disk, so also once Pyr's been closed. A step that can't be
    made leaves everything as it was, to be tried again.
  - What's on in one's own Pyr rests while a step's made, also where it's only just being started (`AddOn::run_till_held`), and goes on as it was where what's gone back to doesn't start.
  - A PNG of a few KB that says it's a million dots wide and high ended Pyr, in a call too (`skins::read_whole`). A mouse pointer whose file says more than its picture lost what's see-through in it.
  - A drawing that came to more than a page can hand over was made, never heard of, and said to have been too slow (`draw::HANDED`); one that ended once the project was closed was put in it.
  - An AI's own line could pass for the person's with the next AI (`door::said_last`); and what nobody had heard yet was told twice.
  - The Keeper: one that can't be built for the machine's sake is told of as that (`Trouble::Build`), and not as "nothing can be put up"; it waits longer each time, and so does one whose line to
    Claude goes down (`Later`); the sandbox looks for itself whether there's room (`build::SCRIPT`: Cargo says there's none among everything else it says); and what's built is built once,
    however long Claude can't be asked.
- **A fourth AI, with nothing but words, made a skin** (Dec 26, 9:46 AM; the likes of the Claude app, which can't run a program): "Make it feel like a rainy city at night, with neon." A street with
  signs, a figure under an umbrella and its light in the wet road, six minutes later, and then a ramen stall. Nearly all of its time went into writing the whole street out four times. Now:
  - **What a picture's drawn from is kept** (`Project::drawing`, by what's in the picture, so Undo and another name don't part them), and `studio_edit` changes a part of it, by the picture's name.
  - Where in the picture words are hard to read, which colors would do, and how much of it may show (`skins::hard_to_read`). How big a picture came out. That one skin.json doesn't name yet
    is no mistake. How long nobody's said anything. And the little Pyr has the skin's own way of showing a voice.
  - "Connect your AI" lay over what was being made till "Done" was pressed. Publish waits while an AI's still writing.
- **A fifth, the same way** (Dec 26, 10:34 AM): "Deep under the sea, calm and blue, with light falling from above.", a yellow submarine (1:24, where the stall had taken 3:07), and that made red (0:52).
  - **It sees Pyr with its skin on**, as wide and high as the person's window is or as it says, with words on it, and any part of that nearer (`studio/still.rs`: egui in a context of its own, put
    together by the processor; `skins::as_worn`). It had a picture cut out of the person's screen, taller than it's wide: its submarine was beside the words there, and behind them in the window.
    Nothing's taken off the screen for it any more, and the person may have any page of Pyr before them.
  - Several changes to a file go in one call (`edits`), and a picture's drawn once for all of them. What's worth a look is said once. The guide has the colors first, what `show` comes to, and
    what each color is behind.
  - A picture that's there before skin.json names it was "Not right yet" to the person, in red, for as long as the AI took to write that: the rest of the skin's worn meanwhile (`skins::unused`).
- What a ninth outside reader found (Dec 26, 11:02 AM, of Undo made anew and the rest of that hour), each followed through the code first:
  - What their own plugin had saved went with no way back where they'd typed the next wish while an AI was at the one before (the usual way of it), or where it began here later than ten
    minutes after it had in the Studio (`begins_here`: the newest way something has begun after). A way back is kept in the disk's turn (`Stage::keeps`), is there whole or not at all, and is
    never taken away where it's the only copy.
  - With two AIs in, the one that listened handed over the other's half each time (`Guest::wrote`). One that's at what it heard here is waited for a quarter of an hour (`HEARD`): five minutes over
    a picture, and the half of it was theirs, and what Undo went back to.
  - An AI wasn't told that they'd pressed Undo, and wrote it all back from memory (`News::undone`).
  - A picture's kind is told by what's in it: many a WebP from the web is called .jpg, and Claude's API refuses one that's handed over as that.
  - The Keeper: too much time, room or memory for one thing is a person's after three (`build::TooMuch`), and so is a line that goes down each time, after eight. A model that's gone is looked up
    again, and the owner hears of it.
- What a tenth found (Dec 26, 11:46 AM, of what a skin's drawn with for an AI and of the ninth's mends), each followed through the code first:
  - What they'd saved was lost with no way back if they changed anything by hand (a switch, a letter) while an AI was at it, and it was handed over then: that they had is another thing
    (`Now::by_hand`) than that there's a way back from it (`Now::kept`).
  - On Windows a way back that's just been written may be held for a moment by whoever looks over new files, and wasn't kept then: it's waited for (`studio::held`, as `crates/parts` does).
  - One AI that wrote something and never listened, told what to do in a window of its own, held up the other's finished work for good (`Guest::is_at_work`). An Undo is told to each of
    them (`Guest::undone`); an edit goes in the file it was made for, and not over what they've changed since; a way back that was given up on isn't kept late.
  - **A font whose letters are a hundred times too big took Pyr down at every start** (in every version with skins): `vendor/epaint` (its `PYR.md`), and a font whose lines have no measure
    isn't worn (`skins::font_wrong`). The Keeper leaves a skin that brings another font to a person, for the older Pyrs' sake.
  - The Keeper shows Claude every picture of a skin, whatever it's called: one named `bg.dat` was "binary" to it, and went up unseen.
  - A picture that's see-through has the skin's own `main` under it, in the window as in what an AI's shown.
  - The Keeper: files in each other's way are the thing's own doing; a toolchain that's gone from the VPS isn't. A model that's gone is looked up again in the same go.
- What an eleventh found (Dec 26, 12:42 PM, of the tenth's mends), each followed through the code first:
  - **What's saved goes with the ways back where another version begins on it** (`Project::begins_on`, asked right before each start: `Stage::start`, `Plugins::own_starts`), and no longer where an
    AI hands over what it's done. That had one more road past it each time somebody looked: where the last way led nowhere else, where a switch had been flipped by hand, where "On in your Pyr" went
    off and on with an AI at it, where a start was on its way. It goes with every way that has none of it yet, and where it can't be kept nothing begins on it.
  - Its ten minutes are ten in which the person's used the new version (`Project::used`), and not the first ten since that began. They'd gone for lunch while an AI was at work, and Undo had their
    files back, and took the one copy of what they had saved away. What doesn't come back with a step is put aside (`<project>.aside`), and never thrown away with it.
  - An AI's write is refused where what it changes can't be kept, or the project's been closed meanwhile (`Inside::before`); and its try of a plugin never lands in the person's own (`Trying::apart`).
  - A plugin that saves as it starts and falls over right after has saved nothing (`addon::Running::put`), and one whose saves can't be read just now isn't started (`running::saved_at`). What's known
    of a project isn't gone for a file that something else had open (`About::unread`).
  - A wish that's heard as its AI goes away is there for the next one. What's taken off the Library's list while the Keeper builds something stays off it.
  - Letters many times as big as they're written aren't drawn, however well behaved the font's lines are (`vendor/epaint`), and such a font isn't worn (`skins::font_wrong`).
  - On a screen at 150% an AI that looked at an app in another size was told that it hadn't (`Picture::scale`).
- What's on (the members' button, a voice panel's) was Campfire's brown in every skin (`theme::lit`); so was a reaction of one's own, one's name in a message and the row that's in
  (`theme::mine`, `my_name`, `means_me`), and the letters of the server that's open were dark whatever the accent. In Campfire all of it is as it was.
- **"Start in the tray" put Pyr's window up with Windows all the same** (0.16.32 and before): eframe shows a window after its first frame, whatever the program asked
  for meanwhile (`vendor/eframe`, `starts_hidden`, in its `PYR.md`). Tried on a desktop of its own: hidden and connected for as long as it was watched, up with a second start.
- "Ann is typing…" stayed under her message for eight seconds: whoever's message is there isn't typing any more (`server.rs`; `tests/forward.rs`).
- pyr.gg and the readme show the skin that third AI made, worn, with made-up people in it (`skin-mountains`), and say of the emotes what 0.16.32 made of them.
- **In a window as small as it gets, and in a very wide one** (Dec 26; `960 x 600` in the Terminal skin, whose letters are the widest, and `2533 x 1400`): what's said of a thing
  stays in its card (`shelf::byline`, `few_lines`), an AI's line gives its name where there's no room for more, a scroll bar has a strip of its own (`desk::scrolls`), and the
  featured game's picture is drawn no bigger than it is (`FEATURED_WIDE`): two and a half times over, it was a blur with the top of a house in it.
- **Who hosts a game goes by how long they've been in it** (`Word::Here` says so, by a clock nobody sets). Giving way to those who were there first, by their clocks, made
  the second one in the host whenever they came within five seconds of the first; `crates/engine/tests/play.rs` said so, once it was run again. Run it after any change there.
- **What we made ourselves is listed with a release** (`scripts/make-made.sh`, after `make-keeper.sh`): `apps/made`, what's said of each on its page in `listing.json`. Its files
  are in library.tar beside the rest. The same version again changes nothing at the Keeper, and the script won't have a changed one under the version that's up.

0.16.32 (published Dec 26, 11:15 AM, built from 0cdf5f1; the casino's store and every emote moving; begun Dec 24, and it was to be 0.16.31's, till two outside readers had found what's under "What two outside readers found" here):
- **Every emote moves** (`casino/emotes.rs`, `clip::Reel`). Blue, Dec 25, of the eighteen that stood still and the fourteen that changed their picture a few times a
  second: "remake all the emotes so they all move. and the ones that currently move look terrible. make them move smoothly this is ridiculous and don't make a
  category called moving, just make them all moving and make them amazing."
  - Thirty-two little stories of 3.2 seconds, 192 pictures each, whose end runs into its beginning: modelled and moved by numbers in Blender
    (`rebuild/tools/release-0.16.32/emotes`; its README says how to change one). The names on the wire are the ones there were, so older Pyrs show the stickers they have.
  - H.264 has no way to be seen through, so a picture of a reel has how much of each dot there is under its colours. OpenH264 makes one in under a millisecond, on a
    thread of the reel's own, a frame ahead of its being drawn. One reel has them all small (the menu), one has the bar's, and each that's sent has its own, big, from
    its beginning. Two and a half seconds off the screen, a reel's gone.
  - A screen's frames aren't quite even, and a picture is only two of them long at a hundred and twenty a second: `Beat` goes on by how long frames have been taking,
    leans to the clock, and is put off by some thousandths of a second where frames come just as a picture changes, so each is up for as long as the next (tried at 60,
    59.94, 100, 119.88, 120, 144, 165 and 240 a second, wherever in a picture the frames fall).
  - What an outside reader found in them (Dec 26, before they'd gone out). All the films went by one clock: the menu's was a hundred pictures in as it was opened, all
    of them to be made before there was anything in it, and it stood there with thirty-two empty boxes. One that goes round has a time of its own (`Round`): opened it
    begins with its first picture, shut it's where it was, and one that isn't made in time goes a little slower, where it had fallen further behind with each. A crowd:
    nine people who all had something to say were near thirty films at once, each with a texture made anew for every picture; only the last of each person's is up now
    (`newest`), and a film's gone half a second after it. And a table at rest was laid out sixty times a second for the bar's little faces: those are moved on where the
    window's painted again as it was (`emotes::play_on`, `eframe::again`), and the page is laid out thirty times a second as before, on the same beat (`pace::ask`).
    So is every page at rest: four of them side by side, each at its own time, had the window laid out seventy times a second where thirty would do; and a staff title's
    light, which asked for a frame as soon as the screen could have one, kept its table from ever coming to rest.
    It's begun as much before the beat as it takes (`images::took`): begun on it, every other picture was a layout's time late, and up for one of the screen's frames
    or for three by turns at a hundred and twenty a second.
  - `dev_film.rs` (development builds) films the window at its own speed: from outside it came to twenty pictures a second.
- **The casino's store** (`pyr_poker::store`, the server's `poker::store`, `casino::store`). Blue, Dec 24: "Pyr Casino needs a store to sell chips, cards packs,
  and whatever we can reasonably monetize on within the casino look at this with your game dev skills and use your marketing skills too"; "Add a new currency,
  don't call it gems"; "add the payment system later, we won't worry about that right now, this is just to test it". The money's **Lux**, his pick.
  - It's a test: said to the casino's owner alone, at home (`STORE_FEATURE`), who alone is served; a bundle of Lux says what it would cost and costs nothing. All that's
    been given (`Purse::lux`, and what it bought) is to be wiped before there's ever a way to pay.
  - No look and no card in it helps anybody win; there are play chips too (his "Keep chips in the test"). What's unlocked by playing is never sold.
  - Three chests, three packs, twenty-one looks one by one, three heaps of chips. The Four Houses are one of them (0.16.31's deck to be won: "I want them as
    a deck I can earn/buy", Blue, Dec 25). What may be in a chest and how often is on it, worked out (`odds`) from the numbers
    it's opened with (`open`; tested over 100,000 of each). No countdowns, no was-prices. Anybody's first Ember Chest is on the house and
    has a look in it for sure: another chest, with chances of its own, and those are what's on it till it's been opened (`FIRST`, `Good::is_first`).
  - What's in one comes of two seeds, as a round's cards do: the house's, whose fingerprint my Pyr had before I bought it, and my Pyr's own. It opens it again
    itself and says so (`Opened::check`, `PokerState::store_opened`). A click that's sent twice buys once (`Bought::once`). Read, changed and written back in one
    piece under the poker lock: nothing's paid for and not given.
  - A look I have comes back as Lux, two fifths of what it costs, said beforehand. Four of a kind of somebody's card make one that's finer: Plain, Foil, Gold.
  - The opening (`casino::opening`): a film of the chest (Higgsfield's, 0.5 MB each) that bursts two seconds in, what was in it flying out and lying face down,
    turned over the rarest last, each held back longer as it's rarer. A click goes on to the next moment of it. Where a film can't be played its picture's lit
    from inside. Its sounds are made here (`Cue::StoreChest` and the rest).
  - The album (`casino::album`): all 65 of Emberwick's people, a company to a row, those not met yet in the dark.
  - Four bundles of Lux, the Strongbox (2,300 for $20) between the Casket and the Vault: one Legendary look takes 1,800, and whoever was short of that was shown the
    $50 one. "See every bundle" is in that window too, and the deck that can be won says so where it's sold, with the suits won already.
  - It's on the bar however narrow that is (a quarter of the page, the casino at 200%), in Keys' place if it must be. The looks go six to a row where there's
    room for that: the Legendary ones, the Epic ones, and nobody by themselves in the last.
- **Looks that move** (`poker::looks`): five fires to burn in all in, five lights to win in (the Northern Lights, a phoenix's wings), three rings that aren't still;
  three card backs, two sets of chips and four cloths with them. An older Pyr sees everybody's own in their place.
- **What two outside readers found** in it (Dec 25), each followed through the code first, each with a test:
  - It's sold as it was shown or not at all (`Asked`, `StoreView::stale`): the buy carries the fingerprint, the price and the edition of the store that were on
    the screen. A server that had been started again was called crooked by an honest chest; "Free" pressed on two PCs cost 100 Lux; and a house could have
    tried others till it liked what came out, with "Fair" said under it.
  - What's paid for is shown (`Purse::last`, `Engine::store_buy`): an answer that went with the connection was "The house says no", with the Lux gone, and
    pressed again it was paid for again. The same click's asked for again till it's known what came of it, and it's never sold twice.
  - One click too many bought another chest ("Another" was under the pointer the moment the last card had turned), and a double click two heaps of chips.
  - Game Masters and Ambassadors could give the store's looks away; every server's owner was let in (it's the casino's own, at home, while it's a test).
  - A stage left up went along to another server, and lay over a poker table that opened by itself. It's over the casino's own pages alone.
  - The chest's sound was ahead of its lid; the words at the top of the vault ran over the Lux on a narrow page; "10% more" was 9.89%.
- **An all-in has its odds** (`bots::shares`, `PokerUi::shares_now`): once the cards are up and there's nothing left to bet, how often each of them wins it from here
  is by their chips, "ALL IN 30%", and goes to what the next card makes of it, as a match on television has it. Counted from every board there can still be (from
  the flop on; 20,000 dealt before it), off the drawing's thread. My own meter says the same: it had gone on with my chance against anybody's cards,
  though theirs were on the table; and once a hand's over it says what I had, where it had stood at "73% to win" after I'd lost.
  - What somebody has is said by the cards that have turned over (`board_seen`): "Three of a Kind, Jacks" was under whoever had the other two while the jack was
    still face down. "+20" is beside me where "Rabbit hunt" is over me: that lay on what I'd won.
- **The Bomb Pot's moments** (`poker/bomb.rs`), which were the plainest things left in the casino: a wheel of flat slices, and a yellow haze with "BOOM!" on it.
  - The prize wheel's modelled and rendered (`release-0.16.32/prizewheel.py`, Blender): enamel over engraved metal, brass, a bomb in the middle with its fuse
    burning. Four pictures: the disk, which turns and is lit the same all round; the rim, the bomb and the pointer, which stand still and are lit from the upper left.
    Turning fast it's drawn all the way along since the frame before, as a camera has it. Its numbers are upright as they come to the pointer.
  - Beside it, where there's room, every prize, what it comes to and **how often it comes** (`how_often`, from the server's own weights): its slices are all the
    same size, and they aren't as likely as each other.
  - It lands on any of the slices that show what it gave, each as likely (`landing`): since 0.13.4 it was one just past a bigger prize wherever there was one, so every
    small prize was a near miss. "Make it more addictive too without rigging it", Blue, Dec 24.
  - The bang's a film of 36 pictures (`bang.py`: fire and smoke worked out by Mantaflow, seen from above), with a mark burnt into the cloth from then on (`scorch.py`).
  - What pours down as somebody wins is the casino's own coin turning over (`coin.py`, `look::coin`), there and at a big win.
- **What's won is in metal** (`glow_text`, `look::cast_in`): wins were flat letters with eight copies of themselves round them, on sixty places, on pages where every
  title's cast. Each is in the metal of its own colour now.
- **What drops down in the casino is the casino's** (`casino/menus.rs`): a table's ☰, the hand log's, Auto, the bets, the games' volume, + Invite, the emotes and
  every right click were Pyr's own menus, flat and in whatever skin Pyr's in, in the middle of the gold. Lacquer in a gold rim now, a picture to each row, a
  switch on what's on or off, a chip to each bet. A row with a switch leaves the menu up; and so does the box to look for somebody in under + Invite, which
  had shut the list as it was clicked on. Whoever can be invited has their face there.
- **What an outside reader found** in the odds and the store (Dec 25), each with a test: a flush was told of, and a level, with cards still to come
  (`PokerState::playing_out`); with chips nobody called going back between them, the pot was pushed in the moment the river came (`hold`); an all-in's odds
  started from the last one's, and were said while the cards were turning; a double click on something I was short of could buy a bundle (`StoreUi::just_up`); the
  Four Houses out of a chest couldn't be put on; "+N" lay on my own face.
- **And in the seeds** (0.16.31's `MySeeds`), another: they never heard that a connection had gone (`line_went`). A server that had been started again (every update
  of it) was called crooked by whoever had been at a table, for as many spins as they'd seen: its rounds count from one again, and were held to the
  fingerprints from before. Those are kept apart now (`Commits`): a round that differs from one of them alone is neither right nor wrong. A bet that came
  too late is looked for in the next round; one pressed with nothing down, at craps, isn't held against the house; and an answer's waited for as long as a line can stall.
- **And in those again**, a third (Dec 25, 10:39 PM), each with a test. My Pyr checked a round by the fingerprint that was with the table on the screen; a house
  could show another table and then mine again, cut the line twice, leave a number out, or say a bet had come too late, and have its "✓" for a round it had picked
  knowing my seed. A bet has the fingerprint it was put down on with it now (`SentBet::print`), and whatever round has its seed in it is made of that, or it's
  neither right nor wrong. What's on a blackjack or dominó table as a round's over is held against what's played again (`NOT_AS_SHOWN`), and a roll shown
  twice and not alike is found out (`MySeeds::look`). A table that's been left isn't brought back by what the house still says of it (`left_table`), which had a
  hand in my own numbers twice.
  - What an all-in comes to is told when its board has been shown (`keep_quiet`): "10,250 at tables" was in the lobby beside it, and the hand under "Last hands
    here", with the flop still to come. A Bomb Pot's pick is told once the wheel's stopped (`bomb::picked`), which goes by the house's clock (`house_ms`); its bang's for
    whoever saw it burn; and whoever won, their name fits the page.
- **And in what was mended last** (Dec 26): the bang could be missed by whoever sat there watching, since it went by a clock and the news of it waits for an all-in's board:
  it's for whoever drew the fuse a moment before (`BombFx::bangs`). A new blackjack or dominó table the house said no to was waited for all the same, for five seconds
  (`no_new_table`). Somebody's hands and history, asked for with everybody all in, come once the board's down, and it says so.
- **And a fourth** (Dec 25, 11:38 PM), who stopped the release: chips put down, a click on a text channel (that leaves the table), and back at it, and an honest
  round somebody else had played on was called wrong. The view that says my seat's gone was dropped with the rest of what's said of a table I've left; it's taken
  in now (`PokerState::away`). And older things the same reader found: at craps my chips ride from roll to roll and my seed didn't, so the house alone had
  made a roll that had its "✓" (as each roll's betting opens the same bets go again with a new one: `CrapsTableUi::seeded`, `MySeeds::rides`); "+ Another
  table" at blackjack and "+ New table" at dominó never took me to the one I'd opened (`opened`); what somebody's won at a table, right-clicked in the
  middle of an all-in, had the hand in it (it waits with the hand: `hold`); a line in the casino's chat couldn't be taken down; and the row the keyboard's on
  in the casino's menus is lit.
- **At the tables** too: a pot won with a flush in a suit that's new to me is said, with what's left to win for the Four Houses (`news::of_flushes`). A table's cloth is
  made beside the drawing (`felt::Cloth`: its weave held a frame up, and the store's two, velvet and the night sky, several times as long). "Who are you
  tonight?" gives way to a table that opens by itself, as a tournament starts. Omaha's cards on a small page never lose their corner under the next one
  (`cards::face_seen`); Ember Dragon's Fairness is clear of its reels on a quarter of the page.

0.16.31 (published Dec 25, 10:50 PM, built from 9739c9f; begun Dec 25, while 0.16.29 was being built; it was to be 0.16.30, till the Salamander went ahead of it by himself):
- **The front seat's the control room's to give** (`CmsReq::Face`, `ToApp::Lobby::face`, `FRONT_SEAT_FEATURE`, `cms_face`). The Salamander was made the casino's face
  by a release (0.16.30), and Blue: "You're telling me it takes you about 1 hour to move one character around?" Whoever's picked there is in the middle of the
  Poker Room for everybody on the server who hasn't picked a character of their own, within seconds. Nobody picked, or
  somebody this Pyr doesn't know: the casino's own (`avatars::FACE`).
- **Several games at once** (`casino::split`). Blue, Dec 24, of a sheet of four I'd laid beside each other: "I like this, will I be able to open 4 games at
  once?"; and in one click, "Yes, next Pyr". The Split button, beside Size on the lobby's bar, on a game's and on a poker table's, makes two of the casino's
  page, or four: beside each other, or one over the other where a game's bigger that way (`places`). Each has all a page has: its own lobby, game or table,
  its windows, its lists and its size. It's a pass of egui's inside Pyr's own for each (`size::page_at`, `eframe::inner`: up to four of them now, where there
  was the one), with what egui keeps (`IdTypeMap`) its own too, so two lobbies don't scroll together.
  - The one the pointer's on is the one I'm at, with gold round it: it has the keyboard, it's the one that's heard (`Engine::hush_games`), and what's told once
    (a level, an achievement, a gift) is told there. Its state is `PyrApp::poker` as ever, so the rest of Pyr needn't know; the others' take its place for as
    long as they're drawn (`lend`, `give_back`). While I'm writing on one it's that one till I click on another.
  - Four poker tables, two machines, any mix. Blackjack, roulette, baccarat, craps and dominó have one table for me at a time (so has the house), so a second
    page that goes there goes to the page that's there already (`same_place`).
  - A round against the house is asked for on its word for the next (`commit`), and there's one of those at a time: a page takes its own rounds only
    (`asked`), and one that has to wait a moment for the next word plays as soon as it's there (`Soon`). What's won on one page isn't in the chips on the one
    beside it till it's been seen (`held_elsewhere`).
  - A new page begins with **Pick a game** (`casino::pick`, `Tab::Games`): poker across the top, then every game by its picture. Four of the whole lobby was four
    times my card and the Poker Room, and the games a long way down each. The way back from a game is to there, on a page that began there.
  - My turn at a table I'm not looking at (poker, blackjack, dominó): YOUR TURN by what I'd bet with, its edge lit, and the chime, the one sound that's heard
    from a page I'm not at (`Cue::calls_me`). Where there isn't room for all of them (each at least 600 by 420), those that fit are there under a strip that
    says what's on each. The button's there where there's room for two.
  - What my chips say is one truth on every page (`not_told`, `without_its_win`): a machine and the dominó table beside it were 6,600 apart, a level's chips.
  - About sixty frames a second at the most (`size::BEAT`), whatever the screen can show: four pages take four times as long to lay out.
  - Sit down on a second page is at another table (`tables_not_beside`), one of my own if there's none: "Blue's table 2" (`another_name`, `new_after`). Four of
    mine at once (`MAX_TABLES_EACH`). Each of a server's tables has a dealer of its own while there are enough of them, and other bots (`Room::made_beside`):
    side by side it was the same man at three.
- **What a small page needed**, and a small window has too: Plinko's payouts always inside their buckets (they lay over each other. Blue: "put the numbers in the
  boxes", "just make the numbers smaller": fewer signs and Anton, as big as the bucket takes, `plinko::narrow`), a slimmer panel and all of the board's width;
  roulette's seats on one line where they're low; a machine's name clear of what its top prize is (`row::named`); baccarat's circles in a letter where the word
  can't be read; the buy-ins of a Sit & Go all on their card; a bar's line cut at the end of a sentence; what's said over a head at the top of a table, and "+50",
  off the bar; a countdown that isn't on a letter.
- **A bot gets up for whoever wants its seat** (`Room::sit`, `POKER_BOT_SEATS_FEATURE`). The New table window had said so for months and it was never true. At
  once if it isn't in the hand; if it is, they're down for it (`Coming`, their chips with them, `SeatView::coming`), and sit when the hand's over. Sit down in
  the lobby finds a bot's seat when there's no empty one (`free_seat`, `seat_for_me`), and at a table I'm watching there's Sit down under it. Older Pyrs see the
  bot go and somebody sit; on an older server it's all as it was.
- Found on the way: whoever sat down where somebody had folded and left in the same hand paid what those had put in, and it was gone from the game
  (`InHand::gone`, `a_seat_that_was_left_in_a_hand_costs_whoever_takes_it_nothing`). The hand I open from a table's list is shown at that table only. And what
  happened at a seat stays with whoever it happened to (`TableLive::theirs`): sat down where a bot had just won, I had its chips floating up off me and its
  words in my mouth.
- **What two outside readers found** (Dec 25), each followed through the code before anything was touched, each with a test:
  - Chips. A table closed with people at it gave them their chips back and left them counted as at it: the server's next start gave them once more
    (`ToServer::Close`; it's told, gone, and only then paid back). Whoever sat down in the middle of a hand counted as having nothing there till the next was
    dealt, and a server stopped before that kept what they'd brought (`Room::chips_of`). Folded, up and down again in the same seat with less, a table closed
    paid what they'd had before (`Room::close`), and the rating took the difference for the hand's (`RateHand`, by `read_hand` now). All of it but the bots'
    seats is older than this version.
  - Every word on the screen was laid out afresh in every frame with two pages up (`epaint`'s `flush_cache` kept the last two passes' words; a frame is up to
    five).
  - The page whose round it is is drawn first (`split::first`): drawn before it, another's bar had the win on it while the reels were turning. A bet on one page
    comes off what every page has aside (`less_the_bet`): a bet lost beside a slower round came out as "+100".
  - What waits for the house's word (`split::Waiting`) goes with the game it's of; auto play waits for as long as it's on; and only a round, or the house's no to
    one, frees the word (`CasinoLive::turns`: Ember Dragon asks after its dragon every eight seconds, and that did too).
  - Pages there's no room for: my turn rings from them, a tournament's table opens where I can see it (`free_page`, `opens_here`), and a win nobody can see being
    shown isn't waited for.
  - Streamer mode's stage stays while there's a game on any page; the Bonfire's lit once whatever page I'm on; back on one page an old round isn't played over
    again; after the graphics card's been opened anew the pages have their pictures; a volume set by a slider let go of on the next page is kept; two windows of
    the same kind on two pages have a light each (`look::own`); a second table of somebody with a long name can be made (`a_table_of`); another server's casino is
    left before one's opened.
  - Down for a bot's seat and gone before it's up is not sitting down (`ToServer::Unwatch`), and a bot that's sent away meanwhile goes whoever was coming.
- **Sharp, the deck everybody plays with** (`poker::sharp_deck`). Blue, an evening's poker after the Four Houses came out, with a picture of his hand (a mint jack
  on black beside a dark six on ivory, both of clubs): "These look really really good and I want them as a deck I can earn/buy. But it's hard to know what I have
  cause the cards are so non traditional. I want good looking cards, but easy to read as well as a poker player." Of two looks drawn on that very picture he took
  what's between them ("go with this", "beautiful"): A's fat corner, a rank a quarter of the card high with its suit as wide under it, and B's pips and
  double-ended royals. One white, one gold, and **one colour a suit on every card it's on** (`a_suit_is_one_colour_on_every_card`). Small cards, in a seat or
  a hand's story, are their corner alone, half as big again. In a deck of four colours the royals of diamonds are dressed in blue.
  - **The Four Houses are won**: a pot with a flush in every one of the four suits (`Record::flushes`, `Achievement` "four_houses", `COSMETICS` "deck_houses",
    the first of a new `Kind::Deck`). Game Masters can give them. Whoever had them on sees Sharp till they're theirs; Classic is everybody's as it was
    (`cards::Faces`, kept in the settings: which deck I see cards in is my own Pyr's business). The Looks page has the three of them, with the four suits lit
    as they're won.
  - Its pictures: `rebuild/tools/cards/sharp` (from the Four Houses' own paintings; nothing new was generated).
  - What an outside reader found in it: every jack, queen and king had the white that's round its letter all on one side (a sheet of thirteen ranks isn't a whole
    number of points to a rank, and it was cut as if it were: `sharp::part`; the Four Houses' sheets too, by less); a royal was a white card till its
    pictures were made; in Omaha, on a small page, a tenth to a third of a rank was under the next card (`cards::face_seen`). And a pot won with a flush that
    everybody folded to before the river didn't count for the Four Houses, whose words are "Win a pot with a flush": it does.
- **Gary the Shark**, from the land Down Under (`avatars`, key "shark" as ever). Blue: "name him Gary the Shark, make him come from the land Down Under".
- **A fair round was called wrong** (`poker::MySeeds`): "⚠ 1 round didn't check out", "Roulette table: spin 2: my Pyr's seed wasn't used", after five chips put
  down in a second. Every bet goes with a seed of my Pyr's own and the round's to have the last one the house took; but the answers to bets are taken in by
  tasks of their own, so they could be noted in another order than they were sent, and after the round had been shown. Each bet's noted as it's sent now, with
  what the house says of it when it does, and a round that's shown without my last one's seed has three seconds for the answers to come in. Roulette, craps,
  baccarat and dominó; and blackjack, which noted a bet's seed whatever the house said of it: a second click on Bet, refused, did it every time. Older
  than this version.
  - (The first try at it, never out, noted a seed with the house's answer. An outside reader: so the house said when I had one. It could spin with an older
    seed of mine and say it had taken my last bet after the spin was shown, or never, and be called fair: `a_house_that_picks_its_seed_is_found_out` is every
    order of that. The seeds are kept by table now, not with its page: a round still waiting for its answers was let off when I left its table, or
    when the house dropped the connection.)
- Dominó, each for themselves: "Deal me in" pressed just as the others were dealt put my chips up for a hand I wasn't in, and they were gone when it was
  over (`DomRoom::ready`; as old as the table). It's refused then, before anything's taken. And my seed is looked for in a hand I stood up from.
- Pyr Sevens' Play Feature and Fairness have a place of their own on a narrow page (`slots::beside_it`): Fairness lay over "Line bet" on half of one. The words
  under a Sit & Go that's filling are on the dark, not on the picture's cards.

0.16.30 (Dec 25, made in an evening, over 0.16.29 as it went out; published that evening at 8:33): one change, for everybody at once.
- **The Salamander's the casino's face** (`pokerroom::FACE`): he has the front seat at the Poker Room's table till I've picked somebody to be. Blue, of Golden
  Fatso, who had it: "Choose a better Mascot than Gold Fatty"; of what he'd just been looking at, "Salamander is cool"; and then, "I want other people to see
  the Salamander in the middle". (Tried beside him: the Young Dragon, the Fox, the Phoenix.)
- **Nobody bends as the mouse moves** (`cast::standing_in`, `pokerroom::PLACES`). Whoever stands behind a table leaned with the mouse, their feet where they were:
  a picture pulled out of its shape. They slide now, each as one piece, less than the table in front of them and more than the wall behind; and the star that ran
  along the table's edge with the mouse is gone. Blue: "I want a similar effect I just don't want the characters stretching weird angles and I'm not sure I like
  the star or whatever it is light effect on the table moving left and right with the mouse". The dealer at a table the same.
- **A character's page on a server that hasn't got them yet** (`cast::not_yet`). Blue, minutes after 0.16.29 was out, on The Salamander's page with nothing on it
  to press: "How do I select a character?" His server was still on the Pyr before, and that was said in small grey words. "Play as …" is there all the same now,
  quiet, and under it which Pyr the server's on and what it's waiting for. (Tried with the releases' own programs, the server changed under an open page: the
  button comes by itself within seconds of the server's update.)

0.16.29 (published Dec 25, 6:15 PM, built from dabece6; begun Dec 24, while 0.16.28 was in its last checks): what the bug reports said. Blue: "I've submitted new bugs
for you to looks at, tell me what you are going to fix, I will give you the ok or not then fix them"; he OK'd these six of
the 300 there were.
- **An app that lost a file gets it again** (`plugins::Plugins::mend`). Chimbrowser "is gone. Antivirus may have removed or
  blocked it", three times, on a PC where Windows Security had no record of it. As it's opened, a file that's gone, can't be
  read or isn't what was installed is got again from the Library, only that one, checked as ever, and the app opens by
  itself. If it's gone again within half an hour, something there is taking it, and only then is that said.
- **A download that breaks off is asked for again** (`install::download`): the file it was, up to three times, a second,
  three and eight apart; once more where what came wasn't it; never for one that isn't there. It gave up the first time, and
  a hundred files were as good as their worst moment. What's come is counted once.
- **242 of the 300 were one old Pyr's own**: "Automatic: my voice went up and down for the others", sent by 0.13.19 to
  0.13.28 whenever a voice's loudness moved about. The server thanks for it and keeps none, and those there go as it starts
  (`db::OLD_VOICE_REPORT`). Nothing of the voice's own is touched.
- **"Pyropoly closed by mistake (1073807364)"**: that number is Windows, ending it as the PC shut down
  (`programs::ended_with_windows`). Nothing's said and nothing's sent.
- **"There's already a GIF called pasted image"**: every pasted picture is called that. A name that's taken is numbered.
- Kicked from a server, or an app taken out of the Library (by its name now, not its id): said, and not sent in as a bug; nor
  is an install that no connection, no room or an open app got in the way of. Only a file that isn't what the Library's list
  says it is still is.

And what he asked for the same day:
- **Somebody to be at a poker table** (`pyr_poker::avatars`, `app::poker::cast`). "Create 64 avatars that people can play as at a
  Pyr Poker table"; "add some fantastical characters, but don't make them all fantastical"; "Create 5 Dealers, and I want those
  dealers to change randomly"; "Create a fantasy world that ties all these characters together"; "I want a way to look at the
  entire character... from head to toe."
  - Painted head to toe by Higgsfield (1100 high, WebP, 8.8 MB in all: `assets/avatars`). Everything else is made from that one
    picture as it's wanted, off the screen's thread: a seat's (the face's place and size are `cast_art.rs`), a small one for the
    lists, the dealer to the waist; each goes again when it hasn't been drawn for 20 s.
  - In their seat they rise out of the ring, breathing: lean in on their turn, go grey when they fold, burn when they're all in,
    have the light behind them and a hop when they win. Nothing of a seat's is drawn over anybody ("the circle is showing
    through her image"): the clock is behind them, running down both sides at once to just over their name, and the last ten
    seconds count on a badge by their head. What they show at the end is beside them, not over their face.
  - Click anybody for the whole of them: the wheel goes nearer to what's pointed at, the rail goes from their hat to their
    shoes, the arrows to the next; their story, where they're from, what they brought and how they play beside them.
  - It's kept in the record by its key (`Record::avatar`) and goes round on the seat (`SeatView::avatar`), chosen as any look is
    (`ToServer::Equip`, "avatar_grandma"): an older server says there's no such look, and its apps are shown no choice
    (`RecordView::avatar` is none). An older app sees people as it did. Who a bot is follows from its name (each plays the way
    whoever it is does: Flint, the rock, is Granite), and who deals from the table's number, so nothing's sent for either.
  - The 65th is Golden Fatso, from a picture of his of a big lad in another game: "make him gold plated, name him Golden Fatso", "the donut is
    funnier I think", "crumbs on the chin is better".
- **Pyr Casino made anew** (`casino::look` and what's drawn with it). Of a picture of its old home page: "this looks cheap, please improve
  the graphics on Pyr Casino". One look all through it: dark lacquer, gold with a light that goes over all of it at once ("if these are
  metallic why aren't they shining"), lettering cast in metal (`look::metal`), Higgsfield's pictures. The slots are as they were ("don't
  overhaul the slots yet").
  - Poker comes first ("Poker will be the meta"): the Poker Room's at the top of the lobby, with Sit down beside whoever's there; the
    Games button is as it was ("for whatever reason this button pleases me").
  - **As big as you like it** (`casino::size`): "Make an option to scale Pyr Casino's UI, I want to make the fonts bigger for anyone with
    reading problems, but I don't want it looking tacky". 100 to 200%, everything in it, not its letters alone: the page is a pass inside
    egui's pass (`vendor/eframe/src/inner.rs`), laid out for a smaller window and drawn bigger, so it's as sharp at any of them. A poker table's always
    as big as its page, so nothing on it but its bar came out any bigger: its names, chips, bets, buttons and what's said at it grow by themselves
    (`table::grown`, `Layout::w`: by up to a third, less with more than six seats), and the bets and the dealer's button find room beside them.
  - **Its pictures are made at the size they're shown** (`casino::sharp`): "the die need to be sharper and the 7 there".
  - Roulette, craps, dice, keno and Plinko are at real tables; the VIP Club, the leaderboard, the profile, a tournament's page and every
    window it opens are in the same look. A guard in `look.rs` looks for any that aren't.
  - Winning's told as it is: what pays back the bet or less sounds like chips, not like a win (`CasinoUi::paid_sound`).
  - **A level reached is a moment** (`casino::rise`): its medal comes down like a seal and lands, with a sound of its own (there was none),
    what it paid and what's next; for a new tier the old one bursts, and what it gives is shown beside what I had. At a poker table it waits
    till the hand's been seen, and it goes if my turn comes.
- **A deck of Pyr's own, the Four Houses** (`poker::deck`, `assets/cards/deck`). Of a table with the faces there'd been since 0.13.22: "design
  much cooler looking awesome card faces". A house to a suit: night, fire, gold, forest. Twelve royals and four aces painted by Higgsfield (the
  royals keep to the old decks' ways: the King of Hearts has no mustache and his sword behind his head, the King of Diamonds an axe and one eye,
  the Jacks of Hearts and Spades one eye each); a number's its suit cut as a gem, in a fine engraving of its ace. The corner's bigger the smaller
  the card. They're made ready while a card's still turning over, and a royal comes up in its house's light. The four-color deck works as it did,
  and it's kept now (it was forgotten as Pyr closed). The faces there were are the Classic ones: Profile, Looks, Card faces.
- **Every shape the mouse takes is the cursor's own** (`cursor_sets`): "when I put the cursor over the 100% I see a double sided arrow that
  doesn't follow the theme of the cursor, please add all those to the cursor designs".
- **The Skins page is there when you are**: its pictures are kept made, small, and made ahead ("can you make them there before I get there").
- **The YouTube player** is quiet once it's stopped, takes a click wherever it's clicked, and its card in the chat is pulled to any size. Stopped,
  it's muted before anything else is done to it, and one whose own thread is held up, and can't be, has its browser ended after 0.4 s (`webview::windows`).
  Its browser's gone 0.4 s after the click, and Pyr didn't know: WebView2 tells only whoever still holds what it was opened with, so four seconds were
  waited for each one closed, as Pyr quit with a video open too. Windows is asked now.
- **Compact mode's visualizer** is turned off and on from its own right click.
- **Names in the voice list are in line**, whatever's beside them.
- **An update Windows won't open** (`held`): Alpha's Smart App Control stopped the new Pyr ("An Application Control policy has blocked this
  file", 4551). It's told from one that's broken, the old one stays, and what can be done about it is said. (Signing: "Not now".)
- **Pyr opens where it was** (`place`, `vendor/eframe/src/place.rs`), from its first frame, on whichever screen, maximized or full screen too; after an
  update as well. Gonz: "If I am in full screen mode and I update, the updated pyr starts in windowed mode... keep the same window size and
  positioning".
- **The middle button scrolls** (`glide`): pressed and let go, the page goes after the mouse till the next click; held, till it's let go. Gonz: "I
  cannot middle-mouse scroll through my chats". So do the channels, the people, friends, Settings, Apps, Skins, the slim window's lists and the
  casino's pages at any of its sizes.
- **What a morning's playing on Windows turned up** (Dec 25). Who's at a table: a bot was named as if it were somebody ("Blue, Ivy and 2 more is
  playing now"), and so was I. A table's summary says which of the names are people's now (`TableSummary::people`; an older server doesn't, and
  then it's how many there are): people by name, bots by how many, and a table I've a seat at is my seat to go back to, on the Poker Room's button,
  in the lobby's row and in the list (`lobby::Company`). What a bot says goes over its head, not over its name and its chips (`table::words_at`,
  tried at every size of window and number of seats). Baccarat's PLAYER and BANKER were their own colour on a glow of the same and couldn't be read:
  they're cast in metal, as other titles are. The page I'm on, pressed again in the bar, goes back up to its top. And the Bonfire's card says who the
  last one went to.
- **What I've earned, said in the casino's own look** (`casino::news`). An achievement, a mission, the day's chest, an Ember Star, chips back, a gift, a
  drink, what's said to everybody and what the house won't do were Pyr's plain grey notices at the foot of the page: at a poker table, right over the
  raise bar while it was my turn. Each comes in under the page's bar now, on a plate with its seal, its name and what it paid, one after another and
  three at once at the most; a level's own moment comes first. A table's "no" isn't called "Something went wrong" any more. Pyr's own notices keep
  clear of a table's bets (`notices_over`). The gifts and the rest come from the engine as what they are, not as a sentence (`poker::Notice`), each
  told once whatever comes between (`poker::Telling`). Two soft bells with what's won (`Cue::Earned`), and the level's and tier's sounds are a little
  quieter than they were first made.
- **Buying in is a moment** (`poker::buyin`). Blue, Dec 25, of 0.16.28's Sit down (a box with a slider in it): "I don't like this sitdown menu, make it look
  much better"; and of the first of it in the casino's look, "nice". It's the seat as it'll be: whoever I play as at the rail with the hall behind them
  (nobody chosen: three of the sixty-five, another three each day, and "Who will you be?"), and the chips I'm putting down before them, a pile that grows
  one chip at a time as I drag, heard as they land. More chips are always more on the felt (`pile`, tried at every table's blinds). How much in metal,
  how many big blinds and what a stack like that's called (short, full, deep), and the least, the usual and the most with their amounts on them. "Add
  chips" is the same window, with what I have there already. Whoever I pick on my way to a seat brings me back to it. The casino's windows really come in
  now (`look::coming`: egui's `animate_bool` begins at its end the first time it's asked, so they never had). And the casino's sounds are let out on every
  page of it: picking who to play as was heard at the next game I opened.
- **The tables' pictures are twice as big** (blackjack, baccarat, craps, roulette: 2400 by 1350). Blackjack's and baccarat's were 1376 across and shown at
  1930 on Blue's screen; they're done again from themselves, everything where it was (0.75 credits each), and blackjack's chip tray has chips in it: empty,
  it looked like a grille. (`pics::nine`: a table's rim out of a picture its own size, its cloth out of all there is.) The cards come out of a dealing shoe
  (`art::shoe`), black lacquer with the next card in its mouth: it was a brown box with a card on it, and baccarat's hung over the rail.
- **A table at rest is drawn thirty times a second** (`casino::pace`). Every game's page was drawn as often as the screen can, whatever was on it: a hundred
  and nineteen times a second for an empty blackjack table, a third of a processor, in 0.16.28 too. While anybody's touching it, the server's saying
  something or a thing's moving it still is, and for three seconds after. On
  Blue's PC, a quick build of each: blackjack 10%, was 30; a poker table waiting for me 15%, was 23 in 0.16.28.
- **A bot's one-line remark stopped all of Pyr** (never in a release: it came with where remarks go, this morning, and was seen when the table was filmed).
  Its bubble's lower than the margins its tail keeps to, and `f32::clamp` panics when its ends cross. `theme::within` keeps something between two sides
  whatever's between them; every other place a side of something was clamped to uses it. `PYR_DEV_NO_LINKS` (development builds) keeps what's clicked from
  opening a browser, for a Pyr that's clicked all over by a program.
- **What the film of a table showed** (Dec 25). What a bot says hides the least there is to hide, of a dozen places round them (`table::words_at`, `in_the_way`):
  off its own name, it was on the next one's. What I've bet is before me, on the side my cards aren't: "All in 3,955" was over the chips and their number.
  All in, I'm not asked what to do when my turn comes. The pot's come over to whoever won it before a level's moment begins. The people there are to be are all
  there when the list's opened, and the next one when they're turned to (`cast::everybody_ready`); every poster in the lobby once it's been up a moment. Somebody
  looked at close to goes out softly at the sides. In a wide window the Bomb Pot and Bounty Poker are side by side: each across all of it was a hole with
  words at one end and a picture at the other. "Rabbit hunt" is in the casino's look. The forms (New table, New tournament, Which bot, Give chips, a prize
  box) open in the middle of the casino's page with the rest dimmed (`look::dialog`): they were in the middle of all of Pyr, over the channels.
- **A page comes in whole** (`casino::curtain`; filmed on Windows, each opened for the first time). A table's felt came a moment after its lettering, the VIP
  Club's medals one after another, and the lobby's pictures over a second and a half. A page with anything on it still to be made is dark till it's there,
  half a second at the most, and comes out of that in a moment; one that's all there is there at once, as ever. The pictures come five to twenty times as fast
  (`casino::sharp`): on three threads instead of one, what's looked at before what's got ready, a sheet read once for all its pieces, and made smaller by
  our own hand, the same to a two hundredth as the `image` crate's (a table's rim took 0.76 s, and takes 0.05). The VIP Club's and the leaderboard's are got
  ready from the lobby. The small faces in the list of who to be come in softly (another of egui's that began at its end).
- **What looking at every page once more found** (Dec 25). The third on the leaderboard had their numbers on the card's edge. Tournaments, Bomb Pot and Bounty
  Poker in the Games menu went to the top of poker's chapter, not to themselves (`Jump::{SitGo, Tournaments}`). A tournament nobody had paid into yet said
  it was free, over what it cost. At a table made bigger, "13s · time bank 30s" was written over the emotes: as many are shown as there's room for
  (`for_emotes`), in small windows too, which had none. The dealer's button lay on the cards of whoever sat at the table's sides, or on their chips: it's
  where it covers nothing (`button_at`), and so is what anybody bets (`bet_at`). The room's name on the cloth was half under my cards: it's between them and
  the board (`print_at`). The Staff page and the Control room, which only the Owner of the Game and those they let in ever see, were still as they'd been:
  they're in the casino's look (`look::card`, `poker::{staff, cms}`; `PYR_DEV_HOME` has a development server be the Game Masters' home, to see them).
  The Games menu cut its names short on a page that's narrower, or made bigger ("Emb…", "Sco…"): it's poker, the tables and Pyr's own over the slots there,
  and scrolls where it's higher than the page (`games_menu::laid_out`). What a level pays was in my chips while the dice were still going, and its moment
  began in the frame they stopped in: both wait (`rise::AFTER_A_ROUND`; a ball of Plinko's has to land first), and its chips go on mine as its moment ends,
  where they're seen to ("Not this time" had "+175,000" beside it). With too few chips for a seat, the day's free ones are taken from its window.
  The wheel over the Games menu, the sizes and the casino's own windows moved the page behind them: to egui an `Area` is as big as what's allocated in it
  (`ui.allocate_rect`), not as what's drawn or asked about (`ui.interact`). A click beside the sizes, which is how they're shut, pressed what was there too:
  another page, or Fold; it only shuts them (`size::menu`). Size and Keys said two things at once under the pointer, over the sizes: one, and none while the
  sizes are open. Sit down says "One moment…" when a server takes more than a quarter of a second over the table.
  With a big bet down Keno's prizes were written into each other ("Catch 10100,000×"): they're in columns, in short where there's no room ("2.5B").
  In a small window the way to be somebody was further down their page than it went: it's under their story, always there. What's written on the craps
  felt grows with it (small words in big empty boxes, full screen), its chips too; and the faint words on blackjack's, craps' and baccarat's cloth are two to
  three times as light as they were (`look::apart` measures it).
- **A real update on Windows, its window where it was** (Dec 25, `pyr-lab/upd29/try.sh`: this version to the next from a website of one's own, on a desktop
  nobody sees). Maximized, 1500 by 1000 in the bottom right corner and 1210 by 760 in the top left: each time the new one's window is the old one's to the
  pixel, from before it's shown, and it's up five seconds after the press. Maximized, it's shown once it's drawn (nothing flashes by).
- **What two outside readers found** (Dec 25; each checked in the code, fixed, and given a test that fails with the fault back).
  - *The middle button, up a long conversation*, ran on by itself: each 50 older messages that came put it at the top of them, which asked for 50 more.
    A list that glides is scrolled by the end of the pass now (`glide::list`: egui keeps a scroll for later, over whatever's come in since), and where
    a conversation's kept counts from the message at the top however it's being scrolled (`chat::steady_scroll`), the wheel too. It begins on
    whatever's under the pointer (it wouldn't on a picture or a channel); on a link it opens the link.
  - *An update by the whole setup that Windows then won't open* left no Pyr that opens: the setup can be let in and `pyr.exe` not. The one before goes
    back from where the setup put it aside (`quick::Undo::Setup`), a few seconds after nothing's come up. A PC that's turned a release away is asked
    about every one after it before that's offered (`held`), Check for updates doesn't wait for a trial's download, and the copy that was tried is what
    goes in.
  - *The casino at its bigger sizes* (`casino::size`). The click beside a dialog that shuts it pressed what's under it on the page. A mouse button let go
    of where the page didn't hear it left the page deaf. The casino's keys stopped after the Keys window had been open, and one-letter shortcuts went off
    while writing in its boxes. And games ran out of room: every game has the least room it needs (`size::room_for`, found by looking at each on smaller
    and smaller pages) and is drawn as big as that leaves, or a little smaller than its own size in a very small window. Plinko's button stays at its
    panel's foot, blackjack's moves fit beside the hints, Keno's are all on the page, and a game's bar gives up its extras before it runs over the way back
    (`bar_fits`). The casino's own bar has its pages' names wherever they fit (`menubar::layout`): made bigger, it was all pictures. Words are laid out
    once, not in every frame (`vendor/epaint/PYR.md`).
- **What a third outside reader found** (Dec 25, of what came after that; each checked in the code, fixed, and given a test).
  - *New table and New tournament* were higher than most pages the casino's made bigger on, and could be neither scrolled nor moved: from 130% in Pyr's window
    as it first opens their button and their cross were both off the page. In any of the casino's windows what there's no room for is scrolled to, a form's
    button always in sight under it (`look::{framed, form}`); the forms' lines go on under themselves, and the picture of the table is as narrow as it has to
    be. Which bot? takes New table's place while it's open: a click on that one's edge had put it behind, and Esc shut them both.
  - *Roulette's and craps' tables* are as big as the page has room for, so a window being pulled bigger asked for another picture of the rim in every frame, each
    made on a thread of its own out of all of it; and those that came too late to be drawn were kept for good. They're made in steps (`pics::rim_wide`), the
    whole picture stands in till one's there, and what nobody's asked for in a while goes, drawn or not (the characters' too).
  - *The hand log open, at a bigger size*: my clock and the way to more time were off the page's edge. What's bigger at a table is never more than its bar has
    room for (`table::arranged`), and the meter ends where the log begins.
  - *The middle button*: letting go of it brought the pointer back, and everything that went by under it lit up. It's gone again after that; and a list with
    nothing further down doesn't glide, which only took the next click.
  - *Giving chips to somebody in a voice channel* with the casino made bigger opened over the channels: a page's place is each viewport's own (`look::page`).
    (Putting that right, I had egui asked who's asking with its data in hand, which stops it for ever. A test that never ended told of it, and another now
    looks through all of the app for the like.)
  - *Nine at a table*, as every tournament sits them: two of them had a fifth of their face under the name beside them. The two beside whoever is at the bottom are further off, and the rest the same way apart along its
    edge (`table::round`); on a wide page the table is a longer one, and Omaha's four cards are closer together (`my_card`): nothing of mine is over anybody's
    name, face or cards, in any window, at any size, with two to nine at the table (`everybody_has_room_of_their_own`). The two at either side of the dealer
    showed their cards on each other's, two people's bets were in one place, and the dealer's button lay on a third: everybody's cards are on a side where
    nobody else's are (`cards_side`), all the bets are placed together (`bets_found`), off the pot too and with two stacks of chips at the most where there are more
    than six at the table (`cards::pile`), and the button goes to a corner of its own plate where there's nowhere better (`button_minds`).
    At a table of eight whoever deals stood on somebody's face: they're half way between two as those sit (`Layout::stand`), and the cards come from their
    hands. With somebody opposite me and no height for their bet over the pot, the pot is to one side of it (`Layout::pot`).
    A winner's words lay on the cards they'd won with: a bot's words mind who's still in the hand and what there is to read just then (`There`), sooner over
    somebody who's folded, and stay where they began (`said_at`). With the hand log open in a small window two names lay on the board's first card and its last:
    the cards are as wide as there's room for between the names (`board_card`).
  - *A hand sat out* counted as one of somebody's for their rating (25 on the Leaderboard, 2 on the Profile), and there are only so many before a rating
    settles. It's the hands they were dealt (`a_hand_sat_out_is_nobodys_to_rate`).
  - A line cut short after a dot ("with friends and bots ·…") says one thing less instead (`lobby::clauses`); a table's row says its stakes where there's no
    room for all of what's played there.
  - What the last outside reader found: *a window that scrolled in one frame and not in the next, for ever* (a part opened in it, as "Check the shuffle
    yourself"; a list that takes all the room it's given). What's in it has the same ids either way, and one that scrolls goes on till it's well within the
    room (`look::framed`, `a_window_comes_to_rest`); and a list in one is as high as it is (`min_scrolled_height`): of a player's last hands there was one to be
    seen. *What's shown at the two ends of a full table* went off the page, Omaha's four most: it's all on it (`shown_at`), and so in the test, for two cards and
    four, with the log open too. A bot's words for a seat there isn't would have stopped Pyr. Two levels at once in the lobby are one moment there as well; the
    page stays dark between one window that asks something and the next; a form keeps to the page and off the channels; and "1000M" is 1B (`chips_short`).
  - *Fairness* said the house keeps 5.5% of the slots, as it did till they paid back 99%. It says what the rules do now, out of their own numbers
    (`house_keeps`).
  - *Blackjack for seven*: the cards of whoever is nearer the middle lay over the face of whoever is further out. The seats are drawn from the middle out.
  - *How much I'm betting* was said nowhere on a bar that hadn't room for it beside the chips: Keno's, in a window 1600 wide. It's under them there
    (`rack_over_words`).
  - A tournament's card in a narrower window wrote what it costs over what it is; two levels in one go are one moment, with what both
    paid; and where a bet and the dealer's button go is worked out once for a table, not in every frame (`table::placed`).
  - Looking at all that in Pyr's window as it first opens, the casino at 150%: a window of it was as wide as it had ever been, on a page that had got narrower
    too; "80 XP t…", "Who will yo…" and the like are said in fewer words, all of them whole (`lobby::{whole, clauses}`).
  - *The lobby named people who were invisible* as playing. It names whom everybody sees as here (`Poker::here`).
  - *The first press of Sit down, Join or Watch* went back to the lobby at the next frame, unless the server was on this very PC: the table was taken for
    one that had closed. It's waited for (`PokerUi::opening`). Pressed twice, it makes one table; and Take a seat is the table's it was asked at.
  - Smaller: big chips showed the next value's face; Esc shuts one thing at a time (it left full screen as well); the casino's pictures go from the
    graphics card once it's been left; what an app saves in its own folder stays when it's updated or its files are got again; skins' small pictures are
    used at 150% too; the window's kept on its own screen when it's dragged to another and maximized there.
  - *The new lobby cost more than the old one* (measured on Windows, the same quick build of each, the lobby in front: 32% of a processor for 0.16.28, 78%
    for this). Everything on it was worked out in every frame, on the page or scrolled off it: what's off it draws nothing now (`look::off`; its pictures
    are got ready a screen ahead). egui takes a frame's time off a wait, so what asked for thirty frames a second got sixty: the lobby's lights and
    people keep to `lobby::PACE`, thirty. A page at another size had it taken off twice (`size::page_at`). Its two films are 960 by 540, as big as
    they're shown, and don't have the window painted for each of their pictures (`VideoStore::put_quietly`). 29% in front, 13% behind another window.
  - *While a list glides* (the middle button), nothing it passes is pointed at: rows lit up one after another under a pointer that hadn't moved.

0.16.28 (published in the night of Dec 24; begun Dec 23, while 0.16.27 was in its last checks): compact mode, and an audio visualizer among a skin's
pieces.
- **Compact mode** (`app::compact`; ARCHITECTURE.md, "Compact mode"). Blue, with a picture of the voice channels'
  list by itself, who's in them, LIVE and Voice Connected under it: "Create a brilliant compact mode. Make it look
  amazing. I want the regular mode/current ui to be default. I want Pyr to have a compact mode that is highly
  functional."
  - A button at the top of Pyr's window folds it to a slim one (340 by 660, 300 by 380 at the least) and the same
    button opens it out, each where it was last; in Settings, Appearance and in the tray's menu too. A pin keeps it
    over the other windows.
  - The call I'm in is on a card lit by its fire, which flares up as people talk; who's in it lights up as they do;
    a share's watched right there, one click from its LIVE; who's written to me is a row over it all. Not in a call,
    it's who's in one, and Join. Under it the server's channels, voice first; the call's buttons along the bottom of
    every page, and who's in it over those on a page that isn't the call's.
  - Chats, conversations, friends, the other servers, menus, profiles, the soundboard, emoji and GIFs, the share
    picker and the small dialogs all fit it. What doesn't (Settings, a server's settings, apps, the casino) opens the
    window out, and it folds back after.
  - The regular window is as it was, but for that button; and, found on the way, the title of a page in Settings and
    the ring round its cross were cut off at the bottom by the fade under them.
- **An audio visualizer is a piece of a skin** (`proto::skin::Visualizer`, `app::{pieces, meter}`). Blue, with a
  picture of the pieces' card: "add audio visualizer to this list". Its row moves as voices do; Swap has Pyr's five
  looks, each moving, those your skins bring in their own colors, and none. The look somebody picked in Settings
  stays till they swap it.
  It was called a voice meter in Voice & Video ("where is the option to switch through visualizers", with the card
  open): it's the audio visualizer everywhere now.
- **24 cursors to choose from** (`app::cursor_sets`, `assets/cursors`). Blue, with a picture of the cursor's Swap ("No
  other skin you have brings a cursor"): "add 24 cursor presets to choose from", and "for the cursors use meshy or
  higgsfield, whichever looks better to craft the cursors". Each has an arrow, a hand, a text bar and a closed hand; one
  that's pointed at is the pointer there and then, its arrow over its arrow and its hand over its hand. Painted by
  Higgsfield's Nano Banana 3 from a plain sheet of the four shapes, which beat Meshy's on the same brief; cut out and
  given their click points by a script (`rebuild/tools/release-0.16.28/cursors`); the 24th is gorpnostic's Pixel. The hands are
  seen from behind, as my own is ("the palm is facing me, should I be looking at the back of the hand?").
- **The mini player's pulled bigger or smaller by its edges and corners**, moved by its strip, and is as it was left next
  time (`tube.rs`; `Settings::mini_player`). Blue: "it's a cool feature but allow me to resize it as well as be able to
  move it." It stays by the edges of the window it was put by. Over what fills the screen, and over a program, it has a
  place of its own, never kept; in compact mode it has one at the bottom of the page.
- **Read by two others** before it went out, one compact mode, one the rest; each thing they found was checked against the
  code and put right. The worst of them:
  - Back out of a direct message in compact mode, and the server's current channel was marked read by nobody's reading it:
    the page that slides off was drawn from what had been opened since. It's drawn as it was now, and what it asks for is
    let go.
  - In a call, a file dropped on a channel's chat went nowhere; clicking somebody in "Who's here" opened nothing; and
    Settings' way to the skins' gallery only folded the window.
  - The mini player covered mute, deafen and hang up in the slim window.
  - With two screens of different scales the full window came back on the wrong one: a place was kept in points, whose
    size is the screen's. It's in pixels now. Maximized by the desktop's keys, or folded from the tray with something
    over the whole screen, the window opened out slim, or folded full.
  - The green button for an update ran under the slim window's own buttons. It says less where there's less room.
  - **A skin in the Library that gains a pointer or a visualizer was taken off everyone on an older Pyr**, who were told
    it had been taken out of the Library: their list no longer had it. The Keeper leaves them the version they can wear
    now, after the new one (`keeper::list_skin`): every Pyr since 0.8.1 takes the first of a name that fits it.
- **And read again**, the last round's fixes by someone who had seen neither: thirteen things, all put right. The worst:
  - Folded again after another channel was opened in the full window, it opened that one's chat by itself.
  - By the edge of a screen of another scale it opened out in the wrong place, further off each time.
  - Enter, pressed while a chat slid off, cleared what was written and sent nothing.
  - The casino's table didn't come back once a chat had been open; who's in a group stayed up once it was left; "Find
    skins in the Gallery" only folded the window when Compact had just been picked.
  - A Keeper that starts from what's published, and the tool that signs lists, dropped the older version of a skin that's
    kept for older Pyrs: they take the list whole now (`library::open_whole`).
- **On Hyprland it never got slim**: a desktop that sizes windows itself, and nobody had tried it there. It's asked for the
  size and the place now, so the slim window floats where it's left and goes back in its tile after, and there's a pin for
  it there too (`pyr_engine::desk_window`).
- **The member list has a heading for every role** (`app::sections::people`). Blue, with a picture of a Centurion under
  "Online — 1": "This should indicate the role". Only roles set to be shown separately had one, which a new role isn't.
  Online is for those with no role now; somebody with several is under their highest, or their highest that's set to have
  its people under it (the same setting as before, said so).
- He's gorpnostic. Blue: "use his github name gorpnostic". So he is everywhere here, and a hook refuses a commit that
  calls him otherwise (`.githooks/names`).
- **A busy disk held up the call** (`config::Saver`). Blue, in a call: "Sometimes when Mag speaks it skip, skip, skip,
  it's very bad sometimes. Then it goes away", "seems like it could be my end", "please diagnose". It was, and it wasn't
  the voice call's own doing, whose code is as it was:
  - Pyr's settings are saved now and then (which messages have been read, for one), and whoever saved them waited for the
    disk with the settings held. A flush takes 4 to 40 ms on his PC at rest. While its disk was written to as my builds
    wrote to it, it took up to 1.6 seconds. Everything from the network comes in on two threads: with one of them waiting
    for the disk and the other for the settings, nobody was heard, and what came late after that was caught up with by
    skipping.
  - Made to happen: a call between two made-up people, the listener with a chat open where something's said all the time,
    on a disk whose flushes take 1.2 seconds. 8 skips in 34 seconds, 1.5 seconds of nothing, 15 seconds apart as the saves
    are. With the settings saved on a thread of their own, none.
  - Ruled out on the way: the connection (5,600 questions to servers outside, none lost), the processors (Pyr's own voice
    thread with voice isolation, on four slow cores with twelve threads fighting it for them: never over 4 ms late), and
    anything held up while the window draws (it takes a frame of over a tenth of a second; his take 3 ms).
  - Asked first, since it's about the voice call: "Yes, fix it". `tests/slow_disk.rs` keeps it so.
  - **And the hourly backup of a server, the worse of the two**, found while looking for anything else that waits for a disk.
    Its owner's Pyr asks for it every hour. The server copied its whole database into a file, read that, and wrote it over with
    zeros, on one of the few threads that pass on everyone's voices and with the database shut to all the others; then the
    owner's Pyr put what came on its own disk, twice, on one of its two. In the made-up call, on a server of 80 MB (Blue's is
    82) and a slow disk: 2.8 to 4.3 seconds of nothing, every time. The copy's made in memory now, through a connection of its
    own (`Db::copy`), and the server's disk has nothing written to it; the owner's Pyr writes it from a thread that may wait, a
    part at a time as it comes (it was all held in memory first), and in a call no faster than a screen share
    (`engine::backup`). In the same call: none, twice over. What was tried in between, the copy still made in a file but off to
    the side, left 1.7 to 1.9 seconds: whoever flushed anything waited for those 80 MB.
  - The watcher left on his call (from outside: how often Pyr used the network, and whether anyone was talking) couldn't have
    seen that one: a backup's download is network too.
- **The red mark for a ping has no black ring** (`unread::{badge_pixels, corner_dot}`), on the taskbar or by the clock,
  and is Discord's red. Blue, with a picture of Discord's: "I want it to look more like Discords, discords doesn't have a
  black outline around the red circle". The light dot for what's only unread keeps its ring: it's as light as his taskbar.
- **Compact mode, read a third time**, the last two commits by someone new to them. One thing would have reached
  everybody: a maximized Pyr, folded and opened out again, came back small in the top left corner. The second round's
  fix had the window told its place once more in the frame it was told to be maximized in, and that ends being
  maximized. The tests' model of Windows had no maximized window in it; it has now, and shows the fault with the code as
  it was. And nine smaller things, two of them on two screens of different scales and six on Hyprland: a full window
  maximized by its keys came back in its tile; the pin made a maximized slim window as big as the screen; its place was
  forgotten at every update.
- **And a fourth time**, those fixes and the busy disk's by someone new again. The one that mattered was the backup's: held
  back in a call, one could be cut short as Pyr was stopped, and what was left of it counted as that day's copy two days on,
  in place of the whole ones, which were deleted. Only whole copies count (`backup::prune`). Restoring a window that had been
  maximized through compact mode had it small in the corner; Windows is asked where it was (`compact::before_maximized`).
- **And a fifth**, the server's copy of its database. The copy was right, but nothing looked at what was in it: SQLite hands
  over a page it can't read as zeros, and a damaged one as it is, without a word. A server's database going bad would have been
  backed up every hour as if it were whole, over `latest.db` too, the one "Restore from a backup" takes; until then the copying
  itself failed on that, and its owner was told. It's looked through first now, at the one moment it's copied (`PRAGMA
  quick_check`: 84 ms for 89 MB of messages; in the made-up call no skips, nor with the server on one processor). What doesn't
  pass, or is over the 2 GB SQLite hands over at once, is copied the old way, row by row, which says what's wrong. Smaller: a
  failure that came after one the connection had cut short was never announced; two of the owner's PCs on one backup folder
  wrote into the same file; a power cut could leave an empty file with a copy's name; and a copy of the database someone had
  made by hand and named by its date (`backup-2026122403100000.db`) would have been wiped as a leftover.
- **And a sixth**, in what that left open; nothing that would have held it. With some kinds of damage the old way of copying goes
  through without a word too, with half of what there was not in it: that copy's looked through as well. One that comes to
  nothing isn't written again every five minutes, but once an hour, with the same answer in between. A backup the connection cut
  short leaves the reason that was there on the Backups page, and a day without a whole one is said, once. A database that takes
  minutes to look through is waited for (ten; it was one). The test for a damaged database failed when run by itself: it looked
  at a page the server still had in memory.
- **Found, not touched**: "Start in the tray" doesn't: signed in with Windows, Pyr's window opens all the same (eframe shows
  it after its first frame, whatever it was told). Seen on a hidden desktop, with `--autostart`. It would change what everyone
  sees as their PC starts, so it's his to say.

0.16.27 (begun Dec 23, after 0.16.26 was packed): YouTube plays in the chat on Linux too, for Prog and whoever
else is on it. Blue: "same with youtube videos, allow them to play within PYr".
- It's a browser the PC has (Chromium, Chrome, Brave, Edge or Vivaldi) as an ordinary window on a screen that's only
  Pyr's: a Wayland compositor for that one program, and a door on 127.0.0.1 to talk through (ARCHITECTURE.md,
  "YouTube in the chat"; `webview/{linux,screen,door}.rs`). About 1.5 seconds from Play to the video playing. On its
  card it takes 20 to 30% of a core here, 9 more in Pyr full screen at 1080p60, and nearly nothing on another
  workspace. Tried with all four of those browsers from their makers, and with Arch's Chromium set up as Omarchy
  has it, on Hyprland 0.57.2 itself: played for minutes, full screen, the corner, another workspace, a link out of
  it, closed; its tests run on each of the four.
- **The first way was thrown away.** A browser with no window at all, steered by its developers' tools
  (`--headless=new`, `--remote-debugging-pipe`), was half the work and passed every test I had; and YouTube stopped
  each video 45 seconds in. None of the tries before had run that long. It stops a browser it takes for a robot
  (`errorCode: "ump.spsrejectfailure"`): that one was; so was an ordinary one in a small Arch whose clock said UTC,
  hours off from where its address is, until its time zone was put right.
- So when YouTube says that, wherever it is (Windows too), the video goes on in the person's own browser from the
  second it stopped at, Pyr says so, and videos open there till Pyr's opened again. On Windows a video was left to
  run for four minutes, and it hadn't stopped.
- A link in the player (its title, "Watch on YouTube") pauses it here, since it's to be watched there.
- **Read by someone else**, who had written none of it, before it went out. Two of what they found would have kept
  it from playing, or stopped it, for ordinary people, and each was made to happen here first:
  - With Qt on the PC (Omarchy's list of packages brings it) and no screen by the name `wayland-0` (Hyprland and
    Sway don't use it, and X has none), no video would ever have played: the browser starts a toolkit for its own
    menus, which looks for a desktop, and Qt ends the program when it finds none. In the small Arch with `qt6-base`
    put in, the page's test failed on Hyprland, KDE, LXQt and GNOME alike; with `--ui-toolkit=fallback`, and not
    told which desktop it's on, it passes on all four (`pyr-lab\ytlx\qt.sh`). Neither place I'd tried it in had Qt.
  - A link in the player pressed and moved a little before it was let go of is a drag, and the browser falls over
    where a screen has nothing to drag with. This one has now, and ends each drag as it begins.
  - And: a video or a film went on playing under "Updating Pyr"; quitting from the tray left the player's folder
    for the next start; the memory of pictures gone by was no use after two changes of size (8 MB asked for anew at
    each picture); the door could be held by whoever sent a byte now and then; a picture that came just as nobody was
    looking was thrown away; and Play said "Play" where it opens the browser.

- **Pyr says when it hears noise around you** (`engine::{ear, room}`, `app::noise_card`; ARCHITECTURE.md, "Noise
  around you"). Blue: "When someone first gets on voice chat in Pyr, It doesn't start with Voice Isolation, if you
  detect background noise, let the person know that Pyr is detecting background noise, then recommends Voice Isolation,
  use your /game-dev skills to make it look amazing." The voice call is as it was: nothing of `audio/`, `call.rs` or
  the rest of what's locked was touched, which is why the ear opens the microphone for itself.
  - Measured on the voice lab's recordings (`pyr-lab\room`; `examples/room_eval.rs`, which has the figures' scenes in
    a list of its own making: the recordings aren't Pyr's to give away). The first rules told 1 quiet room in 23; what
    was wrong with them the tests' made-up voices found as well as the recordings did.
  - Tried in the app on Windows (hidden desktop, 150%, a small window) and Linux, in all 24 skins, on a sound server
    with a microphone in it (two streams while it listens, one after), on Home, on Apps, behind Settings and the
    soundboard. In a call on Blue's PC 59 MB with the card up, 57 after it with voice isolation on.
  - Its tests make their own sounds; the one from end to end (`tests/noise.rs`) takes 75 seconds of real time.
- **Three of gorpnostic's pull requests**, each read whole before it was merged; none touches what's locked. Blue: "merge
  and compile"; "add this too"; "merge this please".
  - *#7: songs play in the chat, and invites show the server's picture* (ARCHITECTURE.md, "Songs in a conversation").
  - *#8: a skin's pieces are yours to mix, and skins can bring a mouse pointer* (`app::pieces`, `vendor/eframe`'s
    `cursors.rs`; two to go with it, `skins/ember-cursors` and `skins/pixel-cursors`). It said 0.16.28 for when a
    skin's pointers begin: it's in this one.
  - *#9: pictures in the menus, emoji to react with at a click, and the microphone's and headphones' options by their
    buttons* (`app::{menu, quick_voice}`). Deleting a message is under the three dots now; with Shift held, the bin's on
    the bar.
- **A song's file can't take Pyr with it.** #7 gave every sound file somebody sends to Symphonia's search as soon as it
  was on the window, and that believes a file's word for how much memory it needs. An M4A of 15 KB made for it stopped
  the program at once (tried: "memory allocation of 17179869180 bytes failed"), and would have every time that
  conversation was opened. So how a file is read was written again, under his player and his card, which are as they were
  (`songs::read`). It also goes where it's told to in an ADPCM WAV (Symphonia's reader goes past the end of one), knows
  how long an AAC file is, and plays a song from the disk instead of keeping all of it in memory.
- **Read by two others**, who had written none of it, before it went out: one the app, one the engine. Each thing they
  found was checked against the code, put right, and has a test where one can be made that fails without it:
  - A sound file of 163 bytes still stopped Pyr: a Vorbis file's tables were measured, but not what its first piece had
    after the thirty bytes it should have, which the decoder reads straight on into. And an M4A that says its sound comes
    once a second took 1.7 GB on Linux.
  - An MP3 with no word of its length in it was cut short (its length is guessed from its first half second: a test's six
    seconds played as two), and so was one made of several end to end.
  - With 25 songs near the window, each new one put the last one out, and it was fetched again, for ever.
  - A skin's pointers were half their size on a Wayland screen at 200%, and one made of a bare line could have closed Pyr
    there; and one could stay after its skin was off.
  - The noise card kept the window painting sixty times a second while it waited behind Settings; "double-click for 100%"
    closed three of the menus that say it; a song went on after its message was deleted; a server that's gone kept every
    other song from coming; and the ear listened at a low priority, so on a very busy PC the call could have had to wait
    for it.
- **The Keeper is this code's own**, for the first time since 0.16.4, whose program each release had put up again. The
  release's check stopped at its code having changed, and it would have mattered: 0.16.4's turns down a listed skin's new
  version that brings a mouse pointer ("cursors" is nothing a skin sets, to it), so gorpnostic's pointers could never have
  reached the Library by themselves. `crates/keeper/tests/keeper.rs` has one go up, for the Pyrs that know pointers.
- Built from df35dae: the tests on both systems, Escape, the graphics card going away, hidden on Wayland, YouTube in six
  browsers' worlds, and 45 pairings with the programs of 0.14.0 to 0.16.26, all good; its patches from 0.16.26 make the
  very files its setup has (8 to 9 MB); 477 checks, all good, and its own pyr.exe opened on Blue's PC. Blue published it the
  same evening at 21:54, and pyr.gg serves what was built (`pyr-lab\live-01627.py`). **The first real quick update**: his own
  Pyr was open again two seconds after, and a 0.16.26 on Linux swapped to it in 1.5 (`pyr-lab\delta\lx-real.sh`).

0.16.26 (Dec 23): YouTube plays in the chat; updates that bring only what changed; forwarding; corrections
people can see; and all of 0.16.25, which never went out. Blue: "same with youtube videos, allow them to play
within PYr"; "I want Pyr updates to work just like the Hearthbound update, speed it up by only updating what
has changed. Make updates faster, just like we did in Hearthbound."; "give me the ability to forward messages,
make it work similar to Discord for Pyr"; and, from prognostic by way of him, "I wish Pyr's spellcheck was more
suggestive of correction words".
- **Escape.** 0.16.25 as it was packed took Escape away from everything in Pyr: the films' full screen asked for
  it in every frame, film or not (`film_full_ui`), so no window, menu, picker or picture closed with it. Its 325
  checks all passed. Found by hand on Dec 23, trying YouTube's full screen, with 0.16.25 waiting for Blue to
  publish it: its publish command was switched off, and it never went out. `scripts/check-escape.sh` now clicks
  through nine things in the program itself, opening each and pressing Escape, in every release's run; on the
  program with the fault, all nine fail.
- **Read again by others.** After that, two reviewers who had written none of it read everything since 0.16.24
  (13,000 lines, one the app, one the engine, the server and the scripts). What they found, each fixed with a test:
  every icon gone for good once a lost graphics card was opened again, since 0.16.25's icons are kept on it (they're
  in the lost card's trial now, which fails without the fix by 2,332 pixels); a film that played on unseen with
  Friends or Apps open; a film of 33 KB that claims a hundred tracks of 6 million pieces, which took 14 GB and Pyr
  with it as it came on the screen (`mp4::Left`: no more than there's room for in the file); a film in fragments
  fetched whole by being looked at, up to 2 GB for everyone in the conversation (`mp4::look`); an update's way back
  that did nothing once a virus scanner had taken the new pyr.exe away, and up to 15 seconds with no pyr.exe at all
  while one was being scanned (`parts::place`); a message with a link lost if Pyr was closed while it waited for its
  card, and an edit overwritten by a slower one from before it; and a forwarded message's channel, and a video's
  message, that didn't open from a direct message or with the casino open (`go_to_message`).
  A third read those fixes. They do what they say, and what they brought with them is put right too: a film that
  was still being read (one in fragments) played over whatever had been pressed since; a call answered over a film
  or a video that fills the screen stayed behind it; going to a message on Home gave up a place at a casino table;
  a video that couldn't be opened took four seconds more to say so; and a film whose edits start past its end took
  Pyr down at an arrow key in its full screen.
- YouTube (ARCHITECTURE.md, "YouTube in the chat"): its own player, in the card, with no window of its own, so it
  scrolls, menus go over it and it can go on in a corner. About two seconds from Play to the video playing, on
  Blue's PC. The web view has a test on Windows itself with a page made for it (seen, heard, clicked, made bigger,
  kept to its page, nothing left behind). With the graphics card taken away while a video was paused, Pyr's window
  came back the same to the pixel.
- Updates (`crates/parts`; ARCHITECTURE.md, "Updates by what changed"): a release has its files by themselves
  too, each as patches of the last versions'. 0.16.24 to 0.16.25 would have been 8.5 MB instead of 107. Pyr makes
  the new files beside the ones in use while you carry on, puts them in place in 8 ms and opens the new one. On
  Blue's PC, in a call (development builds, the website on the same PC): 2.3 s from the click to back in the call,
  1.3 of them out of it. A new Pyr that closes as it opens: the one before goes back and says so. A file that's
  been changed, or anything else: the whole setup, as before. On Linux in a home folder, the same (1.3 s). Every
  patch of the last three releases, Windows' and Linux's, was also read by a second program written apart from
  Pyr's. Pyrs before this one still bring the whole of it; the first quick update is the one after this.
- Publishing: the downloads go up once each, and the VPS makes the copies under the names that never change
  (they were 540 MB of 870). The patches' files of the last two versions stay on the website.
- Forwarding (ARCHITECTURE.md, "Forwarding"): beside Reply, to five places at once, looked up by name, with a
  note. Going to where it's from loads what's in between, and lights it up.
- Corrections: there were some in the message box's menu, drawn dark on dark, so nobody ever saw one. A test
  holds every menu's rows to 4.5 to 1 now. And they're worked out better (`app::fixes`): the word that was meant
  is the first offered for 93% of Wikipedia's list of 3,948 common misspellings (it was 87%), 86% of Birkbeck's
  (72%), 99% of what people type in chat (77%); and they come up over the word as you type.
- Settings, About said messages aren't end-to-end encrypted, which they have been since 0.9.
- Built and packed Dec 23 (`pyr-lab\pyr-rel-01626.sh`), from d8d9b8b. Tests in release mode 703, all passed, and 51
  more on Windows itself (voice's priority, YouTube's web view, updates by what changed); the release's own guild
  server for VPSes run as a program, a forwarded message with it; the graphics card taken away from under a window
  six times; what Escape closes, clicked through in the very program that ships. Old Pyrs with this one, the
  programs themselves: 0.14.0 to 0.16.25, 41 pairings, all good. This release's patches from 0.16.25, 0.16.24 and
  0.16.23, tried and thrown away, make the very files its setup has (8 to 15 MB instead of 107). Checked: 400
  checks, all good, and its own pyr.exe opened on Blue's PC, where it finds the web view. In
  `Downloads\pyr-release-0.16.26`, read back by SHA-256. Blue published it the same day at 17:30, and pyr.gg serves
  what was built (`pyr-lab\live-01626.py`): the downloads under both their names, the update file and the page.

0.16.25 (Dec 23; never published, see 0.16.26, which has it all): gorpnostic's pull request (#5), with his icons
and link previews; films play in a
conversation; a custom status; lists that fold; the menu under a server's name; a ping the moment an update's
out; and voice that keeps its place on a busy PC (gorpnostic's issue #6). Blue: "we have a pull request from
[gorpnostic] please merge and push out a pyr update in the next version"; "make it so I can see the .mp4"; "Prog is
on Omachy and he his version number and update button is on the left, it should be on the top. Also, I want you
to ping people's Pyr with the update once it lands."; "make sure the update show's on Windows too"; "allow
channels to minimize/maximize like Discord. when the channel is hidden, show the number of people in the call";
"make this menu under the server name."; of Discord's custom status, "add this too."
- The pull request is merged as he wrote it, his three commits in the history: every icon drawn again from one
  set of shapes (`icon_art.rs`), cards for pages linked in chat, Edit Profile on my own card, a plain slider for
  the soundboard. Where both sides had built the same thing (the menu, the folding, the status) it's one, with
  the best of both.
- One thing of it works another way: a page linked in chat was asked by the PC of everyone who read the message.
  Anyone can post a link, so anyone could have learned the address of whoever looked at it, and when. Now the
  Pyr of whoever writes the link asks, and the card goes inside their message, its picture with it, encrypted
  as the rest is (ARCHITECTURE.md, "Links' cards"). It looks the same. Tried with pages made up for it, served
  on the same PC: only the writer's Pyr asked them anything; 0.16.24 beside it shows the link as it always did.
- Voice on a busy PC (issue #6, gorpnostic's find and his fix). Blue, of it: "add this into it too, and give
  [gorpnostic] credit". That's the voice call's lock opened for one line of `audio/mod.rs`, and nothing of what makes the
  sound: Pyr asks Windows to run its audio thread as "Pro Audio", and the next line set a priority by hand,
  which takes that back. So it ran at 10 of Windows' 31, or at 8 in a Pyr started at a low priority, where Pro
  Audio is 24. Measured on Blue's PC, a thread with 3 ms of work every 10 ms sharing a core with a busy program:
    beside an ordinary one, Pyr at a low priority    246 of 400 turns missed  ->  0
    beside a game that asks for high priority         39 of 400, up to 135 ms late  ->  0, 3 ms at the worst
    the same with 8.5 ms of work (a slow PC)         395 of 400, over a second late  ->  0
  A low priority Pyr was started at (an update's new Pyr is started by the old one, and has its priority) ends
  as it starts now, so its window and its shares aren't behind everything either. What he saw besides is left as
  it was: voice isolation turning him down now and then, and Opus told to expect 10% of packets lost (Discord
  says 30, and asks for lost ones again), are how calls sound.
- Films (`engine::clip`): an MP4 or MOV sent in a direct message shows its first picture and plays there, full
  screen too, from anywhere in it. Every test film comes out byte for byte as ffmpeg decodes it, sound within
  2 ms of the picture. A 1080p60 recording plays in 92 MB on Blue's PC, 99 in a call with voice isolation, and
  Pyr is back at 15 (32 in the call) half a minute after its end: what decodes it, its parts and the speakers
  are let go of, and start again when it's played on. ARCHITECTURE.md, "Films in a conversation".
- A custom status, for as long as you pick; a server without it says so in its window. Folded lists keep what's
  open, the call you're in and news in view, and folded voice channels say how many people are in them.
- The version and the Update button are on top on Linux too, and a server tells its people's Pyrs which version
  it runs, so they look for an update the moment there's one, and ping.
- Built and packed Dec 23 (`pyr-lab\pyr-rel-01625.sh`), from cc3294b. Tests in release mode 660, all passed (the
  engine 224 and its programs' 11, the app 235, the server 116, pyr-proto 73, the clipboard's 1), two more run on
  Windows itself (voice's priority, and Pyr's own); the release's own guild server for VPSes run as a program,
  custom statuses and links' cards with it; the graphics card taken away from under a window six times. The rest of
  the engine's test programs too, but `tests/isolation.rs`, which has failed since 0.16.19 (see 0.16.22). Old Pyrs
  with this one, the released programs: 0.14.0, 0.15.1, 0.16.0, 0.16.4, 0.16.12, 0.16.18, 0.16.22, 0.16.23 and
  0.16.24, 37 pairings, all good. Checked: 325 checks, all good, and its own pyr.exe opened on Blue's PC. In
  `Downloads\pyr-release-0.16.25`, read back by SHA-256; his to publish.

0.16.24 (Dec 23): less than a third of the memory and the processor; a graphics card that goes away takes
nothing with it; a game's share that keeps its frame rate, and says what's slow; zoom on a share; the tray
fire; one soundboard volume; what the AFK channel does. Blue:
"Discord is now using Rust in a version called Phoenix, It only uses 100MB/ram Pyr uses double that on
average, make Pyr more efficient than the new Discord and make it uses less ram than Discord. Also solve
[gorpnostic]'s issue where Pyr uses 100% when he maximizes the window and such."; "we want to lower it to less than
100MB/s"; "also, do not degrade the quality or function of any of the features in Pyr."; "[gorpnostic] keeps cutting
out it seems to happen more when he's screen sharing. please solve"; of Gonz's share, "he's getting like 3-5
FPS", "fix Gonz's screen share yourself"; "allow people to scroll in and out / zoom in and out while watching
a screen sharing."; "I want Pyr to light up in the bottom right tray icon when I'm speaking. I want it to
look amazing."; of the soundboard's button, "make it a circle like the rest", and "one bar that sets the
volume of the soundboard no matter who's playing sounds ... but only on my end"; "Put an AFK channel:
Deafen/Mute channel options. Make it make sense."
- The same evening in a full server (12 members, 40 photos, 16 GIFs, 24 sounds, 38 emoji), 0.16.23 and
  0.16.24 side by side on Blue's PC, what Task Manager shows and how much of one core:
    in its chat                     248.6 MB, 11.9%  ->  21.1 MB, 1.0%
    its photos and GIFs scrolled    293.8 MB, 7.8%   ->  43.8 MB, 1.6%
    in a call                       299.6 MB, 42.2%  ->  20.7 MB, 24.2%
    watching a 1080p60 share        343.1 MB, 120.5% ->  56.1 MB, 55.6%
    minimized, still watching       335.1 MB, 83.2%  ->  56.5 MB, 51.5%
    sharing a screen (another run)  424 MB, 57%      ->  124 MB, 33% (most of it NVIDIA's encoder)
  Before what isn't in use is handed back (`engine::rest`), an empty server is 60 MB, 70 in a call.
- Where it went: DirectX 12 alone for the window, its memory as it's needed (Windows opened the card three
  ways at once, and set 128 MB blocks aside); the window laid out when something changes and only painted
  again when a picture moves (eframe's `again.rs`); minimized or in the tray, asleep (its thread went round
  and round a whole core for a hidden window: gorpnostic's 100%); files put by, encrypted, and sounds decoded when
  they play; GIFs kept packed; emoji unpacked as they're shown; videos' frames to the card as their decoder
  made them. ARCHITECTURE.md, "Staying small". The voice call isn't touched: one line of `call.rs` is
  different, the video rate's, for the share's label.
- gorpnostic cutting out: his picture was "Pyr ran into a problem and has to close ... Failed to create staging
  buffer". That's the graphics card gone from under the window, which 0.16.23 met by starting Pyr again, out
  of the call and back in, three times at the most however far apart, and then the message. Now eframe opens
  the card again on the same window, in 0.1 to 0.4 s, and the call and the share carry on. Tried on Blue's PC
  with the card taken away for real (`ID3D12Device5::RemoveDevice`) in a call and sharing, over a chat full of
  pictures, minimized, and watching a share: the window's the same to the pixel, and nobody left the call.
  0.16.23 beside it logged in again each time, and stayed closed the fourth. What took his card away can't be
  seen from here; a share asks it for 223 MB now, 398 before.
- Gonz's share (an AMD card): it was 0.16.22's; on 0.16.23 he came to 30 at 720p, 15 to 30 at 1080p, the
  rate control's own steps on a slow road. Now what moves keeps its frame rate and gets softer; a capture
  that misses most of what the screen shows is swapped for a copy of the screen (`video/dupl.rs`); and the
  label on a share says what holds it back, from its sender (`video/note.rs`), so nobody has to run
  anything to find out.
- Zoom (`app/src/zoom.rs`): the wheel, where you point; drag; a magnifier with Reset; a small map.
- The tray's flame flares while you're speaking (`app/src/tray_fire.rs`; the art's Higgsfield's, 28 credits,
  Blue's OK).
- The AFK channel: "While they're in it": Muted, Muted and deafened, or Neither, in its own Edit and in
  Server settings (`AfkDoes`). Servers before 0.16.24 mute, and say so.
- Released Dec 23 (`pyr-lab\pyr-rel-01624.sh`), from bd9fa3d. Tests in release mode 615, all passed (the
  engine 212, the app 215, the server 116, pyr-proto 70, its programs' 2), the release's own guild server
  for VPSes run as a program, and the graphics card taken away from under a window six times (0 pixels
  different after). Old Pyrs with this one, the released programs: 0.14.0, 0.15.1, 0.16.0, 0.16.4, 0.16.12,
  0.16.18, 0.16.22 and 0.16.23, 33 pairings, all good. Packed and checked (281 checks, all good). Blue was
  sent its notes with the command that publishes it, and published it; what pyr.gg serves is what was built,
  by its SHA-256.

0.16.23 (Dec 22): the microphone picks you up wherever you sit; the soundboard's volume and mute; a
quiet AFK channel; the rest of the shortcuts, the idle moon and the drawings on Linux; video at its
full speed again, and a share from any graphics card that looks after itself; Plugins called Apps.
Blue:
"sometimes I have to get very close to my mic for Pyr to pick up my voice. I can even see with the
voice visualizer that my voice isn't registering. please solve this"; "make it so the AFK channel in
Pyr functions just like it does in Discord. I don't want people to be able to talk in the AFK
channel, please make this more like Discord AFK."; "and allow people to mute, turn up or turn down
the soundboard, make it easy to find and easy to use and make it look amazing."; and of what was
left for Omarchy, "Mute shortcut and soundboard keys, Idle moon".
- The microphone: the one change to the voice call since 0.16.12's lock, by the words above, in
  `capture.rs` (`NEAR_STANDS_DB`, which has all of it, how it was measured, and what it costs) and
  the switch to go back in `ab.rs` (`PYR_AB=isonear`). Voice isolation went by how loud you were
  against your loudest, and by the dips between your syllables, so one loud hello, or a minute leaned
  in, made your ordinary voice too quiet to be you, and what it refused it then took for a TV and
  asked still more. Now it goes by how far a voice stands out from the room, by DeepFilterNet's own
  measure. Measured with 11 voices sat 8 to 90 cm from a microphone in a room, the finished program
  over every one of the rooms recorded: phrases the meter stayed still for, alone in a quiet room 22.6%
  -> 1.0%, sat back after talking with lips on the microphone 81.2% -> 0.6%, by a fan 29.9% -> 0.2%.
  The echo test: all 14 call starts, and `aec_eval`, as they were.
- What it costs, told Blue: your own coughs, laughs and sips between sentences go out more than they
  did (67 -> 293 of 3,168 s in a test packed with them), and so does a clear TV under 2 m from the
  microphone (464 -> 719 of 2,888 s); over twenty-minute calls a TV goes out less (688 -> 537 of
  2,258 s).
- The soundboard's volume, 0 to 200%, and its mute: beside its button in the call, along the top of
  the soundboard, on the mixer, on the voice panel (right-click, and the wheel) and in Settings. Only
  what you hear. The one function it needed in the locked mixer (`Mixer::turn_effect`) is Blue's:
  "Yes, soundboard only". It turns only the soundboard sound it's given.
- The AFK channel: the server passes on nobody's voice there, the owner's neither, and takes no
  camera, screen or sound; a moderator's mute is kept through it (`tests/afk_quiet.rs`). An older
  server does as it did.
- On Hyprland, the mute shortcut, the soundboard's keys and the AFK key work whatever program's in
  front (`hotkey/anywhere.rs`: each a global shortcut of Pyr's own with a bind on its keys); one press
  heard two ways goes off once. Alt with a letter types nothing on Linux.
- The idle moon goes by what the desktop says of the whole of it (ext-idle-notify; Hyprland, KDE,
  Sway): typing in a Wayland program for five minutes showed you as idle before.
- The drawings on a Linux sharer's own screen: a layer over the monitor on Wayland, a window of the
  lines on X11. A monitor turned on its side is shared upright everywhere (Sway and the like handed it
  over on its side; `wl_capture::upright`), and drawn on so.
- Live, with real Pyrs: on Hyprland 0.57.2 (at 100% and 150%, on its side, over a program full
  screen), on Sway on its side, on X11 with a compositor and without. Seen there and put right: the
  drawings a quarter turn round on a turned monitor, and Hyprland's binds made three times over.
- Server settings' Done is at its right edge (`dialogs.rs`, `server_settings_head`): with every tab,
  it was in the middle of the window. Blue: "Yes, fix it".
- Video three times slower since 0.16.19, and why: the builds moved to Blue's PC on Dec 10, whose
  Linux had no NASM, and `openh264-sys2` makes its library without its assembly then, saying so only
  in a build log nobody read ("Failed to compile NASM files, not using any assembly."); `mozjpeg-sys`
  the same. Found through Gonz's share on an AMD card ("he's getting like 3-5 FPS"): the processor's
  way, which a card that won't encode falls back to and every Linux share goes by, made 18 to 28
  pictures a second at 1080p60 on an i7-14700KF. With the assembly, 60. Out of the released programs
  themselves, a share watched by a real Pyr: 0.16.18's 60 a second, 0.16.22's 12 to 24. Watching one
  costs a third too. The installers' scripts now refuse a Pyr without it
  (`scripts/check-fast-video.sh`, which looks for the assembly's own tables in the program).
- The processor's way can use several cores (`codec::slices_for`): a picture's made in slices, each on
  a core, once one core takes more than six tenths of the time there is; a PC that's fast enough makes
  them as it did. And `to_i420` no longer copies its picture (2.8 ms -> 0.8 at 1080p).
- A share the graphics card makes looks after itself (Blue: "Can you make the screen sharing on AMD as
  good as it currently is on Nvidia for Mag and me", "at a good framerate too", "fix Gonz's screen
  share yourself, I'm not having him enter any info"; ARCHITECTURE.md has how it works). Nobody here
  has an AMD card, so what its encoder did on his PC isn't known, and every way it could go wrong is
  seen to: the card is asked in the way Chrome and FFmpeg found AMD's does best, its first pictures
  are played back with the decoder everyone has, each second's counted, and when either's wrong it's
  asked another way, then the processor makes them, by itself, in three seconds or so. NVIDIA's is
  asked as it was, and only given up on when it all but stops.
- What the old code could do wrong there, all put right: a capture that held one frame at a time (three
  now, `vendor/windows-capture`); captured on Windows' default card, not the one the screen's plugged
  into (a Ryzen's own graphics beside a Radeon); a keyframe that took longer than a tenth of a second
  made a new encoder for every keyframe from then on; pictures that lean on later ones (B-frames),
  which Pyr's decoder can't play; every picture padded out to the bitrate.
- Tried on Blue's card with each fault put on by hand (`examples/share_card.rs`, no window and nothing
  captured): an encoder that stalls, takes one picture in twelve, won't start or makes no keyframes
  comes back to 60 shown a second.
- Plugins are called Apps (Blue: "rename Plugins in Pyr to Apps", "rename it everywhere even the
  github", "and webpage"): in Pyr, on pyr.gg, in Claude's connector (`app_guide`, `check_app` and
  `send_app`; the names before still work) and in the repository (`apps/`). What other programs go by
  stays: the folders on people's PCs, the signed list's words, the protocol's and the database's, and
  the kit's crate, `pyr-plugin`, which the Keeper builds with. `plugins/` keeps a page that points to
  `apps/`, for the links in Pyr 0.16.22 and before. A test reads every piece of text in the code for
  the old word.
- `tests/isolation.rs` fails as it did (see 0.16.22), typing alone letting some frames through; the
  rest of the tests pass.
- Released Dec 22 (`pyr-lab\pyr-rel-01623.sh`), from d2cab47. Tests in release mode 563, all passed
  (the engine 189, the app 180, the server 116, pyr-proto 70, its programs' 8), and the release's own
  guild server for VPSes run as a program. New to a release, and part of every one from now on:
  `scripts/check-fast-video.sh` (its second mark had a line's end in it, which grep can't find, so it
  refused good programs too: put right) and old Pyrs with new ones, the released programs themselves
  (`pyr-lab\pyr-old-new.sh`, Blue: "they should still work, even if they aren't 100% up to date"):
  0.14.0, 0.15.1, 0.16.0, 0.16.4, 0.16.12, 0.16.18 and 0.16.22, each sharing to this one, watching it,
  and with each version's own server, 29 pairings, all at 60 pictures a second with voice and chat
  (0.16.22's own share 25: it's one without the fast code). Those pairings seemed to stop for 3.6
  seconds now and then: it was WSL's clock, stepped forward every 35.8 seconds to catch up with
  Windows', and what says how it went (`old-new-judge.py`) knows it now. Packed and checked (233
  checks, all good). Blue, shown its notes: "Ship it". Published by him the same night; what pyr.gg
  serves is what was built, by its SHA-256.

0.16.22 (Dec 22): drawing on someone's screen share, once they allow it; the AFK key. Blue: "Allow
people to draw on someone's screen in Pyr. I want a couple different options: 1) I want 3
different thicknesses of lines and 5 different awesome colors to choose from. get this shipped
soon." Then: "Make it so that someone has to allow someone to write on their screen", and "make it
so everyone has to give permission in a given session to use the ability to write on the screen".
And: "afk key. Feature to bind a key to flag you as AFK so others have an indicator you walked
away, when you come back, pressing any key or mouseclick would take you out of AFK. add this to
Pyr".
- Drawing (ARCHITECTURE.md has how it works): watching a share, the pencil by its full screen
  button asks its sharer, who gets a card (Allow, Not now; a minute) and, on Windows with Pyr
  behind something, a Windows notice. A yes is for that person and that call, whichever share it
  is: nobody's let draw for good, there's no "allow everyone", and either of them out of the call
  ends it. The server keeps to it (`Voice::draw_ok`): it passes on nothing from anyone else, and
  every Pyr looks again before it shows a line. Asked, and told no: not again for 20 seconds, nor
  at all after two noes in the call. Taken back (the sharer's picture's pencil, or right-click the
  share button: who can draw, a click takes it back), what they drew goes from everyone's screen
  at once. "Let people watching ask to draw on it" in the share window turns asking off.
- Colors Flare, Sunbeam, Volt, Ice and Nova (red, yellow, green, blue, purple, each with a thin
  dark edge, so it reads on a dark game and a white page); thicknesses 0.45, 1 and 2 hundredths of
  the picture's height. Lines land on the same spot at every size; everything thins away six
  seconds after the last bit of drawing (45 seconds at the most), so nothing piles up.
- On Windows the lines show on the sharer's own screen (`video/ink_overlay.rs`), over what's
  shared, clicks passing through, and out of the capture, so the viewers don't see them twice. On
  Linux they show on the share's picture in Pyr, not on the desktop.
- The AFK key (Settings, Voice & Video, by the mute shortcut): AFK by your name, a clock on your
  picture, your tile in a call darkened with AFK on it; ended by the next key or click anywhere on
  the PC. Not by moving the mouse, and not by Win+L, the PC locked on the way out. An older server
  shows it as idle. Two short sounds of Pyr's own (three steps down, up again), which a skin can't
  change: the Library's checks on pyr.gg don't know their names.
- Two keys on one thing are said, as before: the AFK key can't be the push-to-talk key, the mute
  shortcut or Copy, Paste and the like, and a soundboard key it takes over is said.
- `call.rs` is touched for the drawings alone (what a share says of itself, and sealing and opening
  a drawing under a key of its own, `track::DRAW`); nothing of the voice call changed.
- Tested end to end with a real server and headless Pyrs (`crates/engine/tests/draw.rs`,
  `tests/afk_key.rs`): nothing drawn without a yes, a Pyr that sends it all the same refused, a yes
  to one isn't one to another, taken back it's gone from everyone's, back in the call they ask
  again, nothing from someone muted by a moderator or blocked; AFK said and ended for everyone,
  from another of your PCs too. The take-back's part fails on the code before it (58d883d: the one
  drawing still saw their own line).
- Live, with two real Pyrs on two X displays (`pyr-lab\pyr-draw-live.sh`): asked, allowed, drawn on
  a tile and full screen, taken back from the menu, asking turned off; the AFK key set in
  Settings, pressed, ended by a click outside Pyr. On Windows itself (Blue's OK, a small window of
  its own: `crates/engine/examples/ink_overlay.rs`): the lines on the right spot, under a window
  put over it, along with the window as it moved, gone by themselves, and never in the share. Not
  tried: the Windows notice for a request, a PC really locked with Win+L, and the AFK key on
  Hyprland (as the mute shortcut, Pyr hears it there only with an X program in front, or its own
  window).
- One old test fails on Blue's PC, and did before any of this (9459742 too):
  `tests/isolation.rs`, `isolation_loads_its_model_and_typing_alone_sends_nothing` (496 frames of
  typing let through where it wants none). It's the voice call's, which is locked, so nothing was
  changed; earlier releases didn't run it (they run the engine's own tests and the idle ones).
- Released Dec 22 as 0.16.20 was (`pyr-lab\pyr-rel-01622.sh`, WSL's Ubuntu on Blue's PC), from
  4ca00c7. The guild server changes (the drawings and who may draw, AFK), so the one for VPSes is
  built again (static, x86_64 and aarch64; the directory, keeper and props go up as 0.16.4 built
  them). Tests in release mode 527, all passed (the app 173, the engine 161, the server 116,
  pyr-proto 70, the engine's idle tests 3, its drawing and AFK ones 1 each, the vendored clipboard
  2; the app's one ignored test as before); and the release's own guild server for VPSes, run as a
  program with the release's engine (`pyr-lab\vps_server_draw.rs`, put in for its build alone):
  nothing drawn unasked, a line let through once allowed and gone from everyone's when taken back,
  AFK and back. Built, packed and checked (`check-01622.py`, made from check-01621.py by
  `make-check-01622.py`: 177 checks, all good; among them the voice call's own files as 0.16.21 had
  them and `call.rs` changed by the drawings' lines alone). Then the release's own Linux program and
  guild server, live (two Pyrs on two X displays): Not now and the pencil ready to ask again, asked
  again, allowed, drawn, taken back and gone from both, asking switched off and the pencil gone, AFK
  by the key and back at a press. Blue, shown its notes: "Ship it". On Blue's PC in
  `Downloads\pyr-release-0.16.22`, all 54 files read back by their SHA-256.
- Next (Blue's picks, Dec 22, shown both): the AFK key through Hyprland, as push to talk goes, and
  the drawings on a Linux sharer's own desktop.

0.16.21 (Dec 11): Pyr on Hyprland no longer "not responding" while it's out of sight; Message from
a call's tile. Blue, of Prog on Omarchy (0.16.19), with a picture of Hyprland's "Application Not
Responding: An application (1) Pyr - pyr is not responding. Terminate / Wait": "Prog's Pyr seems
to freeze up on Omarchy. Please fix." Then: "it says this but he's talking to me while sharing
this. lol", "so obviously it's working, so why this error, and is there anyway to get rid of this
error." And, the same day: "he wants to be able to left click on the screen and message me. right
now it works in when he left clicks on my name. But he wants to be able to click on the big blue
screen and be able to message either by right or left clicking."
- Why "not responding": eframe 0.33.3 (glow) swaps with vsync (`SwapInterval::Wait(1)`) and never
  calls winit's `pre_present_notify`. On Wayland, Mesa's eglSwapBuffers then waits, on its own
  queue, for the previous frame's callback, and a compositor sends none to a window it doesn't
  show: Hyprland, to one on another workspace (its `renderunfocused` rule exists for this). So
  Pyr's window thread stopped in EGL at its next frame and answered none of Hyprland's pings, and
  Hyprland offered to close it; the call, the screen share and the network run in threads of their
  own, so they went on. Shown again, it drew at once: it was never stuck for good.
- The fix: `vendor/eframe`, eframe 0.33.3 with eframe 0.37's Wayland pacing put back into it
  (egui#5136, #8326; `vendor/eframe/PYR.md`), patched in from the root `Cargo.toml`. On Wayland
  only: the swap doesn't wait (`DontWait`); `pre_present_notify` before each swap, so winit holds
  `RedrawRequested` back until the compositor asks for a frame; the event loop sleeps (no `Poll`)
  until the next repaint or deadline; and a window whose redraw is 250 ms overdue has the app run
  without painting (`run_ui_and_paint(.., present: false)`: textures still uploaded or freed, the
  viewport's commands still carried out, nothing drawn or swapped). So out of sight Pyr carries on:
  the unread count in its title (and the join and leave sounds, from the same `update`; not heard
  here, the test desktop has no sound). X11 and Windows as before. Both renderers (glow and
  wgpu). The voice call untouched (locked): nothing in it changed.
- Message from a call's tile: right-click someone's tile and Message is first, as in the member
  list's menu (someone I can message: not me, a server with messages that's connected, not a
  bot). Left-click, Blue's choice: someone's big tile opens their profile card by the click, with
  Message on it, as clicking their name does, and the next click closes it; a small tile still
  becomes the big one; a screen share as before (`stage.rs`, `UiState::profile_card_at`).
- Tried on a headless sway (wlroots, tiling as Hyprland does; Hyprland itself can't run in WSL: no
  KMS), with a pyr-server and Blue's and Prog's Pyrs on two workspaces (`pyr-lab\wl-click.sh`).
  0.16.20 out of sight: its window thread in poll under libEGL (`wl_display_dispatch_queue`), and
  its title didn't change when Prog posted. 0.16.21: waiting for events (epoll), its title "• Pyr"
  when Prog posted and "(1) Pyr" for a message from him in the middle of a call; shown again, drawn
  at once with the new messages marked. The same with wgpu (lavapipe); on X11 (Xvfb) it starts and
  draws as before. The tiles clicked on Prog's test Pyr: a small tile became the big one, the big
  one opened Blue's card by the click (to the click's left near the window's right edge) and closed
  at the next click, Message on the card and first in the right-click menu opened the conversation
  with Blue. `pyr-lab\hidden-check.sh` does the out-of-sight part with no clicks (Prog's Pyr joins
  while Blue's isn't shown): 0.16.20's waits in EGL, 0.16.21's doesn't; the release runs it on its
  own Linux program beside 0.16.20's. Not tried: Hyprland itself, Prog's PC.
- Released Dec 11 as 0.16.20 was (`pyr-lab\pyr-rel-01621.sh`, WSL's Ubuntu on Blue's PC), from
  4f3674b. Only the app changes, so the guild server for VPSes is 0.16.20's, carried from its upload
  byte for byte (the directory, keeper and props as 0.16.4 built them), as 0.16.19 carried
  0.16.15's: publishing leaves pyr.gg's guild server running and nobody drops (install-site.sh
  restarts it only for a different program). Tests in release mode 510, all passed (the app 169,
  the engine 153, the server 116, pyr-proto 67, the engine's idle tests 3, the vendored clipboard
  2; the app's one ignored test, the casino table's sound levels, ignored in 0.16.20 too). Out of
  sight on the release's own Linux program (`hidden-check.sh`, beside 0.16.20's from its .tar.gz):
  0.16.20's window thread in poll (syscall 7) under libEGL in all five samples, 0.16.21's waiting
  for events (epoll_pwait, 281) in all five, neither using any CPU. Built, packed and checked
  (`check-01621.py`, made from check-01620.py by `make-check-01621.py`: 147 checks, all good; among
  them eframe's two new traces in both programs, the patch to `vendor/eframe` and the lock file
  taking it, the vendored copy differing from crates.io's in its four changed files alone, glow's
  vsync left on except on Wayland, the out-of-sight logs, and the guild server for VPSes 0.16.20's
  byte for byte). Blue, shown its notes: "ok ship it". On Blue's PC in
  `Downloads\pyr-release-0.16.21`, all 54 files read back by their SHA-256.

0.16.20 (Dec 11): your status from the tray icon's menu, and Invisible. Blue, on 0.16.19, with a
picture of the tray icon's menu (Open Pyr, Mute, Deafen, Leave voice, Check for updates, Quit Pyr):
"Allow me to set my status in the task bar, to Idle, Do Not Disturb, or Invisible."
- The tray icon's menu (`tray.rs`, Windows only, as the icon is): Online, Idle, Do Not Disturb and
  Invisible under Open Pyr, a dot by the one you're on (`CheckMenuRadioItem`); Online is the way
  back. It's the same status as the window's (your picture and name at the bottom left), and both
  set it through one switch, `Engine::set_status` (`idle::Status`): Idle by hand, Do Not Disturb
  and Invisible set together and saved together, so no status in between is ever told.
- Invisible is new, like Discord's: everyone sees you as offline, and you can still do everything
  (`Settings::invisible`, kept). A server that has it (`INVISIBLE_FEATURE`, "invisible") hears it
  in a connection's login (`Login::invisible`), so you're not shown online even while Pyr
  connects, then by `SetInvisible` when it changes (`idle::check`, as `SetDnd`): said first when
  you go invisible and last when you come back, so nobody sees a green dot in between (from Do Not
  Disturb to Invisible: the red dot, then offline). The server keeps it per connection, as Do Not
  Disturb (any of your Pyrs saying so hides you); what others are shown of you (`Shown`: online,
  idle, Do Not Disturb, all off while you're invisible) is worked out before and after each change
  (`change_conn`, `register`, `unregister_locked`), and `MemberUpserted` goes out only when it
  changed. Invisible people aren't counted among those online (`online_people`). The handshake and
  sealed keys still go by the real connection (`is_online`): an invisible person can start one and
  be answered.
- The window's status menu has Invisible too, saying what it does ("You look offline, but can still
  do everything") or which servers still run an older Pyr and show you online ("Not on <server>
  yet: it runs an older Pyr"); your picture's dot is a grey ring while you're invisible, and your
  profile card says Invisible ("Everyone else sees you as offline").
- Tested (`crates/engine/tests/idle.rs`, `invisible_shows_as_offline_to_everyone`: a real server,
  two Pyrs, everything Bob sees of Alice recorded as it changes, every 100 µs): Do Not Disturb to
  Invisible, the red dot then offline and nothing else; her Pyr started again, Invisible
  remembered, and never seen online while it connected; Invisible to Do Not Disturb, offline then
  the red dot; Online as before. The idle tests 3, the server's own 116, all pass. The A/B, the
  login's flag taken out (Invisible said only after Ready): the test fails, Bob seeing her offline,
  online, offline as her Pyr connected; with it, offline all along.
- Against 0.13.28's own server (its VPS program, from `pyr_0.13.28_amd64.deb` on Blue's PC, run in
  WSL; `pyr-lab\old_server_invisible.rs`, scratch): a Pyr invisible before it ever connected is let
  in (the login's flag unknown to it, and left alone), Bob sees her online there, as the status menu
  says, her Do Not Disturb shows and goes, and her connection never dropped (Pyr asks a server
  without the feature nothing about Invisible).
- Released Dec 11 as 0.16.19 was (`pyr-lab\pyr-rel-01620.sh`, WSL's Ubuntu on Blue's PC), but for
  the guild server: Invisible changes it, so the guild server for VPSes is built again, as for
  0.16.15 (static, x86_64 and aarch64, together with the directory, keeper and props as
  `scripts/build-vps-server.sh` builds them; only pyr-server taken, the others going up as 0.16.4
  built them, byte for byte). Since 0.16.15 the server's code changed for Invisible alone (ab.rs's
  change is its notes; the lock file's new packages are the app's sound and clipboard on Linux).
  Tests in release mode 510, all passed (the app 169, the engine 153, the server 116, pyr-proto 67,
  the engine's idle tests 3, the vendored clipboard 2); and the release's own guild server for
  VPSes, run as a program as on a VPS, with the release's engine (`pyr-lab\vps_server_invisible.rs`,
  put in for its build alone): Bob saw Alice offline once she went invisible, never online while
  her Pyr connected again, offline then the red dot from Invisible to Do Not Disturb, and online
  with Online, her connection never dropping. Built, packed and checked (`check-01620.py`, made
  from check-01619.py by `make-check-01620.py`: 135 checks, all good; among them the tray menu's
  four items in pyr.exe, as Win32 takes them, UTF-16, and none in the Linux program; Invisible's
  words in both programs; and the new guild server for both kinds of VPS offering `invisible` in
  its features, between `dnd` and `files-25mb`, and reading eight fields of a login, where 0.16.15's
  lists no such feature and reads seven). The first run's check looked for "set_invisible" as text
  in the server and stopped: a request's name the server only reads is compiled as numbers (0.16.15's
  server hasn't "set_dnd" as text either), so that was the check's mistake, not the server's. On Blue's
  PC in `Downloads\pyr-release-0.16.20`, all 54 files read back by their SHA-256. publish.cmd puts it
  up, and pyr.gg's guild server with it, 0.16.15 to 0.16.20 (install-site.sh: everyone in it drops
  for a few seconds and reconnects; its database kept beside it first). Not tried on Windows itself:
  the tray menu wasn't opened there.

0.16.19 (Dec 9 and 10): your first words in a call go out whole; voice isolation takes your
ordinary speech as yours in a room with some noise; Linux lists the sound server's microphones and
speakers by name; push to talk on Hyprland outside Pyr's window. Blue, Dec 9: "So the mic doesn't
pick up my voice sometimes, this usually happens initially the louder I talk and the more I talk
it seems to get better, but I don't want my voice blocked out like it does sometimes. Fix the
voice so it picks up every word of mine." Then Dec 10, still on 0.16.18 (0.16.19's version waited
on his word for the voice lock): "make the voice changes necessary for my mic to work every time,
right now it cuts off at the beginning of the conversation."
- Dec 9 and 10, the cloud session: 10166ee (Linux's device names), 104ef0d (Hyprland's push to
  talk), 7088837 (with headphones, the echo canceller stops taking their voices to come back once
  Pyr hears none of them), f10b908 (`ISO_SURE_DB` 3 -> 6 dB). Their measurements are in their
  commits.
- Dec 10, on Blue's PC (the work moved there from the cloud that evening, HANDOFF.md): the call's
  start. `onset_eval` counts from the second minute unless told (`--from 0`), so a call's start was
  never in its numbers; with it, on the cloud's dense track (`dense.py`: 12 phrases a second apart
  from the call's first second, EARS p001), only the first phrase was cut, and badly: at -40 dBFS
  its first 210 ms and a quarter of its loud moments, every phrase after it nothing. DeepFilterNet
  is cold at a call's start: with a quiet microphone, before the automatic gain has brought it up,
  its speech-to-noise stays at its floor (-15 dB) through the first words, speech waited for it to
  pass 3 dB (`ISO_START_LSNR`), and its own sound was near silence (40 dB under what went in) even
  after. The cloud's isowarm (Dec 9, not shipped) let RNNoise stand in while it's cold, and was
  held back because isolation then learned your level sooner and higher and, with a TV on, turned
  more of your quiet syllables down. Now (`capture.rs`: `COLD_WARM_LSNR` 10 dB, `COLD_START_PROB`
  0.8 two 10 ms frames running, `cold_line`, `COLD_MAX_MS` 15 s, `warm_speech_until`): till
  DeepFilterNet has once heard a voice 10 dB over the noise, in a call's first 15 s, speech may
  start on RNNoise alone when it's that sure, and RNNoise's cleaning goes out in DeepFilterNet's
  place (as late as its own); never while the speakers' sound could be in the microphone. Your
  level, the dips and the test for a voice across the room go by speech as it started before
  (`warm_speech_until`), so they learn as they did. `PYR_AB=coldstart`: as before.
- Measured back to back, one build, `PYR_AB=coldstart` flipped (old -> new), the first phrase of
  the dense track: -40 dBFS start lost 210 -> 20 ms, its loud moments lost 25 -> 16% (the
  track's: 5.5 -> 4.9%, 90% of starts under 180 -> 60 ms); -45: 210 -> 40 ms, 26 -> 19% (the
  track's 6.4 -> 6.0%, 180 -> 150 ms); -33: 40 -> 10 ms (3.8 -> 3.7%). The whole conversation (86
  phrases, from the start): -40 6.0 -> 5.9% (90% under 90 -> 70 ms); -25 and a fan the same; the
  others out of speakers in your pauses, and a TV 10 dB under you, 4.6 -> 4.7% and 11.5 -> 11.6%
  (three phrases a point more each, minutes in: how much the echo canceller and the automatic gain
  lift your speech, `speech_lift_db`, is learned a few frames sooner at the start); what goes out
  while you're quiet the same (none, or the TV's 128 of 208 s both ways). Coughs where each phrase
  starts: the same (3 of 86 opened the microphone before `COLD_MAX_MS`: none now, as before).
  Identical: headphones and speakers with the others talking all along (5 scenes), `tv_eval` at
  -35 (the scene isowarm lost), `mag_eval`, six of `start_eval`'s scenes (speakers 5 and 10 dB
  down, rooms, a fan, headphones and speakers with you talking); `aec_eval` but its last scene's
  echo through, -91 -> -90 dB; `iso_ref_eval` (four scenes over long talking: louder moments, a
  speaker, you quieter, a voice across the room). The engine's unit tests: 144 pass (three
  tests that set speech going by hand set `warm_speech_until` too).
- Not mended: the first phrase with headphones while the others are talking from the call's
  start (230 ms lost at -25 dBFS, 420 at -40): the echo canceller turns you down till Pyr's
  detector is sure nothing comes back (7088837 shortened that, not to nothing). Remembering what a
  call found (headphones: no echo) for the next would mend it, but it changes the echo canceller:
  it waits for Pyr's own echo test on a real PC.
- Released Dec 10 as 0.16.18 was, with 0.16.15's guild server (nothing of it changed): the first
  built on Blue's PC, in WSL's Ubuntu (`pyr-lab\pyr-rel-01619.sh`, as the cloud's go-01619.sh).
  Tests in release mode 507, all passed (the app 169, the engine 153, the server 116, pyr-proto
  67, the vendored clipboard 2), this release's, 0.16.17's and 0.16.18's among them. Built, packed
  and checked (`check-01619.py`, made from the cloud's check-01616.py by `make-check-01619.py`:
  118 checks, all good; among them the cold start's switch as both programs compiled it, the
  source built holding the three voice fixes' commits and nothing uncommitted, the sound server's
  devices and Hyprland's Lua push to talk in the Linux program alone, 0.16.18's Test output in
  both, the props feed's programs as 0.16.4 built them). Its first run made a release without the
  props feed's maker (the packing's `set -e` does nothing in a subshell on the left of `||`), and
  the check stopped it there. On Blue's PC in `Downloads\pyr-release-0.16.19`, all 54 files read
  back by their SHA-256. publish.cmd puts it up. Not tried on Windows itself.

0.16.18 (Dec 9): Test input and Test output, a beep when Output volume is let go of; pasting and
dropping files on Wayland. Blue: "there should be either an input and output test button in pyr
audio", then "or like when you drop the output volume bar you hear a slight beep you know where its
at". Settings, Voice & Video, under the devices: Test input and output. The mic test (Let's check)
is Test input; Test output beside it plays a tune made here (sfx.rs `output_test`: two notes on the
left, the same on the right, a chord on both; each part at `TEST_DB`, -20 dBFS while it sounds, as
loud as speech comes through) on the output device at the output volume. In a call (or while the mic
test runs) it goes through that sound's mixer, as a soundboard sound tried out does (in what the
echo canceller hears, so not out to the others; played as nobody's, so no tile lights); else on the
notification sounds' stream (`Sfx::play_test`). Its parts (Left, Right, Both) are lit beside the
button from when it really starts (`sfx::test_play`: opening the speakers takes a moment), and
speakers that don't open for it, or stop taking sound, are said. Deafened in a call, the button's
off and says why. Letting go of Output volume (a drag, a click, a double-click to 100%, an arrow
key) beeps at the new volume (`volume_beep`, 150 ms, the same level), after the volume's set. No
voice files touched. And Prog, on Omarchy: "I have trouble both pasting an image in here and drag
dropping in Pyr". On Wayland, Ctrl+V's keys were asked of X (`paste_keys_down`), which sees none of
a Wayland window's keys, and egui keeps a paste's press to itself: a paste is now also known by V
let go of without its press seen (`chat::paste_swallowed`; once a press either way,
`pasted_by_keys`). arboard reads and writes the Wayland clipboard (`wayland-data-control`:
wlr-data-control, Hyprland, Sway, KDE; X where a desktop has none). winit 0.30 takes no file drops
on Wayland, and a compositor sends drags to a program's first data device (Hyprland to that one
alone), which is egui's Wayland clipboard's: `vendor/smithay-clipboard` (crates.io's 0.7.3 with
`src/dnd.rs`, patched in) takes a drag of files (`text/uri-list`) as a copy (never a move), reads
the list when dropped and queues it; the app puts it into its window's input
(`images::wayland_drops`, eframe's raw input hook), where a drop is taken as on X11 and Windows.
CLAUDE.md says to keep the copy at egui-winit's version.
- Heard live with no network (`rebuild/tools/release-0.16.18/e2e`: `out.sh up`, `ui.sh` clicking,
  `out.sh rec` recording what Pyr plays into a PulseAudio of its own, `hear.py` measuring it):
  0.16.17 and this build back to back on the same page (Let's check, then Test input and Test output
  beside it). Test output out of a call: left alone at -20.00 dBFS (the right silent), the right
  alone 0.81 s later, then both, -20.00 each. Output volume dragged to 50% and let go: one beep at
  -26.02 dBFS (-6.02, as 50% is), none while dragged; back at 100%: -20.00. In a call: the same tune
  through the call's own stream (one stream playing before and during it; out of a call it opens its
  own), -20.2 dBFS. Deafened: the button off, saying why. Filmed, its parts lit Left, Right, Both
  0.8 s apart from when the sound started. On the test screen with software drawing (two cores),
  Settings' Voice & Video page draws all the time (0.16.17's too: its voice meter looks move), and
  starved the speakers' stream now and then: Test output then said it couldn't play.
- Wayland tried on a headless sway with XWayland beside it, as Omarchy has
  (`rebuild/tools/release-0.16.18/wayland`: `wl.sh`, vdrag a drag source of its own, wl-copy, wtype,
  vinput): Pyr natively on Wayland (xdg_shell). 0.16.17: a picture copied, Ctrl+V in the message box
  did nothing; a photo dragged over it showed nothing, and the drag was refused. This build: the
  picture pasted (pasted-image.png), the drop sheet showed while the photo was over the window and
  it was taken on the drop (the source told text/uri-list was taken, as a copy, and finished), a
  drag taken back out left nothing; words pasted as words with no picture; the message sent with
  both pictures; Copy picture put image/png on the Wayland clipboard (read back with wl-paste: the
  same pixels) and pasted back into Pyr. On X11 (xclip): Ctrl+V held, one picture (the keys'); a
  quick tap the keys missed, one picture (the let go's). Not tried on a real Hyprland or KDE, and on
  GNOME (no data control) a picture is still read through X.
- Released Dec 9 as 0.16.17 was, with 0.16.15's guild server (nothing of it changed): tests in
  release mode 502, all passed (the app 169, the engine 148, pyr-proto 67, the server 116, the
  vendored clipboard 2), this release's among them. Built, packed and checked (`check-01618.py`: 126
  checks, all good, once its own check of lib.rs was given the lines as committed; among them the
  programs' new words, the Wayland parts in the Linux program alone, the lock file since 0.16.17
  (wl-clipboard-rs and what it takes added, smithay-clipboard from vendor/, nothing else; the voice
  call's libraries as they were) and no voice file changed since). The release's own Linux program
  tried once more on the headless sway: a picture pasted, a photo dropped. On Blue's PC in
  `Downloads\pyr-release-0.16.18`, all 54 files read back by their SHA-256. publish.cmd puts it up.
  Not tried on Windows itself. (`rebuild/tools/release-0.16.18`.)

0.16.17 (Dec 9): a conversation shorter than the window sits at its bottom. Blue, with a picture of
his conversation with Sir Alpha: "why is there a big space in my an Sir Alpha's conversation on the
bottom." It was the room left below a conversation shorter than the window: Pyr laid messages out
from the top, so what didn't fill the window left the rest empty under the newest message (Discord
stacks them from the bottom). In d533221: chat.rs's `bottom_fit` (tested: a short conversation at
the bottom, staying there as messages come; grown past the window, from its newest messages; room
again when the window's made taller) and `ChatScroll::room`, the room kept above a short one and
laid out with it next time (a pass that would lay it out differently is drawn again before
anything shows, as a misplaced one was). Every conversation: direct messages, groups, channels and
the chat beside a call. No voice files touched.
- Tried live with no network (`rebuild/tools/release-0.16.17/e2e`: `dm.sh up`, then `ui.sh`
  clicking): a server, "Brethren of Blood", Blue's Pyr and Marcus's on test screens; a direct
  message between them (three of Blue's, two of Marcus's). 0.16.16's Pyr and this one back to back
  on the same conversation, the same window, nothing else touched: 0.16.16's left 407 pixels empty
  between the newest message and the box you write in; this one's 43 (the typing line's room and the
  end's), the room above the conversation's start. Filmed at 30 frames a second: a message from
  Marcus coming in (the conversation moved up by it in one frame, nothing between); sixteen of
  Blue's sent one by one until it was longer than the window (its newest line on the same row in
  every one of 1,200 frames, and the start went off the top); scrolled up, a message coming kept the
  view where it was (scrolled down, it was there); #General, short, kept at its bottom as the window
  went from 960 to 640 tall and back.
- Released Dec 9 as 0.16.16 was, with 0.16.15's guild server (nothing of it changed): tests in
  release mode 499, all passed (the app 169, the engine 147, pyr-proto 67, the server 116),
  bottom_fit's two among them. Built (Windows's from nothing, its build folder gone: older copies of
  the dependencies' builds in target/release/deps let go to make room), packed and checked
  (`check-01617.py`: 101 checks, all good; that chat.rs lays a conversation out by bottom_fit, and
  that the source built is the one committed, among them). On Blue's PC in
  `Downloads\pyr-release-0.16.17`, all 54 files read back by their SHA-256. publish.cmd puts it
  up. Not tried on Windows itself. (`rebuild/tools/release-0.16.17`.)

0.16.16 (Dec 7): the camera can be set to Off. Blue: "under video settings it has Default, I want
to be able to select off. So my camera is off by default." His pick: it stays off. In 7491648:
Settings, Voice & Video's camera list has Off under Default; with it, no camera comes on in any call
(the camera button, Video call, Join with video and a call coming back all leave it off) until a
camera is chosen there. No voice files touched.
- Released Dec 7 as 0.16.15 was, without the guild server (nothing of it changed): tests in release
  mode 498, all passed; built, packed and checked (`check-01616.py`: 98 checks, all good, after
  its notes check was made to compare as make-release.sh is given them, without the file's last
  newline: the release's notes were right). The machine restarted under the first build; the
  tests had passed (`go-01616-resume.sh` went on from the builds). On Blue's PC in
  `Downloads\pyr-release-0.16.16`, all 54 files read back by their SHA-256. publish.cmd puts it
  up. (`rebuild/tools/release-0.16.16`.)

0.16.15 (Dec 3): the audit log. Blue: "create an audit log like Discord has for Pyr,
allow me to set permissions so Tribunus or Officers can see audit log". In f57972e (its commit
says what's kept, for how long, and who may see it). Built as the release builds it
(`rebuild/tools/release-0.16.15/check-build.sh`). Tried live with no network
(`rebuild/tools/release-0.16.15/e2e`: `audit.sh up`, then `ui.sh` clicking): a server, "Brethren
of Blood", its owner's Pyr and a member's (Marcus), both the release builds. The owner's Server
settings, Audit log: nothing done yet. A role made, named Officers, its colour chosen and View
audit log ticked; Marcus given it; Troll (offline) kicked; #raid-plans made. Marcus before the
role: his server menu opened nothing. With it: Server settings with the Audit log tab alone, five
entries newest first ("Blue changed the role Officers": Name: new role → Officers, Color: #99aab5 →
#f1c40f, Permissions: none → View audit log; "Blue changed the roles of Marcus": Given: Officers;
"Blue kicked Troll"; "Blue created the channel raid-plans": Kind: text), and Channel created
picked in the filter: #raid-plans alone. The role taken away: his menu opened nothing again, and
the owner's log had "Blue changed the roles of Marcus: Taken away: Officers" first.
- Released Dec 3, as 0.16.14 was but for the guild server: the audit log is kept by the server
  (`Request::AuditLog` is new), so the guild server for VPSes is built again (static, x86_64 and
  aarch64, together with the directory, keeper and props as `scripts/build-vps-server.sh` builds
  them, so Cargo picks the dependencies' features as it did for 0.16.4's; only pyr-server is
  taken), before what carries it: the .deb, the home folder's .tar.gz, the Windows installer and
  the release's upload, each checked by SHA-256 against that build (7z reads the installer). The
  directory, keeper and props go up as 0.16.4's builds, byte for byte: their code is 0.16.4's but
  for pyr-proto's control.rs, which only gained (the audit log's types, request and answer, and the
  permission), and of which they use SKIN_KIND and SourceFile only, as 0.16.4 had them. Tests in
  release mode: 496, all passed (the app 167, the engine 146, pyr-proto 67, the server 116), the
  audit log's among them. The change-over as publishing makes it on pyr.gg (`migrate.sh`): a
  community set up and run by 0.16.4's own VPS server, with members, then 0.16.15's VPS server on
  its `--data`: SQLite's integrity check ok before and after, all 31 of 0.16.4's tables there with
  their rows, audit_log made with its three indexes, no error. Then live on it
  (`e2e/migrated.sh`): Blue's Pyr (the release's Linux build) joining by the owner link 0.16.4
  made; its Audit log: "Nothing's been done yet"; Troll kicked; "Blue kicked Troll" in it (in
  pyr.db as member_kick). Packed and checked (`check-01615.py`: 102 checks, all good). On Blue's
  PC in `Downloads\pyr-release-0.16.15`, all 54 files read back by their SHA-256. publish.cmd
  updates pyr.gg's guild server too (install-site.sh keeps its database as it was beside it and
  the program before as pyr-server.previous; everyone in it drops for a few seconds and
  reconnects). Not tried: the aarch64 server running (no ARM here: checked as a static ARM
  program with the audit log in it), and the update on pyr.gg's VPS itself. The machine
  restarted once during the tests' build; the run began again (`go-01615.sh`), nothing lost.
  (`rebuild/tools/release-0.16.15`.)

0.16.12 (Nov 29), 0.16.11 on Blue's PC. Blue: "btw, very occasionally I can still here myself
echo on Mag's/Chimbita's end on Pyr.", then "I still hear an echo occasionally, it seems to happen
at the beginning, then the echo goes away." Built in, on for everyone (his say since 0.16.11:
fixes come built in); `PYR_AB=startecho` puts back 0.16.11's way. The notes: "On speakers, the
first second or two of a call could send the others' own voices back to them, before echo
cancellation had learned the room. It holds them back from the first word now."
- What let it through: until AEC3's own filter can be used (its delay found, or the filter seen
  to converge: about the first second of the others talking), what's left of the echo is taken
  to be what's played times `default_gain` squared, and Pyr's tuning has had `default_gain` 0.1
  since 0.11.0 (WebRTC's is 1): the echo taken to be 20 dB weaker than what's played. Speakers
  coming back 10 dB down or louder got through for half a second to a second and a half
  (`examples/start_eval.rs`: a moment's quiet, then the others out of speakers while you're
  quiet; WebRTC's own settings let none through). And AEC3's transparent mode (its model taking
  it that there's no echo when its filter hasn't converged after a couple of seconds of sound)
  could switch on in that time and let it through for a second or two more, the last of it at
  11.5 s with Pyr's noise suppression on.
- The fix, `startecho`: `ep_strength.initial_gain` 1.0, WebRTC's own gain, until the canceller's
  filter can first be used; and Pyr's own echo detector (`mic_echo`, the GCC-PHAT look that finds
  the speakers in the microphone even while you talk) tells the canceller what it knows
  (`AudioProcessing::set_echo_present`, `MicEcho::present`): while the speakers are found in the
  microphone, transparent mode is held off; once there's been no sign of them in half a second
  of plenty played (two looks), or what comes back is too faint to hear, the initial gain isn't
  taken (0.16.11's 0.1 then). AEC3's copy (`vendor/sonora-aec3`, its `PYR.md`): the setting and
  the call, in `config.rs`, `residual_echo_estimator.rs`, `aec_state.rs`, `echo_remover.rs` and
  `block_processor.rs`; sonora's copy passes the call through. Unset and uncalled, as before.
- Measured back to back in one build, as it ships against `PYR_AB=startecho` (`start_eval`, the
  seconds the others' voices went out over -45 dBFS in the call's first 2 s, and over -60): voice
  isolation, speakers 10 dB down 0.5 -> 0 (-60: 1.0 -> 0), a room ringing 0.4 s 0.5 -> 0, 5 dB
  down 1.0 -> 0 (1.5 -> 1.0), as loud as they play 1.0 -> 0.5, a fan 21 dB under the voice 1.5
  -> 0, push to talk 0.5 -> 0, the others starting 10 s in 1.0 -> 0; Pyr's strong noise
  suppression 1.5 -> 1.0 (the first 10 s: 3.0 -> 2.5; 5 dB down 6.0 -> 5.5), standard 1.5 ->
  1.0, none 1.5 -> 1.0; 18 dB down: none either way. With headphones (nothing coming back) and
  you talking over them from the start: what of you goes out the same within 0.3 dB but for its
  first half second, 1.5 dB down (before the detector has looked twice); leaky headphones (30,
  40, 50 dB down) the same, once 1.8 dB down at 4.5 s. (A first try without the detector's word
  took 3 to 6 dB off you for the first 2 s and again at 4.5 s with headphones: why it's there.)
- 0.16.11's own A/B scenes, the same way: `onset_eval`'s eleven line for line as before, but your
  loud moments lost 10.6% -> 11.2% (a fan and the others in your pauses, speakers) and 5.4% ->
  5.5% (headphones, the others all along); `mag_eval` (Mag's room), their voices heard 21 -> 19
  of 196 s, loud 17 -> 15; `tv_eval`, `iso_ref_eval` the same; `aec_eval` (thirteen scenes, three
  noise settings) your talking turned down in one more 200 ms stretch of 244 in the scenes with
  the others talking (headphones 0 -> 1, speakers 4 -> 5 and 5 -> 6; the call's first second),
  what comes back within a dB either way.
- Tests: AEC3's copy 183 (its own 174, Pyr's 9: the initial gain until the filter can be used,
  unless the caller says there's no echo); the echo detector's word (headphones: "none" within
  2 s, never "there"; speakers 18 and 30 dB down: "there" within 2 s and never "none"); the
  canceller's tuning, with the initial gain. The lab's only, like 0.16.11's: not tried with real
  microphones, speakers and rooms (Blue's, Mag's).
Built, packed and checked (122 checks, all good: among them the notes; in the source, the start's
fix on unless `PYR_AB=startecho`, both parts; both programs with the switch's name (the Linux
build keeps no copy of it: the compiler compares it as numbers, "startech" where it's read, so the
check looks for that), 0.16.11's two fixes and the canceller's line in the log; the VPS's
programs 0.16.4's byte for byte), and the Windows installer's pyr.exe the checked one, byte for
byte (7z). The disk ran out making the installer the first time (22:44); made again once there was
room (`resume-01612.sh`). Tests in release mode with the release settings (each run with
`PYR_BUG_SERVER=off`): engine 146, app 164. (`rebuild/tools/release-0.16.12`; the A/B's scripts
and lines in `rebuild/tools/release-0.16.12` too.) Not tried: the release itself on a PC; the fix
with real microphones, speakers and rooms, in anyone's call.

0.16.11 (Nov 29), 0.16.10 on Blue's PC a few hours. Blue, shown the commands that turned the
held-back fixes on: "I don't want to do work for you, you work for me. Does the new version of
Pyr have the fix or not? if it doesn't have the fix built in, fix it." So both are everyone's,
on with nothing set: the microphone's (`isonoise`, 0.16.9: he had tried it on his PC, "ok it's
picking up my voice nicely now") and the echo's while both ends talk (`bothtalk`, 0.16.10: tried
in the lab only; his say stands in for the echo test's half on a real PC, and that it's the
lab's word alone was said to him). The notes: "Two fixes. On speakers, when two people talked at
the same time, one could hear their own voice coming back through the other's microphone. And
voice isolation in a room with a fan's or a PC's noise could miss your voice unless you were
close to your microphone."
- The code is 0.16.10's with the two switches turned round (`capture.rs`: `tune_aec3`,
  `near_dips_db`): they're A/B parts now, `PYR_AB=isonoise` and `PYR_AB=bothtalk` putting back
  the way before (`pyr_proto::ab::old`'s list); `PYR_FIX` holds back `pcgate` alone, and naming
  the two there does no harm (Blue's PC may have it set from 0.16.10's commands).
- Back to back in one build, as it ships against `PYR_AB=isonoise,bothtalk` (`onset_eval`). The
  earlier A/Bs' scenes come out line for line as they did, the new way as the fix's side and the
  way before as unset: the others out of speakers all along in a dry room and a ringing one,
  coughing with Pyr's own noise suppression, nobody else talking, headphones, and the labs whole
  (`mag_eval`: the others heard in 18 -> 21 of 196 s, no better there, as 0.16.10 found;
  `tv_eval`, `iso_ref_eval`: the same either way; `aec_eval`). A fan 20, 15 and 12 dB under your
  voice: your loud moments lost 24.9% -> 8.0%, 38.8% -> 10.3%, 25.0% -> 12.0%, the meter still
  for 1 -> 0, 16 -> 0, 4 -> 0 of 31 phrases; the fan 15 dB under and the others in your pauses,
  in headphones 38.8% -> 10.4%, out of speakers 38.8% -> 10.6% (0.16.9's figures). Both at once,
  which neither A/B had against nothing at all: a fan 21 dB under you and the others out of
  speakers all along in a ringing room, their voices under your talking -28 -> -31 dB, loud in
  4.9 -> 1.1 of 130 s of it, your loud moments lost 36.6% -> 17.6%, the meter still 2 -> 0.
- What 0.16.10 said of the echo fix stands, for everyone now: nothing for a room as loud as the
  talker; a little worse for a few seconds after the room or the volume changes; aside (AEC3 as
  published) while the clocks of microphone and speakers run apart, where the echo is worst;
  and 0.16.9's of the microphone fix: a TV turned on in the middle of a call goes out as you
  (in a fan's noise too now). Should either do worse in real calls, the way back is a version
  with its part named in `ab::old` by default, or `PYR_AB` on that PC.
- For next time: a fix its user has to type commands to turn on isn't a fix to him. Held back,
  say first that it does nothing until turned on, and ask whether it goes on for everyone;
  don't hand over commands to run on every PC.
Built, packed and checked (115 checks, all good: among them the notes; in the source, each fix on
unless `PYR_AB` names it and nothing but `pcgate` held back still; the echo canceller tuned for
both ends talking with nothing set, in the tests; both programs with the two parts' names and
0.16.10's line in the log; the VPS's programs 0.16.4's byte for byte, their code unchanged but
for doc comments in `ab.rs`), and the Windows installer's pyr.exe the checked one, byte for byte
(7z). Tests in release mode with the release settings (each run with `PYR_BUG_SERVER=off`):
engine 145, app 164. (`rebuild/tools/release-0.16.11`; the A/B's script and lines in
`rebuild/tools/echo-both-talk`.) Not tried: the release itself on a PC; the echo fix with real
microphones, speakers and rooms, in anyone's call.

0.16.10 (Nov 29), 0.16.9 on Blue's PC; Blue: "fix it in Pyr yourself." (the echo while both
talk). The fix is held back, `PYR_FIX=bothtalk`, off unless named, for the echo test on real PCs
(his and Mag's). The notes: "Two fixes are in this version, being tried first: nothing changes
until they're turned on for everyone. On speakers, when two people talked at the same time, one
could hear their own voice coming back through the other's microphone. And voice isolation in a
room with a fan's or a PC's noise could miss your voice unless you were close to your
microphone."
- "It's echoing if we speak near the same time", then "the echo is back mainly when Mag/Chimbita
  speaks or coughs, I can hear myself when speaking" (everyone on speakers). What's left of the
  others' voices under your own is what the echo canceller's filter leaves: the rest of the
  canceller only takes out what's as loud as your voice (0.12.0, so your voice isn't turned
  down), and no noise suppression takes one voice out from under another. Found with
  `examples/onset_eval.rs` (the others out of speakers all along, your phrases over them; the
  scene sent twice, their voices upside down the second time, so half of what the two differ by
  is theirs) and with AEC3 by itself (`rebuild/tools/echo-both-talk`): under your talking the
  filter took 6 dB off their echo in a dry room, against 15 while you're quiet. AEC3 keeps a
  fast, coarse filter beside the refined one whose output goes on, and compares the two a block
  (4 ms) at a time: where the coarse one's error is the smaller in a band, the refined one is
  let adapt fast there; when it's a tenth smaller over all, the coarse one's output goes on
  instead. While you talk the coarse one's error is often the smaller only because it's fast
  enough to take some of your own voice out, so the refined filter kept unlearning the room and
  one block in six went out through the coarse one, less of you in it and more of them. And the
  filter's 52 ms is the direct sound and the first reflections; a room rings on for hundreds.
- The fix needed AEC3 itself changed, so its code is a copy in the source now
  (`vendor/sonora-aec3`, sonora-aec3 0.2.0 as published in its own commit, then Pyr's addition:
  `PYR.md` there). Two settings, unset unless the fix is on: `filter.comparison` (the two filters
  compared over the last ten blocks; while the microphone holds twice the echo estimate or more,
  the coarse one's error has to be half the refined one's for a band to be let go or for its
  own output to go on; with only echo at the microphone AEC3's own comparisons, so a room that
  changes is followed as before) and `filter.clock_drift_length_blocks` (while AEC3 finds the
  microphone's and the speakers' clocks running apart, and for five minutes after, its own 13
  blocks and comparisons: the first A/B had the fix letting the others through in 25 of 61 s of
  your pauses with the clocks 100 parts in a million apart, against 3 without it). With them the
  fix sets filters of 25 blocks, 100 ms (`tune_aec3_both_talk`). Unset, the copy's sound is the
  published crate's byte for byte (twelve five-minute scenes through both, by the filter alone;
  through the whole pipeline, fourteen of `onset_eval`'s scenes line for line as before the
  copy); eight tests with the addition, the crate's own
  174 passing as before; with every check the code has turned on (a debug build) the fix ran
  through a room and through clocks 100 apart.
- Measured back to back, without -> with (`onset_eval`; their voices under your talking against
  yours, the seconds of your 130 s of talking they were loud in what went out, your own loud
  moments lost). Voice isolation: a dry room, the speakers 18 dB down at the microphone, -31 ->
  -36 dB, 5.7 -> 0.8 s, 12.0% -> 11.5%; a room ringing 0.4 s, its tail 6 dB under the direct
  sound, 10 dB down, -26 -> -28 dB, 13.7 -> 7.8 s, 28.7% -> 21.7% (another talker: -27 -> -29,
  6.3 -> 3.5 s; you 10 dB quieter: -26 -> -27, 8.3 -> 6.0 s; with a fan 21 dB under you and
  `isonoise`: -27 -> -31, 5.0 -> 1.1 s). Pyr's own noise suppression, which lets what's left of
  them out in your pauses too: the dry room -31 -> -36 dB, 5.6 -> 1.0 s; the ringing one -24 ->
  -28 dB, 21.2 -> 8.2 s, and something went out in 26 -> 2 of 61 s of your pauses; coughing
  there instead of talking, their voices under the coughs 10.7 -> 7.6 of 19.5 s and between
  them in 85 -> 5 of 153 s. Music out of the speakers instead of voices: the dry room -22 -> -27
  dB, 25.1 -> 11.2 s; the ringing one -23 -> -25 dB, 7.2 -> 4.4 s (Pyr's own noise suppression:
  -21 -> -23 dB, 19.6 -> 15.0 s).
- Where it does nothing for the echo: a room as loud as you or louder (its tail as loud as the
  direct sound: -25 -> -26 dB, 12.4 -> 13.0 s; the speakers 5 dB down: -26 dB either way, 9.8 ->
  11.2 s; as loud as they play: 6.7 -> 8.5 s): more of your own voice goes out (lost 41.7% ->
  29.0%, 50.1% -> 38.4%, 57.9% -> 54.4%) and their echo with it. Where it's worse: a whole new
  room every 20 s (-24 -> -21 dB, 17.5 -> 23.0 s: a longer filter takes longer to learn one),
  the speakers 6 dB up and back every 20 s (-25 -> -24 dB, 14.8 -> 17.8 s); and the lab's Mag
  room (`mag_eval`: a TV across the room, voice isolation, the others out of speakers while
  you're quiet), their voices heard in 18 -> 21 of 196 s: no better there, where what lets them
  out is the TV's talk holding the microphone open (0.15.1), not both ends talking, and a
  longer filter is a little longer learning the room when they first speak. Where it stands
  aside: the clocks apart, 20, 50 and 100 parts in a million (under you -24, -25, -21 dB either
  way, loud 16.1 -> 19.1, 21.1 -> 22.8, 20.4 -> 20.6 s). The same with it as without: nothing
  reaching the microphone, headphones, nobody else talking, the others only in your pauses,
  `tv_eval`, `iso_ref_eval`. `aec_eval` (thirteen scenes, three noise settings): your talking
  turned down in as many 200 ms stretches or fewer in 37 of the 39 (out of speakers: others
  talking 5 -> 4, 5 -> 5, 5 -> 5 of 244; music 13 -> 12, 19 -> 17, 18 -> 17; music with the
  clocks apart, which AEC3 didn't find in a minute and a half of music, 22 -> 8, 28 -> 19, 26 ->
  17; a game on 6 -> 5, 12 -> 7, 14 -> 12), one more in 2 (leaky headphones, music: 0 -> 1, 1 ->
  2); what comes back while you're quiet within 2 dB either way (once 5 dB less; headphones the
  same). Its own figure for the echo under your talking (how alike what went out and the echo
  are, 200 ms at a time: a figure that sits near its floor, -22 to -30 dB in every scene) is 2
  to 3 dB up in nine of the scenes, seven of them with music; `onset_eval`'s, which counts their
  sound itself, has the music scenes 2 to 5 dB down (above).
- Not mended, and where the echo is worst: a microphone and speakers on two clocks (a USB
  microphone, the PC's speakers). As published, AEC3's filter takes 2 to 4 dB off the echo with
  the clocks 100 parts in a million apart and 5 to 7 at 20 (9 to 15 on one clock), and takes
  15 s and more to relearn a room; with Pyr's own noise suppression and the clocks 20 apart
  something went out in 45 of 61 s of your pauses, the fix or no fix. What would mend it is
  handing the canceller what's played at the microphone's own pace (resampled by how far the
  two run apart): next, if the logs show such PCs. For that, each minute the speakers played
  ten seconds or more, Pyr writes the canceller's own figures in its log ("the echo canceller,
  this last minute": erl, erle, its delay, and how far what's played runs ahead of the
  microphone, which creeps when the clocks run apart: 1.2 ms a minute is 20 parts in a million).
- The lab's TV (`tvroom/tv_far.wav`) is made of the same talk as the lab's other voices: both
  from their starts are the same words 5 ms apart, and the canceller took the TV for the
  speakers' own echo (its delay went there, the real echo out of its filter's reach).
  `onset_eval` starts the TV 47 s in when the others talk too; `mag_eval` always had them apart.
  Tools: `onset_eval`'s `--room`, `--coughs`, `--plain`, `--strong`, `--moves`, `--steps`,
  `--drift`, and the second run that tells their voices in what went out.
Built, packed and checked (111 checks, all good: among them the notes, both programs carrying the
fix's switch and the log's line, and 0.16.9's too, and 0.16.9's released Pyr without this one's
(the control, from its .deb); the copy of sonora-aec3 the published crate's file for file but for
the five with Pyr's addition, its `Cargo.toml` the published one, the lock file changed since
0.16.9 only by the version and the two lines that said where the crate came from; the VPS's
programs 0.16.4's byte for byte, the server with no echo canceller in it (`cargo tree`), their
code unchanged but for the doc comment in `ab.rs`), and the Windows installer's pyr.exe the
checked one, byte for byte (7z). Tests in release mode with the release settings (each run with
`PYR_BUG_SERVER=off`): engine 145 (1 new), app 164; the copy's own 182 apart (above).
(`rebuild/tools/release-0.16.10`.) Not tried: the release itself on a PC; the fix with real
microphones, speakers and rooms (Blue's and his friends' to try, `PYR_FIX=bothtalk`: it works in
the Pyr whose microphone hears its own speakers, so the echo of your voice stops when the others
turn it on, and theirs when you do).

0.16.9 (Nov 28), 0.16.8 on Blue's PC; Blue: "build it now", to try the fix (it's held back,
`PYR_FIX=isonoise`, off unless named). The notes: "Voice isolation in a room with a fan's or a
PC's noise: it could miss your voice unless you were close to your microphone. The fix is in this
version, being tried first: nothing changes until it's turned on for everyone." It brings pyr.gg's
settings v8 too (Nov 27, for Hearthbound's server: install-site.sh sets them up over v7).
- "Pyr is not always picking up my voice, I have to be really close to my mic, please fix this.
  My mic isn't registering when I speak half the time." Found with `examples/onset_eval.rs`
  (phrases with pauses, voice isolation, a fan's noise under them): voice isolation tells your
  voice from one across the room by its dips between syllables (25 dB, `NEAR_DIPS_DB`), and a
  near voice's dips stop at the room's noise: with a fan or a PC's fans 15 dB under your voice,
  yours sounds far. Then a phrase starts as yours only within 3 dB of your usual level, your
  softer phrases are heard as a voice across the room, and your level creeps up while one is:
  with the fan 15 dB under you, 39% of your loud moments didn't go out and the meter stayed
  still for 16 of 31 phrases (Strong noise suppression instead: 7%; 0.13.28's isolation: 9%).
  The fix (`capture.rs`, `NEAR_NOISE_MARGIN_DB`, `Noise`, `Quiet`): the dips asked for are what a
  near voice at your level can show over the room's steady noise less 6 dB (12 to 25: a quiet
  room asks 25 as before), the noise heard between speech with nothing played; only where it's
  often quiet between speech (a fifth of the last 30 s), since a TV 10 dB under you talking on
  in a fan's noise dips as deep as you there and went out as you. Measured, back to back,
  before -> with it: the fan 20, 15 and 12 dB under your voice, loud moments lost 24.9% -> 8.0%,
  38.8% -> 10.3%, 25.0% -> 12.0% (another speaker: 37.0% -> 6.5%, 48.7% -> 19.5%, 48.2% ->
  20.1%), the meter still for 1 -> 0, 16 -> 0, 4 -> 0 of 31 phrases (7 -> 0, 18 -> 2, 20 -> 2 of
  26); with the others talking in your pauses, in headphones 38.8% -> 10.4%, out of speakers
  38.8% -> 10.6% (the first try lost most of it there: after echo cancellation the noise moves a
  few dB while others talk, even in headphones, so it's taken from the microphone's own sound).
  The same with it as without: a quiet room, a TV on from the start 10 and 15 dB under you with
  a fan's noise or without, the others out of speakers in a quiet room, `tv_eval`, `tv_drift` (6,
  10 and 15 dB under), `mag_eval`, `iso_ref_eval`, `aec_eval`. On the way out: speech 3 dB under
  your level always learned from while a TV is heard (it let a TV 6 dB under you lower your level:
  `tv_drift` 762 -> 896 of 1,129 s). Tools: onset_eval's `DUMP` has the dips asked for, the
  noise, and the TV test's inside.
- Not mended (0.16.8 too), found on the way: a TV turned on in the middle of a call, once your
  level is known, goes out as you: 10 dB under you from the second minute, 39 of 61 s of your
  pauses (on from the start: 6). Its loudest moments are as loud as your usual level, so it's
  taken as you at each of them and held on, and never heard as a voice across the room (whose
  test reads the level after the automatic gain, 6 dB lifted, against yours before it). It fits
  Mag's "when he goes and reselects the input and output it seems to fix it" (Nov 24): choosing
  the microphone again starts isolation afresh, with the TV on from the start. In a fan's noise
  0.16.8 kept such a TV out only because your level was learned there late and too high (0 of
  61 s, and 27% of your loud moments lost); with the fix it goes out as in a quiet room (39 s,
  12% lost). Tried, not kept: speech counted as yours for the TV test only by its own sound, and
  while a TV is heard, as loud as you only louder than its loudest (`tv_drift`'s TV 6 dB under
  you 762 -> 309, but in a fan's noise your softer phrases were heard as a TV: lost 6.5% ->
  30%); with the TV test by the microphone's own level too, the TV turned on mid-call 39 -> 6 s,
  but in a quiet room your own softer speech was heard as a TV now and then (lost 3.8% -> 11%).
  It needs the TV test to hold for longer than a soft stretch of yours; next, if Blue wants it.
  (Scenes: `tvroom/tv_late120.wav`, 120 s of silence then `tv_far.wav`, at -36.25 dBFS over the
  whole file so the TV is at -35.)
Built, packed and checked (103 checks, all good: among them the notes, both programs carrying the
fix's switch and 0.16.8's released Pyr not (the control, from its .deb), pyr.gg's settings v8
going up as the source has them, the VPS's programs 0.16.4's byte for byte, their code unchanged
but for a doc comment in `ab.rs`), and the Windows installer's pyr.exe the checked one, byte for
byte (7z). Tests in release mode with the release settings (each run with `PYR_BUG_SERVER=off`):
engine 144 (1 new), app 164. (`rebuild/tools/release-0.16.9`.) Not tried: the release itself on a
PC; the fix with a real microphone in a real room (Blue's to try, `PYR_FIX=isonoise`).
Blue, trying it (everyone in his calls on speakers): "it's echoing if we speak near the same time"
(his own voice back: through the others' microphones, which the fix on his PC doesn't touch), then
"it's not echoing anymore. after applying the fix". Checked that the fix sends no more of the
others' voices back from a noisy room, back to back: `aec_eval`'s speakers scenes with a steady
noise 20 and 15 dB under your talking (`NOISE`), what came back under your talking -29/-27 dB either
way, while you're quiet -85/-84 dB with it (-85/-86 without), your talking turned down 1/2 of 244
(1/3); `onset_eval` with the others talking all along out of speakers 18 dB down and a fan 15 dB
under you: nothing went out while you were quiet either way (0 of 61 s; the fix on 99% of the
time), your loud moments lost 26.4% -> 12.0%.

0.16.8 (Nov 26), 0.16.7 on Blue's PC:
- "make the sunrise ringtone the default ringtone on Pyr": calls with no ringtone chosen ring with
  Sunrise (one of the ten ringtones every Pyr has, 0.13.2) instead of Pyr's own ring. No choice is
  still saved as none (`ringtone: null`), so everyone who never chose one hears Sunrise, and what
  the default is stays Pyr's to change (`ring::DEFAULT_RING`). Pyr's own ring is a choice of its
  own now (`Ringtone::pyr_ring`, saved as `{"name": "Pyr ring"}`; a Pyr before 0.16.8 reads that
  as a file ringtone with no file, and rings with its own ring, as it would have). In the menus
  (Settings, Notifications, Change...; and right-click someone, Ringtone) Sunrise comes first,
  "(default)", and Pyr ring after the ten. A built-in ringtone is decoded the moment it's needed
  (`ring::built_in_now`), so a call's first ring is its own ringtone (until now a chosen
  ringtone's first ring was Pyr's while it got ready). Checked: tests (the default, Pyr ring
  chosen and kept, settings saved by 0.16.7 ringing with Sunrise, Sunrise's sound decoding: 4.02
  s); a real call on the test screen (the bot's new `--call`: Mara calls Riley in a direct
  message), what Riley's Pyr played recorded through a PulseAudio of the test's own, 0.16.7's
  released Pyr and this build back to back with the same account and settings: 0.16.7 rang with
  Pyr's ring (two short tones every 2 s; against Sunrise 0.117), 0.16.8 with Sunrise (4 s every
  5 s; against Sunrise's own samples 1.000). That test found a hang first: the ringtones' cache
  locked twice in one statement in `play_ringtone`, so the ringer waited on itself (no sound, and
  anything else wanting the cache would have waited with it); fixed before the release was built.
  Seen on the test screen: Settings says Sunrise for an account that chose nothing; Pyr ring
  chosen is saved and shown, Sunrise (default) chosen is saved as none; the per-person menu has
  Same as everyone (Sunrise) first. (`rebuild/tools/release-0.16.8`: ring-ab.sh,
  ring-compare.py, ui.sh.)
Built, packed and checked (98 checks, all good: among them the notes, both programs marking the
default ringtone and 0.16.7's released Pyr not (the control), 0.16.7's home folder download whole
as before, the VPS's programs 0.16.4's byte for byte, their code unchanged). The release check's
line for pyr.exe looks for what writes "Pyr was ended by" (the signals' names, the exit hook:
Linux's alone), not the text itself, which the bug reports' code reads for on every system and
which pyr.exe has since this release (0.16.7's pyr.exe was built before that fix). Tests in
release mode with the release settings (each run with `PYR_BUG_SERVER=off`): engine 143 (1 new),
app 164. On Blue's PC (`Downloads\pyr-release-0.16.8`): 54 files, the sizes compared, 51 read
back byte for byte (all but the three installers, which publish.ps1 checks against latest2.json's
SHA-256 before it uploads anything).

0.16.7 (Nov 25), 0.16.6 on Blue's PC:
- "make it so when Prog updates his Pyr on Omarchy it does it fast and automatically like windows
  does it. Make it super easy to update." Pyr's Linux updater knew only the .deb (apt through
  pkexec, with the password), and Omarchy (Arch) has no apt: Prognostic's Pyr couldn't update
  itself at all. Now Pyr can live in your home folder (`home_install.rs`):
  `~/.local/share/pyr/app/<version>/`, `current` naming the one in use. An update there is the
  release's new `linux` download (a .tar.gz of a version's folder, signed in latest2.json beside
  the others; Pyrs before 0.16.7 read past the field): checked against its SHA-256, unpacked beside
  the others (folders and plain files only, nothing outside its folder, a size cap), `current`
  switched in one rename, the apps menu's entry (pyr:// and ingle:// links), the icon and
  `~/.local/bin/pyr` put right, and the new one opened, back in the call; the version before stays,
  older ones go. No password: nothing outside the home folder. `update::how`: the Debian package
  (dpkg's record of it) updates through apt as before; Pyr in the home folder, or a Pyr put on a
  PC without the Debian package any other way, updates into the home folder. The first time, one
  line: `curl -fsSL https://pyr.gg/install.sh | sh` (installer/site/install.sh: as yourself, never
  with sudo; the download checked against the checksum beside it; missing libraries named with the
  pacman, dnf, zypper or apt line for them; a version that can't start taken back out; asks
  before closing a Pyr that's open). The release: installer/linux/build-tar.sh, make-release.sh
  (`--linux`, install.sh and the checksum), publish.ps1 (the name that never changes), the website's
  Linux steps and FAQ, README. Checked: unit tests (6 new); install.sh as an ordinary user against
  a local server with the real download, 26 checks (the first time, again, an upgrade, one that
  can't start put back, a broken download, a missing library, root refused); the update's last
  step with the real Pyr in a window (`PYR_DEV_UPDATING=handoff`), from the home folder to the
  version `current` names, and from a PC-wide copy with no Debian package to the home folder's;
  install.sh with Pyr open (n leaves it, y closes it and opens the new one). Not tried here: Pyr
  downloading and installing a signed `linux` release itself (only a release signed with the
  release key would do, and test files never are): its pieces are tested; the first is 0.16.7 to
  0.16.8. Prognostic's 0.16.6 can't move itself: he runs the line once.
- "while Prog is connected to Pyropoly, his Pyr loses connection however Pyropoly keeps working.
  something is bugging out making him leave the call on Omarchy" / "Pyr is silently crashing for
  him". No log from his PC yet. Found reading what Pyr does on Linux all the time: push to talk and
  the shortcut keys read the keys (two threads, 200 times a second) with device_query, which (1)
  has Xlib's `XQueryKeymap` write into an array that's already gone (`[0; 32].as_mut_ptr()`:
  undefined, an optimized build may keep anything there), and (2) is Xlib, which ends the whole
  program when its connection to the X server breaks: XWayland going away under a Wayland desktop.
  (2) reproduced with the new `examples/x11_keys.rs`, the X server killed and started again under
  each reader: device_query's was ended by Xlib (exit code 1, "X connection to :91 broken" on
  stderr only, which nobody sees), the new one said it lost the server, carried on and read the
  keys from the next one. Now `hotkey::x11keys` (x11rb: no Xlib, the keymap in memory of its own;
  connected again every 3 s), the paste check too; `pyr` no longer needs libX11 at all. And
  `last_words.rs` (Linux): a signal (SEGV, BUS, ILL, FPE, ABRT), or `exit` called from a thread
  other than the window's, writes "Pyr was ended by …" and the thread's name (for `exit` a
  backtrace) into pyr.log, and the next start reports it as a crash (`bugs::last_run_trouble`).
  Whether (1), (2) or something else ended Prognostic's isn't known: his pyr.log, `coredumpctl
  info pyr` and the kernel's log would say (Blue has the three commands for him).
Built, packed and checked (95 checks, all good: among them the home folder download whole and its
Pyr the .deb's byte for byte, install.sh as in the source and plain sh, the notes, the Linux program
reading the keys without Xlib and with its last words; the VPS's programs 0.16.4's again, their code
unchanged but for the release file's new field, which 0.16.4's reader passes over). Tests in release
mode with the release settings (each test program run with `PYR_BUG_SERVER=off`): app 164, engine
142 (3 new), proto 66. pyr.exe was built before the crash fix, which is Linux's code only: nothing in
it differs in what it does on Windows. On Blue's PC (`Downloads\pyr-release-0.16.7`): 54 files, the
sizes compared, 51 read back byte for byte (all but the three installers); publish.ps1 checks those
three against latest2.json's SHA-256 before it uploads anything.
- (Pyropoly 0.2.12, the same day, a Library-only update: a player's box finds their piece, and a
  storm no longer darkens the night nor the haze covers the board; see its PLAN.md.)

0.16.6 (Nov 24), 0.16.5 live:
- "Chimbita/Maggpul aka Mag's mic allows his mother's TV to bleed through the mic, but when he
  goes and reselects the input and output it seems to fix it, please look into this and solve
  this mic issue. I don't want to hear TV's playing through the mic, also I don't want my Star
  Trek on my end to bleed through the mic". Voice isolation learned your level from any speech
  within 6 dB of it, a TV's louder syllables too. Over a call where you mostly listen they came
  to outnumber your own speech in what was learned, and your level crept down toward the TV's;
  the TV went out more and more, and once it was within a few dB of your level it wasn't heard as
  a voice across the room any more and went out most of the time. Choosing the microphone again
  started it all afresh. Now, while a voice across the room has been heard in the last minute,
  only speech 6 dB louder than its loudest (as the microphone hears it), or that sounds near, is
  learned from (`FAR_LEARN_DB`; `PYR_AB=tvlearn`: as before). Measured A/B in one build, one
  switch flipped (`examples/tv_drift.rs`, new: a twenty-minute call, you talking 30 s and then
  10 s every five minutes, a TV through a room all along; `tools/make-tv-room.py` makes TVs of
  any length now): the TV 10 dB under you went out 524 -> 82 of 1,129 s while you were quiet (4
  s a minute all along; before, from the eighth minute on, 22 to 48 s a minute, your level down
  4 dB), 6 dB under 905 -> 762, 15 dB under 61 -> 61; your talking turned down 10 dB or more 30
  -> 31 of 247, 38 -> 39, 28 -> 28. A TV of fifteen minutes of other talk 15 and 20 dB under, the
  PC's own sound out of speakers, `tv_eval`'s six minutes, `iso_ref_eval`, `mag_eval`,
  `aec_eval`: the same either way. The cost, `onset_eval` (phrases with pauses, the TV on all
  along) with the TV 10 dB under: it went out 42 -> 6 of 61 s of the pauses (another voice: 58
  -> 5 of 87), and the softer phrases, as quiet as its louder words, now wait as they're meant
  to while a TV is heard (0.16.2's rule, which the creeping level had undone): phrases never sent
  0 -> 3 of 31 (0 -> 6 of 26), loud moments lost 14% -> 33% (16% -> 36%); with the TV 15 dB
  under, the TV 5 -> 2 of 61 s, phrases never sent 1 -> 1, loud moments lost 16% -> 23%; a quiet
  room the same. Tried and not kept: the TV's level against yours before the automatic gain
  (it's compared after it, and the gain moves 3 to 6 dB): the same everywhere, a little worse
  with the TV 15 dB under; new speech starting as yours only within 1 dB of your level while a TV
  is heard: more of a TV 6 dB under kept out (791 -> 623 s) but more of your phrases lost; and
  down to 6 dB under your level when 7 dB over the TV's loudest: a phrase or two back, but the TV
  out 82 -> 296 s. Not changed: what the echo canceller does.
- His Star Trek: Pyr hands the echo canceller what the PC plays (WASAPI process loopback,
  Windows 11) only with voice isolation; with Strong, the default, it doesn't hear it at all.
  `tv_drift`'s `pc` (the PC's sound out of speakers into the microphone, 16 dB down): with voice
  isolation none of it went out in twenty minutes; with Strong, 995 of 1,129 s. Settings says so
  now under Voice isolation, and the README. Handing it to the canceller with the other modes too
  would change what the canceller does for everyone: that waits for the echo test (ground rules).
- (Pyropoly 0.2.11, the same night, a Library-only update: the districts' glyphs on the deal
  table, the deal's Total that could land on the other side's first line, and the offers'
  buttons cut off under a deed's card; see its PLAN.md.)
Built, packed and checked (71 checks, all good: among them both Pyrs with this release's
changes in them, the TV part and Settings' new line; 0.16.5's YouTube previews still in; the VPS's
programs 0.16.4's again, byte for byte, their code unchanged since). Tests in release mode with
the release settings, each test program run with `PYR_BUG_SERVER=off`: app 158, engine 139 (the
new `a_tv_heard_lately_doesn_t_teach_isolation_your_level` among them). On Blue's PC as
`Downloads\pyr-release-0.16.6` (51 files: every size compared, the 48 small ones read back and
compared; the installers checked by publish.ps1 itself against latest2.json). Not tried: a real
call with a TV in the room.

0.16.5 (Nov 22), 0.16.4 built and on Blue's PC:
- "I want to see a youtube preview when someone links youtube." (A picture of his Pyr 0.16.4: a
  YouTube link in Brethren of Blood's #General Chat, a plain link.) Like Discord's: under a
  message with a YouTube link (youtube.com's watch, shorts, live and embed pages, www., m. and
  music. too, and youtu.be; three a message, each video once) a card: "YouTube", the channel (its
  page opens), the title (one line, "…" when long; the link opens, a time in it kept) and the
  picture (the 16:9 band of YouTube's hqdefault) with a play button (the link opens).
  `crates/app/src/youtube.rs`: title and channel from YouTube's oEmbed address (no key), the
  picture from i.ytimg.com; only YouTube's own addresses, three videos at a time, each once, only
  for messages on the screen; the card is its size from the start, its title in before its
  picture. oEmbed's 404 (or 400): a small "This video isn't available" card. 401 or 403 (a video
  that mayn't be shown on other sites, or a private one): its picture says which: a card with the
  picture and "Watch on YouTube", or gone. Nothing to show otherwise (no network, YouTube down):
  no card, asked again two minutes later. Only links chat shows as links get one: not
  `<like this>` (Discord's "no preview"), not in code. Settings → Appearance → Links → "Show
  previews of YouTube links" (on; `Settings::youtube_previews`). `PYR_YOUTUBE` points it at a
  stand-in for tests (`tools/release-0.16.5/fake_youtube.py`, `pipe-yt.sh`). Tried on the X11
  test screen against the stand-in: every state (the title before a slow picture, gone, private,
  no-embed, unreachable and asked again, a long title and channel, narrow and wide), the setting,
  and what each click opens (a stand-in browser wrote it down). Not tried against the real
  YouTube from here.
Built, packed and checked (65 checks, all good). The VPS's programs weren't built again: their
code is 0.16.4's (the check: no change in their crates since fb762c0, the lock file's changes
only the version), so 0.16.4's builds go up again, byte for byte (`pyr-server --version` says
0.16.4). Tests in release mode with the release settings (the debug build folder went for room):
app 158 (the five YouTube ones among them), engine 63 (settings, audio, the casino, bug reports,
push to talk, the Wayland capture); server, proto, poker and the props feed unchanged since
0.16.4's run. On Blue's PC as `Downloads\pyr-release-0.16.5` (51 files, once his PC was back:
every size compared, 49 read back and compared, the two installers checked by publish.ps1
itself against latest2.json; he ran `publish.cmd` as they landed).

0.16.4 (Nov 20), 0.16.3 built and on Blue's PC, not yet published (0.16.4 has it all):
- "make Pyropoly work in Omarchy/linux" and "make Torch and Conquer work in Omarchy/linux." Blue
  chose "Both: Wine now, rebuild later". On Linux the Library's programs made only for Windows
  (Torch & Conquer, Pyropoly, Chimbrowser) install and open through Wine when it's installed
  (`plugins::wine`: a Wine folder of Pyr's own in its plugins folder, readied once with wineboot,
  `WINEDLLOVERRIDES=mscoree=;mshtml=`, `WINEDEBUG=-all`; `PYR_WINE` for another wine); without it
  the Library card says it's Windows only here and how to install Wine (`sudo pacman -S wine` on
  Arch and Omarchy, and the others' commands). Tried with a stand-in for wine on the X11 test
  screen, with the Library's real signed list and Torch & Conquer 0.5.1's files: Install, "Plays
  through Wine", opening it; the plugin tests. Real Wine crashed in this workspace (its
  wineserver), so not tried with real Wine. The native builds come later (Pyropoly first, 0.2.5).
- "Prognostic is sharing his screen on Omarchy/linux and when I click watch stream it doesn't
  work." On Wayland the sharer's Pyr took the screen the X11 way, which there sees only X11
  programs' windows: nothing to watch. Now (`video::wl_capture`) each monitor through
  wlr-screencopy (Hyprland, Sway, river and the like), listed as monitors ("wl:<name>"); KDE and
  GNOME still the X11 way (their screen cast portal isn't done). Tried on a headless Sway: the
  frame the same as grim's; a bot sharing wl:HEADLESS-1 and another watching decoded it right
  (1280x720), where sharing X11's screen there showed nothing in 15 s. Not tried on a real
  Hyprland.
Built, packed and checked (50 checks, all good; the Wayland capture's first check looked for its
thread's name, too short to stay in an optimised program as text: it looks for the protocol's
name and its message now, and that pyr.exe has neither); every test (app 153 and window 9, server
114, props feed 56, proto 65, poker 188, engine audio, casino, bug reports, push to talk and the
Wayland capture 58, a bug report end to end). On Blue's PC as `Downloads\pyr-release-0.16.4`
(51 files, read back and compared; `publish.cmd` there). Not tried: real Wine, a real Hyprland.

0.16.3 (Nov 20), 0.16.2 being live:
- "Prop bets is frozen again, after the update. it's just frozen on this screen, buttons do not
  work" (a picture: Pyr 0.16.2, Prop Bets' page drawn, a black strip along its bottom and right as
  wide as a window frame). His pyr.log: it froze within seconds every time it opened, just after
  Pyr took its frame off again (it put it back as it showed itself: "a program put its frame or
  taskbar button back", once), never "not responding", no frame errors (0.3.1 didn't say the
  "outdated" ones). The likeliest reading, not confirmed on Windows: the window's inside grew when
  its frame came off, and egui went on drawing at the size it had with its frame; the graphics
  card calls such frames outdated and egui skips them until the size changes again, which never
  happens inside Pyr. Pyr Prop Bets 0.3.2: after three frames in a row couldn't be shown, a
  second or more apart in all, it changes its window's size by a pixel and back (at most every
  5 s, never minimized) and says why on its errors (every kind, at most every 10 s; Pyr keeps
  them in pyr.log). Pyr: the first time a program's window is put in its place, and the first
  five times its frame comes off again, its size is changed and changed back (Windows only).
  Tried: `PROP_BETS_TRY_UNSHOWN` on a test screen (1100x780 -> 1100x781 -> 1100x780 in X's own
  events, drawing on: `release-0.16.3/after-nudge.png`). Not tried on Windows; Blue was asked to
  resize Pyr while it's frozen, to tell (no answer yet).
- The control room's Access page (a picture: "Take out" by "Someone", and "Something went wrong:
  there's nobody by that id here"): someone let in who had since left the server (a member's
  record goes when they leave or are removed). Taken out now all the same; the list says
  "Someone who's left the server" (their name and "no longer on the server" when a ban kept it);
  letting someone in still needs them here. In the control room's test.
- "change the by line in Pyr Prop bets to by Firelit Games instead of Maanix", then "remove that
  credit too": the Library listing's author is Firelit Games, and its description no longer says
  the odds are "as in Maanix's PlayProps" (the code's own notes still say where the market maker
  came from).
- "The push to talk keys don't really work on my friends version of linux, Omarchy. please get
  the push to talk buttons working." Omarchy is Hyprland (Wayland): push to talk read keys the X11
  way, which there sees keys only while an X11 program has them. Now on Wayland (`hotkey::wayland`):
  the desktop's global shortcut "Push to talk (Pyr)" (the XDG GlobalShortcuts portal, ashpd on the
  engine's runtime), down and up with Activated and Deactivated; KDE and GNOME ask for its key (Pyr
  suggests yours); on Hyprland Pyr binds your key to it itself while push to talk's on (`hyprctl
  keyword bindnip ,<key>,global,<its name>`, falling back to bindni and bindn), again when Hyprland
  reads its config again, moved with the key, taken away when it's off or Pyr closes. In Pyr's own
  window the key works anyway (the app says each frame). And on X11, "Mouse button 4 (back)" and
  "5 (forward)" were the wheel (device_query's 4 and 5 on Linux); now X11's 8 and 9 through
  XInput 2. Tried against stand-ins for the portal (answering as Hyprland's does) and Hyprland's
  socket on a session bus of its own (`release-0.16.3/ptt`), and on the X11 test screen. Not tried
  on a real Hyprland, KDE or GNOME.
- Seen meanwhile, not changed: in Blue's pyr.log (0.16.2, a GoXLR's chat mic, headphones) voice
  isolation heard "a voice across the room" 15 times in two hours of a call, 12 of them 4.0 to
  6.7 dB under his level: most likely his own softer speech in a room with some noise (his dips
  shallow, so it isn't taken as near), which puts 0.16.1's strict starts back for a minute each
  time. Needs measuring before anything changes (Blue was asked whether his starts are still cut).
Built, packed and checked (49 checks, all good: among them Pyr Prop Bets 0.3.2's listing signed
and endorsed, by Firelit Games with no other credit, its two programs in library.tar with the
frame fix and the size change in them, 0.3.1 the one up now so the Keeper takes 0.3.2; the Linux
Pyr with push to talk's shortcut and Hyprland's bind, pyr.exe without them; the VPS's server
taking out someone who's left); every test (app 150 and window 9, server 114, props feed 56,
proto 65, poker 188, engine audio, casino, bug reports and push to talk 57, a bug report end to
end). The Windows build compiles the program size change. Prop Bets 0.3.2's release build on the
test screen with the stand-in for Pyr and the pretend failed frames: put right, drawing. On
Blue's PC as `Downloads\pyr-release-0.16.3` (51 files, read back and compared; `publish.cmd`
there). Not tried: Windows (the freeze), a real Hyprland, KDE or GNOME.

0.14.0 couldn't send bug reports at all (Report a bug, Suggest a feature, the automatic ones):
Blue's pyr.log, Nov 17, "couldn't find the server "SERVER2.24.121.231": No such host is known".
The bug server's address in `release-env.sh` had been read out of 0.13.28's program with the
end of the string before it ("…BUG_SERVER") stuck on its front. Fixed in the outputs' copy, the
workspace's and Blue's `Downloads\pyr-keys` (by path, never printed); 0.14.1 is built with it.
(The release script's check that the address is in the program couldn't catch it: the right
address is inside the wrong one.)

## Checklist

Version in brackets: where 0.13.x first had it.

### Server, protocol and chat
- [x] Pictures that arrive before their key keep them (0.13.4)
- [x] AFK channel: picked in Server settings, 5/15/30/60/120 min, a channel called AFK by
      default (0.13.4); never while sharing or watching a screen, an hour by default (0.13.25);
      away vs Idle by hand, from joining the channel, the app checks before going (0.13.28)
- [x] Invite someone to your voice channel (card with Join) (0.13.6)
- [x] The Owner's crown by their name, "a new drawn gold crown, jewelled" (0.13.6): missed until a
      side-by-side sweep of the screens found 0.13.0's flat crown by Olive's name (Nov 15). Traced
      off 0.13.28 at six times the size (`icons::crown_jewelled`): three gold points with a ball on
      each, a band light above and gold below with a red stone between two blue ones (each ringed,
      a light at its top left), a glint down the middle point, the dark brown outline, a faint
      gold glow; 18.9 by 12.8 in the member list, 14 after the name, the top 8 over the row's
      middle. The body fitted pixel by pixel at 6x (1.25% off); at its own size against 0.13.28's
      (both seen by someone else than the Owner): 9 pixels of 250 more than 24 levels off, at most
      43. The same crown in the profile card (as much bigger as 0.13.0's was there) and by a
      group call's owner.
- [x] Taskbar badge with mentions and DMs, 9+ (0.13.7)
- [x] Files in DMs and groups: up to 2 GB, E2EE, resumable, kept 7 days, 4 GB a week (0.13.13)
- [x] New DM said "isn't end-to-end encrypted yet" (0.13.13): a bug of 0.13.1 to 0.13.12 the
      rebuild never had (0.13.0 checks the server's sealed feature; its words are 0.13.28's, both
      of them, and no "yet" anywhere). 0.13.28's intro on screen, for the record:
      `rebuild/ref28/dm-call-intro-0.13.28.png`.
- [x] Plugins sent in with big files: parts (0.13.14)
- [x] Game invites to friends from programs (0.13.15/16), as links pyr.gg/<game>/<code> (0.13.18)
      In Pyr; pyr.gg's side was missed until after 0.14.0 went up (Nov 17): its page was still
      0.13.0's (`installer/site/index.html` had none of 0.13.x's changes), so a game's invite
      opened in a browser said "this invite isn't valid", and the casino showed Flash Pots and
      the Reel Row before Remastered. The page is now 0.13.28's with the key change
      (`latest2.json`): filled in, it differs from 0.13.28's in the release's version, size and
      day and that file's name only. Seen through 0.13.28's own invite directory (run here,
      `--site` a copy of the website): a game's invite (`/pyropoly/CHECK`) as 0.13.28's page
      shows it ("You're invited to play", Room, Open in Pyr), and the home page's words as
      0.13.28's but for the release. A page goes up between releases with
      `scripts/make-page.sh` (VERSION, WIN_MB, DATE) and `publish-page.cmd` (`install-page.sh`:
      the page alone, the one before kept in /root; run on a stand-in VPS here). Still the
      rebuild's to do: the directory's games' invites, and pyr.gg's settings v6 (0.13.28's,
      up on the VPS, stay till then).

### Voice, video, sounds
- [~] Voice isolation takes the PC's own sound out of the microphone (0.13.2); headphones dips
      (0.13.11), its echo (0.13.12); double-talk on speakers (0.13.19); 0.13.24's try taken out
      (0.13.25). 0.13.28's voice is 0.13.23's: the PC's own sound to the echo canceller (0.13.2),
      the canceller on with isolation, headphones or not (0.13.12 took 0.13.11's change back
      out), 0.13.19's double-talk tuning; 0.13.24's "dipguard" taken out again (PYR_AB=dipguard
      does nothing, as in 0.13.28). Rebuilt (5b62cc1, 92bf1df; the details under reports 657 to
      675). Left: Pyr's own echo test on Blue's PC, A/B against 0.13.28.
- [x] Headset that drops out and comes back isn't an error (0.13.2): the call screen says what's
      going on at once (as before), but "Sound problem in the call: …" (an error, so reported
      by itself) only comes if the same trouble lasts 15 s; a device back before then says
      nothing. (0.13.28's words for it are the same; how long it waits couldn't be read out of
      its program: 15 s is the rebuild's.) 0.13.28's call bar has no "Audio problem:" line:
      see what it shows with the call bar (screen share items).
- [x] Streamer mode only when turned on (0.13.2): sharing the screen no longer turns it on by
      itself; 0.13.28's words in Settings, the casino's Streaming menu and its button ("It's on
      only when you turn it on.", no "(hold Space)" there). The poker table's peek line is
      "Streamer mode · hold Space to peek" (0.13.28: "hold {key}", with the keys for every game).
- [x] Sound profiles Classic / Ember; ten new ringtones; soundboard redrawn (0.13.2/3). Settings →
      Notifications → Sound profile (Classic first, everyone starts with it; saved as 0.13.28
      saves it: `sound_profile` "" or "ember"), its words and place on the page pixel for pixel.
      Ember's fifteen sounds are what 0.13.28 played, recorded off it sample for sample
      (`work/ui/alsashim.c`: a stand-in sound card that keeps time and writes down what's
      played; each set off on 0.13.28 with a second Pyr: a message, joining and leaving, someone
      joining and leaving, sharing, watching, someone watching mine, being called and calling,
      the mute shortcut), kept as 24-bit FLAC (`crates/engine/assets/ember`, 1.5 MB). Recorded
      the same way, 0.13.28's Classic message is the rebuild's chime to the sample, and the
      rebuilt Pyr's Test plays Ember's and Classic's messages as 0.13.28 does (within 2^-23).
      The ten ringtones (Sunrise, Kalimba, Music box, Island, Arcade, Night drive, Lo-fi,
      Lounge, Old phone, Daydream) and the redrawn soundboard are 0.13.28's own files (carved
      out of it, every frame checked); a ringtone is saved as 0.13.28 saves it (`ring-kalimba`,
      its name and emoji), the menu is 0.13.28's (RINGTONES between Pyr ring and SOUNDS), and
      Kalimba plays as 0.13.28 plays it, to the sample. A skin's own sounds play in place of
      either profile's.
- [x] Join chime in Classic climbs and rings (0.13.23): someone else joining my channel; me
      joining keeps the old chime. Its notes, read out of 0.13.28's program (the table just
      before Join's; Hz, start ms, length ms, loudness): (523.3, 0, 120, 0.60), (659.3, 70, 120,
      0.60), (784.0, 140, 120, 0.65), then the chord at 210 ms for 560 ms: (1046.5, 0.70),
      (659.3, 0.25), (784.0, 0.25). Every other chime's table is the rebuild's, unchanged (the
      renderer can't be read out of the program; 0.13.0's is kept). Skins' sound names as
      0.13.28's: `you_join`, `you_leave`, `viewer_join`, `viewer_leave`, `mute`, `unmute` (a
      skin without one plays its `join`, `leave`, `watch_start`, `watch_stop`); someone else
      tuning in to a stream in the call plays `viewer_join`.
- [x] Mute shortcut: any key combo, then any single key (0.13.20/22); soundboard keys the same.
      As 0.13.28 has it, tried key by key on it: Settings → Voice & Video → Mute shortcut (Set a
      shortcut, "Press the keys…", the keys as caps with Change and Remove), refused on Copy,
      Cut, Paste, Select all, Undo, Redo, Save, Find (Ctrl with the key alone), Switch windows
      and Close the window (Alt + Tab, Alt + F4), and on the push-to-talk key in Push to Talk;
      Esc stops it (not with Ctrl: Ctrl + Esc is a shortcut). A key on its own is said under it
      and just types in Pyr's own boxes (anywhere else it goes off). It mutes from anywhere,
      as the microphone button does (a moderator's mute stays, and says so), with 0.13.28's
      step down or up (its tables, after Ringback's: muted (523.3, 0, 90, 0.45), (392.0, 60,
      170, 0.45); unmuted (392.0, 0, 90, 0.45), (523.3, 60, 170, 0.45)), and the log line
      "the mute shortcut muted=…". A longer combination holds a shorter one inside it (Ctrl +
      M doesn't go off with Ctrl + Shift + M); held keys otherwise don't matter (Shift + M sets
      off M, as on 0.13.28). Soundboard keys: the same refusals, "is your mute shortcut", a key
      on its own allowed with 0.13.28's words; a mute shortcut taking a soundboard key says
      so. Saved as 0.13.28 saves it (`mute_key`), and settings this Pyr doesn't know yet are
      kept as they are (0.13.28's `casino_keys`, `games_volume`, `sound_profile`,
      `poker_auto_top_up`): a 0.13.28 config.json read and written back loses nothing.
- [x] Share picker redesign (0.13.14), written from 0.13.28's own code (its heading, tile, line,
      preview and Refresh functions read out of its program) and checked against its screen
      pixel for pixel: 1600 wide at 700, 800, 900 and 1000 tall; one, two and five screens
      (one screen alone takes half the width, 270 at most; as many across as fit 160 each, three
      at most); a window picked; a tile, a line and Refresh (with its box and hint) pointed at.
      Only the preview's picture differs (the screens behind differ). Its icons (monitor,
      window, test bars) are 0.13.28's, in proportion to their square. Made-up screens and
      windows in any build (PYR_FAKE_SCREENS / PYR_FAKE_WINDOWS; screens named "Screen 2 —
      XB273K GP" as 0.13.28 names them, the tile showing the number from the name); Windows
      lists screens by their own names ("Display 2" when none) and leaves out windows it keeps
      hidden (cloaked).
- [x] Labels in dialogs easier to read (0.13.14): `theme::readable` (WCAG contrast; towards TEXT a
      tenth at a time) at the seven places 0.13.28 has it: field labels (6:1 on SIDE; and 12
      high, spaced 0.6, as 0.13.28), the picker's subtitle and Refresh (5:1), a line's size and
      icon and a tile's monitor and size (4.5:1), and the picker's note (DIM on SIDE, 4.5:1: in
      Campfire the only one that changes, to 148,136,127). Checked against 0.13.28's Invite
      dialog (EXPIRE AFTER, MAX NUMBER OF USES) pixel for pixel.
- [x] Still screens keep their quality (0.13.21): RateControl's app-limited test (under a quarter
      of the target or of the most that got through lately, a megabit at least, over the round
      trip and a quarter second, and in what's on its way), then no queue cut and a viewer's
      only for frames skipped or a lot lost; cuts while app-limited from where it was. High
      profile (CABAC) after the encoder starts, and Catmull-Rom scaling for text, as 0.13.28
      (PYR_AB=cabac / sharp for the old). Tests: a still moment on a busy road isn't a reason to
      cut; a struggling viewer of a busy share still backs off.
- [x] A share keeps its size and lowers its frame rate instead (0.13.22): the ladder is the
      preset's size at 6/6, 5/6, 4/6 and 3/6 of its frame rate (PYR_AB=ladder for the old one).
- [x] 60 fps shares keep their 60 (0.13.26): a frame up to a quarter of a frame early is taken,
      the wait for the next is up to then (1 to 40 ms), and Windows is asked for frames twice as
      often as the frame rate.
- [x] The call's stats say what really goes out (0.13.26): "sending 1080p 57 fps · 6.0 Mbps ·
      processor encoder", the frames sent in the last second or so, " (screen still)" when only
      the last picture went out again, and the encoder (NVIDIA, AMD, Intel, the card's, or the
      processor's for a screen share). Same line as 0.13.28's, side by side with a test picture
      shared (both 49 to 59 fps here); the "screen still" case by a test (no source here stops
      sending).
- [x] Watching a share costs less (0.13.26): each decoded frame goes up as it is
      (from_rgba_premultiplied: a decoded frame is opaque), not looked at pixel by pixel.
- [~] On the graphics card end to end (0.13.26, Windows): rebuilt (video/hw.rs, wired into the
      capture and the publisher; what 0.13.28 does is in rebuild/notes-hw.md). The capture keeps
      copies on the card (three textures, frames taken twice as often), the card's video engine
      scales them and makes them NV12 (eight textures in turn), Media Foundation's hardware
      H.264 encoder of the capture's card encodes them (asynchronous ones by their events; a
      keyframe asked for, or the encoder made anew for each where it won't); the card's priority
      raised while sharing; small copies read back without waiting for the preview and the
      content watch; the processor's way (read back, OpenH264) from the first failure, and the
      card again with a new graphics device. PYR_AB=hwenc for the processor's way always. Builds
      for Windows; can't run here. To do on Blue's PC, A/B against 0.13.28: a share's stats
      line names the card's encoder (NVIDIA, AMD or Intel), the picture and colours look the
      same, keyframes come when a viewer joins, the log has "encoding on the graphics card",
      and PYR_AB=hwenc gives "processor encoder".
- [x] Automatic reports (voice went up and down, stopped responding, sound problems): 0.13.0
      has the swells (dips) detector and the watchdog; what 0.13.x added, by its notes: a
      headset dropping out and back isn't an error (0.13.2, above); the voice report in 0.13.28's
      words (657 to 675, below); stopped responding (668 to 670, below); and a table's "no" (not
      enough chips, more than it takes, the dice already rolling) shown as before but no longer
      sent in by itself (0.13.24: it was a reported error toast, now a refusal).

### The approved bug reports (657 to 675)
Blue, Nov 17, on the voice ones: "If I can't hear a problem, with voice don't report it as a bug"
... "you've never fixed it, because it's working as designed" ... "stop reporting the same bug,
volume goes up, then down then up ... What actually happens is you introduce old bugs and it
just starts echoing again." So: the voice stays 0.13.28's, the held-back `pcgate` stays off for
good, and Pyr no longer sends "my voice went up and down for the others" by itself (the detector,
`audio/swells.rs`, only logs it now, for a report someone sends about what they heard, and for
`examples/aec_eval.rs`). Seen in Blue's Pyr the same day: the Bug reports list showed Approved
(0), Fixed (0), Rejected (0) under 15 new ones, and his PC's `approved-bug-reports` folder was
empty: the owner's list was what's waiting first, logs and all, cut at 700 KB, so fifteen new
reports with long logs filled it, the approved ones never came, and his Pyr took their file off
the PC as if there were none. The server now sends the approved ones first, then what's waiting,
then the rest without their logs (`Db::bug_list`).
And the other way round on Nov 19 (0.16.1, above): sixteen approved reports with long logs
filled the list and hid a new one. Neither kind can hide the other now: the logs give way.
- [x] 668, 670 (stopped responding): false. 668 was the update's installer being checked on the
      window's thread just before quitting (now: quitting is marked first; a freeze the window
      came out of by quitting isn't reported); 670 was the window being opened again after the
      graphics card went away (not watched meanwhile, not reported).
- [ ] 669 (stopped responding): the window's thread at 60 to 100% for ten minutes, the PC's
      memory 92 to 94% in use. Now: the log says what the window was showing and at how many
      frames a second; casino pictures not drawn for 90 s are let go. Look again when it comes
      back with that.
- [x] 657 to 667, 671 to 675: working as designed (Blue, above): not reported any more, nothing
      changed in the voice. What was looked at before that, for the record (voice down and back
      up, voice isolation, headphones): all with
      isolation, echo cancellation on, automatic gain on; 0.13.11's note says it's while
      something plays on the PC (a game's music) with headphones. Plan, keeping what the echo
      canceller does with others' voices as it is:
      1. pc_sound (0.13.2, WASAPI process loopback, thread `pyr-pc-sound`, `PYR_AB=pcsound`):
         the PC's own sound goes to the echo canceller only while the speakers can be heard in
         the microphone (`mic_echo`: found, or not known yet). With headphones it can't come
         back, so it isn't there to turn the voice down by.
      2. 0.13.19's `aechfcap` (double-talk on speakers): get its numbers from the 0.13.28
         binary (`tune_aec3`'s stores; field offsets from `offset_of!` on sonora's config built
         with the same compiler) rather than guess.
      3. `examples/aec_eval.rs` before and after (headphones and speakers, others talking and
         music, with the PC's sound), then Pyr's own echo test on Blue's PC: speakers into
         the microphone, A/B against 0.13.28, before anything ships.
      Done (1 and 2; 3 in the container). `aechfcap` is `bands_in_limiting_gain = 0` (0.13.28's
      `tune_aec3` at 0x1510860: aecsat, aectune, gains, aecmask, then the store to 0x1c4).
      `aec_eval`, voice isolation, others talking, a game on the PC at -10 dBFS, your voice at
      -40 dBFS (a quiet headset microphone): headphones, as 0.13.28 (`PYR_AB=pcgate`): 7 of
      133 stretches of your talking turned down, and "my voice went down and back up for the
      others 3 times within 60 s of talking (by up to 31 dB), turned down by the echo
      cancellation and automatic gain (... headphones ...)", the reports' own words; the
      rebuild: 3 of 133, all in the first 2 s (the canceller starting; both have them), none
      said. Speakers: the same either way (the PC's sound goes to the canceller; echo
      through -99 dB). Still to do: Pyr's own echo test on Blue's PC, A/B against 0.13.28. **The released rebuild
      does as 0.13.28 does** (Blue's ground rule for voice): the PC's own sound always goes to the
      echo canceller, and the fix is held back behind `PYR_FIX=pcgate` (`pyr_proto::ab::fix`, off
      unless named) until the echo test on Blue's PC and he asks for it. Checked with `aec_eval`
      (voice isolation, headphones, others talking, a game at -10 dBFS, your voice at -40 dBFS):
      as it starts, 7 of 133 turned down and 0.13.28's report word for word, as 0.13.28; with
      `PYR_FIX=pcgate`, 3 of 133 and no report.

### Library and programs
- [x] Plugins with art: up to 100 MB and 5,000 files, any Rust (0.13.6). 0.13.28's checks run
      side by side (its pyr-mcp's check_plugin on the same folders): 101 MB, 5,000 files, built
      files and other languages refused in its words, "(100 MB at most)", its tool and guide
      texts and the Make your own page word for word. Its client sends a big file in pieces of
      640,000 bytes one after another under its path (seen in the rebuilt server's frame log);
      the rebuilt server puts them together and stores exactly what 0.13.28's stores (every
      column, the same plugin from 0.13.28's pyr-mcp to each server). Fixed (0.13.28's bug): with
      a couple of thousand files its first frame went over 1 MiB with the list of files in it,
      and the plugin never arrived (4,900 sprites: refused by both servers); the rebuild keeps
      room for the list, and 0.13.28's server takes it. Owners looking at thousands of files:
      each reply fits a frame (room kept for the list of the rest), and the parts of big files
      come from the submission kept, not read again for each.
- [ ] Programs open inside Pyr, stay in their page, Opening..., NVIDIA helper windows
      (0.13.7 to 0.13.10, 0.13.17, 0.13.18). In: a few frames a second while one's on show
      (0.13.7) and "Opening {name}…" (as 0.13.0 and 0.13.28 say it); a program's windows
      watched (shown, hidden, moved: Pyr steps at once, and puts one that moved itself back);
      its windows looked at every step: one showing outside Pyr is taken in as it starts after
      a hidden first one, or once the one in its page was hidden (a browser's second window
      stays its own); taken in out of sight and shown only in its place; helper windows skipped
      by 0.13.28's list of their classes (wgpu, GLFW, SDL_app_hidden, OLE, IME, MSCTFIME,
      NVOpenGLPbuffer, GDI+, Cicero, DDEML); pyr.log says which window, in 0.13.28's words
      ("taking a program's window in", "a program shows a window of its own outside Pyr: taking
      that one in", "a program's window closed: looking for its next one"). Windows only:
      **to A/B on Blue's PC** (Torch & Conquer, Pyropoly, Chimbrowser against 0.13.28).
      Found on Blue's PC (0.14.0, Nov 17: "Pyropoly won't start a game without crashing"): his
      pyr.log has Pyropoly's window taken in, then five seconds later "Pyr's window stopped
      responding (it was drawing the window; shared state being written, ...)", in a call, and
      the run before ended the same way. The rebuild's 0.13.15 bridge (`programs_talk`) had
      `place_programs` read the state again while the frame still held it: parking_lot's read
      waits behind a waiting writer, and that writer waits for the frame's read, for good (and
      what the programs asked for was done under the frame's read too). Pyr froze, and closing
      it closed the program with it. Now the programs are placed after the frame lets the state
      go (0.14.1), and a folder dropped on Make your own reads it with `read_recursive`.
- [x] Programs know your Pyr name and friends; PYR_BRIDGE; invite friends (0.13.15)
- [x] Library shows plugins added since setup (0.13.7); Dominó program removed and never listed
      (0.13.12, 0.13.25). Pyr: `domino-cubano` taken off the PC as Pyr starts (its files, data
      and line, "plugins: a program Pyr took over was removed", as 0.13.28 does it, run side by
      side) and never shown whatever list it's given. The Keeper, run side by side with
      0.13.28's (`pyr-keeper-0.13.28` and the rebuilt one on the same test lists, keys and
      server database, nine steps: first run, `once`, `unlist`, `import`s): a list taken in is
      merged with what's up (what it adds, newer versions in place, never an older one; what's
      up stays), what's taken off is kept in `state.json`'s `unlisted` (`"skin:<id>"` for
      skins, written even when empty) and stays off, and a program Pyr does itself goes when
      the list is next put up ("programs Pyr does itself now taken off the list"): the same
      lists, the same log lines, the same state.
- [x] One-click update of open programs, programs can ask, invites update first, list fetched
      again, every ten minutes (0.13.27). Joining from an invite to a game that has an update:
      "Updating <game> first, then into the room." as it starts (0.13.28's words, Nov 16; not
      seen on its screen, which needs a game with a newer version in the Library).

### Pyr Casino

How (decided while starting it):
- The real 0.13.28 runs in the workspace (`work/ui/up28.sh`: its own server and app on a
  screen of their own): every screen is matched against it, side by side. Its art and sounds
  are carved out under their own names (`rebuild/assets-0.13.28`, `rebuild/sounds-0.13.28`).
- Measuring text off 0.13.28's screen: egui sizes a font by its em (epaint's `px_scale_factor` is
  size / units per em), so a font's cap height on screen is size × capHeight / unitsPerEm (Inter
  0.7275, Anton 0.8594, Bebas 0.7). `rebuild/tools/fitsize.py` finds the size from an ink width,
  `eguitext.py` lays text out as egui does (glyphs on whole pixels with 4 sub-pixel bins, its
  "…" cutting), `tilefont.py` tells a display font by its shapes.
- A casino game's round is checked by everyone's own Pyr, replaying it from the seeds with the
  same code. A rebuilt game can't replay 0.13.28's rounds bit for bit without its source, so a
  rebuilt game doesn't take a 0.13.28 feature name it can't honor exactly: it gets the rebuild's
  own (and a 0.13.28 app on a rebuilt server plays the games from before it, which 0.13.x apps
  already do on older servers). Same look, same rules, same 99% (checked by simulation, as
  0.13.x did); new seeds and code.

- [x] Reel Row Remastered: twelve machines with features (tumbles and bombs, Hold & Win,
      wilds that grow/freeze/walk/stay), ante, Play Feature, slowing reels, splashes, plaques,
      a sound band per machine, 99% checked by simulation (0.13.2). Under the rebuild's own
      feature name (`reel_row_remastered`, `Bet::Remaster`): 0.13.28's rules, points, prices,
      odds and words as its Info pages and Play Feature show them (rebuild/notes-reelrow.md),
      new code and seeds. Every way to play pays 99%: the wild machines worked out exactly
      (99.00 ±0.02%, Bonus Chance with each machine's own odds, still 1 in 45), the tumbling and
      Hold & Win machines played twenty million times a way, tuned and then checked on other
      rounds: each within 0.2% of 99%, most within 0.1% (what's left is the runs' own noise:
      Hold & Win's Grand comes once in a quarter of a million spins). Each family filmed beside 0.13.28 and matched: the reels' timing
      (each reel's stop to a tenth of a second), tumbles (the winners aglow, a ring of lights
      flying off, the drop), bombs and the multiplier badge, Hold & Win (its splash over the
      page, the jackpot plaques across the top, RESPINS and the total in the machine's
      lettering, coins' worth on a dark pill), Hot Wilds and Espresso Shots landing where they
      landed and filling from the reel's foot, Frozen respins, the Spotlight's walk, the feature
      banner, no armed tag over the reels (0.13.28 has none), 0.13.28's symbol sheets. The
      machine's bar fits its width (0.13.28's ran Info and Turbo into the spin button under
      about 1,450 wide). The last reels slow and light up a scatter (or a coin) away. Bomb
      Spins and Super Hold & Win come with the next item. The sounds (Nov 14), heard off
      0.13.28 on its server and the rebuild on its own (the swap, the same data and settings),
      72 spins each, every machine, taken apart into the machines' own files
      (`work/snd/rmgains.py`, `rmcmp.py`): a reel's stop climbs the machine's own scale (Scoville
      and Tomb 0 1 4 5 7 semitones, Deep Sea and Gold Rush 0 2 4 7 9, Cosmic, Neon, Cauldron and
      the Grind 0 2 3 5 7, Sugar and Cabaret 0 2 4 5 7, Frostbite 0 2 4 6 7, the Hoard 0 3 5 7
      10); a bomb landing has its sound under its reel; the spin, stops, scatter, wins by size,
      pops, drops, the bombs adding up, the multiplier, filling, the step, a bought round and
      the bonus won as loud as 0.13.28's (they were 3 to 10 dB louder): now the same gains to the
      thousandth, the stops 0.93 s apart on both. Left: a screen's wins light 0.1 s later than
      0.13.28's sound for them, and its bursts and drops come within 0.2 s of its. Hold & Win
      filmed at 30 frames a second with its sound (ten rounds bought on Dragon's Hoard, the
      rebuild's the same way, `work/snd/hwfilm.sh`, `hwan.py`, `hwev.py`): the board 2.55 s
      after the splash starts, its starting pieces small in their places and aglow, landing
      whole one after another reel by reel with the coin's sound twice (the second a minor third
      up); a respin every 0.9 s with its own sound, its places landing 0.6 s in, its dot going
      out as they land, the reset's sound as a coin lands; then the count, each piece lit in turn
      in the order it landed, 0.18 s apart, the count's tick a step and a half higher each time;
      then the win sound (the middle one to 14 times the bet, the big one from 21) and the board
      gives way. Each step within a few hundredths of a second of 0.13.28's. Better than 0.13.28:
      at 1280 wide its jackpot plaques cover RESPINS (only "NS" shows); the rebuild's shows.
      The most a round pays, as 0.13.28's Info pages say (read again Nov 16: on Gold Rush,
      Dragon's Hoard, Cosmic Jackpot and Tomb of Ra the line had fallen between two
      screenshots): a fixed-top machine's top prize; Gold Rush and Dragon's Hoard 25,000× the
      bet with the progressive jackpot on top (they had no cap; three million Super and bought
      Hold & Win rounds on each never came past 3,400×, so the 99% stands). All twelve Info
      pages beside 0.13.28's, remastered (each on its own server) and 0.13.0's Reel Row (each on
      the other's), every scroll position: the same pixels but the pools and the game behind,
      now that Ante and the feature spin are one paragraph, Super Hold & Win's price is said to
      the hundredth (63.00×), and no "Funny" tag (0.13.28 has none on either).
      Frozen Wilds freezing as 0.13.28's (filmed at 30 frames a second, three Frozen Spins on
      each, Nov 16): a wild lands as Frostbite's snowman, its win lights so, then it turns to
      ice with "FROZEN! THE REST SPINS AGAIN" across the reels' foot for half a second (0.13.28
      0.33 to 0.63 s, its own frames about 0.13 s apart) before the rest spins again; the
      rebuild had them as ice from the start and no note. A bonus bought or won: 0.13.28's
      splash over the whole page (the reels emptied for a bought one), measured over the bare
      picture at four page sizes (`rebuild/measured/splash.md`): the picture closing in, the
      top and the foot darkened, sixteen rays in the machine's colour from the title turning a
      quarter of a radian a second, the title 0.091 of the page's width (at most 110, running
      off a narrow page as 0.13.28's) with its black shadow 6 under it, the line under it on its
      box, "click to start" breathing, motes rising; the board 2.55 s after, or at a click. The
      title's letters within a pixel of 0.13.28's, the line to its pixel. Its words: the
      tagline, "The Mystery Bonus", "The Mystery Bonus turned out SUPER: every prize ×3",
      "Every prize ×3", "3 scrolls! " and the game's own; a Super's board opens "SUPER: EVERY
      PRIZE ×3". (The rebuild showed a toast over the reels for a moment.) Better than 0.13.28:
      the line fades in and out with the rest (0.13.28's shows alone over the reels before the
      splash, for a frame bought and 0.4 s won, and lingers as it fades).
- [x] Bonus rounds that build: Bomb Spins, Super Hold & Win (0.13.6). Play Feature's seventh
      card at 0.13.28's prices (Bomb Spins 102.80× / 97.80× / 98.60× / 98.20×, Super Hold & Win
      66.70× / 62.70× / 66.80× / 63.00×), words and order; 0.13.28's splash, "SPIN n / 10",
      "MULTIPLIER ×N AND BUILDING", "W × M = T", the tag at the end, Payers on a purple ribbon,
      jackpot coins' names on a red one, collectors landing anywhere (filmed beside 0.13.28).
      The rebuild's own numbers for 99% (`Feature::Builds`): Bomb Spins on richer reels (pay
      symbols 1.15 times as likely, a bomb in about one cell in fifteen: about one a screen, as
      0.13.28's showed), its bombs about as the machine's own; Super Hold & Win's Payers (0.5×
      to 5×, adding to every coin as they land) and Hoarders (worth everything else on the
      reels, gathered again whenever something new lands: 0.13.28's, seen in two rounds of ten)
      tuned on forty-million-round samples. A
      free spin lands at Turbo's pace (as 0.13.28's do), and its tumbles show at the player's.
      Bomb Spins and tumbles as 0.13.28 shows them (filmed beside it on Cosmic Jackpot, Neon
      Nights and Sugar Rush, Nov 16; the pill and the panel measured on 0.13.28 and the rebuild
      at six page sizes each): "SPIN n / 10  ·  TUMBLE k" in a pill over the reels' top left,
      "TUMBLE k" in an ordinary spin's tumbles (lettering 0.18 of a cell, at most 26; its foot
      the same height over the reels whatever the lettering's; corners of 14, an edge of 1.5);
      "WIN n", "TUMBLE WIN n" under the reels (a win of two symbols or more then says what
      each paid, in the symbols' order, each an equal share of the time it's lit: "WIN 46",
      "Moon × 3 · 2 ways · 21", "Ringed planet × 4 · 1 way · 25"; a respin's too, a tumble's
      never: filmed on Cosmic Jackpot, Scoville Slots and Starlight Cabaret, Nov 16, at 30
      frames a second); a Bomb Spin's bombs over a dimmed board,
      "MULTIPLIER ×N AND BUILDING" counting as each is added, "W × M = T" at its end ("WIN n"
      for half a second when the spin paid with no multiplier yet), and no badge of the
      rebuild's own. A tumble's moments as 0.13.28 times them (both filmed over the whole reels
      at 30 frames a second, Nov 16, each cell's light frame by frame; rebuild/measured/
      wintags.md): the win lit 0.875 s, the burst 0.45 (the winners gone by 0.7 of it), the cells
      falling in 0.32 and the board still till 0.51 after it; a free spin's quicker (0.79, 0.405,
      0.29 and 0.43); each within a frame of 0.13.28's. The bombs adding up, an ordinary spin's
      and a free spin's alike: the first bomb's worth 0.31 s in, each next 0.45 s after, the total
      0.11 s after the last; then "W × M = T" 1.4 s (a free spin's 1.2). The tags' and
      words' lettering 0.16 of a cell between 15 and 24, their pill 15 either side of the words
      and 6 over and under, a win's tag 0.147 of a cell over its winner's foot (0.13.28's at five
      page sizes; the same to the pixel at 900x600, within a pixel at the others). The words
      across the reels' foot ("ENCORE! A STEP TO THE LEFT", "FROZEN! THE REST SPINS AGAIN"):
      the same lettering and pill, their middle 0.218 of a cell over the reels' foot (Starlight
      Cabaret at 1280x800: the same to the pixel). A Hot Wild as 0.13.28's (Scoville's Hot
      Spin filmed at 30 frames a second on both, Nov 16): its flames spread from where the wild
      landed, up and down, over 0.6 s (they rose from the foot in 0.2), edged in the machine's
      colour mixed with gold, breathing from 0.6 to full every 0.8 s; "HOT WILDS ×N" across the
      reels' foot as the other notes (it was at the reel's foot), for 0.81 s, then the win;
      "HOT WILD" at the reel's foot from the start, in gold (0.15 of a cell, white before); the
      ×N popping in 0.6 s on, 0.367 of a cell. The ×N's and the label's letters on the same rows
      and columns as 0.13.28's; each moment within a frame. Two Hot Wilds landing at once: the
      note's ×N is the two multiplied (not seen on 0.13.28). The MULTIPLIER panel right of the reels (the machine's bomb
      with what the multiplier stands at, "STAYS ALL SPINS"): no bigger than a cell of 124
      makes it, cut off where the page ends rather than hidden (0.13.28 shows its edge on Cosmic
      Jackpot at 1280x800), its edge breathing from 0.7 to full every 1.3 s and the bomb's light
      over the panel and round it, the bomb a little over its number. Side by side at six page
      sizes on Sugar Rush: the pill the same to the pixel, the bomb within a pixel, the light
      round the panel within 2 levels, the words within a pixel; the edge's breath filmed at 20
      frames a second on both, the same to a hundredth. The pill and the panel stay after the
      round until the next spin or another machine, as 0.13.28's. Not changed,
      for Blue: 0.13.28's "W × M = T" always multiplied out in every round filmed ("92 × 12 =
      1,104", "234 × 3 = 702"); the rebuild's once showed "42 × 26 = 1,087". Most likely W is
      shown rounded and T paid on a win with a fraction of a chip in it, which would be a
      difference in how a round is paid, not in the picture: not checked further, not changed.
      Three scatters in Bomb Spins as 0.13.28's (a round of 20 spins filmed at 5 frames a
      second, Nov 16, two in it): the board dimmed but the scatters, "+5 SPINS" in the machine's
      colour and "Three scatters: more Bomb Spins, the multiplier and all" in white on a box
      over the reels' top two rows (popping up over 0.35 s; up 2.75 s, into the next spin, its
      last 0.45 s fading); the count's five more 0.7 s after it comes up, the next spin 1.7 s
      after (the rebuild had "3 SCATTERS: 5 MORE SPINS" at the foot and the count up from the
      spin's start). Its sizes are from one machine at one page size (Cosmic Jackpot, a cell of
      161.6): taken as a cell's, not seen at others.
      Play Feature's card and Buy box for a round that builds as 0.13.28's (both side by side on
      Cosmic Jackpot and Gold Rush, Nov 16): a medallion, a thin gold ring with an ember glow
      inside, the machine's three bombs or coins in a row, the middle one in front and the two
      behind smaller and darker (the rebuild had three in a pile, no ring); the feature spin's
      bomb or coin 0.88 of its badge (it was 0.8). Within a pixel; 0.13.28's are a little softer
      (a smaller picture drawn bigger), not copied.
- [x] Big wins: Big, Mega, Epic, Legendary, Mythic with fireworks (0.13.2/4). Measured on
      0.13.28's own rounds, chosen: a test server with a fixed house seed (a scratch build, kept
      out of the repository) let its app play rounds whose seeds were searched for in advance:
      Pyr Sevens at 247.65, 250.10, 252.15 and 316.50 times, Ember Dragon's Grand at 1,078 and
      1,079 and Minis at 20.20 and 21.20, Dice at 22 and 26.75, filmed and their sound recorded,
      then the same rounds on the rebuild side by side. Big from 10 times, Mega 25, Epic 50,
      Legendary 250 (0.13.28 went in between 248.55 and 250.10), Mythic 1,000. The count's
      length (3.65 s for one level, 2.3 more each, 11 at most; every jackpot's 11), its curve,
      the beat at each level, the plaques and their colours, the rays, the fountain of coins at
      each hit, the ring, the flash; Mythic's crown with the rays and its words turning through
      the colours, sparks, fireworks and lightning; a jackpot ends on the crown, "JACKPOT!",
      whatever it reached; the total held 2.5 s (Big) to 4.5 s (the crown). Its sounds,
      0.13.28's files at its pitches (found in its recordings by matching the waveforms): the
      tier-up a whole tone higher at each level, a slam with it from Legendary on, ticks fifty a
      second rising half a semitone at a time to an octave, the landing's slam two semitones
      under the level's; the slots' sounds at a slot, the casino's elsewhere; as loud as 0.13.28's
      at the same settings. Fixed on the way: a game's sounds were limited to six at once (a big
      win's hits were turned away under its ticks); in a call a tick waits while the call's
      mixer has four sounds going (the mixer itself unchanged). Unverified: the ticks' loudness
      at a real PC's frame rate (this machine draws the debug build at about twelve frames a
      second, and a late frame plays its latest tick only). Plinko's comes 1.25 s after the
      ball lands, once its bucket's lit (0.13.28's, filmed in autoplay: 1.15 and 1.35 s at 11
      times; the balls keep dropping under it); the rebuild showed it as the ball landed.
      A big win booked while another shows waits behind it and takes its place when its moment
      comes (0.13.28's, filmed in Plinko's autoplay; the rebuild's blanked the one showing for
      the 1.25 s); a new round (Dice and Keno playing by themselves, a spin, a deal) fades the
      one showing out over half a second (0.13.28's Dice autoplay, filmed; the rebuild cut it).
      Both filmed on the rebuild after, the same.
- [x] Pyr Sevens' Turbo as 0.13.28's: the reels land at once on their stops (they waited for
      each stop to come round on the strip, up to a second a reel, so a Turbo round of free
      spins took three times as long). The same round (same seed and number) on both apps:
      its big win 17.1 s after the click on 0.13.28, 17.4 on the rebuild (56 before), each spin
      in step; without Turbo they were in step already (68.7 and 68.5 s).
- [x] Bets to 100,000 on blackjack, baccarat, keno, slots (0.13.2/4/6); Pyr Sevens' Phoenix
      Jackpot in proportion (0.13.6); new players 100,000 (0.13.6). Every limit asked of
      0.13.28's server and answered the same, word for word, by the rebuilt one: blackjack,
      dice and keno to 100,000 a round, baccarat's Tie and pairs to 25,000, roulette 25,000 on a
      number to 500,000 on red or black and 1,000,000 a spin, Pyr Sevens' line bets to 5,000
      (0.13.28's list: 1 to 2,500 and 5,000), Reel Row and Ember Dragon's bets 20,000, 50,000 and
      100,000 added (a progressive jackpot's whole pool from 10,000 up, as before), what a round
      can pay 50,000,000,000. The Phoenix Jackpot starts at 10,000,000 and pays its pool in
      proportion to the bet; the machine shows your share (10,010 at a line bet of 5). Under
      0.13.28's names (`casino_100k`, `big_slot_bets`, `slots_100k`): 0.13.28's rounds at the top
      bets replayed by the rebuild's code (60 of them, every game), and 0.13.28's app on the
      rebuilt server bets 5,000 a line and checks its rounds. The rack as 0.13.28 lays it out
      (the 100K chip, 1K/5K/25K/100K on the chips, chips narrower to fit, the bet's words beside
      them while there's room: measured at eleven widths), except that where 0.13.28's chips ran
      under the buttons (Keno at 1,280 wide, anything narrower) they sit on a tray over the
      controls instead. Keno's ½, −chip and 2× and Dice's −chip (0.13.4) with it.
- [x] The casino's menu bar (0.13.6): the mark and name, Lobby, Games, VIP Club, Leaderboard,
      Profile (Staff and the control room for those who have them), Fairness at the right; each
      button's name by it on a bar over 1150 wide, the icon alone (its name on hovering) under
      that. The Games menu (0.13.6): every game this server has in four columns (the slots two
      wide), its picture, a word, its badge; "See all" goes to that chapter of the lobby, poker's
      lines too, "The whole lobby" to its top; a click anywhere else closes it (and does what it
      does there), as 0.13.28's. Measured off 0.13.28's screen at 1100, 1280 and 1500 wide: the
      panel (1198 wide at most, 16 in from the bar's right and the window's left), its ember and
      violet glows (over the bar too), its shadow, the caret, the columns narrowing with the
      window, names cut with "…" where they don't fit, every hover. (Keys comes with keys for
      every game; Bounty Poker and Dominó Cubano join the menu when they're in.)
- [x] Floor (0.13.2/4/6/7): in chapters (Slots, Poker, Table games, Pyr Originals), a bar of
      four buttons in their colors to jump to each (as wide as the page less 92 allows, 260 at
      most), each chapter's heading on a band of its color. Tiles like Stake's: each game's name
      big in its own lettering (0.13.28's fonts, game by game: Barlow Condensed, Anton, Bebas,
      Squada, Fjalla, Archivo Black), sized by the tile and cut down to fit 85% of its width,
      the studio tiny and spaced under it (PYR ORIGINALS, CHIMBITA GAMES), the tile darkened
      toward its foot as 0.13.28's; under each tile how many are playing it right now (a green
      dot when anyone is) and my best win; what it pays back shows when you point at it. The
      server says who's playing (everyone who played a round of it in the last five minutes, as
      0.13.28's server does, read off the wire) and the floor asks again every 45 seconds and on
      coming back to it. The casino's chat is at the table games and poker tables only (not on
      the floor), the "funny" tags gone.
      Measured off 0.13.28's screen at 900, 1100, 1280, 1500 and 1600 wide: every text's font,
      size and place (`work/textlab` draws text exactly as egui does, `work/ui/textfit.py` finds
      it on the screen), the bar, the bands, the tiles' shade, corners and spacing. (The
      machines' feature badges come with Reel Row Remastered; Bomb Pot, Bounty Poker and Dominó
      Cubano with theirs.)
- [x] Levels: 100 levels, ten tiers and crests, XP by time played, level chips, tier chests,
      frames and felts, missions (0.13.5). Every number measured on 0.13.28 (`measured/levels.md`):
      the curve, what each level pays, a round's XP at each game and stake, the long day's half,
      the house edges Ember Back is a share of, the missions and their rewards, the stars (one
      star's pay however many a round crosses, as 0.13.28). Missions are the day's, the same for
      everyone. The card's "almost there" in a level's last 15%; the burst as 0.13.28's ("LEVEL
      13", "EMBER!", the chips counting up), filmed beside it frame by frame (2026-11-16,
      `measured/levels.md`): a level's (3.6 s; its crest, ring, rays, six glow discs, words and
      count; no toast with it) and a new tier's (6.5 s: the old crest fading under the new one
      popping out a quarter bigger, darker, 28 rays, fourteen sparkles flying off it, "FLAME!",
      what the tier gives, the chips; rays and sparkles turn with the app's clock, as 0.13.28's).
      Both in an area of their own over the page, as 0.13.28's: it takes the page's clicks (a
      click on Roll rolls nothing), a click from 0.7 s in sends it away, keys go through, and a
      toast already up is under its shade while the ones that come with it are over it; the
      day's chest toast before the mission's, so the mission's is on top (filmed both ways).
      Fixed on the way: past 100, the card says how far the
      next star is (0.13.28 always said 0); "1 more level", not "levels"; the VIP tiers' perks fit
      their cards.
- [x] VIP Club: Ember Back, daily chips by tier, weekly bonus, VIP page (0.13.5) (a tab until the
      menu bar comes with the floor)
- [x] The levels' look, matched at 6x and at 1x with the same account in both (2026-11-16,
      `rebuild/measured/vip.md`): today's missions (a card like the player's, the day's color down
      its left edge, done ones a quarter of it, the reward in gold); Ember Back (an ember's dark
      edged in the tier's color, the amount in gold, Claim in the accent with dark letters or grey);
      the crest with its level (a faint glow of the tier's color, the dark disc and its ring, the
      progress round it, the level on a pill); the VIP card in the tier's color (0.13.28 colors it
      by the tier: silver at Flame, gold at Blaze; the rebuild had it orange at every tier), its
      wide soft glow over everything round it, the weekly box; the tiers' cards (reached ones a
      little of their color, mine edged thicker, the next edged in its color, its crest breathing,
      the rest plain with their crests dimmed). The player card's next-level line lights up in a
      level's last stretch. The casino bar's hairline of dark gold along its foot (shows only on a
      screen scaled past 1). Kept as fixes: Ember Back's line under the amount stays inside its
      card, and the tiers' cards stay tall enough for every perk (0.13.28's ran past both).
- [x] Plinko (0.13.5): the four difficulties' tables for 8 to 16 rows as 0.13.28 has them (every
      one pays back 99%), its round (a ball's path from the round's seed, bit for bit: 900 of
      0.13.28's own rounds replayed), its limits and words, the Edge of the Board achievement
      and the play's XP. The page as 0.13.28 draws it, measured off its screen and filmed: the
      board's size and place at three sizes, the temple as bright, pegs, ball (its warm glow and
      the faint ghost it leaves a frame behind, filmed 2026-11-16), buckets and their colors, a
      tenth of a second a row, the bucket pressed and lit as a ball lands and its
      multiple floating up, the last ten buckets down the right. The peg and bucket sounds are
      made here. Its panel as 0.13.28's to the pixel (both tabs, measured off its screen at 1280
      by 800 and checked by a pixel difference): its rows' places, the Difficulty buttons' widths
      (61, 75, 61, 64, six apart) and corners, the sizes of its words and the Campfire palette's
      colours for them, the full-width rows to three from the right, the slider's handle inside
      its track; Auto play's words ("Number of games (0: until you stop it)", "Stop on a big win
      (10× or more)" by its switch on the left, "Start autoplay", a red "Stop autoplay (∞
      left)"), the field and switch dimmed while it runs.
      The page measured again on 0.13.28 (2026-11-16, `rebuild/measured/plinko.md`; at 1280x800,
      1600x1000 and 1600x700, 8 to 16 rows, at rest, filmed and at 6x): the temple at full
      brightness under a shade darkening down the page; the panel and board's glass, edges and
      corners; the pegs' layout (it was up to 2.8% off at 1600 wide); two glows over the board and
      past it that go with the pegs, the warm one swelling every 4.8 s (filmed: the same steps at
      the same times); the ring smaller, its glow beating every 1.4 s; the pegs' shadow and shine;
      the buckets' foot, shine, corners and multiples sized by their letters; the title in gold
      edged in black. At rest only the ring's beat, words a fraction of a pixel apart in the panel
      and the version line differ.
- [x] The control room (0.13.5); GMs give/take chips, staff log and download (0.13.4). As 0.13.28
      has it, measured off its screen page by page: Overview (eight numbers, the VIP Club's
      players at each tier, the big wins, the latest in the log), Players (look one up, give or
      take chips: taking is clicked twice, "Take N away now"), the Chips log (filter, the first
      500, green/red/blue as given/taken/other, "Download the whole log": 0.13.28's CSV to the
      byte), Announce (a toast for everyone in the casino, big at a table), Access (the Owner of
      the Game lets people in and out). Game Masters give without a limit on a 0.13.4 server
      (prize boxes too; Ambassadors from their allowance), they and the owner take chips away
      (never more than they have), every gift and chip taken in the log with the balance before
      and after; the staff page's typed chips box, Take away and Download the whole log. Checked
      both ways: the rebuilt app on 0.13.28's server and 0.13.28's app on the rebuilt server
      (the server's home fingerprint changed in a test copy so its owner is the Owner of the
      Game), every page and every action. Today's missions and Ember Back now show on every
      casino page, as 0.13.28's do. Better than 0.13.28: a long log line stops at its card's
      edge instead of running off it.
- [x] Bomb Pot (was Flash Pot), new art, 50,000 and 100,000 (0.13.4/6); the crown win (0.13.4).
      Bomb Pot everywhere (the server's words as 0.13.28's, probed on it; its refusal lists all
      five buy-ins, 0.13.28's says three), `big_bomb_pots` with 50,000 and 100,000. The card as
      0.13.28's, measured at 1100, 1280 and 1600 wide and checked side by side on 0.13.28's
      server (glow, art and its fade, wrap at 46%, title glow, buttons and their shadows, the
      hint beside them from 1330 wide, waiting with Leave and the seats' pictures, running with
      Go to my table, "N GOING OFF NOW"). The crown win as 0.13.28's, filmed in the same games
      on both apps (a loser's and a winner's view of each): the picture pops up as a ring goes
      out, the laurel, the crown dropping and swaying (2.25° and 3.5 px, 4.8 s and 3.9 s), the
      words where 0.13.28 has them (held frames match to the pixel), the count over 3 s, 12.4 s
      in all; its art read before it's wanted. The wheel, fuse, bang and "ALL IN EVERY HAND"
      unchanged from 0.13.0 (side by side, by eye). The card's ember glow as 0.13.28 draws it
      (2026-11-16): over the card and past its edges, breathing every 1.85 s (filmed on both:
      the same curve, frames at the same moment within 2 levels). The Games menu's jumps land where 0.13.28's
      do (6 higher); a debug build no longer panics at a tournament's table (buy-in sums
      saturate). A filled seat's gold ring and "PLAY" (a lighter brown than the amount) as
      0.13.28's (found side by side with Bounty Poker's). Not matched: 0.13.28's finale starts
      4.4 to 5.1 s after the last hand (the rebuild: 4.4). Its sounds heard beside 0.13.28's
      (Nov 14, in the table sounds below): the same.
      Measurements in `rebuild/measured/bombpot.md`.
- [x] Bounty Poker (0.13.6). The server as 0.13.28's (`bounty`, `bounty_poker`): six seats,
      1,500 chips, two-minute levels, 45 s for people then bots; half of each buy-in on that
      head; a knockout pays half on the spot and puts half on the winner's head (who won the
      last pot the busted player was in; split if it was split); the winner takes their own
      with the prize; the pool the buy-ins less the bounties less 3% (2,910 for 1,000, the house
      staking the bots), to the top two; 0.13.28's refusals word for word. Checked over three
      watched games on 0.13.28's server (bounties, prizes, places) and a test of twelve games
      (every bounty paid to someone). One change: calling one off names Bounty Poker (0.13.28
      says a Bomb Pot). The card under the Bomb Pot card as 0.13.28's, side by side to the pixel
      (the description at 50%, the turning crosshair drawn as 0.13.28 draws it, its wide glow
      that darkens the Bomb card's corner, waiting with red seat rings, playing with the price
      on my head), "Five seats and one fuse, or six seats and a price on every head", the Games
      menu line with NEW and its drawn picture (the menu's pictures' corners now 8, as
      0.13.28's). At the table, the price on each head on a pill at the plate's foot (0.13.28's
      at its table's size, drawn at 0.84 it matches 0.13.28's at 1280 wide; the table's sizes
      are the scaling item's). Not seen on 0.13.28: a person's knockout (paid on the spot, its
      card says), a split pot's knockout. Measurements in `rebuild/measured/bounty.md`. A
      knockout of mine shows "BOUNTY +n" under a crosshair at the table's top for three seconds,
      as 0.13.28's: filmed beside one of Olive's knockouts there (Nov 14, lossless, a burst
      through it) with the rebuild's shown at will (debug builds: `PYR_DEV_KO=500`), the
      crosshair's centre 16.5 over the top seat's middle (it was on it) to a tenth of a pixel, the
      words 69 under it (rows to the pixel, the glyphs' edges within one), the same size, colour
      and glow, there about three seconds.
- [x] High stakes and higher-than-high tables, 500K/1M/5M chips (0.13.6): three tables of each,
      0.13.28's names and bets (Hearth 10–1,000, High Limit 500–100,000, Crown Room 10,000 to
      10,000,000; Monte Carlo, Riviera High Rollers to 500,000, Grand Salle; Salon Privé, Black
      Pearl, Imperial Salon; Lucky Sevens, High Rollers, Sky Rollers). A roulette place's most is
      its own (25,000 on a number to 500,000 on red), twenty times that at the Grand Salle (500,000
      on a number, 10,000,000 on red: tried in 0.13.28's app on both servers, the same); Tie and
      the pairs to 25,000, to the table's most at the Imperial Salon; craps to 50,000, 2,500,000
      and 500,000,000 on the layout at once. The 500K, 1000K and 5000K chips (0.13.28's colors
      and words), a table's rack from the biggest chip not over its least bet (the Crown Room's
      5K to 5000K). The tables to pick from as 0.13.28's cards (0.13.4), measured: TABLES pick
      one, a card a table with YOU'RE HERE or how many seats are open, its bets and a dot a seat;
      better than 0.13.28 where its Crown Room's bets ran over the dots (said shorter there). The
      tables below as 0.13.28 lays them out (checked side by side, all four). Under 0.13.28's
      name (`high_tables`): its app plays the rebuilt server's Grand Salle and checks the spin.
- [x] The blackjack table to 0.13.28's pixels (both apps at Hearth on 0.13.28's server, its bots
      and Olive and Reba playing, at 1280x800 and 1600x1000): the seats' circles where 0.13.28
      has them, to a tenth of the art's pixel (fitted off the open seats' hover disc, its centre
      to a hundredth of a pixel), so SIT, + BOT and the plates land on its pixels; a bet's chips
      stand centred on the circle (one to four chips measured; a split hand's own chips as
      before); whose turn and my circle ringed on the painted circle, 30 of the art's pixels out
      for anyone, mine a little inside (the time on it, its dark track outside; my gold ring 2.5
      wide in GOLD2). Baccarat side by side the same way: the same but for what's below. Left
      as they are: the shoe's and face-down cards' backs and the court figures softer in
      0.13.28 (fewer texels, as at poker: no texture size and filter tried comes within ten
      levels of it), the bots' suits a pixel apart here and there at 1x, the cards' edges
      within a fifth of a pixel.
- [x] Craps: lay odds (0.13.6), buy and lay (0.13.23, 0.13.26), chips stay as piled (0.13.24),
      lay win callout (0.13.25). The rules settle as 0.13.28's server does: 125 of its rolls
      replayed (`craps_0_13_28.json`), its refusals in its words and its order (read out of its
      program and tried on it: the most on the layout is 500,000,000 everywhere, its High
      Rollers took 2,700,000; buys and lays too small are said before what the point allows,
      then what the table takes). Its bots, read out of its program (`bots_bet` at 0x24b2d0)
      and watched: the pass-line-with-odds one buys the 4 and 10 one time in three, the dark
      side lays full odds half the time and the 4 (or 10) one time in four, in twenties. The
      table, side by side with 0.13.28 on its own server, same pixels watching (five players
      with every bet) and sitting (my piles, tags, the rack, Buys off / Buys working): LAY and
      BUY strips (`craps_buy_lay`), LAY ODDS on a point (`high_tables`), the OFF puck at the
      field's end, piles as put down (the last twelve chips drawn, 0.3 of a chip apart), the
      words by the pointer (wrapped at 420, kept 6 from the edge), "Can't: ..." and "You have
      N chips left to put down" as notices, the rack only chips I have left, a table's point
      on its card. A server without those features shows the layout it knows, as 0.13.28
      does there (tried with each name hidden). Better than 0.13.28: the words show over the
      chat button (it covered them); no "pick a smaller chip" when the rack has none; a bet
      put down and then standing up no longer says "my Pyr's seed wasn't used" (0.13.28 does,
      at all four table games); after a reconnect the casino table I'm at is watched again
      (0.13.28's stands still till I leave and come back). Not done: the house game's page
      (only shown by servers older than 0.12, which have neither) keeps 0.13.0's layout; the
      server takes buys and lays there as 0.13.28's does.
- [x] Dominó Cubano tables in the casino, to 10,000,000, El Presidente (0.13.11/12). The five
      standing tables (El Presidente the fifth: at 1280 wide neither app's strip shows it, nor
      scrolls), every page and sound checked side by side with 0.13.28 (`measured/domino.md`).
      Its line in the casino as 0.13.28's: "Double-nine Cuban dominoes for chips: play in pairs
      or on your own, double the stake, and win big on a Capicúa." (seen on its page at
      1600x1000, Nov 16).
  - [x] The game and the server as 0.13.28's (`casino_domino`): Pairs and Solo, double-nine,
        ten tiles each (Solo two to four, drawing from what's left), capicúa half again (never
        on a double), chiva double, ¡Doblo! to ×8 within what everyone covers (answered by the
        people on the answering side, 25 s, taken if unanswered; bots take every one), 25 s a
        turn and 3 s a turn after a person's time runs out; 86 of 0.13.28's hands played again
        move for move (`crates/poker/tests/domino`), its words, its views key for key, its
        fourteen bots.
  - [x] The page as 0.13.28's, side by side to the pixel (`rebuild/measured/domino.md`): the
        tables strip and New table, the room, the table, the line laid as it lays it (turning at
        9.5 tiles' halves, doubles across), the seats, plates and turn rings, the cube, the
        rack, the controls and covers, the ¡Doblo! offer, the hand's end; the Games menu line
        (NEW); the floor's card first among the table games (NEW, PAIRS OR SOLO, its name in
        Archivo Black), side by side.
  - [x] Its sounds (`measured/domino.md`): the tiles, the opening tile, the slam and the
        shuffle made sample for sample as 0.13.28 makes them, each tile placed toward who laid
        it and sounding as it lands; the table's knock, all-in and chips for a pass, a ¡Doblo!
        and an accept, my turn's bells, a win's; heard side by side with 0.13.28 at one table,
        watching and both sitting (`measured/domino.md`). Fixed on the way: ¡Doblo! showed past
        what everyone covered (0.13.28 shows it only up to the cap), and a refused move stopped
        any other from going (the turn ran out).
        Not the same: the table's own sounds' tails (0.13.28's differ between the two sides
        after the first 25 ms), and its all-in's shove is brighter than the rebuild's (the
        poker table's sounds: to look at). (Since: the all-in rebuilt, in the room, and 0.13.28's
        soft clipping found, `measured/cardsounds.md`. The table sounds' 0.4 here, read before
        it was known, heard again by their quiet samples at a game the probe played with three
        bots, both apps watching: passes from the side seats 0.395 on 0.13.28, 0.398 on the
        rebuild.)
  - [x] A ¡Doblo! from both sides, side by side with 0.13.28 (Olive and Reba doubling against
        each other): the doubling side's banner on the felt, the answering side's panel, their
        words lit orange; the cube's ring gold only when it's my side's (watching, teal).
  - [x] Solo side by side (El Malecón): four in Solo pass and don't draw (the rebuild let them:
        fixed, with a test), the pozo on the felt, Draw's words, "· drew", "sitting this one
        out", the draw's sound as loud as 0.13.28's, the felt's Solo words.
  - [x] A ¡Doblo! watched (the banner, as the doubling side's) and put to me as the next in
        turn (my tiles bright, my time on the bar), side by side.
  - [x] A Chiva, a Capicúa and both, on 0.13.28's screen: a development server (the rebuilt one,
        `PYR_DEV_DOM_OVER=capicua`, `chiva` or both, debug builds only) makes every hand won by
        a dominó one, and 0.13.28 watched and played them (Pairs and Solo, ×1 and ×2) beside the
        rebuild. Its hand-end box, measured on lossless captures, settled frames, side by side:
        black 200 (not 217); the how 12.5 above the middle (its edge's centre of mass on
        0.13.28's to 0.1 px), bold 24 gold2 edged dark (glow_text, black 120; not plain bold
        22); a Capicúa or Chiva's box edged ember, its how bold 28 gold2 lit ember round (2 px);
        the line 18 below: "Olive & Chucho · pot 400 · +150% bonus · ×2" (the bonus was
        missing); a tranque's line 14 under the box, and in Solo
        "(P1: 52  ·  P2: 15)" (the rebuild named them). All fixed (`result_line`, with a test):
        the box now the same to the pixel but for the tiles under it. Mine called out as before
        ("¡CAPICÚA Y CHIVA!", +385 or −100); the ¡Capicúa! achievement's toast; the words
        "Chiva & " in 0.13.28's binary never came on its screen in any of this.
  - [x] The newest tile glows on after the hand's over (the dominó that won it, under the
        result), as 0.13.28's: the rebuild's stopped at the hand's end (Nov 14, side by side).
  - [x] The tiles' shadows (Nov 14, lossless captures of both apps watching the same hands, 43
        hands): 0.13.28's tiles have a shadow down and to the right (3 across and 4 down under
        one in my hand, its depth 2; on the line about 0.9 and 1.3, its depth 0.6, so the depth
        and the shadow show under a tile by turns as the line falls on the pixels), and a line
        tile's edge is a single lighter one (201, 188, 157). The rebuild had no shadow and a
        whole pixel of depth under every tile: now 0.13.28's, the light or dark row under each
        row of tiles the same as 0.13.28's in every hand since. The line sits 0.6 above the
        felt's middle and 0.2 left of it, as 0.13.28's (to a tenth of a pixel).
  - [x] The rest of the felt, side by side on lossless captures (Nov 14): the newest tile's gold
        edge is just outside it (round its depth and shadow), its glow 26 round (the rebuild's
        was inside the tile and 31 round); the plates' boxes 176 wide and black 185 (175 and
        200), the side plates half a pixel out (96 off the table, their names where 0.13.28's
        are to the pixel); "N pips left" in a grey of its own (white 150, not the warm muted);
        "Pot 400" a pixel lower; the cube ringed white (2.5) while it's open, its "2" brown
        (42, 16, 4) a pixel higher, and a tile's shadow under it. All fixed. Left: the side
        plates' faces half a pixel left of 0.13.28's, the felt under the table a shade darker
        and the content area's top corners darker (single-digit levels).
  - [ ] Left over on the line: 0.13.28's tiles bleed a faint line (8%) of their edge out on
        their top and left, and its pips fall a little differently on the pixels (within a
        pixel). And once in 30 hands its line sat 2.1 px higher than the middle of its tiles'
        middles puts it (both times a line that had only gone up from the first tile): not
        explained.
- [x] Poker: the suits on bot faces and card pips (0.13.28's are one smooth shape each; the
      rebuild's are 0.13.0's circles and polygons), the Shark's crown and star
      (`measured/newtable.md`, `measured/cards.md`).
  - [x] Bot faces: the suits as 0.13.28's shapes (traced at 6x), one near-white shape with a dark
        shadow; a Shark (only a Shark) wears 0.13.0's fin, the violet ring and a star in a soft
        violet glow over the top, with a small one on the ring either side, drawn again with
        egui's own tessellator against 0.13.28's picture and checked in the app at 3x (Which bot?
        and a seat: the same to the pixel but for the discs' edges). Which bot? shows the faces
        as the level picked has them, as 0.13.28's does.
  - [x] The cards as 0.13.28's (`measured/cards.md`), measured with both apps watching one table
        at 3x, the same cards side by side: the body (its edge a 79th of the card, the face
        shading white to warm white), the rank in Barlow Condensed Black a fifth of the card
        high, its red (204,31,46) and black (23,25,31), pips lit from above (1.15 to 0.875 of
        their color down each), laid out as its board (rows 0.2155 in, a 7's and 8's halfway,
        a 9's and 10's four rows evenly), aces one pip 3/8 across; jacks, queens and kings in
        its gold frame (three golds down it, a fine line inside), the figure cut by a gold line
        slanting through the middle with a small gold diamond, the suit small in the corners;
        backs with the painting in a white margin. No small kind of card (a seat's shown cards,
        a history's hands: whole faces), a seat's badges give way to its shown cards. To the
        pixel but for the edges' softness and the figures (0.13.28's softer: fewer texels).
        The four-colour deck in its colours (clubs (27,128,69), diamonds (28,99,196)).
  - [x] The hand's name on the board and the bots' speech bubbles stay full size on a small
        table (0.13.28's: 1.19 times the rebuild's at 1280x800, the table's scale 0.84).
  - [x] Bots think and bluff like people (0.13.26), measured off 0.13.28's Medium bots at two
        tables (`measured/bots.md`: each turn's think by what it ended in, betting street by
        street) and played again in a simulation of the same tables: a bot's time comes from how
        hard its choice was (its hand against the price, or against a hand worth a bet) and
        what's riding on it, not from what it does; rags go in the least time; a trapper acts
        out a long think over a monster now and then. 0.13.28's medians (fold 0.60 s, check
        1.00, call 1.20, raise 1.80-1.98) and long thinks (two in five ending in a fold) come
        out within a few tenths and points. The preflop raiser bets the flop (0.13.28: 75%; the
        simulation 73-85%), draws are bet and raised, a missed draw fired on the river heads up,
        the Hard and Expert bots check-raise a bluff now and then, a maniac bluffs far more than
        a rock and a rookie hardly ever. Before the flop they play as before (VPIP and PFR as
        0.13.28's, bot by bot). Genius (Shark) keeps its own (it had all of these).
  - [~] Table sounds (0.13.6: chips that ring, cards that slide and snap, the felt, the rail, a
        better win), recorded off 0.13.28 at a table of bots and measured
        (`measured/tablesounds.md`), made again in `engine/src/table_sfx.rs`: fresh each time as
        0.13.28's are, from what each is made of (the chips' clicks and their four partials, the
        rail's 120 Hz knock, the slides, the snap, the felt; the bells' exact notes and timing),
        each measured against 0.13.28's over many takes (partials, decays, click counts and
        gaps, band levels over time) and as loud as 0.13.28's at the same settings (within 1 dB,
        at 0.13.0's cue volumes, which 0.13.28 keeps). The table's cues change everywhere they're
        used (roulette's chips are these chips on 0.13.28 too). As 0.13.28: the blinds' chips 0.1 s
        after the deal, an action's sound 40 ms after the board's card it brings, a time bank's
        a turn's last seconds ticking at one of two pitches and its time bank's at the other
        (`Cue::TickUp`; which one a turn starts on followed nothing watched, so it's a toss), and
        Time out's new knocks and bells (E5, C#5). Checked side by side: both apps watching the
        same table, sound for sound (`work/ui/ab.py`): the same latency (57 and 60 ms) and within a
        few dB in every band over a sound's first 0.3 s; and both seated, running their clocks
        out (the bells' levels by the same measure on both). The Ember profile plays them the same.
        The ticks fitted again to their own shape (F#6 and A6, each partial at a chance phase, its
        decays and level: 98.5% of each 0.13.28 tick explained so). A rabbit hunted at a table
        both apps watched: no sound for its cards on 0.13.28 either, the pot's chips before it
        and the next deal 7 s after the same on both (Nov 14). A Bomb Pot played by both: below.
        Heard again closer (Nov 14, `measured/cardsounds.md`), once baccarat side by side showed its
        cards weren't 0.13.28's, then at a bot table both apps watched with every event timed: what
        that check (four windows, pan-free) missed, now made as 0.13.28's. Its cards (dealt, turned,
        folded) are in a quiet stereo room, measured off its stereo (four combs and two all-passes a
        side, 99.8% of the difference explained; fed the card unplaced, louder on the far side); its
        chips and knocks aren't. Its slides are noise through a resonance that moves over the slide
        (a dealt card's rising, folded cards' falling; the top end held to 24 kHz, where the
        rebuild's stopped at 12); a card off the casino's shoe lands as its slide ends (88-119 ms,
        each its own) where the hand dealt at poker has a thump 42 ms in (two cues on 0.13.28:
        `Cue::Card` now beside `Cue::Deal`); a turned card's click is a 1.4 ms burst through 1.73,
        3.18 and 5.04 kHz over a bright floor; the felt under the cards and the chips has the
        cloth's body (150-600 Hz, 14-21 dB short before); a stack's first click comes 4-5 ms after
        it meets the felt, its rattle bright to 20 kHz. Each against 0.13.28's mean spectrogram,
        band by band in 5 ms steps, within 1-2 dB where it carries. It places the seats' sounds less
        far out than 0.13.0's 0.7: checks and chips 0.533 out from the side seats (each bet's chips
        0.04 either way), folds as far and all 0.033 to the left,
        and it finishes each table sound by turning it down to 0.85 if louder, then softly
        clipping each side (tanh), so its loudest is 0.691 and loud moments are bent (from a side
        seat the far side is 0.553 of the near where quiet, 0.634 at the loudest: first taken for
        where it was placed, then found sample by sample, within 0.005 of tanh). Now the same in
        the rebuild (it had scaled sounds down to 0.691, 1.8 dB quieter in the body, and placed
        them where the loudest samples said, 0.9 dB short of 0.13.28's 5.15 dB), the check's
        knock, the turned card and the fold refitted to it. And a hand's sounds play as one clip: one by one,
        the second waited behind the 40 ms the speakers already held (an action's sound came 44 ms
        after the board's card it brought, where 0.13.28 lands it with the card's click). The pot
        heard too (105 pots): the push the same every time, through the slides' resonance rising
        1.04 to 2.13 kHz, faded out by 493 ms over a quiet tail; three stacks of four chips 520,
        660 and 790 ms on, every time, each click softer, no rattle or knock under them (the
        rebuild's: one darker 560 ms slide, stacks of two to four as loud, 115-170 ms apart); the
        push placed halfway toward the winner and the stacks further out than the bets (R/L 2.3 and
        5.1 dB from a side seat; the rebuild's 4.1 throughout); folded to, the pot 38 ms after the
        fold, and at a showdown the push, the shown cards and the action together (the rebuild had
        the fold and the pot together, and a showdown's action 40 ms late, as at a street, where
        0.13.28 does delay it). The all-in heard too (66, the
        probe going all in): a bright 360 ms shove rising 505 Hz to 1.14 kHz, a thump and about
        thirty chips from 360 ms, softer and softer, now and then two together, over A1 and E2
        from 320 ms, cut off at 1.397 s; all in the room, fed 4 dB hotter than the cards; the
        shove 1.2 times the seat's pan out, each chip within 0.39 of there, the swell in the middle
        (the rebuild's: a dark shove, twenty chips from 355-420 ms as loud, a quieter E2 to 1.5 s,
        no room, one place). Someone else's clock heard too (Nov 14: a player that never acts, at
        the middle seat and at both side seats, both apps watching; 35 turns, 200 ticks, 39 banks,
        12 time-outs): the ticks as loud (0.3 dB), as late and placed the same (from a side seat
        the near side 1.70 dB up and the far 3.22 down on both), the turn's and its bank's at the
        two pitches, which first a toss on 0.13.28 too (low 30 turns, high 36); its time bank's bells
        struck 95 and 190 ms after the first (the rebuild's at 98 and 199), spread 0.15 either way
        of the seat and as loud at their loudest from any seat (the near side no louder from a side
        seat than from the middle), now each bell on each side within 0.2 dB at all three seats
        (and in the app, at the right seat: 0.16 dB, struck 95.5 and 190.4 ms on);
        the time-out when the clock's run out before the fold comes, on both, its bells 270 and
        430.5 ms after the first knock (the rebuild's at 245 and 394), now the same, and its knocks
        as loud as 0.13.28's in the middle (the second nearly as the first: the rebuild's had been
        2.7 dB softer), so that from a side seat it's turned down when it'd go over, as 0.13.28's
        is (0.3 to 2 dB, time by time; within 1.2 dB of it at both sides). And seated (Olive and
        Reba each running their own clock out): my turn's E6 111 ms after its A5 (the rebuild's 118)
        and the two spread as the bank's (A5 0.09 to the left, E6 0.09 to the right), now within 0.4
        dB a side; my hurry two A6 bells 120 ms apart, the second a little softer and longer (the
        rebuild's one), each fitted (99.85%), now within 0.4 dB. The shown hands heard too (16
        showdowns, both watching): on both one card turned a showdown, the first hand shown's, at
        its seat, its snap 33-34 ms after the last action's first click. And the check again (25
        checks with nothing else sounding, both watching): the rebuild's padding's rustle had been
        9-14 dB too bright over 1 kHz from 5 ms on (what had looked like 0.13.28's first 10 ms
        being brighter was a check with another sound under it), now its tap, rings and rustle
        fitted band by band over the first 40 ms (within 3.6 dB, most within 2) with the knock's
        strength, so it's at the table's most as often (two times in three from the sides); in the
        app after, side by side, from 5 to 40 ms within 4 dB a band but 700 Hz early (+5.4).
        The all-in again (Nov 14, 40 of the probe's, both watching): 0.13.28's third poured chip
        lands at 400 ms whenever the second did (35 of 42 at 396-401; the rebuild's 395-421), its
        pour leaves only the room by 720 ms (the top bands dying 0.35 dB a ms, the side as loud as
        the middle), where the rebuild's thirty chips' longer rattles rang on 15-30 dB over it, and
        its swell leans left (0.55 and 0.68 dB) from the side seats as from the middle, so it's
        not in the room: now all three so. And chip by chip (27 of 0.13.28's lone all-ins): its
        pour isn't random after the third: the fourth 6-21 ms after it, the fifth at 431-446 ms
        whatever the fourth did, one time in two another just after, the next at 457-470, then
        about 15 ms apart and less, each chip's time spreading no more than 13-14 ms (the
        rebuild's wandered, 22 by the end), twenty-five or so, the last at 700 (683-712); its
        third chip 2.6 dB softer; and its swell rings on in the room after the cut (46 dB under
        it). Now the same (in the app, 14 of the rebuild's: the fourth at 413.8 ms, the fifth
        437.4, the 22nd 662.0, to 0.13.28's 414.9, 438.4, 661.4), the swell in a room of its own:
        its ring after the cut 5 dB under 0.13.28's, in the middle where 0.13.28's leans right
        (1.3 dB at 55 Hz; 46 dB under the swell, below hearing at any ordinary level).
        My win heard closer (Nov 14, heads-up, each folding at once: 64 of 0.13.28's own wins, 61
        of the rebuild's): its bells 72 ms apart (the rebuild's 77), 0.28 dB softer, and spread
        left to right, 0.345 either way of the win, 0.138 a bell (R/L -3.1 to +3.1 dB; the
        rebuild's all in the middle); its sixteen chips from 380 ms every time (the rebuild's 14
        to 20 from 370-420), each 5% sooner after the last and 0.48 dB softer, each anywhere
        within 0.39 of the win (the rebuild's all as loud, in the middle): now all so; in the app
        after, 25 wins each, the bells struck within 0.1 ms of 0.13.28's, as loud within 0.1 dB,
        placed within 0.13 dB, the chips within 1-8 ms, spread the same, within 1 dB. (Its bells'
        rings swing, about 180 ms a swing, 1-4 dB, deeper on one side: below.)
        Not matched: the clock's own room: on 0.13.28 a tick's
        tail goes wide 15 ms on (the rebuild's a faint echo in the middle) and the bank's bells
        drift right after 50 ms, the same at every seat (the last bell from 1.3 to 6 dB right),
        their sum as loud: not the cards' room, not an echo, not found. My win's bells (26 wins,
        each bell's envelope per side against the rebuild's): every one swings, about 180 ms
        a swing at every note (up 0.5-1.2 dB by 30-60 ms, down 1-4.7 by 110-150, up 1.5-4 by
        200-240), deeper on one side, which side by note; as if a second part 5-6 Hz off the
        note, 0.05-0.22 as strong. A room with moving delays (weak to a click, building under
        a held note, wobbling) fits all three; the rebuild's bells ring steady.
  - [x] The casino games' sounds as 0.13.28's (`measured/casinosounds.md`), heard off it game by
        game and taken apart into its own files (`work/ui/decomp.py`): the casino's cues play its
        `c_*` files (dice, Keno, roulette, craps and blackjack heard: which file, when, how loud,
        where), turned down to 0.9 when louder, placed by turning the other side down 0.7 of the
        pan; the table's own sounds (chips, cards) fresh as the poker table's. Pyr Sevens and Ember
        Dragon play the slots' band (0.13.2's "new slot sounds"): the reels' stops climbing a
        pentatonic, each sound's file and loudness as heard (the free spins, the big wins, Ember
        Respins, the dragon growing, All or Nothing). Plinko's pegs and buckets are 0.13.0's own
        helpers as 0.13.28 used them, sample for sample (a peg's pitch by its row, a bucket's by
        its place). The rebuild taken apart the same way at dice, Keno, Pyr Sevens and Plinko: the
        same files at the same gains, pitches and places. A Bomb Pot both apps sat in (Nov 14):
        the wheel's launch, its peg clicks (the same 50, each within 5 ms), the landing and the
        prize's chips, the fuse's hiss at ten seconds, the last five ticks and the bang, each
        within 0.3 dB of 0.13.28's (the bang's top octave 3.7 dB under, cards dealt over it).
        The Bonfire's draw seen and heard on both (Nov 14, 21:08, filmed side by side: 5 people,
        a Spark, three Blazes and the Grand Ember): the same show to the frame (the title, the
        pool, the Spark flying left, each Blaze's reel landing and its prize at 10.57 s on both,
        the Grand Ember's reel, the crown and the same fireworks in the same places, "And you won
        a ..." for each viewer, their own row ringed in gold, the next fire after it) and the same
        sounds (the boom, the Spark's coin, each Blaze's reel spinning and stopping, the wheel,
        the jackpot and my win, each 0.13.28's own file at the same gain, within 40 ms of it);
        only 0.13.28's boom 136 ms later, as its window stood still for 0.27 s while the show
        came up (its picture being loaded, no frames drawn). The names rushing past on the reels
        go round in the same order on both (each landing on the same winner at the same moment);
        here both drew the show at 4 to 8 frames a second, so the films catch them at other names.
        Not heard, so by the rule: Ember Dragon's jackpots, a slot's All or
        Nothing win. Ember Dragon's big win, heard on both (Nov 14, 200 spins each with "a big
        win stops it"): an Ember Respins' 72 times on 0.13.28 (EPIC WIN), 15 times on the rebuild
        (BIG WIN): the respins' jackpot, coins and ticks, their winbig, then the big win's tier-up,
        count and slam at the level's pitch, each file at the same gain on both (0.465, 0.304,
        0.441, 0.598 and 0.595) and the same spacing within a tenth of a second. Baccarat heard on
        both (Nov 14, Salon Privé, ten coups): its cards at the same times within 50 ms, dealt at
        0.55 and turned at 0.7 as 0.13.28's; the cards themselves now 0.13.28's (the table's sounds,
        above). The Remastered machines' stops: they climb each
        machine's own scale (above, Reel Row Remastered). All or Nothing that misses, heard at
        Dragon's Hoard on both (Nov 14): the fuse as the dial starts, cut at 0.900 s to the sample
        on 0.13.28 (0.13.0's fuse's length; the rebuild played the whole 1.02 s file, now cut
        there too, the Bomb Pot's with it), the table's fold as it lands 3.24 s on, as loud on
        both (the "bright short sound a second in" noted at Ember Dragon's was the fuse's cut).
  - [x] Staff titles on seats (0.13.4/0.13.6), as 0.13.28's (`measured/tablefeatures.md`): the
        seat's `badge` (`owner`, `game_master`, `ambassador`, none when hidden), the server
        sending it (with the MMRs) and `hide_title` (a change shows at once); "Show my title" in
        the table's menu for staff, its notices, the prize box after the separator as 0.13.28
        has it. The pill (GAME MASTER for the Owner too, AMBASSADOR) to the pixel at 1× and 3×.
        The emblems over the picture, traced off 0.13.28 drawn three times over with the title
        and without (the winged shields with crown or gem, the Ambassador's silver shield, the
        glows), and their moving parts filmed at 1× (a 3 s beat, nine rays turning 20° a second,
        sparkles in turns): side by side at 3× they look the same; the shapes are drawn again,
        not 0.13.28's to the pixel, and the sparkles' places are the rebuild's own. At the
        casino's table games 0.13.28 shows no title: the Owner seated at blackjack and at
        baccarat has only her name's pill, on its screen and the rebuild's (Nov 14).
  - [x] The level badge's ring in its tier's colour (Ember bronze, Flame silver, Blaze gold...),
        read off 0.13.28's seats.
  - [x] Slower wins (0.13.4), as 0.13.28's (`measured/tablefeatures.md`): its server waits 7 s
        after a showdown (3 s after a fold) and 7 s plus the board's time after an all-in; an
        all-in's board shows the first street 1.8 s on, each next 2.1 s after, the win 1.75 s
        after the river. (The street's 2.15 s had been read off the server, whose 0.2 s tick
        can't tell 2.1 from 2.15; heard on 0.13.28's app, 57 runouts, each next street's sound
        2.09-2.12 s after the last, the rebuild's 2.14-2.17: now 2.1, and in the app after 2.09
        and 2.11, 0.13.28's beside it 2.10 and 2.15.) The win: the pot's chips gather in its middle, stay 0.65 s, slide to
        the winner in 1.2 s wherever they sit; the ring and "+N" come in from 1.45 s, the "+N"
        rising 25 k; the name's pill fades from 5 s, the ring and "+N" from 5.55 s. Filmed
        beside 0.13.28's with the other apps stopped so each drew at full speed (six all-in
        hands each): the streets within a frame, the slide's fitted start and length (0.62 /
        1.19 s against 0.63 / 1.21), the "+N"'s fade and rise to the pixel and frame, the
        fades within 0.07 s. Not filmed again since: the Bomb Pot's crown win comes 4.4 s
        after the last hand's win is shown, which the slower board makes later on the clock
        (0.13.28's does too, as far as the reference measured goes).
  - [x] The casino chat's round button at a poker table, seated or watching (as at the table
        games; not on the floor or the poker room's lobby), to the pixel; its panel the same.
  - [x] The buttons before my turn (0.13.4) and Out of chips with Rebuy (0.13.22), as 0.13.28's
        (`measured/tablefeatures.md`): Check / Fold, Check, Call any; Fold, Call N, Call any
        once someone's bet, a raise taking the tick off Call N (checked at a three-handed table
        with two 0.13.28 apps); diffed with 0.13.28's at 1280×800 and 1600×1000, plain and
        ticked, to the anti-aliasing. Out of chips: the panel, Rebuy, Leave seat and the gold
        + Add chips, diffed at 1280×800 (Rebuy under the pointer too).
  - [x] The table's top bar (0.13.22) as 0.13.28's: Sit out / I'm back / Away and + Add chips,
        then icons (the hand log and Last hand, the sound, fullscreen, ☰), and the ☰ menu in
        0.13.28's order: Auto top-up, Straddle, Auto-muck, Drop a prize box (staff), Streamer
        mode..., Keys..., Leave seat, Close this table... (the owner). Diffed with 0.13.28's.
  - [x] Straddle (0.13.4, `poker_straddle`), Rabbit (0.13.4, `poker_rabbit`), Add chips any
        time and Auto top-up (0.13.22, `poker_top_up_anytime`), closing a table (0.13.4/24), as
        0.13.28 has them (`measured/tablefeatures.md`: its requests captured from its app, what
        its server sends from the rebuilt app's frame log, the timings from both):
        `straddle {table, on}` (the app keeps the box per table in memory, as 0.13.28's);
        the first after the big blind posts 2 big blinds (`posted … "what":"straddle"`), acts
        last with the option, a raise to 2 straddles at least; never heads-up. `rabbit {table,
        hand}` → `rabbit {table, hand, by, board, had}` to everyone, once; the next hand 7 s
        after it; the board is the deck's next cards with a burn before each street (the
        test checks two of 0.13.28's own shuffles give its boards). "Rabbit" in the middle
        for everyone at the table after a hand over before the river; the cards turn over
        one by one (0.45 s apart, 0.36 s each) light blue with a blue rim under "Rabbit
        hunted by …", then small in a panel when the next hand's dealt, gone 14 s after (its
        last second fading): filmed beside 0.13.28's at 30 fps, the same frames to one or
        two. `top_up` in a hand: kept on the seat (`pending`, "+400" green at the plate's
        right, for everyone; pointed at, 0.13.28's "Chips on their way: they join the stack
        when this hand is over."), on the stack when the hand's over; the window as 0.13.28's
        (stack · most · chips, Top up to …, +20/+50/+100 big blinds that fit, the slider and
        Add, the in-a-hand line, Auto top-up). Auto top-up (`poker_auto_top_up`, 0.13.28's
        setting) tops up to the most whenever I'm not in a hand. `close` → `closed` to
        everyone ("… was closed: the chips at it went back to whoever had them."), a hand
        called off with each getting back what they started it with; the menu's "Close
        {table}?" (who's sitting, Close the table / Keep it open) and the lobby's Close →
        Close it now for the owner (`TableSummary.owner`, as 0.13.28 sends it). The 0.13.28
        app on the rebuilt server: its straddle posted and read ("Friend posts the straddle
        (40)"), its rabbit turned over, its chips added in a hand shown waiting and then on
        the stack, its Close closing. Better than 0.13.28: its server refused its own "Top up
        to the most" after a bet in the hand (it counted the stack the hand started with);
        the rebuild takes it and gives back at the hand's end whatever wouldn't fit. Found
        on the way (0.13.0's, fixed): standing up after folding in a hand gave back the
        chips already put in the pot.
  - [x] The table grows and shrinks with the window (0.13.2/0.13.6), as 0.13.28's, measured at 55
        window sizes (`measured/scaling.md`): k = (width/1150).min((height − 180)/620), 0.72 to
        1.6; the bar under the table 124k, the room for the seats 78k; pictures, plates, cards,
        badges, pills, the pot, the meter, the buttons and their words all k times (corner
        radii, shadows and the 16 to the window's edges not). 0.13.28's action bar: Fold 144,
        Call and Raise 184, 58 high, 12 apart, the words 20 / 17.5 / 15.5; the amount row 28
        high (presets 56 wide, 60 apart); my cards 104 wide (0.13.0's 96), the meter under them
        kept 7 over the bar; the board's cards a·0.22 to 150. Diffed with 0.13.28's at 1100×700,
        1280×800, 1600×800, 1600×1000 and 2560×1440: the felt, seats, plates, cards, meter and
        buttons fall on 0.13.28's pixels (what differs is the hand: cards, names, faces).
  - [x] New table (0.13.4/0.13.22) as 0.13.28's, measured: the High roller blinds (500/1K to
        25K/50K), a picture of the table with each seat's bot (who and how good, × to take one
        away, Fill the seats, Clear), and Which bot? (How good, then Anyone or one of the 20 by
        name, the ones sitting greyed "Ace's at this table already"); the same at a table's
        empty seat; a server without `poker_pick_bot` gets "Add a Medium bot", one without
        `hard_bots` no Hard. Compared with 0.13.28 to the pixel but for the suits on the faces.
        `create`/`add_bot` with `who` as 0.13.28 sends them (taken off it; Anyone sends none).
  - [x] Bot levels (0.13.7): Easy, Medium, Hard (new: between Medium and Expert, look level 20,
        first MMR 1,075), Expert, Shark; their wire names stay rookie, regular, hard, shark,
        genius, and so do the ratings' ids (`bot:shark:…` is an Expert, as 0.13.28 keeps them).
        Tags EASY/MEDIUM/HARD/EXPERT/SHARK BOT; an Expert has no fin, a Shark a violet ring
        (168,122,255) and its star (above: Bot faces). Apps without `casino_0_13_7` (0.13.28's
        cap) are told a Hard bot is a Medium one, as 0.13.28's server tells them; the rebuilt app
        sends it. New tournament: the five levels (Hard where the server has it).
- [x] Keys for every game (0.13.26): a Keys button on every game's top bar (lit while open, where
      0.13.28 has it: left of the sound), Keys in the casino's menu bar, Keys… in a poker table's
      menu: the Keys window as 0.13.28 has it, measured (its moves, words, keys, colors, the ×
      drawn as two strokes, every place to the pixel, the list half the window and 141 more), the
      game it was opened from first, "(this game)". Click a key and press another (Ctrl, Alt,
      Shift with it), two a move; a key another move of the same game had moves over and it says
      so; × takes one off, ↺ puts a move back, one button puts every key back; Esc stops
      waiting. Kept as 0.13.28 keeps them (`casino_keys` in the settings, only what's changed,
      0.13.28's names: tried, `{"chip.bigger":["Ctrl+Shift+W"]}` both), so a Pyr updated from
      0.13.28 keeps its keys. Every game's keys go through it: the four slot machines (spin, bet
      less and more), blackjack alone and at the tables (H S D P, Enter, R rebet or clear),
      baccarat (Enter, Backspace, R), roulette (Space or Enter, D, Backspace, R, Ctrl+Z against the
      house), craps (Space throws or says I'm ready, Backspace), Dice, Keno, Plinko, the chip rack
      (Left and Right), poker (F C R, 1 to 5 the amounts, Space held to peek in streamer mode).
      Buttons and hints show the key as it is now ("Roll  (Space)", "Hit  (H)", poker's corners,
      "· Space" under a table's button). Never while typing, nor while the window's open. Tried:
      rebinding, Up/Down, Left/Right, Space at Dice; tests. (Dominó's "Pass, or deal me in" is
      in the list and waits for Dominó.)
- [x] Emotes that move (0.13.23): fourteen (rofl, river, mindblown, rage, shades, rain, fire,
      dance, clown, fish, popcorn, salty, sleep, chicken), sent as 0.13.28 sends them (`e:<name>`,
      read off the frame log) both ways (tried: 0.13.28's to the rebuild and the rebuild's to
      0.13.28); their sheet carved from 0.13.28; the picker's "Moving" under the stickers with
      0.13.28's words, each standing still on its picture and acting when hovered; the poker bar
      as 0.13.28's (GG, Nice, rofl, rage, shades, ALL IN). Each act filmed in 0.13.28 at 60
      frames a second and fitted picture by picture (`rebuild/measured/emotes.md`): pictures and
      their pace, sway, turn, hops, shakes, the ring, the falling shades, fire's blaze, a tenth
      bigger than a sticker; the Zs as 0.13.28's to the frame; the other little things as many,
      as big, where and as fast (0.13.28's are the same every time, worked out from the time:
      so are the rebuild's, from its own numbers). Better than 0.13.28: the first one at a table
      shows its face at once (0.13.28's came without it for about a second).
- [x] New cards and backs (0.13.22): Meshy's court figures, ace of spades and six backs (carved
      from 0.13.28); every face-down card in the back picked, and a back picked while sitting
      shows at that seat at once (Blue: "dealt green after picking red")
- [x] Congrats / buy a drink on a big win (0.13.7), as 0.13.28's (`rebuild/measured/cheers.md`):
      a big win of 100 times the bet for 10,000 chips or more (a jackpot, a million up) has a
      moment for three minutes (its `cheer` on the big win); everyone else in the casino gets
      the banner for 12 seconds with Congrats! and Buy a drink · 5,000 (Congrats sent, Drink
      bought once clicked; the banner as wide, its rim 2), the winner a toast for each (in the
      casino; one away gets them on coming back, as 0.13.28's); 0.13.0's banner, 5 seconds, for
      the other big wins. 0.13.28's refusals word for word; apps before 0.13.7 are told none of
      it. Checked side by side with 0.13.28 (same server, same banners: pixel for pixel, each
      state; the tooltips; a big win without a moment; the winner's toasts), and 0.13.28's demo
      (`PYR_DEMO_CHEER=1`) is the rebuild's too.
- [x] Table invites (0.13.6): "+ Invite" on the top bar of every blackjack, roulette, baccarat and
      craps table (left of the rounds checked) and beside a poker table's Lobby, "Invite someone
      here to this table" (not at a tournament's table: 0.13.28's Bomb Pot table has none, and
      the rebuild had one there; fixed, Nov 14); its list as 0.13.28's (Invite to this table, Look for someone, everyone
      here online first, "(offline)", 600 wide, scrolls past eight; never me, bots or anyone I've
      blocked); "Invited Olive to the table". 0.13.28's words both ways, taken from its app and its
      server (`invite_to_table {uid, table: {game, id}}`, `table_invite {from, table, name}`): its
      app invites on the rebuilt server, its server's invites reach the rebuilt app, and Join goes
      there. The server as 0.13.28's answers (tried on it): not to me, a bot, someone blocked
      either way, or the same person again within 20 seconds; anyone else, online or not; "that
      table's closed". Shown where the server has `voice_invite` (0.13.28 names no feature for
      it). The card in the corner (0.13.28's, measured: 332 by 126 at the bottom right, its bar
      running down the minute, Not now and Join), the same card for an invite to a voice channel
      ("invites you to 🔊 Lounge", which the rebuild had at the top right, drawn its own way), and
      Invite to 🔊 Lounge under Call in someone's menu, as 0.13.28 has it. Better than 0.13.28: two
      cards no longer overlap. Volume for the games (0.13.4): the speaker on every game's top bar
      ("Volume") and Volume at a poker table open GAME VOLUME's slider, Sound off and "Every game
      here, poker too. Pyr's other sounds follow Settings → Sounds."; kept as 0.13.28 keeps it
      (`games_volume`), on top of Pyr's sounds (tried on 0.13.28 by its sound: half and half, a
      quarter); Sound off for every game, poker and the Bonfire too. The keyboard on a game's Keys
      button drawn as 0.13.28's (smaller than the menu bar's, in the middle).
- [x] No freezes from reading or writing Pyr's state in the middle of drawing it (0.13.2: "Playing
      craps no longer makes Pyr stop responding"; 0.13.5: the games' volume froze it): a notice
      raised while a page draws (roulette, baccarat and craps setting bets to fit a table, 0.13.0's
      code) waits for the frame to finish, and so does the games' volume moved; the invite list
      and the volume take what they need from the frame. (Found here: inviting froze a test Pyr.)
- [x] Mini-game backgrounds (0.13.4), bonus games clearer (0.13.6), Keno and Dice tweaks
  - [x] Reel Row's twelve mini games side by side with 0.13.28's (each bought on both, played
        through): 0.13.28's scenes (the places only, nothing of the pieces painted in); the
        Champagne Tower in the middle of its stage; the Treasure Match's chests in the middle
        (90 wide at least, the tally beside them); "GOOD LUCK" before the first step; at the end
        the game dimmed and the total in its middle. Cargo Run: the rocket flies the route drawn
        in the picture, its marks along it (10×, 50×, 100×, 250×, 720× BLACK HOLE), a multiple
        as far along it as its log is to 720's (the marks fall where 0.13.28's do, to a pixel),
        the way flown in gold, the cargo delivered where it got to, the panel's words ("PRESS
        LAUNCH", "CARGO WORTH", "CARGO DELIVERED") and the new description. Candy Grab: one
        claw, the machine's own and bigger, on a carriage riding the rail; across to its place
        (five along the pile, a go to every third: 0.13.28's to the pixel at two sizes), a light
        in the candy there, down, closed on what it caught, up, back; its idle sway as
        0.13.28's. Ice Fishing: one place to fish, the picture's pond, ripples while the line's
        in. Casts and goes left big, as lamps. Better than 0.13.28: what's won stays readable
        over the claw's carriage (0.13.28's carriage hid it). Not seen: the Cargo Run's route
        past 281× (taken as straight from the 250× mark to the black hole: the marks' places
        agree with it).
  - [x] Ember Respins (0.13.6), side by side with 0.13.28's: over the board a plate as wide as
        the board (620 at most), RESPINS LEFT and three big lamps (lit, or grey once used),
        the board's total, the spots; SUPER ×3 under RESPINS LEFT in the Super ones; RESET TO 3!
        over the lamps' middle whenever a fireball lands (rising and fading over a second); under
        the board "3 respins left · a new fireball puts it back to 3" (1 respin left, singular),
        gone once they're over. Measured at 1100, 1280 and 1600 wide.
  - [x] Keno (0.13.7): a win counts up to its total (about a second, slowing to it) in bigger
        words than a loss's (26 to 21), and is called out "1 OF 1 · A WIN"; playing by itself it
        waits 2.65 s after a win before the next draw (turbo too), 0.75 s after a loss (0.4 in
        turbo), from the result, as 0.13.28's (filmed: draws, waits and count to the frame). No
        sound for the count (0.13.28's recorded: none). Dice (0.13.6): rolling by itself, 0.35 s
        after a loss, 1.55 s after a win, 2.6 s after a big one (its show faded out by the next
        roll), as 0.13.28's filmed. Keno and Dice keep going through wins unless "A big win stops
        it" and it's a big one (0.13.4). Unverified: the waits at a real PC's frame rate (here a
        frame is about 80 ms, so the rebuild's came 0.05 to 0.1 s late, as anything timed by
        frames does here).
- [~] 0.13.28's words, all of them (2026-11-16, `rebuild/measured/strings-gaps.md`, tools in
      `rebuild/tools/strdiff`): its strings set beside every literal of the rebuild's, both ways.
      Done, each pointed at or filmed in 0.13.28 and matched in the rebuild: the poker table's
      tips (bar, menu with its "…", pre-action boxes, Rebuy, Add chips, Fill the seats), the
      casino's (menu bar and game bar Keys, Ember Back, Plinko's Drop a ball and Start
      autoplay, the lobby's Close), dominó ("Pulling up a chair…", the Havana regulars, its
      refusals as 0.13.28's server words them), a game's invite card (pixel for pixel), the
      attach button in direct messages; tips the rebuild made up are gone; Plinko's buttons
      don't light when pointed at. Left in the list: slot and craps words seen only in rounds
      that have to be set up (the remastered machines' callouts, "Buys off on come-out"),
      a tournament's ordinals and "Table in", the bot picker's words in New table, the
      settings search words, the add-on template and skin guide texts, the server setup
      script's words.

### New in the rebuild
- [x] Prop bets in chat, shared: one market per prop for everyone in the channel, Pyr Casino
      chips, odds from an LMSR market maker (credit: Maanix's PlayProps); the server keeps every prop,
      bet, cash-out, payout and refund; whoever opens one backs its odds (b ln n chips, back
      when settled), so props never make chips out of nothing; Meshy art
- [x] "Updating Pyr" (Blue: "sometimes Pyr just disappears for a moment ... I want some loading
      screen, while it's updating"): Pyr's window shows it from Update until the new Pyr's
      window is up, then closes; if the install fails or the new Pyr doesn't open, it says so
      and offers Open Pyr. Windows: the setup's /STAYOPEN puts the running pyr.exe aside
      (renamed) instead of waiting for it to quit; the new Pyr deletes pyr.exe.old. Linux: the
      password's asked for while Pyr carries on (cancelled: nothing changes). `PYR_DEV_UPDATING`
      shows the screen's stages without updating. Seen first on the update after the rebuild's.
- [x] Prop Bets as its own install (Blue, Nov 17: "I want Prop betting to have it's own app
      but also be an addon for Pyr. I want to choose to install Prop bets or not."). His
      choices: a program in the Pyr Library, its own window opened from Pyr like Pyropoly (or
      popped out) with every prop on the server, your bets and the odds moving live, with your
      Pyr chips; one Install gives both that window and props in chat (the cards, `/prop`),
      and uninstalling takes both; without it, a prop in chat is a line ("Blue opened a prop")
      with Install, which installs it from the Library.
      The plan: (1) Pyr shows prop cards and `/prop` only with `prop-bets` installed; without
      it, the message's line and Install (the card follows the install); (2) the program bridge
      gets props: Pyr tells the program the shown server's props, my chips and its channels, as
      they change; the program asks Pyr to bet, cash out, open, settle and call off
      (`@pyr {"op":"prop_bet",…}`), sent to the server as the card does, answered only for the
      program installed as `prop-bets`; (3) the program, `plugins/prop-bets` (Rust, egui, its own
      window in Pyr's page or popped out, the card's art); (4) the server lists the props of every
      channel I can read at once; (5) in the Library: built for Windows and Linux, endorsed with
      the new release key, published (`make-library-upload.sh`, the Keeper takes it in); (6) a
      release with the Pyr side.
      Done (Nov 17): 1 to 5. The program is `crates/prop-bets` (in the workspace, so it shares
      Pyr's builds of eframe; build it with the rest, `-p prop-bets`): Pyr's chat cards to the
      letter (art, words, odds) under Open, My bets and Settled, New prop with a channel picker,
      what Pyr said (a win, or what the server said no to) along the top; started by itself it
      says to open it from Pyr, and from a Pyr older than it (nothing heard in 6 s) to update
      Pyr. Pyr's side: told at once when it opens (before: never, with no server showing), the
      list asked for without ever answering on the drawing thread (the 0.14.0 freeze's kind), and
      a server without `prop_bets_list` (0.14.0, 0.14.1) asked each text channel's open ones,
      quietly. Checked on a test screen with a stand-in for Pyr (cards, tabs, a refusal, New
      prop; every ask read back as Pyr reads it) and the Keeper's import with test keys (Prop
      Bets in `index4.json`, endorsed; not in `index3.json`; taken in twice, listed once).
      Listing it, in a release, after `make-keeper.sh`: `KEY=… scripts/make-prop-bets.sh` (its
      files into `dist/library/files/prop-bets/`, which `make-release.sh` carries as
      `library.tar`; its listing signed and endorsed in `dist/keeper/add/`, which
      `setup-keeper.sh` takes in every time, the Keeper stopped meanwhile). Its description says
      which Pyr it needs (the workspace's version, filled in). Then end to end on a test screen
      (a test server, a test Library on localhost, a local-only Pyr build trusting a test key,
      never committed): /prop without it opens its Library page, Install, /prop and its card,
      Open (the window with the server's props, chips, channels), New prop and Settle from the
      window, a refusal said there, Close and Remove (each prop a line with Install), Install
      from that line (the cards back). Fixed from it: Install before the list came was "Something
      went wrong" (now its page waits for the list), and Close on Linux was "closed by mistake".
      Left: (6), the release, with Pyr's side (the cards follow the install, so both go up
      together); Blue's go-ahead first. Done: built into 0.14.2, and up with 0.15.0 (published
      Nov 18), where Blue bet with it the first night; Pyr Prop Bets since 0.15.1.
- [x] Voice isolation keeps a TV across the room out (Blue, Nov 17: "I don't want to hear
      Mag's mother's TV coming through his mic, it's spanish television in the background,
      remove it please"; Mag has voice isolation on). Isolation went by level only, and a TV
      talking on 15 dB under your voice at the mic went out most of the time you were quiet
      (`examples/tv_eval.rs`: a TV through a room, six minutes, you now and then): its louder
      syllables started "yours", stayed yours as long as it talked, and taught isolation its level
      as yours. Now it also listens for a near voice's deep dips between syllables (a voice at
      the mic 30 to 45 dB, one across a room 13 to 19), measured on the microphone's own sound
      (DeepFilterNet takes the room's echo out of the TV too: cleaned, it dipped as deep as you).
      Back to back, only `PYR_AB=tvgate` flipped: the TV 15 dB under you 217 -> 15 s of 289 (10
      dB under: 252 -> 21); your own talking alone the same or nearly (6 of 381 when you get
      12 dB quieter); with the TV going on under you, more of your softest words go with it (30
      -> 42 of 243, 37 -> 54 of 255); `aec_eval`'s isolation scenes: echo the same or better, the
      dips in your talking the same ones (none from isolation). Mag needs the release with it.
      Not tried yet: a real room and a real TV (Blue's or Mag's PC); `PYR_AB=tvgate` puts it back.
- [x] Prop Bets for everything, by itself (Blue, Nov 17: "add the full features of Prop bets
      ... NFL, NBA, NHL, MLB, College Football, College Basketball, Topical (ie. world events),
      even allow prop bets for Pyr Casino ... Crypto ... weather, entertainment, science, art.
      It should update itself regularly ... without requiring human intervention"; "Make it
      beautiful and impressive"; "make it mostly automated"). His choices: public data only (no
      paid sources, no model writing props), ESPN's public scoreboard for the leagues, and off
      on a server until whoever manages it turns them on. The plan and what's checked is
      `docs/PROPS.md`. In short:
      the feed's maker, `crates/props-feed` (`pyr-props`, a service on the VPS: eighteen sources
      on their own clocks, one signed file, `https://pyr.gg/props/feed.json`, and
      `status.json`); the server follows it (`props_feed.rs`, `poker/props.rs`: house props,
      backed by the casino, opened, moved, settled and called off as the feed says; the feed's
      key certified by the release key); Pyr Casino's own, made by each server from its count
      of rounds (`poker/props/own.rs`); categories on every prop; who's best at props; Pyr's
      bridge tells the window only what changed (`props_hello`, v2); and Prop Bets 0.2's window,
      rebuilt (`crates/prop-bets`: a front page, a board a category, a page a prop with how its
      odds went, my bets, the best, results, the setting for whoever manages the server; a
      picture a category, made with Meshy: balls and coins, no league's or team's marks).
      Tried end to end on a test screen (Nov 17), nothing of it on the network: a made-up feed
      (`cargo run -p pyr-props --example demo_feed`) signed with test keys and served on
      localhost, the test server following it (`PYR_PROPS_FEED`, `PYR_PROPS_FEED_KEY`), Pyr and
      the window: turned on from the window (65 props open within a second), bets, a cash-out,
      a member's prop in the Pyr Casino category, Share (its card in chat), the casino's own
      three for tomorrow from the test server's real rounds, and the quick ones coming out
      (winners paid, one called off and its chips back). Fixed from it: Cash out in My bets
      opened the prop's page instead (the row took the click), and a card in chat with a
      two-line question sat on its own heading.
      Not tried: the real sources from the VPS (`pyr-props check` there says how each reads:
      the weather's, Steam's and NASA's picture were written from their documented shapes, as
      the fetch tool here is refused by them), Windows, and a real server's load of props.
- [x] Parlays, and the name Pyr Prop Bets (Blue, Nov 18, with how sportsbooks do parlays: "add
      the ability to parlay into and rename it to Pyr Prop Bets"). Pyr 0.16.0, the window 0.3.0;
      `docs/PROPS.md`, "Parlays", has the rules and why. Two to ten of the casino's own props
      in one bet, every one to win; each leg's odds what the stake would get on that prop by
      itself, multiplied; a leg called off counts as 1.00. The casino is the other side, so:
      a parlay never pays more than its stake and its legs' rooms; every parlay moves a
      parlay book of its own on each leg's prop, as a bet of its stake would; one pick to a
      game, and outside the games one to a category; no cash out. And a leg pays the less of
      what its prop's odds say now and what they opened at (`line`, `leg_price`): found on
      reading it all again before the end-to-end run, a single bet cashes out for what it
      cost, so with a leg priced by the odds as they stand alone, a fortune put on one side
      and cashed out again bought the other side at 50 to 1 in a parlay for nothing. In the
      window: a Parlays page (the slip, what there is to pick from, my parlays as tickets),
      Shift and a click on an outcome anywhere else, Add to parlay on a prop's page.
      Checked: the sums (`pyr-poker`: what it pays, the cap whatever the stake and the odds,
      the book moving as a bet of the stake would, which picks clash, single bets shortening
      a leg's odds and never lengthening them); the server (10 tests: paid when every leg wins,
      lost at the first that loses, a leg called off down to none left, what can be a leg,
      the parlay book moving and the props' own odds not, the cap, a prop with a leg on it
      playing out when its category is turned off, nobody pushing a prop's odds to parlay the
      other side, a prop from before parlays getting its line from the feed, a parlay left
      behind its props going on at the next sweep, and a list of forty in two messages); what the window
      asks is what Pyr reads; and the window on a test screen with a stand-in for Pyr
      (`rebuild/tools/release-0.16.0/harness4.py`): picks from three categories onto the slip,
      a pick that can't go in said why, the parlay placed and back as a ticket, tickets
      riding, won, lost and with a leg called off, the last leg coming in (gold falls), a
      Shift-click pick from a board, Add to parlay on a prop's page, the narrow window.
      And the whole line, twice, with no network (`rebuild/tools/release-0.16.0/e2e`: a
      made-up signed feed, the server following it, Riley's Pyr on the test screen with the
      window installed): parlays placed from the window for what the slip said to the chip
      (17,375; 6,071; 3,970; 2,011), the feed's results settling them (won and paid, lost at
      its first leg, a leg called off and what it pays worked out again, one riding on with
      one of two in), the chips right after each, gold falling in the window. The line rule
      on the real thing: 300,000 on Ether's Up left Down at 2% on the board (x40) and x1.99
      on the slip, "At the odds it opened at"; the server placed it for the slip's 5,952; the
      300,000 cashed out for 300,000. A database as 0.15 left it (1,523 of the casino's
      props, none with a line) started under this server: the tables made, every open prop
      the feed lists with its line after the first read, nothing wrong in the log.
      What the first run showed and the second had put right: the tickets were at the foot
      of the page, under everything there is to pick from (the page has two sides now, New
      parlay and Your parlays, and shows the ticket once one is placed); a lost ticket's
      other legs read "closes in 11:08" for good (the server writes on a lost ticket how its
      later legs come out, and until then they read "still to come out, and no longer
      counted"); My bets' sums left parlays out (in play, and won so far, count them).
      Not tried: Windows; more than one person's parlays on the same props at once.
- [ ] Approved bug reports 657 to 675 (voice up and down; stopped responding), without
      touching the echo canceller. All but one are closed above (the voice ones: working as
      designed, by Blue's say; 668 and 670: false); 669 waits to happen again, with the log
      lines added for it.
- [x] The key change (above): built and tried with test keys; the day's steps there. The swap
      itself happened as 0.14.0 was published (Nov 17, 01:07 UTC): `latest2.json` and the
      Keeper's `index4.json` under the new key, 0.13.28's lists left as they were.

## Talking to 0.13.28 (how its messages were found)

- `rebuild/tools/fields.py <elf> <name>...`: the serde field and variant lists in the 0.13.28
  binaries (`&[&str]` statics, through their relocations). The app's has every struct the app
  reads (RecordView's 37 fields, ToApp's variants); the server's has ToServer's 94 variants.
- `PYR_DEV_FRAME_LOG=<file>`: the rebuilt app writes every message a server sends it, and the
  rebuilt server every request it gets, one a line. A rebuilt app on 0.13.28's server shows its
  messages as they are (RecordView, GainsView, a round's record); a 0.13.28 app on the rebuilt
  server shows what it asks. A request the rebuilt server can't read is answered with an error
  and the connection carries on (it used to end it).
- Levels as 0.13.28 sends them: `poker_levels_2` in the server's features (without it a 0.13.28
  app shows the old card); `RecordView` adds `hide_title`, `tier`, `stars`, `ember_back`,
  `ember_bp`, `next_reward`, `missions` (`{text, progress, target, done, xp, chips}`),
  `weekly_ready`, `weekly_building`; `GainsView` adds `chips`, `tier_up` (the level the tier
  starts at), `missions` (their texts), `all_missions`, `star` (left out when empty); a record
  after every casino round (gains only when there's something to celebrate); `claim_ember` and
  `claim_weekly` (no fields) answered with the record and gains `{chips}`.
- ToServer variants only 0.13.28 had: dom_tables, dom_watch, dom_unwatch, dom_sit, dom_leave,
  dom_ready, dom_move, dom_bot, dom_new, and ToApp dom_tables and dom: all in with Dominó Cubano
  (straddle, rabbit, hide_title and bounty were in before). Its achievements: 39, the rebuild's
  39 now (`progress.rs`, Capicúa the last to come in). (take_chips, staff_log_all, cms and announcement are in: see the control
  room; invite_to_table and table_invite too: see the table invites.)
- The control room as 0.13.28 talks it (found by sending it requests exactly as written,
  `crates/engine/examples/raw_probe.rs`, and reading its debug log): `{"op":"cms","req":{"op":
  "overview"}}` and the like (`CmsReq`: overview, players `{query}`, adjust `{uid, delta,
  note}`, announce `{text}`, access, set_access `{uid, on}`), answered `{"op":"cms","res":...}`
  (`CmsRes`: overview, players `{rows}`, access `{owner, people: [[name, id]]}`, done
  `{what}`); `staff_log_all` answered with the whole log; `take_chips {uid, chips, note}`;
  `announcement {from, text}` to everyone in the casino; `StaffView.cms`; who's let in kept in
  the `cms_access` meta as 0.13.28 keeps it (a server moved from 0.13.28 keeps them).

## The 0.13.28 server's feature names, in its order

From the 0.13.28 `pyr-server` binary (what `Ready::features` lists). All in the rebuild
(2026-11-14; casino_domino with Dominó) but two, left out on purpose by the ground rule for
games that can't replay 0.13.28's rounds bit for bit: `casino_0_13_2` (Reel Row Remastered) and
`casino_build` (its bonus rounds that build, Bomb Spins and Super Hold & Win). The rebuild plays
them under its own name, `reel_row_remastered` (and prop bets, `prop_bets`), so a 0.13.28 app
plays Reel Row as 0.13.0's on the rebuilt server, and a rebuilt app does on 0.13.28's.

    roles files avatars dms server_icon custom_emoji friends backup giphy channel_newest
    soundboard klipy groups idle idle_away dnd files-25mb server_gifs handshake vouches
    vouches-for-me invites poker sealed_messages channel_order move_members casino_0_12
    casino_0_13 casino_100k casino_0_13_2 poker_rabbit poker_straddle poker_pick_bot
    afk_channel poker_gm_unlimited big_slot_bets poker_levels_2 casino_cms casino_plinko
    casino_build voice_invite big_bomb_pots slots_100k hide_title bounty_poker high_tables
    hard_bots casino_domino poker_top_up_anytime craps_buy_lay dm-files-2gb

DM files (0.13.13), from the 0.13.28 binaries: each part is a `FileRequest::Put` of kind
`sealed` named `dmfile`, sent as the message's attachments; the server takes them only in
direct messages and groups ("files can only be sent in direct messages"), keeps them 7 days
(`name = 'dmfile' AND kind = 3 AND (created_at < ?1 OR (message_id IS NULL AND created_at <
?2))`), counts them apart from images, and limits them with `PYR_DM_FILES_MB` and
`PYR_USER_DM_FILES_MB` (4 GB a week): "Too many file parts waiting to be sent. Try again in a
while.", "You've sent a lot in the last hour. Try again a bit later.", "You've sent {} GB of
files this week, as much as this server takes from one person. Older files expire after 7
days.", "This server's room for files is full right now. Try again in a few days, when older
files expire." The engine's `dmfiles.rs`.

## Programs and Pyr (0.13.15 to 0.13.18), from Pyropoly 0.2.0's source (`src/pyr.rs`)

Pyr starts a program with `PYR_NAME` (my Pyr name), `PYR_BRIDGE=1` (Pyr listens), `PYR_JOIN`
(a room to join at once, from an invite's Join) and, on Windows, `PYR_EMBED` (it starts
hidden so Pyr can take its window in). Pyr writes one JSON object a line to the program's
standard input: `{"op":"friends","me":…,"list":[{"uid","name","online"}…]}`,
`{"op":"join","room":…}`, `{"op":"invited","uid":…,"ok":bool,"why":…}`. The program asks Pyr
on its standard output with lines `@pyr {"op":"invite","uid":…,"room":…}`: Pyr sends that
friend a direct message with Join. Invite links: `https://pyr.gg/<game>/<ROOM>` (0.13.18;
`pyr://play/<game>/<ROOM>` before), shown in Pyr as the game's card with Join. 0.13.28's
`plugins/programs.rs` has a `program-bridge-out` thread (it reads the program's output).
Pyropoly's embedding notes (`src/embed.rs`): Pyr takes in a top-level window of the process
that isn't a tool or helper window, the first it finds (one showing before a hidden one, then
the bigger), and while it holds one only swaps to another that shows and is about as big or
bigger; graphics drivers' hidden windows (NVIDIA's "NVOGLDC invisible", class
NVOpenGLPbuffer) are never taken in.
0.13.27's additions, from Pyropoly 0.2.4's program (its strings and code): Pyr also writes
`{"op":"pyr","can":["update"],"version":"<the Library's newest version of the program>"}`
(when it opens, and every ten minutes while it's open); Pyropoly offers "Update now" when
`version` isn't its own, and only asks when `can` has "update". It asks with
`@pyr {"op":"update","room":"<ROOM>"}`: Pyr closes it, updates it and opens it again with
`PYR_JOIN` set to that room.
