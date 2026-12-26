//! Pyr's Studio, for the AI (0.17.0): the app, plugin or skin the person has open there, and that alone. All of it is done by
//! Pyr, at the other end of a line on this PC (`pyr_engine::studio::door`), which is only there while the person has the Studio
//! open and lets an AI in; the line is kept while the connector runs, and that's the light they see.
//!
//! The person needn't leave the Studio: what they type there comes back from `studio_listen`, and what's said with
//! `studio_say` shows up there.

use anyhow::{Result, anyhow, bail};
use pyr_engine::studio::{GUIDE, door::Line};
use serde_json::{Value, json};

use crate::tools::Ctx;

/// What a tool gives back: words, and maybe a picture (PNG, base64).
pub struct Answer {
    pub text: String,
    pub picture: Option<String>,
}

impl From<String> for Answer {
    fn from(text: String) -> Answer {
        Answer { text, picture: None }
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
    json!([
        {
            "name": "studio_open", "title": "What's open in the Studio",
            "description": "What the person has open in Pyr's Studio: an app, a plugin or a skin, its files, and whether anything's wrong with it. Call this first when they ask you to work with them in Pyr's Studio, read studio_guide once, then call studio_listen.",
            "inputSchema": none, "annotations": looks,
        },
        {
            "name": "studio_guide", "title": "How apps and plugins are made",
            "description": "How a Pyr app (a page with `pyr` in its scripts) and a Pyr plugin (a script that says what it adds) are made, and all that `pyr` can do in each. Read it before writing either.",
            "inputSchema": none, "annotations": looks,
        },
        {
            "name": "studio_listen", "title": "Hear what the person says in the Studio",
            "description": "Waits (45 seconds at most) for what the person types in the Studio, and gives it to you. This is how you talk with them there: do what they ask with the other studio tools, tell them what you did with `say`, and call it again. Keep calling it, also when nothing's come, until they say they're done.",
            "inputSchema": { "type": "object", "properties": { "say": text("What to tell them first: what you've just done, or a question. A sentence or two in plain words, no code.") } },
            "annotations": does,
        },
        {
            "name": "studio_say", "title": "Say something in the Studio",
            "description": "Shows the person a line in the Studio while you're still working (\"Making the board first\"). To answer them when you're done, use studio_listen's `say`.",
            "inputSchema": { "type": "object", "properties": { "text": text("A sentence in plain words.") }, "required": ["text"] },
            "annotations": does,
        },
        {
            "name": "studio_read", "title": "Read a file",
            "description": "Reads a file of the open project, as it is now: the person may have changed it since you last did.",
            "inputSchema": { "type": "object", "properties": { "path": path }, "required": ["path"] }, "annotations": looks,
        },
        {
            "name": "studio_write", "title": "Write a file",
            "description": "Writes a file of the open project, whole (a new one, or over the one there). It runs again by itself a moment later: write a page last, after the scripts, styles and pictures it uses, or the person watches it look for them. Text goes in `text`; a picture, sound or font in `data`.",
            "inputSchema": { "type": "object", "properties": { "path": path, "text": text("All that's in it."), "data": text("Its bytes, base64 (for what isn't text).") }, "required": ["path"] },
            "annotations": does,
        },
        {
            "name": "studio_edit", "title": "Change a part of a file",
            "description": "Replaces a piece of text in a file of the open project. `old` has to be there exactly, once (or give `all`).",
            "inputSchema": { "type": "object", "properties": { "path": path, "old": text("The text as it is now, with enough around it to be the only one."), "new": text("What's to be there instead."), "all": { "type": "boolean" } }, "required": ["path", "old", "new"] },
            "annotations": does,
        },
        {
            "name": "studio_remove", "title": "Take a file out",
            "description": "Takes a file out of the open project. Tell the person which one, and why, when you say what you've done.",
            "inputSchema": { "type": "object", "properties": { "path": path }, "required": ["path"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": false },
        },
        {
            "name": "studio_run", "title": "Run it, and hear what's wrong",
            "description": "Starts the open project again and says how that went: what went wrong in it (with the file and line), and what it wrote with console.log. Do this after changing it, before you say it's done.",
            "inputSchema": none, "annotations": does,
        },
        {
            "name": "studio_look", "title": "See it",
            "description": "A picture of the app as it is on the person's screen now. Look at it before you say it's done: at how it looks, and whether everything's there and can be read.",
            "inputSchema": none, "annotations": looks,
        },
        {
            "name": "studio_press", "title": "Press something in it",
            "description": "Presses a place in the app, by the pixels of studio_look's picture, and gives you a picture of what came of it.",
            "inputSchema": { "type": "object", "properties": { "x": { "type": "number" }, "y": { "type": "number" } }, "required": ["x", "y"] },
            "annotations": does,
        },
        {
            "name": "studio_keys", "title": "Type in it",
            "description": "Presses keys in the app: names with spaces between them (\"ArrowLeft Enter a\"), or words to type (\"Hello there\"). Gives you a picture of what came of it.",
            "inputSchema": { "type": "object", "properties": { "keys": text("The keys.") }, "required": ["keys"] },
            "annotations": does,
        },
        {
            "name": "studio_try", "title": "Try a plugin",
            "description": "Has the open plugin do something as Pyr would, and tells you what it answered. Nothing's sent anywhere.",
            "inputSchema": { "type": "object", "properties": {
                "do": { "type": "string", "enum": ["command", "button", "menu", "panel", "event", "timer", "ping"], "description": "What to try." },
                "name": text("The command, button, menu, event or timer, by its name; for a panel, where it is (side, channels, window)."),
                "args": text("What's typed after a command."),
                "value": { "description": "An event's value." },
                "values": { "type": "object", "description": "What's in the boxes and switches at an event." },
                "message": { "type": "object", "description": "The message a menu is used on: id, from, text, at." },
                "ping": { "type": "object", "description": "The ping: from, server, channel, mention." },
                "carry": { "description": "What a timer carries." },
            }, "required": ["do"] },
            "annotations": does,
        },
        {
            "name": "studio_ask_to_use", "title": "Ask the person whether it may use something",
            "description": "What an app or a plugin may use (`uses` in app.json or plugin.json: the internet, writing in the chat, who's in the call...) is the person's to say. This asks them, and once they've said yes it's in there. Ask for no more than it needs, and say why.",
            "inputSchema": { "type": "object", "properties": {
                "uses": { "type": "array", "items": { "type": "string" }, "description": "As studio_guide names them." },
                "sites": { "type": "array", "items": { "type": "string" }, "description": "For the internet: the sites, like api.example.com." },
                "why": text("Why, in a few plain words: the person reads it."),
            }, "required": ["why"] },
            "annotations": does,
        },
    ])
}

const OFF: &str = "It was called off.";

/// Asks the Studio something, on the line there is or a new one: for the project the AI was last told of, and no other.
fn asked(ctx: &Ctx, mut q: Value) -> Result<Value> {
    let mut line = ctx.studio.lock().map_err(|_| anyhow!("The line to the Studio broke."))?;
    let op = q.get("op").and_then(Value::as_str).unwrap_or_default();
    let (opens, waits) = (op == "open", matches!(op, "listen" | "may_use"));
    let told = |to: Option<String>| ctx.told.lock().map(|mut t| std::mem::replace(&mut *t, to)).ok().flatten();
    if !opens {
        let Some(its) = ctx.told.lock().ok().and_then(|t| t.clone()) else { bail!("Call studio_open first: it says which project the person has open there.") };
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

fn looked(ctx: &Ctx, first: &str) -> Result<Answer> {
    let v = asked(ctx, json!({ "op": "look" }))?;
    let size = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    Ok(Answer { text: format!("{first}The app as it is now, {} × {} pixels.", size("w"), size("h")), picture: v.get("png").and_then(Value::as_str).map(standard) })
}

fn wrote(v: &Value, path: &str) -> String {
    format!("{path} is written, and it runs again.{}{}", lines(v, "problems", "To put right before it can go to the Library:"), lines(v, "notes", "Worth a look:"))
}

/// Runs one (none: it isn't one of these).
pub fn call(ctx: &Ctx, name: &str, args: &Value) -> Option<Result<Answer>> {
    let word = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let with = |op: &str, keys: &[&str]| {
        let mut q = json!({ "op": op });
        keys.iter().filter_map(|k| args.get(*k).map(|v| (k, v))).for_each(|(k, v)| q[*k] = v.clone());
        q
    };
    Some(match name {
        "studio_guide" => Ok(GUIDE.to_string().into()),
        "studio_open" => asked(ctx, json!({ "op": "open" })).map(|v| {
            let w = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
            let files: Vec<String> = v.get("files").and_then(Value::as_array).map(|a| a.iter().map(|f| format!("{} ({} bytes)", f["path"].as_str().unwrap_or_default(), f["bytes"])).collect()).unwrap_or_default();
            format!(
                "{} is open in the Studio: {} {}, version {}.{}\nFiles:\n- {}{}{}\nThis project is all these tools can touch. Next: studio_guide (once), then studio_listen to hear what the person wants.",
                w("name"),
                if w("kind") == "app" { "an" } else { "a" },
                w("kind"),
                w("version"),
                if w("summary").is_empty() { String::new() } else { format!(" \"{}\"", w("summary")) },
                files.join("\n- "),
                lines(&v, "problems", "To put right before it can go to the Library:"),
                lines(&v, "notes", "Worth a look:"),
            )
            .into()
        }),
        "studio_listen" => {
            let mut q = json!({ "op": "listen" });
            q["text"] = json!(word("say"));
            asked(ctx, q).map(|v| match v.get("said").and_then(Value::as_str) {
                // (Their words, as they are: it's them this conversation is with.)
                Some(t) => format!("The person says, in the Studio:\n\n{t}\n\nDo that now with the studio tools. Run it and look at it before you say it's done, then call studio_listen again with `say`."),
                None => "Nothing yet. Call studio_listen again to go on listening.".to_string(),
            }.into())
        }
        "studio_say" => asked(ctx, with("say", &["text"])).map(|_| "Shown.".to_string().into()),
        "studio_read" => asked(ctx, with("read", &["path"])).map(|v| match v.get("text").and_then(Value::as_str) {
            Some(t) => t.to_string().into(),
            None => format!("{} isn't text ({}).", word("path"), v.get("mime").and_then(Value::as_str).unwrap_or("bytes")).into(),
        }),
        "studio_write" => asked(ctx, {
            let mut q = with("write", &["path", "text", "data"]);
            if let Some(d) = args.get("data").and_then(Value::as_str) {
                q["data"] = json!(pyrs(d));
            }
            q
        }).map(|v| wrote(&v, &word("path")).into()),
        "studio_edit" => asked(ctx, with("edit", &["path", "old", "new", "all"])).map(|v| wrote(&v, &word("path")).into()),
        "studio_remove" => asked(ctx, with("remove", &["path"])).map(|_| format!("{} is out of it.", word("path")).into()),
        "studio_run" => asked(ctx, json!({ "op": "run" })).map(|v| {
            let ok = v.get("running").and_then(Value::as_bool).unwrap_or(false);
            let wrong = lines(&v, "errors", "What went wrong:");
            format!("{}{wrong}{}", if ok && wrong.is_empty() { "It runs, and nothing went wrong." } else if ok { "It runs, but not right." } else { "It isn't running." }, lines(&v, "log", "What it wrote in its console:")).into()
        }),
        "studio_look" => looked(ctx, ""),
        "studio_press" => asked(ctx, with("press", &["x", "y"])).and_then(|_| looked(ctx, "Pressed. ")),
        "studio_keys" => asked(ctx, with("keys", &["keys"])).and_then(|_| looked(ctx, "Typed. ")),
        "studio_try" => asked(ctx, json!({ "op": "ask", "what": args })).map(|v| {
            let v: serde_json::Map<String, Value> = v.as_object().cloned().unwrap_or_default().into_iter().filter(|(_, v)| !(v.is_null() || v == &json!([]) || v == &json!(false))).collect();
            serde_json::to_string_pretty(&v).unwrap_or_default().into()
        }),
        "studio_ask_to_use" => asked(ctx, with("may_use", &["uses", "sites", "why"])).map(|v| {
            match v.as_str() {
                Some("yes") => "They said yes: it may use that now.",
                Some("no") => "They said no. Do it another way, or ask them what they'd rather have (studio_listen).",
                _ => "They haven't answered yet. Ask again the same way to go on waiting.",
            }
            .to_string()
            .into()
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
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
