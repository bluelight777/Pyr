//! Pyr's Studio, for the AI (0.17.0): the app, plugin or skin the person has open there, and that alone. All of it is done by
//! Pyr, at the other end of a line on this PC (`pyr_engine::studio::door`), which is only there while the person has the Studio
//! open and lets an AI in; the line is kept while the connector runs, and that's the light they see.
//!
//! The person needn't leave the Studio: what they type there comes back from `studio_listen`, and what's said with
//! `studio_say` shows up there.

use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use pyr_engine::studio::{GUIDE, door::{Line, News}};
use serde_json::{Value, json};

use crate::tools::Ctx;

/// What a tool gives back: words, and maybe pictures (what kind each is, and itself in base64).
pub struct Answer {
    pub text: String,
    pub pictures: Vec<(String, String)>,
}

/// The most a picture may be for an AI to be shown it (bytes): with more some won't take any of the answer.
const SHOWN: u64 = 3_500_000;

impl From<String> for Answer {
    fn from(text: String) -> Answer {
        Answer { text, pictures: Vec::new() }
    }
}

/// Base64 as MCP has it (`+`, `/` and `=`), from Pyr's own (`-`, `_`, and nothing at the end); and Pyr's from whichever an AI
/// writes.
fn standard(b64: &str) -> String {
    let mut s = b64.replace('-', "+").replace('_', "/");
    while s.len() % 4 != 0 {
        s.push('=');
    }
    s
}

fn pyrs(b64: &str) -> String {
    // (With what may be before it: "data:image/png;base64,".)
    let b = b64.rsplit_once("base64,").map_or(b64, |b| b.1);
    b.chars().filter(|c| !c.is_whitespace() && *c != '=').map(|c| match c {
        '+' => '-',
        '/' => '_',
        c => c,
    }).collect()
}

const NOT_OPEN: &str = "Nothing's open in Pyr's Studio. Ask the person to open Pyr, then the Library (the puzzle piece on the left), Studio, and a project there (or to make a new one). Then try again.";

/// The tools, for the list.
pub fn list() -> Value {
    let none = json!({ "type": "object", "additionalProperties": false });
    let looks = json!({ "readOnlyHint": true, "openWorldHint": false });
    let does = json!({ "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false });
    let path = json!({ "type": "string", "description": "A file of the project by its name, like index.html or art/logo.svg." });
    let text = |what: &str| json!({ "type": "string", "description": what });
    let row = json!({ "type": "integer", "description": "How many pictures, one after another (1 to 6): for what moves." });
    let every = json!({ "type": "integer", "description": "How long from one picture to the next, in thousandths of a second (200 when it isn't said)." });
    let whose = text("Whose, with pretend friends there (studio_friends): one of theirs, by their name. The person's own when it isn't said.");
    let see = text("Whose you're shown after it, if that's another than you did it as: a pretend friend's by their name, `me` for the person's own, or `all`.");
    let no_picture = json!({ "type": "boolean", "description": "Give no picture, only what it reads: enough for a score, a turn or a word, and far shorter." });
    let more = json!({ "type": "boolean", "description": "There's more to come that goes with this: it isn't run before you write something without `more`, or try it. For several files that need each other." });
    let mut all = json!([
        {
            "name": "studio_open", "title": "What's open in the Studio",
            "description": "What the person has open in Pyr's Studio: an app, a plugin or a skin, its files, and whether anything's wrong with it. Call this first when they ask you to work with them in Pyr's Studio, read the guide it names once, then call studio_listen.",
            "inputSchema": none, "annotations": looks,
        },
        {
            "name": "studio_guide", "title": "How apps and plugins are made",
            "description": "How a Pyr app (a page with `pyr` in its scripts) or a Pyr plugin (a script that says what it adds) is made, and all that `pyr` can do in it: of the kind that's open in the Studio. Read it before writing. (For a skin it's skin_guide.)",
            "inputSchema": { "type": "object", "properties": { "kind": { "type": "string", "enum": ["app", "plugin"], "description": "Another kind than the one that's open." } }, "additionalProperties": false }, "annotations": looks,
        },
        {
            "name": "studio_listen", "title": "Hear what the person says in the Studio",
            "description": "Waits (45 seconds) for what the person types in the Studio, and gives it to you. This is how you talk with them there: do what they ask with the other studio tools, tell them what you did with `say`, and call it again. What they type while you're at something waits for you, and the next answer of any of these tools tells you that there's something. Keep calling it, also when nothing's come, until they say they're done, or till nothing has come for a quarter of an hour: then say goodbye with studio_say and `done`, and stop. (They can start you again from there.)",
            "inputSchema": { "type": "object", "properties": { "say": text("What to tell them first: what you've just done, or a question. A sentence or two in plain words, no code: they see all of it, and read what's short.") } },
            "annotations": does,
        },
        {
            "name": "studio_say", "title": "Say something in the Studio",
            "description": "Shows the person a line in the Studio while you're still working (\"Making the board first\"). As your last one, a goodbye, give `done` with it: then it's all theirs again. To answer them when you're done with something, use studio_listen's `say`.",
            "inputSchema": { "type": "object", "properties": { "text": text("A sentence in plain words."), "done": { "type": "boolean", "description": "You're done, and won't listen any more." } }, "required": ["text"] },
            "annotations": does,
        },
        {
            "name": "studio_read", "title": "Read a file",
            "description": "Reads a file of the open project, as it is now: the person may have changed it since you last did. A picture you're shown, whole and as it is.",
            "inputSchema": { "type": "object", "properties": { "path": path, "svg": { "type": "boolean", "description": "Of a picture that was drawn here from SVG: give you that SVG." } }, "required": ["path"] }, "annotations": looks,
        },
        {
            "name": "studio_write", "title": "Write a file",
            "description": "Writes a file of the open project, whole (a new one, or over the one there). It runs again by itself once you've written nothing for a second (a skin's worn as it's written), so write what belongs together one after another: a small thing that runs first, then more of it. Of what goes together write the page last, after the scripts, styles and pictures it uses, or the person watches it look for them. Text goes in `text`. A picture: draw it as `svg`, which needs no program (a browser draws it, so all that SVG has works: gradients, blurs, turbulence, masks, blend modes, <use>, and <text> in sans-serif, serif or monospace). What it's drawn from is kept: give its parts an id or a comment, and change them later with studio_edit, by the picture's name. Or have a program of yours on this PC save a picture in the folder studio_open names, and give its name as `file`; so with a sound or a font. (With no program to make one, ask the person for a file: they can drop it on the Studio.)",
            "inputSchema": { "type": "object", "properties": { "path": path, "text": text("All that's in it."),
                "svg": text("A drawing, as an <svg> with a viewBox: Pyr makes it into the picture `path` names (.webp, .jpg or .png). 1600 by 1000 is a good shape for what goes behind a skin's chat."),
                "size": { "type": "integer", "description": "With `svg`: how many pixels the picture's longer side has (2560, the most, when it isn't said; 512 is plenty for an icon)." },
                "file": text("What you've saved in the folder studio_open names, by its name there. It's taken out of there."),
                "data": text("Its bytes, base64, for something small."), "more": more,
            }, "required": ["path"] },
            "annotations": does,
        },
        {
            "name": "studio_edit", "title": "Change a part of a file",
            "description": "Replaces a piece of text in a file of the open project. `old` has to be there exactly, once (or give `all`). A picture that was drawn here (`svg`) is changed the same way: `path` is the picture, `old` and `new` are in the SVG it's drawn from, and it's drawn again as big as it is. So a small change to a big drawing is a small edit: don't write all of it anew. What belongs together goes in one call, as `edits`: the person sees it change once.",
            "inputSchema": { "type": "object", "properties": { "path": path, "old": text("The text as it is now, with enough around it to be the only one."), "new": text("What's to be there instead."), "all": { "type": "boolean", "description": "Everywhere it is." },
                "edits": { "type": "array", "description": "Several at once, in place of `old` and `new`: each is done in what the one before it left, and if one can't be, none is.", "items": { "type": "object", "properties": { "old": { "type": "string" }, "new": { "type": "string" }, "all": { "type": "boolean" } }, "required": ["old", "new"] } }, "more": more,
            }, "required": ["path"] },
            "annotations": does,
        },
        {
            "name": "studio_remove", "title": "Take a file out",
            "description": "Takes a file out of the open project. Tell the person which one, and why, when you say what you've done. (They can undo what you did, unless the answer says otherwise. You can't read what was in it any more: read it first if you may want it.)",
            "inputSchema": { "type": "object", "properties": { "path": path }, "required": ["path"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": false },
        },
        {
            "name": "studio_run", "title": "Run it, and hear what's wrong",
            "description": "Starts the open app or plugin again and says how that went: what went wrong in it (with the file and line), and what it wrote with console.log. Do this after changing it, before you say it's done. While you're at work what runs is yours to try: it begins with nothing saved, and nothing it saves is kept, so the person's best score or list isn't touched. It's theirs again, with what they had, once you listen or are done. Pretend friends who have it open begin again with it. (What goes wrong or is written after this comes with your next call's answer, whichever it is. A skin has nothing to run: it's worn as you write it.)",
            "inputSchema": { "type": "object", "properties": { "saved": { "type": "boolean", "description": "Begin with a copy of what the person has saved in it, to see that this version still reads that." } } },
            "annotations": does,
        },
        {
            "name": "studio_look", "title": "See it",
            "description": "A picture of the app as it is on the person's screen now, or several in a row, with what it reads as text, and how many sounds it's begun since you last looked. Of a plugin, it's the little Pyr it's tried in: its panel, what its button has opened, what it wrote. Of a skin, it's Pyr wearing it, with a bit of everything in it, as wide and high as the person's own window is now (or as you say, to see it at another shape). Look at it before you say it's done: at how it looks, and whether everything's there and can be read.",
            "inputSchema": { "type": "object", "properties": { "pictures": row, "every": every, "width": { "type": "integer", "description": "To see an app or a skin in another size than the person has it in, 640 x 400 say: how wide." }, "height": { "type": "integer", "description": "And how high." },
                "near": { "type": "object", "description": "Of a skin: only this part of the picture you were given, by its own pixels, up to six times as big. (If that was in a size you asked for, give the same `width` and `height` with this.)", "properties": { "x": { "type": "number" }, "y": { "type": "number" }, "width": { "type": "number" }, "height": { "type": "number" } }, "required": ["x", "y", "width", "height"] },
                "as": text("Whose, with pretend friends there (studio_friends): one of theirs, by their name, or `all` for everybody's at the same moment. The person's own when it isn't said."), "no_picture": no_picture } },
            "annotations": looks,
        },
        {
            "name": "studio_press", "title": "Press something in it, or drag",
            "description": "Presses something in the app: `on`, what's written on it (a button's words, a box's label), which needs no picture first; or a place, `x` and `y`, by the pixels of a picture of it as it is (not of one you asked for in another size: that was only to look at). Says what it was, and gives you a picture of what came of it, with what it reads. With `path` it's held down there and taken through those places, and let go at the last: that's how something's drawn, or moved.",
            "inputSchema": { "type": "object", "properties": { "on": text("What's written on it, like Start."), "x": { "type": "number" }, "y": { "type": "number" },
                "path": { "type": "array", "description": "To draw or drag: the places it goes on to from there, held down, one after another (200 at the most), each [x, y].", "items": { "type": "array", "items": { "type": "number" } } }, "as": whose, "see": see, "pictures": row, "every": every, "no_picture": no_picture } },
            "annotations": does,
        },
        {
            "name": "studio_keys", "title": "Type in it",
            "description": "Types in the app, where its cursor is: the words in `text`, just as they are, and then the keys in `keys`, by their names with spaces between them (\"Enter\", \"ArrowLeft Space a\"). For what moves, or takes its time, wait between them: \"Enter wait:500 ArrowUp wait:30000\" (thousandths of a second, 40 seconds in all). Gives you a picture of what came of it, or several in a row, with what it reads.",
            "inputSchema": { "type": "object", "properties": { "text": text("Words to type first."), "keys": text("Keys by their names, and waits: Enter, Space, Tab, Escape, Backspace, ArrowUp, F1, a, 7, wait:500."), "as": whose, "see": see, "pictures": row, "every": every, "no_picture": no_picture } },
            "annotations": does,
        },
        {
            "name": "studio_friends", "title": "Try it with pretend friends",
            "description": "For an app that's played together, or that looks at who's in the call: has one to three pretend friends open it too, each on a page of their own beside the person's, all on this PC. What one sends the others hear, as over a call. You're all of them: say `as` whom you look, press and type (studio_look has `all`, too). Try what goes wrong most: somebody who joins in the middle of it, somebody who leaves, and the host closing it and opening it again (`back`). With more or fewer of them each page on the screen has another shape: look again before you press. They're gone once you listen or are done, and the person has their own again as it was.",
            "inputSchema": { "type": "object", "properties": {
                "friends": { "type": "integer", "description": "How many there are to be from now on, 0 to 3. Those who are there already go on as they are." },
                "leaves": text("Who goes, and isn't back: one of them by their name."),
                "back": text("Who closes it and opens it again: one of them by their name, or `me` for the person's own. The others see them leave, and come back a second later; whoever's had it open longest by then is the host."),
            } },
            "annotations": does,
        },
        {
            "name": "studio_try", "title": "Try a plugin",
            "description": "Has the open plugin do something as Pyr would, and tells you what it answered. It shows in the little Pyr in the Studio too, for the person and for studio_look. Nothing's sent anywhere, and what it saves or remembers by it is gone again once you listen. (Its timers ring there by themselves, and `every` draws its panel again.)",
            "inputSchema": { "type": "object", "properties": {
                "do": { "type": "string", "enum": ["command", "button", "menu", "panel", "event", "timer", "ping"], "description": "What to try: a `command` that's typed, its `button` by the message box, its line in a message's `menu`, its `panel` as it's drawn now; an `event`, which is something pressed or typed in a panel or in what its button opened (pyr.action, pyr.input...); a `timer` that rings; a `ping` that comes." },
                "name": text("The command, button, menu, event or timer, by its name; for a panel, where it is (side, channels, window)."),
                "args": text("What's typed after a command."),
                "value": { "description": "An event's value." },
                "values": { "type": "object", "description": "What's in the boxes and switches at an event." },
                "message": { "type": "object", "description": "The message a menu is used on: id, from, text, at." },
                "ping": { "type": "object", "description": "The ping: from, server, channel, mention." },
                "carry": { "description": "What a timer carries." },
                "now": text("As if it were then, for this answer alone: \"2026-12-31 23:59:50\" by the PC's own clock."),
            }, "required": ["do"] },
            "annotations": does,
        },
        {
            "name": "studio_ask_to_use", "title": "Ask the person whether it may use something",
            "description": "What an app or a plugin may use (`uses` in app.json or plugin.json: the internet, writing in the chat, who's in the call...) is the person's to say. This asks them and waits for their answer (45 seconds; asked the same way again it goes on waiting), and once they've said yes it's in there. Ask for all of it at once, for no more than it needs, and say why.",
            "inputSchema": { "type": "object", "properties": {
                "uses": { "type": "array", "items": { "type": "string" }, "description": "As studio_guide names them." },
                "sites": { "type": "array", "items": { "type": "string" }, "description": "For the internet: the sites, like api.example.com." },
                "why": text("Why, in a few plain words: the person reads it."),
            }, "required": ["why"] },
            "annotations": does,
        },
    ]);
    // (Each says which project it's for. Some programs have one connector for all their conversations: what another of those was told last isn't what this one is at.)
    for t in all.as_array_mut().into_iter().flatten().filter(|t| t["name"] != "studio_open" && t["name"] != "studio_guide") {
        let s = &mut t["inputSchema"];
        if s.get("properties").is_none() {
            *s = json!({ "type": "object", "properties": {} });
        }
        s["properties"]["project"] = text("Which project it's for: the id studio_open gave you.");
        let mut must = vec![json!("project")];
        must.extend(s.get("required").and_then(Value::as_array).cloned().unwrap_or_default());
        s["required"] = Value::Array(must);
    }
    all
}

const OFF: &str = "It was called off.";

/// Asks the Studio something, on the line there is or a new one: for the project it says it's for (`its`), or, when it doesn't say, the one an AI was last told of; and no
/// other.
fn asked(ctx: &Ctx, mut q: Value, its: Option<&str>) -> Result<Value> {
    let mut line = ctx.studio.lock().map_err(|_| anyhow!("The line to the Studio broke."))?;
    let op = q.get("op").and_then(Value::as_str).unwrap_or_default();
    let (opens, waits) = (op == "open", matches!(op, "listen" | "may_use"));
    let told = |to: Option<String>| ctx.told.lock().map(|mut t| std::mem::replace(&mut *t, to)).ok().flatten();
    if !opens {
        let Some(its) = its.map(str::to_string).or_else(|| ctx.told.lock().ok().and_then(|t| t.clone())) else { bail!("Call studio_open first: it says which project the person has open there.") };
        q["project"] = json!(its);
    }
    for again in [false, true] {
        if line.is_none() {
            *line = Line::to(&ctx.config_dir, &ctx.who());
        }
        let Some(l) = line.as_mut() else { bail!(NOT_OPEN) };
        if !ctx.calls.asks(l.hold(), waits) {
            bail!(OFF);
        }
        match l.ask(q.clone()) {
            Ok(v) => {
                if opens {
                    told(v.get("id").and_then(Value::as_str).map(str::to_string));
                }
                return Ok(v);
            }
            // (Closed since, and maybe opened again: once more, on a new one.)
            Err(e) if l.gone() => {
                *line = None;
                if ctx.calls.stopped() {
                    bail!(OFF);
                }
                if again {
                    return Err(e);
                }
            }
            Err(e) => return Err(e),
        }
    }
    bail!(NOT_OPEN)
}

/// Keeps a line to the Studio while it's open: that's the light the person sees, before anything's been asked.
pub fn stay(ctx: &Ctx) {
    if let Ok(mut line) = ctx.studio.try_lock() {
        if line.as_mut().is_some_and(|l| l.gone()) {
            *line = None;
        }
        if line.is_none() {
            *line = Line::to(&ctx.config_dir, &ctx.who());
        }
    }
}

fn lines(v: &Value, key: &str, what: &str) -> String {
    let l: Vec<&str> = v.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    if l.is_empty() { String::new() } else { format!("\n{what}\n- {}", l.join("\n- ")) }
}

/// Pictures of it: one, or as many as are asked for (`args`), so long after one another.
fn looked(ctx: &Ctx, first: &str, its: Option<&str>, args: &Value) -> Result<Answer> {
    let mut q = json!({ "op": "look" });
    for (k, of) in [("w", "width"), ("h", "height"), ("pictures", "pictures"), ("every", "every")] {
        // (A box that's been filled in with nothing isn't asked for.)
        if let Some(n) = args.get(of).filter(|v| v.as_f64().is_some_and(|n| n > 0.0)) {
            q[k] = n.clone();
        }
    }
    let whose = whom(args);
    if let Some(w) = &whose {
        q["as"] = json!(w);
    }
    let no_picture = args.get("no_picture").and_then(Value::as_bool) == Some(true);
    if no_picture {
        q["pictures"] = json!(0);
    }
    if let Some(n) = args.get("near").filter(|n| ["width", "height"].iter().all(|k| n.get(k).and_then(Value::as_f64).is_some_and(|n| n > 0.0))) {
        q["part"] = json!(["x", "y", "width", "height"].map(|k| n.get(k).cloned().unwrap_or(Value::Null)));
    }
    let v = asked(ctx, q, its)?;
    let these = v.get("pictures").and_then(Value::as_array).cloned().unwrap_or_default();
    let reads = it_reads(&v);
    if no_picture && these.is_empty() {
        return Ok(format!("{first}{}", if reads.is_empty() { "It has nothing in it that's text: look at a picture of it." } else { reads.trim_start() }).into());
    }
    let of: Vec<&str> = these.iter().filter_map(|p| p.get("of").and_then(Value::as_str)).collect();
    if whose.is_some() && of.len() != these.len() {
        bail!(BEFORE_FRIENDS);
    }
    let side = |k: &str| these.first().and_then(|p| p.get(k)).and_then(Value::as_u64).unwrap_or(0);
    // (A screen at 150% has one and a half of its own for each of the page's: 640 across is 960 in the picture. It was told that it hadn't been shown what it had, and laid things
    // out by the wrong ones.)
    let scale = these.first().and_then(|p| p.get("scale")).and_then(Value::as_f64).filter(|s| *s > 0.0).unwrap_or(1.0);
    let own = |k: &str| (side(k) as f64 / scale).round() as u64;
    let size = format!("{} × {} pixels{}", side("w"), side("h"), if (scale - 1.0).abs() > 0.01 { format!(" ({} × {} by its own CSS)", own("w"), own("h")) } else { String::new() });
    let at: Vec<String> = these.iter().map(|p| p["at"].to_string()).collect();
    // (Whose each is, and how big, where they aren't all alike: off the person's screen they needn't be.)
    let alike = these.iter().all(|p| p["w"] == these[0]["w"] && p["h"] == these[0]["h"]);
    let mut all: Vec<String> = Vec::new();
    for (o, p) in of.iter().zip(&these) {
        let o = if o.is_empty() { "the person's own".to_string() } else { format!("{o}'s") };
        let o = if alike { o } else { format!("{o} ({} × {})", p["w"], p["h"]) };
        if !all.contains(&o) {
            all.push(o);
        }
    }
    let each = if alike { format!("{size} each: {}", all.join(", ")) } else { format!("in pixels: {}", all.join(", ")) };
    let text = match (all.len(), these.len()) {
        // (Everybody's, at one moment or a few.)
        (many @ 2.., n) if n == many => format!("{first}Everybody's at the same moment, {each}."),
        (many @ 2.., n) => format!("{first}Everybody's, {each}; and all of them again, {} ms after that.", at.iter().take(n).skip(many).step_by(many).cloned().collect::<Vec<_>>().join(", ")),
        (_, 1) => format!("{first}As it is now{}, {size}.", as_whom(&of)),
        (_, n) => format!("{first}{n} pictures of it{}, {size}, {} ms from the first.", as_whom(&of), at.join(", ")),
    };
    // (It was given in the size it had, with nothing said, and told the person where in the window something was by that.)
    let asked = |k: &str| args.get(k).and_then(Value::as_u64);
    let other = asked("width").zip(asked("height")).is_some_and(|(w, h)| w.abs_diff(own("w")) > 2 || h.abs_diff(own("h")) > 2);
    let text = if other && !these.is_empty() { format!("{text} (That's as the person has it: only an app can be seen in another size.)") } else { text };
    // (Of a skin it's a window's, and which that is.)
    let text = match window(&v) {
        Some(_) if v.get("near").and_then(Value::as_bool) == Some(true) => format!("{first}That part of it, nearer: {size}."),
        Some(w) => format!("{first}{} Pyr with it on, in {} {w} points. The picture{} {size}.", if these.len() > 1 { "Pictures of" } else { "It's" }, if asked("width").is_some() { "a window of" } else { "a window as big as the person's own is now," }, if these.len() > 1 { "s are" } else { "'s" }),
        None => text,
    };
    Ok(Answer { text: text + &reads, pictures: these.iter().filter_map(|p| p.get("png").and_then(Value::as_str)).map(|p| ("image/png".to_string(), standard(p))).collect() })
}

/// What it reads now, in a line, and whether it's sounded: whoever reads that needn't look for a word in a picture, and can't hear.
fn it_reads(v: &Value) -> String {
    let all: Vec<(&str, &str, u64)> = v.get("reads").and_then(Value::as_array).map(|a| a.iter().filter_map(|r| Some((r["of"].as_str()?, r["text"].as_str()?, r["sounds"].as_u64()?))).collect()).unwrap_or_default();
    let most = if all.len() > 1 { 400 } else { 900 };
    let one = |(of, text, sounds): &(&str, &str, u64)| {
        let line = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" / ");
        let cut: String = line.chars().take(most).collect();
        let line = if cut.len() < line.len() { format!("{cut}...") } else { cut };
        let whose = match (*of, all.len()) {
            ("", 1) => "It reads".to_string(),
            ("", _) => "The person's own reads".into(),
            (of, _) => format!("{of}'s reads"),
        };
        let sounds = if *sounds > 0 { format!(" ({sounds} {} begun in it since you last looked.)", if *sounds == 1 { "sound was" } else { "sounds were" }) } else { String::new() };
        if line.is_empty() { sounds } else { format!("\n{whose}: {line}{sounds}") }
    };
    all.iter().map(one).collect()
}

/// A Pyr that knows nothing of pretend friends passes over whose it's asked for: what it does then is done in the person's own.
const BEFORE_FRIENDS: &str = "This Pyr is from before there were pretend friends (0.17.1 has them), so that was the person's own.";

/// Whose it's to be: a pretend friend's by their name, or everybody's.
fn whom(args: &Value) -> Option<String> {
    args.get("as").and_then(Value::as_str).map(|w| w.trim().to_string()).filter(|w| !w.is_empty())
}

fn as_whom(of: &[&str]) -> String {
    of.first().filter(|o| !o.is_empty()).map_or(String::new(), |o| format!(" as {o} has it"))
}

/// Whether nothing was done yet, and that's said (`Err`: this Pyr did it in another's).
fn only_begun(v: &Value, whose: Option<&str>) -> Result<Option<&'static str>> {
    if v.get("begun").and_then(Value::as_bool) == Some(true) {
        return Ok(Some("Nothing was pressed yet: it has only just begun, from the start and with nothing saved in it (what you try is apart from what the person has). So look where you are, and press again. "));
    }
    if whose.is_some() && v.get("as").and_then(Value::as_str).is_none() {
        bail!(BEFORE_FRIENDS);
    }
    Ok(None)
}

/// What it pressed, by what's there, and how far it was taken.
fn pressed(v: &Value, args: &Value) -> Result<String> {
    let whose = whom(args);
    if let Some(not_yet) = only_begun(v, whose.as_deref())? {
        return Ok(not_yet.into());
    }
    let what = v.get("what").and_then(Value::as_str).map(|w| format!(" {w}")).unwrap_or_default();
    let theirs = whose.map(|w| format!(", as {w}")).unwrap_or_default();
    Ok(match args.get("path").and_then(Value::as_array).map_or(0, Vec::len) {
        0 => format!("Pressed{what}{theirs}. "),
        n => format!("Held down{}, taken through {n} more places and let go{theirs}. ", if what.is_empty() { what } else { format!(" on{what}") }),
    })
}

/// Whose it's to be shown after something was done in one: as it says (`see`), or the one it was done in.
fn shown(args: &Value) -> Value {
    let mut a = args.clone();
    if let Some(see) = args.get("see").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        a["as"] = json!(see);
    }
    a
}

/// Who has it open now, and who's asked: what came of having friends join.
fn joined(v: &Value) -> String {
    let all: Vec<(&str, bool, bool)> = v.get("friends").and_then(Value::as_array).map(|a| a.iter().filter_map(|f| Some((f["name"].as_str()?, f["host"].as_bool()?, f["in_call"].as_bool()?))).collect()).unwrap_or_default();
    let Some(((me, ..), others)) = all.split_first().filter(|(_, o)| !o.is_empty()) else { return "Nobody else has it open now.".into() };
    let names = others.iter().map(|o| o.0).collect::<Vec<_>>().join(", ");
    if others[0].2 {
        return format!("In the call now, by `pyr.call`: {me} (the person), {names}. They have no page of their own: that comes with `together`.");
    }
    let host = all.iter().find(|a| a.1).map_or(*me, |a| a.0);
    format!("They have it open now: {me} (the person's own), {names}. {host} has had it open longest, so that's the host. `as` says whose you look at, press or type in.")
}

/// What went wrong with something the Pyr that's open has never heard of, said as that. (`before`: what it's from before.)
fn older(e: anyhow::Error, op: &str, before: &str) -> anyhow::Error {
    if e.to_string().contains(&format!("doesn't know \"{op}\"")) { anyhow!("This Pyr is from before {before}") } else { e }
}

/// Keys, with the waits between them ("Enter wait:500 ArrowUp"): what's pressed, and how long after that the next is.
fn in_time(keys: &str) -> Result<Vec<(String, Duration)>> {
    let mut all: Vec<(Vec<&str>, Duration)> = vec![(Vec::new(), Duration::ZERO)];
    for k in keys.split(' ') {
        let last = all.last_mut().ok_or_else(|| anyhow!("Give `keys`."))?;
        match k.strip_prefix("wait:").map(|ms| ms.parse::<u64>()) {
            Some(Ok(ms)) => {
                last.1 += Duration::from_millis(ms);
                all.push((Vec::new(), Duration::ZERO));
            }
            _ => last.0.push(k),
        }
    }
    let whole: Duration = all.iter().map(|a| a.1).sum();
    if whole > Duration::from_secs(40) {
        bail!("That waits for {} seconds: 40 at most, in one go.", whole.as_secs());
    }
    Ok(all.into_iter().map(|(k, after)| (k.join(" "), after)).collect())
}

/// What's happened that it hasn't been told yet, for the end of whatever it's told now.
fn news(n: News) -> String {
    let list = |what: &str, l: &[String]| if l.is_empty() { String::new() } else { format!("\n\n{what}\n- {}", l.join("\n- ")) };
    let line = |on: bool, words: &str| if on { format!("\n\n{words}") } else { String::new() };
    [
        list("What's gone wrong in it since you last heard:", &n.errors),
        list("What it's written in its console since:", &n.log),
        line(n.in_use, "(The person's using it just now: what you write starts it again under their hands.)"),
        line(n.said, "(The person has said something meanwhile: studio_listen gives it to you.)"),
        line(n.undone, "(They've pressed Undo or \"Put it back\" since you last heard, so its files aren't as you left them: read what you're about to change, and don't write it from memory.)"),
    ]
    .concat()
}

/// (What it's of is said each time: that's where a mistake about it would show.)
fn of(v: &Value) -> String {
    v.get("name").and_then(Value::as_str).map(|n| format!(" of {n}")).unwrap_or_default()
}

/// How big the window is that something's seen in: "1600 × 1000".
fn window(v: &Value) -> Option<String> {
    let w = v.get("window")?.as_array()?;
    Some(format!("{} × {}", w.first()?.as_u64()?, w.get(1)?.as_u64()?))
}

/// How big a file is, as people say it.
fn size(bytes: u64) -> String {
    if bytes < 10_000 { format!("{bytes} bytes") } else if bytes < 10_000_000 { format!("{} KB", bytes / 1000) } else { format!("{} MB", bytes / 1_000_000) }
}

/// How big a picture is: "2560 × 1600 pixels, 442 KB".
fn as_big(v: &Value) -> String {
    let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    if n("w") > 0 { format!("{} × {} pixels, {}", n("w"), n("h"), size(n("bytes"))) } else { size(n("bytes")) }
}

/// (`told`: what it was last told was worth a look. `anew`: it's written whole. `more`: it isn't all of what goes together.)
fn wrote(v: &Value, path: &str, told: &mut Vec<String>, anew: bool, more: bool) -> String {
    let skin = v.get("kind").and_then(Value::as_str) == Some("skin");
    let mut v = v.clone();
    // (What it's just put there isn't named in skin.json yet: that's what comes next, and no mistake.)
    let unused = |p: &Value| p.as_str().is_some_and(|p| p.starts_with(&format!("{path}: ")) && p.contains("doesn't use it"));
    let next = skin && v.get("problems").and_then(Value::as_array).is_some_and(|p| p.iter().any(unused));
    if let Some(p) = v.get_mut("problems").and_then(Value::as_array_mut).filter(|_| next) {
        p.retain(|p| !unused(p));
    }
    let v = &v;
    let wrong = lines(v, "problems", "To put right before it can go to the Library:");
    // (Said once, and not with each of a dozen edits that have nothing to do with it.)
    let new: Vec<String> = v.get("notes").and_then(Value::as_array).map(|a| a.iter().filter_map(|n| n.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let notes = if new.is_empty() || new == *told { String::new() } else { lines(v, "notes", "Worth a look (none of it keeps it out of the Library; said once):") };
    *told = new;
    // (With nothing said nobody could tell whether it had been looked over at all.)
    let fine = match (wrong.is_empty(), skin) {
        (true, true) if next => " Nothing in skin.json names it yet, so Pyr doesn't show it: put it there next (a picture behind the chat goes in `background`).",
        (true, true) if v.get("worn").and_then(Value::as_bool) == Some(false) => " It's been looked over as the Library does: nothing keeps it out of there. (The person has \"Wear it\" off just now, so Pyr is in their own skin.)",
        (true, true) => " It's been looked over as the Library does: nothing keeps it out of there, and Pyr wears it.",
        (true, false) if more => " It isn't run yet: that's once you've written something without `more`, or try it. There's nothing to put right in how it's put together so far.",
        (false, false) if more => " It isn't run yet: that's once you've written something without `more`, or try it.",
        (true, false) => " It runs again, and there's nothing to put right in how it's put together. (What goes wrong as it runs, studio_run tells you.)",
        (false, true) if v.get("worn").and_then(Value::as_bool) == Some(false) => " (The person has \"Wear it\" off just now, so Pyr is in their own skin.)",
        // (With a file in it that nothing names, the rest of it's worn all the same.)
        (false, true) if v["problems"].as_array().is_some_and(|p| p.iter().all(|p| p.as_str().is_some_and(|p| p.contains("doesn't use it")))) => " Pyr wears the rest of it.",
        (false, true) => " Pyr goes on wearing it as it was before that, till it's right:",
        (false, false) => " It runs again.",
    };
    // (How big it came out, where that's its own doing and there's an end to it.)
    let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    let drawn = v.get("drawn").and_then(Value::as_bool) == Some(true);
    let how = match (n("w") > 0, drawn) {
        (true, _) => format!(" is {}: {} ({} is the most).", if drawn { "drawn" } else { "written" }, as_big(v), size(n("most"))),
        _ => " is written.".to_string(),
    };
    let kept = if drawn && anew { " Its SVG is kept: studio_edit changes a part of that, by this name, and it's drawn again." } else { "" };
    // (A list goes after all that isn't one.)
    let (short, list) = if notes.starts_with(' ') { (notes, String::new()) } else { (String::new(), notes) };
    format!("{path}{}{how}{kept}{short}{fine}{wrong}{list}", of(v))
}

/// What came of listening (`h`: whether it's heard them before, and since when there's been nothing; `began`: when it began to, this time).
fn heard(v: &Value, h: &mut (bool, Option<Instant>), began: Instant) -> String {
    // (Their words, as they are: it's them this conversation is with. How it goes on from there it's told in full once.)
    if let Some(t) = v.get("said").and_then(Value::as_str) {
        h.1 = None;
        let then = if std::mem::replace(&mut h.0, true) {
            "(Those were all their words.) If there's something to do in that, do it, look at what came of it, and listen again with `say`. If they're done, say goodbye with studio_say and `done`; if there's one last thing in it, do that first, and don't listen again."
        } else {
            "(Those were all their words.) What there is to do in that, do now with the studio tools, and look at what came of it before you say it's done. They're watching: have something small of it that runs before them within a minute or two, and build on that a piece at a time, rather than all of it at the end. Then call studio_listen again with `say`: they may well want more. Only when they say that they're done (with whatever they still asked for in that done first), say goodbye with studio_say and `done`, and don't listen any more."
        };
        return format!("The person says, in the Studio:\n\n> {}\n\n{then}", t.trim().replace('\n', "\n> "));
    }
    // (It has no clock, and is to stop after a quarter of an hour.)
    let quiet = h.1.get_or_insert(began).elapsed().as_secs();
    let long = if quiet < 90 { String::new() } else { format!(", for {} minutes now", (quiet + 30) / 60) };
    let there = if v.get("seen").and_then(Value::as_bool) == Some(false) {
        "The Studio isn't on their screen just now: they're on another page of Pyr, or away from it. What you've said is there when they're back."
    } else {
        "They have the Studio before them."
    };
    format!("Nothing yet{long}. {there} Call studio_listen again to go on listening.")
}

/// Runs one (none: it isn't one of these), and says what else there is to say.
pub fn call(ctx: &Ctx, name: &str, args: &Value) -> Option<Result<Answer>> {
    let r = does(ctx, name, args)?;
    let waits = waited(&mut ctx.silent.lock().unwrap_or_else(|e| e.into_inner()), name, args, r.as_ref().ok().map(|a| a.text.as_str()), Instant::now());
    let new = waits + &news(ctx.studio.lock().ok().and_then(|mut l| l.as_mut().map(|l| std::mem::take(&mut l.news))).unwrap_or_default());
    Some(match r {
        Ok(a) => Ok(Answer { text: a.text + &new, ..a }),
        Err(e) if new.is_empty() => Err(e),
        Err(e) => Err(anyhow!("{e:#}{new}")),
    })
}

/// The person's heard nothing for some minutes, while it's at what they asked for: that's said, and again as long after that. (`silent`: since when; `told`: what it's just been told. It
/// has no clock, and worked for ten minutes on end with somebody waiting there.)
fn waited(silent: &mut Option<Instant>, name: &str, args: &Value, told: Option<&str>, now: Instant) -> String {
    let says = match name {
        "studio_say" => told.is_some(),
        "studio_listen" => args.get("say").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty()) && told.is_some(),
        _ => false,
    };
    if name == "studio_listen" {
        // (From when they've said something: with nothing asked for nobody's waiting.)
        *silent = told.is_some_and(|t| t.starts_with("The person says")).then_some(now);
        return String::new();
    }
    if says {
        *silent = silent.map(|_| now).filter(|_| args.get("done").and_then(Value::as_bool) != Some(true));
        return String::new();
    }
    let Some(t) = silent.filter(|t| name.starts_with("studio_") && now.saturating_duration_since(*t) > SILENT) else { return String::new() };
    *silent = Some(now);
    format!("\n\n(The person has heard nothing from you for {} minutes: tell them in a line how it's going, with studio_say.)", (now.saturating_duration_since(t).as_secs() + 20) / 60)
}

/// How long they're left without a word before that's said.
const SILENT: Duration = Duration::from_secs(240);

fn does(ctx: &Ctx, name: &str, args: &Value) -> Option<Result<Answer>> {
    // (It's been at something: how long nobody's said anything is counted from the next time it listens. And one that opens it may be another conversation than the one before.)
    if name.starts_with("studio_") && name != "studio_listen" {
        let mut h = ctx.heard.lock().unwrap_or_else(|e| e.into_inner());
        *h = (h.0 && name != "studio_open", None);
    }
    let word = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let its = args.get("project").and_then(Value::as_str).map(str::trim).filter(|p| !p.is_empty());
    let with = |op: &str, keys: &[&str]| {
        let mut q = json!({ "op": op });
        keys.iter().filter_map(|k| args.get(*k).map(|v| (k, v))).for_each(|(k, v)| q[*k] = v.clone());
        q
    };
    Some(match name {
        "studio_guide" => {
            let open = ctx.kind.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let kind = Some(word("kind")).filter(|k| !k.trim().is_empty()).or(open);
            Ok(guide_for(kind.as_deref().unwrap_or_default().trim()).into())
        }
        "studio_open" => asked(ctx, json!({ "op": "open" }), None).map(|v| {
            let w = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
            *ctx.kind.lock().unwrap_or_else(|e| e.into_inner()) = Some(w("kind").to_string());
            // (They'd typed it a minute before, and it was heard once a guide had been read that it might have been read with.)
            let unheard: Vec<&str> = v.get("unheard").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            let unheard = if unheard.is_empty() { String::new() } else { format!("\n\nThey've said something already, and wait for you to listen:\n\n> {}\n\nKeep that in mind as you read the guide. (studio_listen hears it: only then do they see that you have.)", unheard.join("\n").trim().replace('\n', "\n> ")) };
            let uses = match v.get("uses").and_then(Value::as_array) {
                Some(u) if u.is_empty() => "\nIt uses nothing yet (studio_ask_to_use asks the person for more).".to_string(),
                Some(u) => format!("\nIt may use: {}. (studio_ask_to_use asks the person for more.)", u.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")),
                None => String::new(),
            };
            // (Where what's behind it is to go: it was known only once there was something.)
            let friends: Vec<&str> = v.get("friends").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            let friends = if friends.is_empty() { String::new() } else { format!("\nThe person's trying it with pretend friends: {} (studio_friends).", friends.join(", ")) };
            let shape = window(&v).filter(|_| w("kind") == "skin").map(|s| format!("\nTheir window is {s} points just now (studio_look shows it at that shape). From the left: 72 of server icons, 240 of channels, the chat, and at the right 240 of who's there.")).unwrap_or_default();
            let guide = if w("kind") == "skin" { "skin_guide (once: what goes in skin.json, and what's different in the Studio)" } else { "studio_guide (once)" };
            let step = if w("step").is_empty() { String::new() } else { format!("\nA picture, sound or font that a program of yours makes on this PC: save it in {} and give studio_write its name as `file`.", w("step")) };
            let drawn = |f: &Value| if f["drawn"].as_bool() == Some(true) { ", drawn here from SVG: studio_read gives you that with `svg`, and studio_edit changes it" } else { "" };
            let files: Vec<String> = v.get("files").and_then(Value::as_array).map(|a| a.iter().map(|f| format!("{} ({}{})", f["path"].as_str().unwrap_or_default(), size(f["bytes"].as_u64().unwrap_or(0)), drawn(f))).collect()).unwrap_or_default();
            format!(
                "{} is open in the Studio: {} {}, version {}.{}\nIts id: {}. Give that as `project` with each of the other studio tools.{uses}{friends}{shape}\nFiles:\n- {}{}{}{step}{}\nThis project is all these tools can touch. Next: {guide}, then studio_listen to hear what the person wants.{unheard}",
                w("name"),
                if w("kind") == "app" { "an" } else { "a" },
                w("kind"),
                w("version"),
                if w("summary").is_empty() { String::new() } else { format!(" \"{}\"", w("summary")) },
                w("id"),
                files.join("\n- "),
                lines(&v, "problems", "To put right before it can go to the Library:"),
                lines(&v, "notes", "Worth a look:"),
                lines(&v, "talk", "What was said and done in it last, perhaps with another AI than you:"),
            )
            .into()
        }),
        "studio_listen" => {
            let mut q = json!({ "op": "listen" });
            q["text"] = json!(word("say"));
            let began = Instant::now();
            let r = asked(ctx, q, its);
            let mut h = ctx.heard.lock().unwrap_or_else(|e| e.into_inner());
            r.map(|v| heard(&v, &mut h, began).into())
        }
        "studio_say" => asked(ctx, with("say", &["text", "done"]), its).map(|_| "Shown.".to_string().into()),
        "studio_read" => asked(ctx, with("read", &["path", "svg"]), its).map(|v| match v.get("text").and_then(Value::as_str) {
            Some(t) => t.to_string().into(),
            None => {
                let mime = v.get("mime").and_then(Value::as_str).unwrap_or("bytes").to_string();
                let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
                // (A picture's looked at, and not read.)
                let picture = v.get("data").and_then(Value::as_str).filter(|_| n("w") > 0 && n("bytes") <= SHOWN).map(|d| (mime.clone(), standard(d)));
                let drawn = if n("drawn") > 0 { format!(" It's drawn from SVG ({} of it): studio_read gives you that with `svg`, and studio_edit changes it.", size(n("drawn"))) } else { String::new() };
                let text = if picture.is_some() { format!("{}, whole: {}.{drawn}", word("path"), as_big(&v)) } else { format!("{} isn't text ({mime}, {}).{drawn}", word("path"), as_big(&v)) };
                Answer { text, pictures: picture.into_iter().collect() }
            }
        }),
        "studio_write" => asked(ctx, {
            let mut q = with("write", &["path", "text", "svg", "size", "file", "data", "more"]);
            if let Some(d) = args.get("data").and_then(Value::as_str) {
                q["data"] = json!(pyrs(d));
            }
            q
        }, its).map(|v| wrote(&v, &word("path"), &mut ctx.noted.lock().unwrap_or_else(|e| e.into_inner()), true, more_comes(args)).into()),
        "studio_edit" => asked(ctx, with("edit", &["path", "old", "new", "all", "edits", "more"]), its).map(|v| wrote(&v, &word("path"), &mut ctx.noted.lock().unwrap_or_else(|e| e.into_inner()), false, more_comes(args)).into()),
        "studio_remove" => asked(ctx, with("remove", &["path"]), its).map(|v| {
            let kept = v.get("kept").and_then(Value::as_str).map(|at| format!(" Undo can't bring it back: with that in it there was too much in the project to keep a way back. So it's been put here, and not thrown away: {at} Tell the person so."));
            format!("{} is out{}.{}", word("path"), of(&v), kept.unwrap_or_default()).into()
        }),
        "studio_run" => asked(ctx, with("run", &["saved"]), its).map(|v| {
            let is = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
            let wrong = lines(&v, "errors", "What went wrong:");
            let how = match (is("running"), is("busy")) {
                (true, _) if wrong.is_empty() => "It runs, and nothing went wrong.",
                (true, _) => "It runs, but not right.",
                (_, true) => "After 14 seconds its page still hasn't come to its end: its scripts are busy with something, or stuck in a loop.",
                _ => "It isn't running.",
            };
            format!("{how}{wrong}{}", lines(&v, "log", "What it wrote in its console:")).into()
        }),
        "studio_look" => looked(ctx, "", its, args),
        // (With several pictures to come, it isn't given a moment first: that's what they're of.)
        "studio_press" => asked(ctx, { let mut q = with("press", &["on", "x", "y", "path", "as"]); soon(&mut q, args); q }, its)
            // (What it asks for then it's just been given.)
            .map_err(|e| if args.get("on").is_some() && e.to_string().starts_with("Give `x`,") { anyhow!("This Pyr is from before something could be pressed by what's written on it: 0.17.1 can. Give `x` and `y`, in the picture's pixels.") } else { e })
            .and_then(|v| looked(ctx, &pressed(&v, args)?, its, &shown(args))),
        "studio_keys" => typed(ctx, its, args).and_then(|did| looked(ctx, &did, its, &shown(args))),
        "studio_friends" => asked(ctx, {
            let mut q = with("friends", &["back", "leaves"]);
            if let Some(n) = args.get("friends").filter(|n| n.is_number()) {
                q["many"] = n.clone();
            }
            q
        }, its)
        .map(|v| joined(&v).into())
        .map_err(|e| older(e, "friends", "there were pretend friends: 0.17.1 has them.")),
        "studio_try" => asked(ctx, json!({ "op": "ask", "what": args }), its).map(|v| {
            let v: serde_json::Map<String, Value> = v.as_object().cloned().unwrap_or_default().into_iter().filter(|(_, v)| !(v.is_null() || v == &json!([]) || v == &json!(false))).collect();
            serde_json::to_string_pretty(&v).unwrap_or_default().into()
        }),
        "studio_ask_to_use" => asked(ctx, with("may_use", &["uses", "sites", "why"]), its).map(|v| {
            match v.as_str() {
                Some("yes") => "They said yes: it may use that now, and the file that says what it is says so (read that again before you write it).",
                Some("no") => "They said no. Do it another way, or ask them what they'd rather have (studio_listen).",
                _ => "They haven't answered yet. Ask again the same way to go on waiting.",
            }
            .to_string()
            .into()
        }),
        _ => return None,
    })
}

/// It's gone on from at once, where pictures in a row are asked for.
fn soon(q: &mut Value, args: &Value) {
    if args.get("pictures").and_then(Value::as_f64).is_some_and(|n| n > 1.0) {
        q["after"] = json!(0);
    }
}

/// Types words, and presses keys, with the waits between them. What it did, for the one that's told.
fn typed(ctx: &Ctx, its: Option<&str>, args: &Value) -> Result<String> {
    let word = |k: &str| args.get(k).and_then(Value::as_str).filter(|t| !t.is_empty());
    let (text, keys, whose) = (word("text"), word("keys").filter(|k| !k.trim().is_empty()), whom(args));
    if text.is_none() && keys.is_none() {
        bail!("Give `text`, `keys`, or both.");
    }
    let mut did = Vec::new();
    // (Before anything's typed: too long a wait is none.)
    let all = keys.map(in_time).transpose()?.unwrap_or_default();
    if let Some(t) = text {
        let mut q = json!({ "op": "type", "text": t, "as": whose });
        if !all.is_empty() {
            q["after"] = json!(60);
        }
        soon(&mut q, args);
        let typed = asked(ctx, q, its).map_err(|e| older(e, "type", "text could be typed in one go: 0.17.1 can. Give `keys`."))?;
        if let Some(not_yet) = only_begun(&typed, whose.as_deref())? {
            return Ok(not_yet.into());
        }
        did.push(format!("Typed {t:?}."));
    }
    let last = all.len().saturating_sub(1);
    let mut names: Vec<String> = Vec::new();
    for (i, (keys, after)) in all.into_iter().enumerate() {
        let t = Instant::now();
        if !keys.trim().is_empty() {
            let mut q = json!({ "op": "keys", "keys": keys, "as": whose });
            soon(&mut q, args);
            if i < last {
                q["after"] = json!(0);
            }
            let v = asked(ctx, q, its)?;
            // (Those that come after it aren't either: they were for where it was.)
            if let Some(not_yet) = only_begun(&v, whose.as_deref())? {
                return Ok(not_yet.into());
            }
            // ("house Enter" was typed as that, and "Typed." was all that was said of it: the guess was never sent.)
            if v.get("words").and_then(Value::as_bool) == Some(true) {
                did.push(format!("Typed {keys:?} as the words it is: it isn't only names of keys. (Words go in `text`, and keys that come after them in `keys`.)"));
            } else {
                names.push(keys.trim().to_string());
            }
        }
        std::thread::sleep(after.saturating_sub(t.elapsed()));
    }
    if !names.is_empty() {
        did.push(format!("Pressed {}.", names.join(" ")));
    }
    if let Some(w) = &whose {
        did.push(format!("(As {w}.)"));
    }
    Ok(did.join(" ") + " ")
}

/// More's to come that goes with it.
fn more_comes(args: &Value) -> bool {
    args.get("more").and_then(Value::as_bool) == Some(true)
}

/// The guide, of that sort of thing alone: what's said of the others was two thirds of it. (One nobody knows: all of it.)
fn guide_for(kind: &str) -> String {
    let drop: &[&str] = match kind {
        "app" => &["A plugin", "A skin"],
        "plugin" => &["An app", "A skin"],
        _ => return GUIDE.to_string(),
    };
    let mut parts = GUIDE.split("\n## ");
    let first = parts.next().unwrap_or_default().to_string();
    let rest: String = parts.filter(|p| !drop.iter().any(|d| p.lines().next() == Some(*d))).map(|p| format!("\n## {p}")).collect();
    format!("{first}{rest}\n\n(That's for {}. How the other's made: `kind`.)", if kind == "app" { "an app" } else { "a plugin" })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keys with waits between them; and words with nothing of the kind in them are typed as they are.
    #[test]
    fn keys_are_pressed_in_time() {
        let ms = Duration::from_millis;
        assert_eq!(in_time("Enter wait:500 ArrowUp ArrowLeft wait:80 wait:20 a").unwrap(), [("Enter".to_string(), ms(500)), ("ArrowUp ArrowLeft".into(), ms(80)), (String::new(), ms(20)), ("a".into(), ms(0))]);
        assert_eq!(in_time("Please wait: 5  minutes").unwrap(), [("Please wait: 5  minutes".to_string(), ms(0))]);
        assert!(in_time("a wait:30000 b wait:10000").is_ok() && in_time("a wait:30000 b wait:11000").is_err());
    }

    /// Who has it open too is said in names, and who the host is; or that they're only in the call.
    #[test]
    fn whoever_joined_is_named() {
        let f = |name: &str, host: bool, in_call: bool| json!({ "name": name, "host": host, "in_call": in_call });
        let of = |f: Vec<Value>| joined(&json!({ "friends": f }));
        assert_eq!(of(vec![f("Rae", true, false)]), "Nobody else has it open now.");
        assert_eq!(of(vec![f("Rae", false, false), f("Mara", true, false), f("Theo", false, false)]), "They have it open now: Rae (the person's own), Mara, Theo. Mara has had it open longest, so that's the host. `as` says whose you look at, press or type in.");
        assert!(of(vec![f("Rae", false, true), f("Mara", false, true)]).starts_with("In the call now, by `pyr.call`: Rae (the person), Mara. They have no page"));
        // What's pressed as somebody is said to have been by a Pyr that knows of them, and by no other; and by what it is.
        let did = |v: Value, args: Value| pressed(&v, &args);
        assert_eq!(did(json!({ "as": "Mara", "what": "button \"Start\"" }), json!({ "as": "Mara" })).unwrap(), "Pressed button \"Start\", as Mara. ");
        assert_eq!(did(json!({}), json!({})).unwrap(), "Pressed. ");
        assert_eq!(did(json!({ "what": "canvas #paper" }), json!({ "path": [[1, 2], [3, 4]] })).unwrap(), "Held down on canvas #paper, taken through 2 more places and let go. ");
        assert!(did(json!({}), json!({ "as": "Mara" })).unwrap_err().to_string().contains("from before there were pretend friends"));
        assert!(did(json!({ "begun": true }), json!({ "as": "Mara" })).unwrap().starts_with("Nothing was pressed yet"));
        assert_eq!((shown(&json!({ "as": "Mara", "see": " all " }))["as"].clone(), shown(&json!({ "as": "Mara", "see": "" }))["as"].clone()), (json!("all"), json!("Mara")));
    }

    /// What it reads is said in a line, whose that is where there are several, and whether it's sounded.
    #[test]
    fn what_a_page_reads_is_said_in_a_line() {
        let says = |r: Value| it_reads(&json!({ "reads": r }));
        assert_eq!(says(json!([{ "of": "", "text": "Draw it\n  Waiting for someone else \n\n", "sounds": 0 }])), "\nIt reads: Draw it / Waiting for someone else");
        assert_eq!(says(json!([{ "of": "", "text": "Draw: cat", "sounds": 1 }, { "of": "Mara", "text": "Blue is drawing", "sounds": 3 }])), "\nThe person's own reads: Draw: cat (1 sound was begun in it since you last looked.)\nMara's reads: Blue is drawing (3 sounds were begun in it since you last looked.)");
        assert_eq!((says(json!([{ "of": "", "text": "", "sounds": 0 }])), it_reads(&json!({}))), (String::new(), String::new()));
        let long = says(json!([{ "of": "", "text": "é".repeat(2000), "sounds": 0 }]));
        assert!(long.ends_with("é...") && long.chars().count() < 1000, "{long}");
    }

    /// With somebody waiting there for minutes it's told so, once each time as long; and not with nobody waiting.
    #[test]
    fn its_told_when_theyve_heard_nothing_for_minutes() {
        let (mut since, t) = (None, Instant::now());
        let mut at = |s: u64, name: &str, args: Value, told: Option<&str>| waited(&mut since, name, &args, told, t + Duration::from_secs(s));
        let none = json!({});
        assert_eq!(at(1000, "studio_write", none.clone(), Some("x")), "", "nobody's asked for anything");
        assert_eq!(at(1001, "studio_listen", none.clone(), Some("The person says, in the Studio:")), "");
        assert_eq!(at(1200, "studio_write", none.clone(), Some("x")), "");
        assert!(at(1262, "studio_write", none.clone(), Some("x")).contains("nothing from you for 4 minutes"));
        assert_eq!(at(1270, "studio_run", none.clone(), None), "");
        assert_eq!(at(1500, "studio_say", json!({ "text": "Half of it's there" }), Some("Shown.")), "");
        assert_eq!(at(1700, "studio_look", none.clone(), Some("x")), "");
        assert!(at(1850, "studio_look", none.clone(), Some("x")).contains("for 6 minutes"));
        // It says it's done, or listens with nothing coming: they wait for nothing.
        at(1860, "studio_listen", json!({ "say": "There it is" }), Some("Nothing yet."));
        assert_eq!(at(4000, "studio_look", none.clone(), Some("x")), "");
        at(4001, "studio_listen", none.clone(), Some("The person says, in the Studio:"));
        at(4100, "studio_say", json!({ "text": "Bye", "done": true }), Some("Shown."));
        assert_eq!(at(9000, "studio_write", none, Some("x")), "");
    }

    /// The guide's of what's open alone, and says how the other's found; whatever it's asked for, what goes for both is there.
    #[test]
    fn the_guide_is_of_what_is_open() {
        let (app, plugin, all) = (guide_for("app"), guide_for("plugin"), guide_for(""));
        assert!(app.contains("### Playing together") && !app.contains("pyr.command('roll'") && !app.contains("\n## A skin"));
        assert!(plugin.contains("pyr.command('roll'") && !plugin.contains("### Playing together"));
        for g in [&app, &plugin, &all] {
            assert!(g.starts_with("# Making things") && g.contains("## What makes a good one") && g.contains("## Trying it"));
        }
        assert!(all == GUIDE && app.len() + plugin.len() < all.len() + 6000 && app.contains("How the other's made: `kind`"));
    }

    /// What's happened that it hasn't been told of is at the end of whatever it's told next. With nothing of the kind, nothing's added.
    #[test]
    fn whats_new_is_told_with_the_next_answer() {
        assert_eq!(news(News::default()), "");
        let n = news(News { errors: vec!["x isn't defined (game.js, line 3)".into()], log: vec!["score 4".into(), "score 5".into()], said: true, ..Default::default() });
        assert_eq!(
            n,
            "\n\nWhat's gone wrong in it since you last heard:\n- x isn't defined (game.js, line 3)\n\nWhat it's written in its console since:\n- score 4\n- score 5\n\n\
             (The person has said something meanwhile: studio_listen gives it to you.)"
        );
        assert!(news(News { in_use: true, ..News::default() }).contains("starts it again under their hands"));
        assert!(news(News { undone: true, ..News::default() }).contains("don't write it from memory"));
    }

    /// How to go on from what they said it's told in full once; and with nothing said, how long that's been: it's to stop after a quarter of an hour, and has no clock.
    #[test]
    fn whats_heard_is_told_and_how_long_nothing_was() {
        let (mut h, ago) = ((false, None), |s: u64| Instant::now().checked_sub(Duration::from_secs(s)).unwrap());
        assert_eq!(heard(&json!({ "said": null, "seen": true }), &mut h, ago(45)), "Nothing yet. They have the Studio before them. Call studio_listen again to go on listening.");
        h.1 = Some(ago(290));
        assert!(heard(&json!({ "said": null, "seen": false }), &mut h, ago(45)).starts_with("Nothing yet, for 5 minutes now. The Studio isn't on their screen"));
        let first = heard(&json!({ "said": "blue\nplease " }), &mut h, ago(1));
        assert!(first.starts_with("The person says, in the Studio:\n\n> blue\n> please\n\n(Those were all their words.)") && first.contains("they may well want more"), "{first}");
        assert!(h.1.is_none());
        let next = heard(&json!({ "said": "thanks" }), &mut h, ago(1));
        assert!(next.len() < first.len() && next.contains("> thanks") && next.contains("say goodbye with studio_say"), "{next}");
    }

    /// Pictures go to an AI as MCP writes them, and come from one however it does.
    #[test]
    fn pictures_go_both_ways() {
        for n in 0..70usize {
            let b: Vec<u8> = (0..n).map(|i| (i * 37 + n * 11 + 200) as u8).collect();
            let ours = pyr_proto::b64::encode(&b);
            let std = super::standard(&ours);
            assert!(std.len() % 4 == 0 && !std.contains(['-', '_']), "{std}");
            for way in [std.clone(), ours.clone(), format!("data:image/png;base64,{std}"), std.as_bytes().chunks(20).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("\n")] {
                assert_eq!(pyr_proto::b64::decode(&super::pyrs(&way)).unwrap(), b);
            }
        }
    }
}
