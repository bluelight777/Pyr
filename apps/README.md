# Pyr apps

Everything here comes from the **Pyr Library** (the puzzle-piece button in [Pyr](https://pyr.gg)'s server list).

**To make something of your own, start in the Studio** (Library → Studio, Pyr 0.17.0 and later): an app you open, a
plugin that changes how Pyr works, or a skin, made and tried inside Pyr with nothing to install. [STUDIO.md](STUDIO.md)
says how. What Firelit Games made there is in [`made`](made).

The rest of this page is about what's written in Rust, which can do more and takes more. Firelit Games builds every one
from its source after someone has read it. There are two kinds:

- **Add-ons** run inside Pyr, in a sandbox. They're Rust built to WebAssembly, and they can
  add `/commands` to chat, show a small panel and keep a little data. They can't reach your
  files, the internet or anything else on your PC. [Dice](dice) is one.
- **Programs** are bigger: Pyr installs each one and opens it inside its window (on
  Windows), like [Chimbrowser](https://pyr.gg/#apps). They run like anything
  you install, so the review is what stands between you and them: their source is read and
  built by Firelit Games, and Pyr checks every file against the library's signed list
  before installing it and again before opening it. Pyr starts a program with `PYR_EMBED`
  set, so it can start hidden for Pyr to show once it's in place. It should keep its frame:
  Pyr takes the frame off itself, and gives it back for Pop out. What it saves in its own
  folder stays there through updates (from Pyr 0.16.29); removing it takes the folder too.

This folder has:

| Folder | What it is |
|---|---|
| [`made`](made) | what was made in the Studio: Trivia Night, Polls, Remind me, Quiet hours, Scoreboard and Event board, each as it's in the Library |
| [`starters`](starters) | what the Studio begins a new app, plugin or skin with |
| [`kit`](kit) | `pyr-plugin`, the crate an add-on is written with |
| [`template`](template) | a starting point: a `/hello` command and a panel with a counter, plus a `CLAUDE.md` that teaches Claude how add-ons work |
| [`dice`](dice) | Dice, the first add-on in the library: `/roll 2d6+1` |

## Make an add-on with Claude

1. In Pyr: **Library → Studio → Made one in Rust?**, type a name and click **Start an add-on in a
   folder**. Pyr makes a folder with the kit, the template and its `CLAUDE.md`.
2. Open that folder with Claude (Claude Code or Cowork) and say what the add-on should do.
3. Build it (once: `rustup target add wasm32-unknown-unknown`):

   ```
   cargo build --release --target wasm32-unknown-unknown
   cargo test
   ```

4. In the same place: **Try an add-on file**, and pick
   `target/wasm32-unknown-unknown/release/<name>.wasm`. Its commands work in chat and its panel
   opens, until Pyr closes. It runs in the same sandbox as any add-on.
5. Happy with it? **Send an app for review** and pick its folder. Pyr sends the source
   (written in Rust, with any art, sound, fonts and data it uses; up to 100 MB; no built
   files), never the `.wasm` or `.exe`. Nothing is built or listed
   until it has been looked at. With the Claude connector set up (Settings → Claude), Claude
   can send it for you (`send_app`), and later a new version of it (`update_of`): what's
   sent is signed with your Pyr identity, so only you can send a new version of yours.
   The same page shows whether it was approved, with the reviewer's note.

## What an add-on looks like

```rust
use pyr_plugin::*;

struct Coin;

impl AddOn for Coin {
    fn info() -> Info {
        Info::new("Coin Flip").command("flip", "Flip a coin: /flip")
    }
    fn command(ctx: &mut Ctx, _name: &str, _args: &str) -> Result<String, String> {
        let side = if ctx.random(2) == 0 { "heads" } else { "tails" };
        Ok(format!("🪙 {} flipped **{side}**", ctx.me))
    }
}

export!(Coin);
```

What `command` returns is sent as the person's message. `panel` draws headings, text,
buttons, text boxes, rows and dividers; a click calls `event`, which can send a message too.
`ctx.store` is the add-on's own data (a JSON value up to 64 KB), and `ctx.me`, `ctx.server`
and `ctx.channel` say where it's being used. Details are in the kit's documentation
(`cargo doc -p pyr-plugin --open`) and in [`template/CLAUDE.md`](template/CLAUDE.md).

Limits: a module that imports anything is refused, and a call that runs past about 300
million instructions or uses more than 64 MB of memory is stopped. What an add-on sends is
cut at 4,000 characters, and only goes to the channel that's open, as the person's message.

## Building these

```
cargo test                                                   # the kit's, the template's and Dice's tests
cargo build --release --target wasm32-unknown-unknown -p pyr-dice
```

The library's signed list is made with `scripts/make-library.sh` from
`installer/site/library/apps.json` (see the comments in both).
