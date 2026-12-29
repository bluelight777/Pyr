# Making things in Pyr's Studio

The Studio (Library → Studio) makes three things: an **app** you open, a **plugin** that changes how Pyr works, and a
**skin** that changes how it looks. All of it happens in Pyr. There's nothing to download and nothing to build: save, and
it runs right there.

You can write it yourself, or say what you want to an AI of your own (Claude, or any other that speaks MCP): press
**Connect** in the Studio. It can touch the project that's open, and nothing else: a picture that it has made on your PC
it leaves in a folder beside that, and one it can only describe Pyr draws for it, and draws again when a part of that's
changed.

## An app

A folder with these, and whatever else it needs (scripts, styles, pictures, sounds, fonts: 20 MB in all):

- `app.json`: what it is.
- `index.html`: where it starts. An ordinary page, in one file or several.

```json
{ "name": "Trivia Night", "version": "1.0", "summary": "Ten quick questions for a call.", "author": "Blue",
  "kind": "game", "uses": ["call", "together", "saves", "sound"], "icon": "icon.png", "cover": "cover.webp" }
```

`kind` is `game` or `tool`. What's in `uses` is the person's to say: an AI asks them for it (`studio_ask_to_use`), and an `app.json` it writes
with more in it than they've said yes to is refused.
`icon` is a square picture of its own (shown 40 to 66 across, its corners rounded by Pyr: fill it to the edges), or the name of one of Pyr's, which is drawn in the colors of whatever skin's worn: `bell`,
`book`, `calendar`, `chat`, `clock`, `dice`, `gear`, `globe`, `image`, `moon`, `music`, `pencil`, `people`, `play`, `poll`, `puzzle`,
`smile`, `star` or `trophy`.
`cover` is a picture about twice as wide as it's high, for its card in the Library: it's cut to fit there (a strip as wide as the card, 124 high), so keep
what matters in the middle, and its lower left corner is under the icon.

It runs in a page of its own inside Pyr. It can't see your files, your messages or the internet; what it can use, it says in
`uses`, and gets as `pyr`:

| `uses` | What it gets |
|---|---|
| (nothing) | `pyr.me` `{ id, name }`, `pyr.theme` (the colors of the skin you wear, below), `pyr.toast("Saved")` |
| `call` | `pyr.call`: who's in the call with you, `[{ id, name, talking }]`; `pyr.on("call", people => …)` when that changes |
| `together` | the same app open on the others' Pyrs, below |
| `saves` | `pyr.saved`: an object of its own that's kept on this PC (`{}` at first). Change it and it's saved (1 MB) |
| `chat` | `pyr.say("text")`: writes in the channel you have open, as you, right after you've pressed something |
| `sound` | it may play sounds |
| `internet` | the sites it names in `sites`, `["api.example.com"]`, and no others |

The skin's colors are there for its styles too, and change with it: `var(--main)` (behind everything), `--side`, `--card`,
`--card-over`, `--line`, `--text`, `--body`, `--muted`, `--ember` (what's to be pressed), `--on-ember` (what's written on that),
`--good` and `--bad`. For what's drawn by a script they're in `pyr.theme`, by the same names with `_` for the dash inside
(`pyr.theme.card_over`, `pyr.theme.on_ember`), and `pyr.on("theme", theme => …)` says when another skin's been put on.

A link (`<a href="https://…">`, or `window.open`) opens in the person's own browser, right after they've pressed it, once Pyr has
said where it leads and they've said yes. The app stays where it is.

What's to be there the next time goes in `pyr.saved`. Whatever's kept in `localStorage` is gone as the app is closed.

It's an up-to-date Chromium that it runs in (Edge's on Windows). Sounds need no press first, once it uses `sound`. While its page isn't on the screen it may not
be drawn at all: let `requestAnimationFrame` only draw, and go by the clock for what's happening. Timers and what's sent go on.

### Playing together

Everyone in the call who has the app open is in it together:

```js
pyr.together.people                       // [{ id, name, host }], you first (your own id is pyr.me.id)
pyr.on('people', people => …)             // someone opened it, or left
pyr.together.send({ answer: 2 })          // to the others, not to yourself (up to 4 KB, 20 a second)
pyr.together.send({ card: 7 }, person.id) // to one of them
pyr.on('heard', (data, from) => …)        // from: { id, name, host }
pyr.together.host                         // { id, name, host }: the one who's had it open longest. Let them deal, count and decide
```

What's sent arrives, whole and in the order it was sent in; from one to another that takes a tenth of a second or so. Whoever has only just opened it hears
what's sent to them from the moment they're in `people`: it waits for their page. (Only what's sent while somebody's own line is down is lost to them: they're
gone from `people` then, and come back as if they'd just opened it.) More than 4 KB at once is an error, and what's over 20 a second isn't sent (one to
everybody counts once): that's said in the console. Only the very same files play together: with something changed in one, the others are told that it's
another version, and it has to be handed to them again.

As the script starts, `people` is you alone, and you're the `host`: who else is there is known a moment later, and `people` says so. With nobody else there it
says nothing, so show what there is at once, and again each time. Both are new each time somebody comes or goes: ask for them when you need them. An `id` is a
short text, the same for one person every time.

There's no server of its own behind it: one of you decides (the `host`), and tells the rest. When the host leaves, the next
one is it: send everything they'd need to go on, now and then.

To try it alone, press **Pretend friend** over it in the Studio (an AI: `studio_friends`). Up to three of them have it open too,
each on a page of their own beside yours, and hear one another as over a call. Nobody's at theirs but you: play for them. Try
somebody who joins in the middle of a game, somebody who leaves, and the host closing it and opening it again (the arrow over each).

## A plugin

- `plugin.json`: what it is, as an app's. (Where its panel is, `"panel"`, the Studio writes there itself, as `main.js` has it.) Its `cover`
  is a picture of it at work, shown beside its switch. (Without one: Pyr's window, small, with what it changes lit up.)
- `main.js`: a script that says what it adds. It isn't a page: there's no `document`, no timers and nothing that waits.
  Pyr asks, it answers.

```js
pyr.command('roll', 'Rolls dice: /roll 2d6', args => `🎲 ${1 + Math.floor(Math.random() * 6)}`)

pyr.button('poll', { icon: 'poll', tip: 'Start a poll' }, () => [
  pyr.heading('New poll'),
  pyr.input('question', 'Ask something'),
  pyr.input('answers', 'Friday, Saturday'),
  pyr.action('post', 'Post it'),
])
pyr.on('post', (_, { question, answers }) => {
  pyr.say(`📊 **${question}**\n` + answers.split(',').map((a, i) => `${i + 1}️⃣ ${a.trim()}`).join('\n'))
  pyr.close()
})
```

One that says how long there is to go, and does something then:

```js
const due = new Date(2027, 0, 1).getTime() // midnight by this PC's own clock
pyr.panel('channels', () => {
  const left = Math.max(0, due - pyr.now) / 60000
  return [pyr.dim('New Year in'), pyr.heading(`${Math.floor(left / 1440)}d ${Math.floor(left / 60) % 24}h ${Math.floor(left % 60)}m`)]
}, { every: 60 })
if (due > pyr.now) pyr.at(due, 'strikes')
pyr.on('strikes', () => pyr.toast('Happy New Year!'))
```

| `uses` | What it gets |
|---|---|
| (nothing) | `pyr.me` `{ name }`, `pyr.server` and `pyr.channel` (the names of what's open; empty as the script starts, at a timer, and with nothing open), `pyr.now` (ms since 1970), `pyr.toast("…")` |
| `commands` | `pyr.command(name, help, args => …)`: what it returns is sent as your message |
| `button` | `pyr.button(name, { icon, tip }, () => widgets)`: a button by the message box, and what opens from it. (`icon`: one of the names above) |
| `menu` | `pyr.menu(name, words, message => widgets)`: in a message's menu. It sees that message: `{ id, from, text, at }`. With `{ starts: '📅' }` after that, only in the menu of messages that begin so |
| `panel` | `pyr.panel("side", () => widgets)`, in one of three places: `"channels"` is a card over the list of channels (200 points across: about 30 letters of `pyr.text`, 22 of `pyr.heading`), `"side"` a column beside the chat (220), `"window"` a window of its own (270, and it can be made wider). It's drawn again whenever something in it is pressed, or a timer rings. With `{ every: 60 }` after that, also by itself every so many seconds (10 at least) while it can be seen, for one that says how long there is to go |
| `chat` | `pyr.say("text")`: writes as you in the channel you have open, right after you've pressed something in it. (At a timer or a ping nothing's sent, and its console says so: show a button to press then.) `pyr.say("text", { react: ["1️⃣", "2️⃣"] })` puts those emoji under it, for everyone to press |
| `pings` | `pyr.on("ping", p => …)`: `p` is `{ from, server, channel, mention }`; `pyr.hold()` keeps that one quiet. `pyr.ping("text")` makes one |
| `messages` | `pyr.on("message", m => …)`: each message in the channel you have open, as it comes |
| `saves` | `pyr.saved`, kept on this PC (64 KB) |

`pyr.at(time, "name", carry)` (a `Date`, or ms since 1970) and `pyr.after(seconds, "name", carry)` (one at the least) ring later, also if Pyr was
closed in between: `pyr.on("name", carry => …)` hears it, and its panel's drawn again. `pyr.cancel("name")` takes it back. There can be 20 at a time, several of one name too;
one that's set as the script starts takes the place of any it had under that name, so a clock that's started there runs once.
`new Date(pyr.now)` is this PC's own time of day.

`pyr.open("window")` opens its window, if its panel is one. `pyr.close()` closes what's open of it.

A message that goes `📊 **question**`, then a line for each answer after its number (`1️⃣ Friday`, up to nine), is shown as a
poll, voted on with a press, whoever writes it. Put the numbers under it too (`react`) for those on an older Pyr.

What it can draw: `pyr.heading`, `pyr.text`, `pyr.dim`, `pyr.row(…)`, `pyr.divider()`, `pyr.action(name, label)`,
`pyr.input(name, hint)`, `pyr.choice(name, ["A", "B"], value)`, `pyr.toggle(name, label, on)`, `pyr.bar(label, value, most)`.
What a button opens can be typed in at once, and Enter goes on to the next box. A box called `name-1` that's drawn as `name-2` once
what's in it has been taken in is empty, and ready for the next.
`pyr.on(name, (value, all) => …)` hears each one (a box, at Enter), with what's in every box and switch in `all`, and what it returns is drawn in
place of what was there. `pyr.on("*", (value, all, name) => …)` hears those that nothing else does: names made up as it draws.
A name is letters, digits and dashes.

Beside its code there's a little Pyr to try it in. Its buttons, its panel, its commands and its line in a message's menu are there, its timers ring there, and
what it writes goes in the little chat there and nowhere else. **On in your Pyr**, over that, has it at work in your own Pyr, without sending it in: as it is
now and after each change, with the Studio closed too, and the next time Pyr's opened, till you turn it off (there, or on the Library's Installed page). What it
saves there is apart from what it saves as it's tried.

## A skin

`skin.json` says what it is and has its colors; a picture, fonts, sounds and pointers go beside it. All of Pyr wears it while it's open in the Studio, and its
colors and its picture can be picked there: what's picked is what's in `skin.json` a moment later. (A picture that's too big is made to fit.) **Add to my
skins** puts it among the skins of whoever's making it, to wear for good, without sending it in.

## What makes a good one

- One thing, done well. It works the moment it's opened, with nothing to set up.
- It fits the skin: use `pyr.theme`'s colors, or bring a look of its own that's good to look at.
- It says what's going on: who it's waiting for, what a press will do, what went wrong.
- An app works at 640 × 400 and at full screen, with a mouse and with the keyboard.
- Ask for no more than it needs. Everything in `uses` is shown to whoever gets it, and read when it's looked over.

## Trying it, and sending it in

It runs beside the code as you go. **Try it with friends** hands it to people you pick, as it is then, to run on their Pyr once they've said
yes. What an AI has done can be undone with **Undo what it did**, all of it since it was last told something. What you had saved in it comes back with that if
the new one has lost some of it. Else, and once you've used the new one for ten minutes, it stays as you have it now, and there's a press to have back what it had saved before. **Publish** sends it to Firelit Games, who read it before it's in the Library; a new version later goes the same way.
