# Making a Pyr skin

A skin changes how [Pyr](https://pyr.gg) looks and sounds: its colors, a
picture behind the chat, its fonts, the sounds it plays for messages, people joining and
calls, and the mouse pointer over its window. Skins are made with Claude through the **Claude connector**, tried live in Pyr, and
sent in for the Pyr Library. Once Firelit Games looks one over and approves it, it's in the
Library for everyone, in the Skins page's Gallery (the palette under Apps, at the bottom of
the server list), shown under the name its maker gave it.

## In Pyr's Studio

Pyr 0.17.0 and newer: Library, Studio, **Make a skin**. What's in this guide goes for one that's made there too, but
there's no folder to look after:

- All of Pyr wears it while it's open there, and changes with it. Its colors and its picture can be picked by hand, beside
  what an AI writes.
- **Add to my skins** keeps it: it's among your skins then, to wear for good, without sending it in. **Publish** sends it
  in for the Library.
- An AI that's connected works on it with the studio_ tools alone: `studio_write` looks it over as `check_skin` does, each
  time, and says so. `new_skin`, `check_skin`, `preview_skin` and `send_skin` are for a skin in a folder on the PC, and so
  are *Trying one you're making* and *With Claude*, below.
- A picture needn't be a file: an AI can describe it as SVG (`studio_write`'s `svg`), and Pyr draws it. What it's drawn from
  is kept, so `studio_edit` changes a part of it. Write the colors first: they're on at once, and a drawing takes a while.
  Then the picture, and then its `background` in `skin.json`.
- A sound made with `make_sound` goes in with `studio_write`'s `file`, saved in the folder `studio_open` names. An AI that
  can't run programs has no way to make a sound or a font: ask for a file, which can be dropped on the Studio.
- `studio_look` shows Pyr with it on, at the shape the person's window has or any other, and a part of that nearer. There's
  a bit of everything in it: voices too, but no film and no selected text.

## A skin's files

A skin is a folder with a `skin.json` and the files it uses:

```
blood-moon/
  skin.json
  background.webp
  fonts/Body.ttf
  fonts/Bold.ttf
  fonts/OFL.txt          (a font's license travels with it)
  sounds/message.ings
  preview.png            (optional: a picture of Pyr wearing it, for the Library)
```

## skin.json

```json
{
  "name": "Blood Moon",
  "version": "1.0",
  "summary": "Deep red and black, with a moon behind the chat.",
  "author": "Blue",
  "colors": { "main": "#1a0d0f", "side": "#140a0b", "ember": "#d4202c" },
  "background": { "file": "background.webp", "show": 0.3, "under": "chat" },
  "fonts": { "body": "fonts/Body.ttf", "bold": "fonts/Bold.ttf", "scale": 1.0 },
  "sounds": { "message": "sounds/message.ings", "join": "sounds/join.ings" },
  "look": { "corners": 0.5, "avatars": "rounded", "selected": "bar", "outlines": true },
  "cursors": { "size": 32, "normal": { "file": "cursors/normal.png", "at": [4, 2] } },
  "visualizer": { "style": "wave", "colors": ["#7a1520", "#d4202c", "#ff8a5c"] }
}
```

Only `name` and `version` are needed. Anything left out stays as Pyr's own skin, Campfire.

A skin can be one piece and nothing else: just a cursor, just sounds. Whoever wears a skin can
turn off any of its pieces, or wear one from another skin instead, so make each stand on its own
where you can (a picture, say, may end up under someone else's colors).

### colors

Each is written `#rrggbb`:

| Name | Where it shows |
|---|---|
| `rail` | the strip of server icons on the far left |
| `side` | the channel list and the member list |
| `side_dark` | the bars under the channel list (your name, voice) |
| `main` | the chat |
| `elev` | cards, boxes to type in, and buttons |
| `elev2` | the channel that's open; a button or card under the pointer |
| `hover` | a row under the pointer |
| `line` | lines between things |
| `shadow_line` | the darker line under headers |
| `text` | headings and names |
| `body` | message text |
| `muted` | secondary text |
| `dim` | the faintest text (times, hints) |
| `ember` | the accent: main buttons, what's selected |
| `ember2` | the accent's lighter shade (highlights) |
| `glow` | speaking rings and glows |
| `live` | LIVE, alerts and unread badges |
| `online` | online dots |
| `owner` | the owner's crown |
| `admin` | admins' names |
| `link` | links in messages |
| `stage` | behind video and screen shares |
| `tile` | video tiles |
| `code_bg` | code blocks |
| `selection` | selected text |

What else there is, and what it goes by:

- What's written on `ember` is dark or light, whichever can be read.
- A reaction is on `elev`; one that's yours too is on `side_dark` with a breath of `ember` in it, and has a line of `ember` round it.
- A message that means you has a line of `glow` at its left and a breath of that over it. Your name in it is `ember2`, on what's
  behind a reaction of yours.
- Somebody without a picture has a letter on a color of their own, which no skin changes.
- The letters of code are Pyr's own (`#f2d9c4`); what's behind them is `code_bg`.

Text has to stay readable: `body` and `text` on `main` (and `text` on `side`) need a contrast of
at least 4.5, and `muted` on `main` at least 3. The connector's `check_skin` measures it.

Campfire, for reference: rail `#15110f`, side `#1e1916`, side_dark `#1a1512`, main `#26201c`,
elev `#2f2823`, elev2 `#3a312b`, hover `#2a231f`, line `#3b322c`, shadow_line `#14100e`, text
`#eee6df`, body `#e6ddd5`, muted `#a8998c`, dim `#7d7067`, ember `#ff7a3d`, ember2 `#ffb347`, glow
`#ffa94d`, live `#e5484d`, online `#6cc070`, owner `#f5b041`, admin `#ec8f63`, link `#ffad7a`,
stage `#100d0b`, tile `#1d1815`, code_bg `#1a1512`, selection `#8a401c`.

### background

A PNG, JPEG or WebP (4096 pixels a side at most, 700 KB), seen through Pyr's colors. 2560 × 1600 is as big as
it's any use to be.

It's scaled to cover the whole window, and centered: what's left over is cut off, at both sides or at the top
and the bottom. Windows are anything from square to twice as wide as they're high, so what has to be seen goes
near the middle.

- `show`: how much of it shows through, from 0.1 (a hint) to 0.6. What's seen is picture × `show` + the panel's
  own color × (1 − `show`): at 0.5 yellow over navy is olive, and white over it is grey. So paint it lighter and
  stronger than it's to look, in the colors of its light and not in white, and keep it calm where the words go:
  `text`, `body`, `muted` and `dim` are read over the lightest of it too.
- `under`: `"chat"` (only behind the chat) or `"window"` (behind the channel and member lists
  too).

### fonts

TrueType or OpenType files (`.ttf`, `.otf`): `body` for text, `bold` for headings and names (the
body font if there's none). `scale` (0.8 to 1.25) evens out fonts that look bigger or smaller
than Pyr's own at the same size. Pyr keeps its own font for any letter or emoji a skin's
font doesn't have. Most fonts come with a license (the SIL Open Font License, say) that has to
travel with them: put its text file in the skin.

### sounds

Pyr sound files (`.ings`: Opus, 10 seconds at most). The connector's `make_sound` makes one
from an MP3, WAV, OGG or FLAC. The sounds a skin can replace:

| Name | When it plays |
|---|---|
| `message` | a new message |
| `join` | someone joins your voice channel |
| `leave` | someone leaves it |
| `you_join` | you join a voice channel (the skin's `join` if it hasn't this) |
| `you_leave` | you leave one (its `leave` if it hasn't this) |
| `stream_start` | someone starts sharing their screen |
| `stream_stop` | they stop |
| `watch_start` | you start watching a stream |
| `watch_stop` | you stop watching |
| `viewer_join` | someone else starts watching a stream in your call (its `watch_start` if it hasn't this) |
| `viewer_leave` | someone else stops watching (its `watch_stop` if it hasn't this) |
| `ring` | someone's calling you (it repeats while it rings) |
| `ringback` | you're calling someone and it's ringing |
| `mute` | you mute yourself with your mute shortcut (Pyr 0.13.20 and newer) |
| `unmute` | you unmute yourself with it |

Keep them short and gentle: they play often.

### look

Pyr 0.8.1 and newer: the shapes, so a skin can feel like a different program, not just a new
coat of paint.

| Key | What it does |
|---|---|
| `corners` | How round corners are, from 0 (square) through 1 (Pyr's own) to 2 (twice as round): buttons, boxes, cards, menus, server icons and the call buttons. |
| `avatars` | People's pictures: `"circle"`, `"rounded"` (a rounded square) or `"square"`. |
| `selected` | How the channel or page you have open is marked: `"fill"` (with `elev2`), `"bar"` (a bar of the accent at its left) or `"outline"` (a line of the accent around it). |
| `outlines` | `true` gives buttons and boxes to type in a thin outline. |

A skin that sets `look` is listed in the Pyr Library for 0.8.1 and newer only.

### cursors

Pyr 0.16.27 and newer: the mouse pointer while it's over Pyr's window. Set any of these; one left
out stays the person's own.

| Name | When it shows |
|---|---|
| `normal` | most of the time |
| `pointing` | over what can be clicked |
| `typing` | over text, and boxes to type in |
| `dragging` | over what can be dragged, and while it is |
| `open` | over what can be dragged, before it is (an open hand, with `dragging` the closed one) |
| `resizing` | where something's made wider or narrower: an arrow both ways, left and right |
| `moving` | over what can be moved any way |
| `not_allowed` | over what can't be clicked now, and where what's dragged can't go |
| `waiting` | while something's on its way |
| `aiming` | where a spot is picked |

The last six are Pyr 0.16.29's and newer's. Pyr turns `resizing` for up and down and for the two slants. Pixel
art doesn't turn well: give it pictures of its own as `resizing_vertical`, `resizing_nwse` (top left to bottom
right) and `resizing_nesw`.

- `file`: a PNG or WebP with a see-through background, 256 pixels a side at most. Four times the
  size it shows at (128 for 32) stays sharp on every screen; pixel art can be its own size (16 or 32).
- `at`: the pixel of the picture that clicks, from its top left: an arrow's tip. It has to be on
  the pointer or right by it.
- `size` (for all of them): how long the longer side shows, 16 to 64. 32 is about a normal pointer's.
  Whoever wears it can make it bigger or smaller.

Give a pointer an outline: it goes over dark panels and bright pictures alike. Ember Cursors and Pixel
Cursors, in the Library, are two to look at.

A skin that sets `cursors` is listed in the Pyr Library for 0.16.27 and newer only (0.16.29 and newer with any
of the last six).

### visualizer

Pyr 0.16.28 and newer: how voices look as people talk, by their names and in your own voice panel.

| Key | What it does |
|---|---|
| `style` | `"bars"` (from the middle out), `"spectrum"` (an equalizer), `"wave"`, `"dots"` (a row of lights) or `"glow"` (a light, with a ring on each word). |
| `colors` | Two to four colors, from quiet to loud. Left out: the skin's own (`ember`, `ember2`, `glow`, `online`, `live`). |

The last color is how a loud voice looks: it has to stand out on `side`. Whoever wears the skin can turn its
visualizer off, or pick another.

A skin that sets `visualizer` is listed in the Pyr Library for 0.16.28 and newer only.

## Limits

24 files, 700 KB a file, 4 MB in all. Only `skin.json`, what it names, text files (a license,
a readme) and `preview.png`/`.jpg`/`.webp` can be in the folder.

## Trying one you're making

Skins → Make your own → **Try a skin folder** (or Settings → Appearance) wears the skin in a
folder until you stop it, and again each time you save a change to its files.

## With Claude

With the Claude connector set up (Pyr: Settings → Claude, which adds it to the Claude app),
ask Claude to make you a skin. It can:

- `new_skin`: start a skin folder with Campfire's colors written out to change,
- `make_sound`: turn an audio file into a Pyr sound,
- `check_skin`: check a folder the way Pyr and the Library will,
- `preview_skin`: show it live in your Pyr (`stop_preview` puts yours back),
- `send_skin`: send it in for the Pyr Library, and later, a new version of it,
- `my_submissions`: see whether what you sent was approved (and any note about it).

New versions can only come from the Pyr that sent the first one (it's signed with your Pyr
identity), through the connector.
