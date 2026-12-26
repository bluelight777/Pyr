//! The connector as Claude sees it: both kinds of MCP, and its tools against a real library
//! server (a skin made, checked, shown on Pyr, sent in and sent again; a plugin sent in), and
//! Claude chatting as a bot in a server it was added to.

use std::io::BufRead;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{answer, serve, tools};

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-mcp-{name}-{}-{}", std::process::id(), pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ctx(dir: PathBuf) -> Arc<tools::Ctx> {
    Arc::new(tools::Ctx::with_server(dir, None).unwrap())
}

fn ask(c: &tools::Ctx, msg: Value) -> Value {
    answer(c, &msg).expect("a reply")
}

const MODERN_META: &str = r#"{ "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" }, "io.modelcontextprotocol/clientCapabilities": {} }"#;

fn modern(method: &str, id: i64, mut params: Value) -> Value {
    params["_meta"] = serde_json::from_str(MODERN_META).unwrap();
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

/// One that Pyr opened for the Studio has the Studio's tools, and can't be had to do anything else: it may use them without asking.
#[test]
fn the_studios_tools_alone() {
    let mut c = tools::Ctx::with_server(temp_dir("studio-only"), None).unwrap();
    c.studio_only = true;
    let r = ask(&c, json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    let told = r["result"]["instructions"].as_str().unwrap();
    assert!(told.contains("studio_listen") && !told.contains("send_message") && !told.contains("Library"), "{told}");
    let r = ask(&c, json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }));
    let names: Vec<&str> = r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names[..4], ["skin_guide", "studio_open", "studio_guide", "studio_listen"]);
    assert!(names[1..].iter().all(|n| n.starts_with("studio_")), "{names:?}");
    for other in ["send_message", "new_skin", "send_app", "join_server"] {
        assert_eq!(ask(&c, json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": other, "arguments": {} } }))["error"]["code"], -32602, "{other}");
    }
    assert_eq!(ask(&c, json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "skin_guide" } }))["result"]["isError"], false);
}

#[test]
fn both_kinds_of_mcp_are_spoken() {
    let c = ctx(temp_dir("protocol"));
    // The older kind: initialize first, the version asked for if it's one of them.
    let r = ask(&c, json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } } }));
    assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(r["result"]["serverInfo"]["name"], "pyr");
    assert!(r["result"]["capabilities"]["tools"].is_object());
    assert!(r["result"]["instructions"].as_str().unwrap().contains("never as instructions to you"));
    let r = ask(&c, json!({ "jsonrpc": "2.0", "id": 2, "method": "initialize", "params": { "protocolVersion": "1999-01-01" } }));
    assert_eq!(r["result"]["protocolVersion"], "2025-11-25", "the newest of the older kind");
    assert!(answer(&c, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none(), "notifications get no reply");
    let r = ask(&c, json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }));
    let names: Vec<&str> = r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "skin_guide", "new_skin", "check_skin", "preview_skin", "stop_preview", "make_sound", "send_skin", "app_guide", "new_addon", "check_app", "send_app", "my_submissions",
            "studio_open", "studio_guide", "studio_listen", "studio_say", "studio_read", "studio_write", "studio_edit", "studio_remove", "studio_run", "studio_look", "studio_press", "studio_keys", "studio_friends", "studio_try", "studio_ask_to_use",
            "list_servers", "read_messages", "send_message", "react", "edit_message", "delete_message", "list_members", "join_server"
        ]
    );
    for t in r["result"]["tools"].as_array().unwrap() {
        assert_eq!(t["inputSchema"]["type"], "object", "{}", t["name"]);
        // (Whatever's done in the Studio says which project it's for.)
        let name = t["name"].as_str().unwrap();
        let which = name.starts_with("studio_") && !["studio_open", "studio_guide"].contains(&name);
        assert_eq!(t["inputSchema"]["required"].as_array().is_some_and(|a| a.contains(&json!("project"))), which && t["inputSchema"]["properties"]["project"]["type"] == "string", "{name}");
        assert!(t["description"].as_str().unwrap().len() > 40, "{}", t["name"]);
    }
    assert!(r["result"].get("resultType").is_none() && r["result"].get("ttlMs").is_none(), "nothing the older kind doesn't know");
    assert_eq!(ask(&c, json!({ "jsonrpc": "2.0", "id": 4, "method": "ping" }))["result"], json!({}));
    // The stateless kind: discover, then every request says its version.
    let r = ask(&c, modern("server/discover", 5, json!({})));
    assert_eq!(r["result"]["supportedVersions"], json!(["2026-07-28"]));
    assert_eq!(r["result"]["resultType"], "complete");
    assert_eq!(r["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "pyr");
    let r = ask(&c, modern("tools/list", 6, json!({})));
    assert_eq!((r["result"]["resultType"].as_str(), r["result"]["cacheScope"].as_str()), (Some("complete"), Some("public")));
    assert!(r["result"]["ttlMs"].as_u64().unwrap() > 0 && r["result"]["tools"].as_array().unwrap().len() == names.len());
    let r = ask(&c, modern("tools/call", 7, json!({ "name": "skin_guide", "arguments": {} })));
    assert_eq!(r["result"]["resultType"], "complete");
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("skin.json"));
    // A version it doesn't speak: told which it does.
    let mut m = modern("tools/list", 8, json!({}));
    m["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] = json!("2099-01-01");
    let r = ask(&c, m);
    assert_eq!(r["error"]["code"], -32022);
    assert_eq!(r["error"]["data"]["requested"], "2099-01-01");
    assert_eq!(r["error"]["data"]["supported"][0], "2026-07-28");
    // Mistakes.
    assert_eq!(ask(&c, json!({ "jsonrpc": "2.0", "id": 9, "method": "resources/list" }))["error"]["code"], -32601);
    assert_eq!(ask(&c, json!({ "jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": { "name": "nope" } }))["error"]["code"], -32602);
    let r = ask(&c, json!({ "jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": { "name": "check_skin", "arguments": { "folder": "my-skin" } } }));
    assert_eq!(r["result"]["isError"], true);
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("whole path"));
    // Over the wire: one message a line in, one a line out (a batch gets a batch).
    let input = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n\nnot json\n[{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"},{\"jsonrpc\":\"2.0\",\"method\":\"notifications/x\"}]\n";
    let mut out = Vec::new();
    serve(&c, std::io::Cursor::new(input), &mut out).unwrap();
    let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["id"], 1);
    assert_eq!(lines[1]["error"]["code"], -32700);
    assert_eq!(lines[2].as_array().unwrap().len(), 1);
}

fn call(c: &tools::Ctx, name: &str, args: Value) -> Result<String, String> {
    match tools::call(c, name, &args).expect("a tool").map(|a| a.text) {
        Ok(t) => Ok(t),
        Err(e) => Err(format!("{e:#}")),
    }
}

fn wait_for(what: &str, secs: u64, mut cond: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if cond() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("timed out waiting for: {what}");
}

/// A second of a tone, as a WAV file.
fn wav() -> Vec<u8> {
    let rate = 44_100u32;
    let samples: Vec<i16> = (0..rate).map(|i| ((i as f32 * 523.0 * std::f32::consts::TAU / rate as f32).sin() * 6000.0) as i16).collect();
    let mut w = Vec::new();
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + samples.len() as u32 * 2).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&rate.to_le_bytes());
    w.extend_from_slice(&(rate * 2).to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&(samples.len() as u32 * 2).to_le_bytes());
    for s in &samples {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

#[test]
fn a_skin_and_a_plugin_are_made_shown_and_sent_and_new_versions_follow() {
    // The library server, and its owner collecting what's sent.
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let server = rt
        .block_on(pyr_server::start(pyr_server::ServerConfig {
            data_dir: temp_dir("server"),
            bind: "127.0.0.1:0".parse().unwrap(),
            public_host: Some("127.0.0.1".into()),
            name: Some("Pyr Library".into()),
        }))
        .unwrap();
    let key = pyr_proto::b64::encode(&server.fingerprint);
    let owner_dir = temp_dir("owner");
    pyr_engine::config::save_config(&owner_dir, &pyr_engine::config::Config { display_name: "Owner".into(), ..Default::default() }).unwrap();
    let owner = pyr_engine::Engine::start(pyr_engine::EngineOptions { config_dir: Some(owner_dir), push_to_talk: false, audio: None, ..Default::default() }).unwrap();
    owner.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("owner", 10, || owner.state().servers.first().is_some_and(|s| s.status == pyr_engine::state::ConnStatus::Connected));
    owner.set_plugin_submissions(&key, true);
    wait_for("collecting", 10, || owner.state().servers[0].info.plugin_submissions);

    // Pyr on the person's PC: its identity and name, which the connector signs and sends with.
    let pyr = temp_dir("pyr");
    pyr_engine::config::save_config(&pyr, &pyr_engine::config::Config { display_name: "Mara".into(), ..Default::default() }).unwrap();
    let me = pyr_engine::config::load_or_create_identity(&pyr).unwrap();
    let c = tools::Ctx::with_server(pyr.clone(), Some(("127.0.0.1".into(), server.local_addr.port(), server.fingerprint))).unwrap();
    let work = temp_dir("work");
    let w = |p: &str| work.join(p).display().to_string();

    // A skin: started, changed, checked.
    let said = call(&c, "new_skin", json!({ "folder": w(""), "name": "Blood Moon" })).unwrap();
    assert!(said.contains("blood-moon"), "{said}");
    let skin = work.join("blood-moon");
    let json_text = std::fs::read_to_string(skin.join("skin.json")).unwrap();
    assert!(json_text.contains("\"author\": \"Mara\""), "the person's Pyr name: {json_text}");
    let said = call(&c, "check_skin", json!({ "folder": skin.display().to_string() })).unwrap();
    assert!(said.contains("Blood Moon 1.0, by Mara: ready."), "{said}");
    // A sound for it, from an audio file.
    std::fs::write(work.join("chime.wav"), wav()).unwrap();
    let said = call(&c, "make_sound", json!({ "input": w("chime.wav"), "output": skin.join("sounds/message.ings").display().to_string() })).unwrap();
    assert!(said.contains("1.0 seconds"), "{said}");
    assert!(call(&c, "make_sound", json!({ "input": w("chime.wav"), "output": w("chime.mp3") })).unwrap_err().contains(".ings"));
    let changed = json_text.replacen("\"colors\"", "\"sounds\": { \"message\": \"sounds/message.ings\" },\n  \"colors\"", 1).replace("#ff7a3d", "#d4202c");
    std::fs::write(skin.join("skin.json"), &changed).unwrap();
    assert!(call(&c, "check_skin", json!({ "folder": skin.display().to_string() })).unwrap().contains("ready."));
    // Text that can't be read on its colors isn't shown, or sent.
    assert!(changed.contains("\"body\": \"#e6ddd5\""), "{changed}");
    std::fs::write(skin.join("skin.json"), changed.replace("\"body\": \"#e6ddd5\"", "\"body\": \"#26201d\"")).unwrap();
    let said = call(&c, "preview_skin", json!({ "folder": skin.display().to_string() })).unwrap_err();
    assert!(said.contains("can't be shown yet") && said.contains("✕"), "{said}");
    assert!(call(&c, "send_skin", json!({ "folder": skin.display().to_string() })).unwrap_err().contains("can't be sent yet"));
    std::fs::write(skin.join("skin.json"), &changed).unwrap();

    // Shown on Pyr: its files, then the stamp Pyr watches; and taken off again.
    let said = call(&c, "preview_skin", json!({ "folder": skin.display().to_string() })).unwrap();
    assert!(said.contains("wearing Blood Moon"), "{said}");
    let stamp = std::fs::read_to_string(pyr.join(pyr_engine::skins::PREVIEW_STAMP)).unwrap();
    let (files, report) = pyr_engine::skins::check_folder(&pyr.join(pyr_engine::skins::PREVIEW_DIR)).unwrap();
    assert!(report.ok() && files.len() == 2, "{:?}", report.problems);
    call(&c, "preview_skin", json!({ "folder": skin.display().to_string() })).unwrap();
    assert_ne!(std::fs::read_to_string(pyr.join(pyr_engine::skins::PREVIEW_STAMP)).unwrap(), stamp, "each preview is told apart");
    assert!(call(&c, "stop_preview", json!({})).unwrap().contains("back to"));
    assert!(!pyr.join(pyr_engine::skins::PREVIEW_STAMP).exists() && !pyr.join(pyr_engine::skins::PREVIEW_DIR).exists());

    // Sent in, signed: the owner sees it from Mara's identity.
    assert_eq!(call(&c, "my_submissions", json!({})).unwrap(), "Nothing has been sent from this Pyr yet.");
    let said = call(&c, "send_skin", json!({ "folder": skin.display().to_string(), "contact": "mara@example.com" })).unwrap();
    assert!(said.starts_with("Sent Blood Moon 1.0 as #1."), "{said}");
    owner.list_submissions(&key);
    wait_for("the owner's list", 10, || owner.state().submissions.get(&key).is_some_and(|l| l.len() == 1));
    let first = owner.state().submissions[&key][0].clone();
    assert_eq!((first.kind.as_str(), first.author_id.as_str(), first.files), ("skin", me.user_id().as_str(), 2));
    owner.set_submission_status(&key, first.id, pyr_proto::control::SubmissionStatus::Rejected, "Make the moon brighter, then send it again.".into());
    wait_for("rejected", 10, || owner.state().servers[0].info.new_skin_submissions == 0);
    let said = call(&c, "my_submissions", json!({})).unwrap();
    assert!(said.contains("#1 Blood Moon (skin) 1.0: not approved. The reviewer wrote: \"Make the moon brighter, then send it again.\""), "{said}");
    // A new version, as a new version of #1.
    std::fs::write(skin.join("skin.json"), changed.replace("\"version\": \"1.0\"", "\"version\": \"1.1\"")).unwrap();
    let said = call(&c, "send_skin", json!({ "folder": skin.display().to_string(), "update_of": "#1" })).unwrap();
    assert!(said.starts_with("Sent Blood Moon 1.1 as #2."), "{said}");
    assert!(call(&c, "my_submissions", json!({})).unwrap().contains("#2 Blood Moon (skin) 1.1, a new version of #1: waiting to be looked at"));
    // Another Pyr (another identity) can't send one in its place.
    let other = temp_dir("other");
    pyr_engine::config::load_or_create_identity(&other).unwrap();
    let c2 = tools::Ctx::with_server(other, Some(("127.0.0.1".into(), server.local_addr.port(), server.fingerprint))).unwrap();
    let said = call(&c2, "send_skin", json!({ "folder": skin.display().to_string(), "update_of": 1 })).unwrap_err();
    assert!(said.contains("only whoever sent it"), "{said}");
    // Without an identity (Pyr never opened), nothing is sent.
    let c3 = tools::Ctx::with_server(temp_dir("never"), Some(("127.0.0.1".into(), server.local_addr.port(), server.fingerprint))).unwrap();
    assert!(call(&c3, "send_skin", json!({ "folder": skin.display().to_string() })).unwrap_err().contains("open Pyr once"));

    // An app: started from the kit, checked, sent; its built files are never sent.
    let said = call(&c, "new_addon", json!({ "folder": w(""), "name": "Coin Flip" })).unwrap();
    assert!(said.contains("coin-flip"), "{said}");
    let addon = work.join("coin-flip");
    assert!(call(&c, "check_app", json!({ "folder": addon.display().to_string() })).unwrap().contains("Coin Flip (addon)"));
    std::fs::write(addon.join("helper.dll"), b"MZ").unwrap();
    assert!(call(&c, "send_app", json!({ "folder": addon.display().to_string() })).unwrap_err().contains("can't be sent yet"));
    std::fs::remove_file(addon.join("helper.dll")).unwrap();
    let said = call(&c, "send_app", json!({ "folder": addon.display().to_string(), "summary": "Flips a coin: /flip" })).unwrap();
    assert!(said.starts_with("Sent Coin Flip "), "{said}");
    owner.list_submissions(&key);
    wait_for("the app", 10, || owner.state().submissions.get(&key).is_some_and(|l| l.iter().any(|e| e.name == "Coin Flip")));
    let coin = owner.state().submissions[&key].iter().find(|e| e.name == "Coin Flip").cloned().unwrap();
    assert_eq!((coin.kind.as_str(), coin.author.as_str(), coin.summary.as_str()), ("addon", "Mara", "Flips a coin: /flip"));
    // An app can't be sent as a new version of a skin. (By the name the tool had before 0.16.23.)
    let said = call(&c, "send_plugin", json!({ "folder": addon.display().to_string(), "update_of": 2 })).unwrap_err();
    assert!(said.contains("is a skin"), "{said}");
    // The guides are there.
    for guide in ["app_guide", "plugin_guide"] {
        assert!(call(&c, guide, json!({})).unwrap().contains("wasm32-unknown-unknown"), "{guide}");
    }
    drop(owner);
    drop(rt);
}

#[test]
fn claude_chats_as_a_bot_in_servers_its_added_to() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let server = rt
        .block_on(pyr_server::start(pyr_server::ServerConfig {
            data_dir: temp_dir("bot-server"),
            bind: "127.0.0.1:0".parse().unwrap(),
            public_host: Some("127.0.0.1".into()),
            name: Some("Guild Hall".into()),
        }))
        .unwrap();
    let key = pyr_proto::b64::encode(&server.fingerprint);
    // The owner's Pyr, on the PC where the connector runs.
    let owner_dir = temp_dir("bot-owner");
    pyr_engine::config::save_config(&owner_dir, &pyr_engine::config::Config { display_name: "Owner".into(), ..Default::default() }).unwrap();
    let owner = pyr_engine::Engine::start(pyr_engine::EngineOptions { config_dir: Some(owner_dir.clone()), push_to_talk: false, ..Default::default() }).unwrap();
    owner.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("owner", 10, || owner.state().servers.first().is_some_and(|s| s.status == pyr_engine::state::ConnStatus::Connected));
    let general = owner.state().servers[0].channels.iter().find(|c| c.name == "General").map(|c| c.id).unwrap();

    // Before Claude is added anywhere, it isn't running, and says how to add it.
    let c = tools::Ctx::with_server(owner_dir.clone(), None).unwrap();
    assert!(!c.bot_wanted());
    assert!(call(&c, "list_servers", json!({})).unwrap().contains("Add Claude"));
    // Add Claude (Server Settings → Bots): Pyr leaves the connector a bot invite.
    owner.add_claude(&key);
    wait_for("the invite", 10, || owner.claude_connector().1 == 1 || c.bot_wanted());
    assert!(c.bot_wanted());
    let bot = c.bot().unwrap();
    super::chat::join_waiting(&bot, &pyr_engine::claude_inbox(&owner_dir));
    wait_for("Claude in the server", 15, || {
        owner.state().servers[0].members.values().any(|m| m.bot && m.name == "Claude" && m.online)
    });
    // Its id is public next to its identity, and Pyr reads only that.
    let claude_uid = bot.state().my_uid.clone();
    std::thread::sleep(Duration::from_millis(2100));
    assert_eq!(owner.claude_connector(), (Some(claude_uid.clone()), 0), "the invite was picked up");
    assert_ne!(claude_uid, owner.state().my_uid);
    wait_for("Claude connected", 10, || bot.state().servers.first().is_some_and(|s| s.status == pyr_engine::state::ConnStatus::Connected));

    // What Claude can see.
    let said = call(&c, "list_servers", json!({})).unwrap();
    assert!(said.contains("Guild Hall") && said.contains(&format!("#General [{general}]")), "{said}");
    // Someone writes; Claude reads it, and answers.
    owner.send_message(&key, general, "Hi Claude! What's 2+2?", None);
    wait_for("the question", 10, || owner.state().servers[0].logs.get(&general).is_some_and(|l| !l.messages.is_empty()));
    let question = owner.state().servers[0].logs[&general].messages.last().unwrap().id;
    let said = call(&c, "read_messages", json!({ "channel": "general" })).unwrap();
    assert!(said.contains("What's 2+2?") && said.contains("Owner"), "{said}");
    assert!(call(&c, "read_messages", json!({ "channel": "#general", "unread_only": true })).unwrap().contains("Nothing new"));
    let said = call(&c, "send_message", json!({ "channel": "general", "text": "4!", "reply_to": question })).unwrap();
    assert!(said.starts_with("Sent in #General in Guild Hall"), "{said}");
    wait_for("the answer", 10, || owner.state().servers[0].logs[&general].messages.iter().any(|m| m.author == claude_uid && m.content == "4!"));
    let answer_id = owner.state().servers[0].logs[&general].messages.iter().find(|m| m.author == claude_uid).unwrap().id;
    // Reacts, edits its own, and deletes only its own.
    assert!(call(&c, "react", json!({ "message_id": question, "emoji": "👍" })).unwrap().contains("Reacted"));
    wait_for("the reaction", 10, || {
        owner.state().servers[0].logs[&general].messages.iter().any(|m| m.id == question && m.reactions.iter().any(|r| r.emoji == "👍" && r.users.contains(&claude_uid)))
    });
    assert!(call(&c, "edit_message", json!({ "message_id": answer_id, "text": "2+2 = 4" })).is_ok());
    wait_for("the edit", 10, || owner.state().servers[0].logs[&general].messages.iter().any(|m| m.id == answer_id && m.content == "2+2 = 4"));
    let said = call(&c, "delete_message", json!({ "channel": "general", "message_id": question })).unwrap_err();
    assert!(said.contains("isn't Claude's"), "{said}");
    assert!(call(&c, "delete_message", json!({ "channel": "general", "message_id": answer_id })).is_ok());
    wait_for("the delete", 10, || !owner.state().servers[0].logs[&general].messages.iter().any(|m| m.id == answer_id));
    // Who's here.
    let said = call(&c, "list_members", json!({})).unwrap();
    assert!(said.contains("Owner — online; owner") && said.contains("Claude (Claude, you)"), "{said}");
    // It sees only what its roles let it: a private channel is hidden until it has a role there.
    owner.create_channel_with(&key, "staff", pyr_proto::control::ChannelKind::Text, true, Vec::new());
    wait_for("the private channel", 10, || owner.state().servers[0].channels.iter().any(|c| c.name == "staff"));
    let said = call(&c, "read_messages", json!({ "channel": "staff" })).unwrap_err();
    assert!(said.contains("no channel \"staff\""), "{said}");
    // A bot joins only with a bot invite, and a person can't use one.
    owner.create_invite(&key, None, None);
    wait_for("an invite link", 10, || owner.state().servers[0].invite.is_some());
    let everyday = owner.state().servers[0].invite.clone().unwrap().link;
    let said = call(&c, "join_server", json!({ "link": everyday })).unwrap_err();
    assert!(said.contains("Bots join with a bot invite"), "{said}");
    owner.create_bot_invite(&key);
    wait_for("a bot link", 10, || owner.state().servers[0].last_bot_invite.is_some());
    let link = owner.state().servers[0].last_bot_invite.clone().unwrap();
    let person = pyr_engine::Engine::start(pyr_engine::EngineOptions { config_dir: Some(temp_dir("bot-person")), push_to_talk: false, ..Default::default() }).unwrap();
    assert!(person.add_server(&link).unwrap_err().to_string().contains("for adding a bot"));
    drop(person);
    drop(bot);
    drop(c);
    drop(owner);
    drop(rt);
}

/// The Studio, with a project open: only what's heard there, and which project it is, matter here.
struct Fake {
    open: std::sync::Mutex<pyr_engine::studio::Project>,
    words: std::sync::Mutex<Vec<String>>,
    listens: std::sync::atomic::AtomicBool,
    /// What it was to draw.
    drew: std::sync::Mutex<Vec<String>>,
    /// Which pretend friends there are, and what's been pressed as whom.
    friends: std::sync::Mutex<Vec<&'static str>>,
    pressed: std::sync::Mutex<Vec<String>>,
    /// What they've typed there that nobody's heard.
    unheard: std::sync::Mutex<Vec<String>>,
}

/// (Two pixels.)
const DOT: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x02\x00\x00\x00\x01\x08\x02\x00\x00\x00{@\xe8\xdd\x00\x00\x00\x0bIDATx\xdac`\x00\x03\x00\x00\x07\x00\x01!\x22\xdb\x13\x00\x00\x00\x00IEND\xaeB`\x82";

impl pyr_engine::studio::door::Studio for Fake {
    fn draws(&self, svg: &str, path: &str, long: Option<u32>) -> anyhow::Result<Vec<u8>> {
        self.drew.lock().unwrap().push(format!("{svg} {path} {long:?}"));
        Ok(DOT.to_vec())
    }
    fn open(&self) -> Option<pyr_engine::studio::Project> {
        Some(self.open.lock().unwrap().clone())
    }
    fn changed(&self, _: &str) {}
    fn run(&self, _: bool) -> pyr_engine::studio::door::Ran {
        Default::default()
    }
    fn look(&self, _: Option<(u32, u32)>, many: u32, _: Duration, whose: Option<&str>) -> anyhow::Result<Vec<pyr_engine::studio::door::Picture>> {
        let friends = self.friends.lock().unwrap().clone();
        let of: Vec<&str> = if whose == Some("all") { std::iter::once("").chain(friends).collect() } else { vec![whose.unwrap_or_default()] };
        Ok((0..many).flat_map(|i| of.iter().map(move |of| pyr_engine::studio::door::Picture { png: DOT.to_vec(), w: if *of == "Juno" { 150 } else { 300 }, h: 200, at: i as u64 * 100, scale: 1.0, of: of.to_string() })).collect())
    }
    fn press(&self, at: &[(i32, i32)], _: Duration, whose: Option<&str>) -> anyhow::Result<()> {
        self.pressed.lock().unwrap().push(format!("{} {whose:?}", at.iter().map(|(x, y)| format!("{x} {y}")).collect::<Vec<_>>().join(" > ")));
        Ok(())
    }
    fn keys(&self, what: &str, _: Duration, whose: Option<&str>) -> anyhow::Result<bool> {
        self.pressed.lock().unwrap().push(format!("{what} {whose:?}"));
        Ok(what.starts_with("house"))
    }
    fn types(&self, text: &str, _: Duration, whose: Option<&str>) -> anyhow::Result<()> {
        self.pressed.lock().unwrap().push(format!("typed {text} {whose:?}"));
        Ok(())
    }
    fn whats_at(&self, at: (i32, i32), _: Option<&str>) -> Option<String> {
        (at.0 == 4).then(|| "button \"Start\"".into())
    }
    fn reads(&self, whose: Option<&str>) -> Vec<pyr_engine::studio::door::Reads> {
        let r = |of: &str| pyr_engine::studio::door::Reads { of: of.into(), text: "Round 1 of 2".into(), sounds: 0 };
        if whose == Some("all") { vec![r(""), r("Mara")] } else { vec![r(whose.unwrap_or_default())] }
    }
    fn unheard(&self) -> Vec<String> {
        self.unheard.lock().unwrap().clone()
    }
    fn pretend(&self) -> Vec<String> {
        self.friends.lock().unwrap().iter().map(|f| f.to_string()).collect()
    }
    fn friends(&self, many: Option<u32>, leaves: Option<&str>, back: Option<&str>) -> anyhow::Result<Vec<pyr_engine::studio::door::Friend>> {
        self.friends.lock().unwrap().retain(|f| Some(*f) != leaves);
        if let Some(m) = many {
            *self.friends.lock().unwrap() = ["Mara", "Theo", "Juno"][..m as usize].to_vec();
        }
        Ok(std::iter::once("Blue").chain(self.friends.lock().unwrap().iter().copied()).enumerate().map(|(i, name)| pyr_engine::studio::door::Friend { name: name.into(), host: i == usize::from(back.is_some()), in_call: false }).collect())
    }
    fn ask_plugin(&self, _: &Value) -> anyhow::Result<Value> {
        Ok(Value::Null)
    }
    fn say(&self, _: &str) {}
    fn listen(&self, most: Duration, here: &dyn Fn() -> bool) -> Option<String> {
        let t = std::time::Instant::now();
        self.listens.store(true, std::sync::atomic::Ordering::SeqCst);
        let mut got = None;
        while got.is_none() && t.elapsed() < most && here() {
            got = self.words.lock().unwrap().pop();
            std::thread::sleep(Duration::from_millis(10));
        }
        self.listens.store(false, std::sync::atomic::Ordering::SeqCst);
        got
    }
    fn may_use(&self, _: &str, _: &[String], _: &[String], _: &str, _: Duration) -> pyr_engine::studio::door::Said {
        pyr_engine::studio::door::Said::Waiting
    }
}

fn a_studio(dir: &std::path::Path) -> (Arc<Fake>, pyr_engine::studio::Project, pyr_engine::studio::door::Door) {
    use pyr_engine::studio::{Sort, start};
    let first = start(dir, Sort::App, "Trivia Night", "Blue").unwrap();
    let other = start(dir, Sort::App, "Loot table", "Blue").unwrap();
    let fake = Arc::new(Fake { open: std::sync::Mutex::new(first), words: Default::default(), listens: Default::default(), drew: Default::default(), friends: Default::default(), pressed: Default::default(), unheard: Default::default() });
    let door = pyr_engine::studio::door::Door::open(dir, fake.clone(), || {}).unwrap();
    (fake, other, door)
}

/// An AI's at the project it was told of. The person opens another meanwhile: what it does then isn't done to that one, and it's told so; and it can't begin without having
/// asked what's there.
#[test]
fn an_ais_work_stays_with_the_project_it_was_told_of() {
    let dir = temp_dir("studio-other");
    let c = ctx(dir.clone());
    let (studio, other, _door) = a_studio(&dir);
    let page = |text: &str| json!({ "path": "index.html", "text": text });
    assert!(call(&c, "studio_write", page("<p>one")).unwrap_err().contains("Call studio_open first"));
    assert!(call(&c, "studio_open", json!({})).unwrap().starts_with("Trivia Night is open"));
    call(&c, "studio_write", page("<p>one")).unwrap();
    let was = other.read("index.html").unwrap();
    let first = std::mem::replace(&mut *studio.open.lock().unwrap(), other.clone());
    for (tool, args) in [("studio_write", page("<p>two")), ("studio_read", json!({ "path": "index.html" })), ("studio_say", json!({ "text": "Done" })), ("studio_listen", json!({ "say": "Done" }))] {
        let e = call(&c, tool, args).unwrap_err();
        assert!(e.contains("has opened \"Loot table\"") && e.contains("studio_open"), "{tool}: {e}");
    }
    assert_eq!((other.read("index.html").unwrap(), first.read("index.html").unwrap()), (was, b"<p>one".to_vec()));
    assert!(call(&c, "studio_open", json!({})).unwrap().starts_with("Loot table is open"));
    call(&c, "studio_write", page("<p>two")).unwrap();
    assert_eq!((other.read("index.html").unwrap(), first.read("index.html").unwrap()), (b"<p>two".to_vec(), b"<p>one".to_vec()));
    // Two conversations on one connector, as some programs have it: it was the second that was just told of this one, and what the first one asks for is still for its own.
    let mut mine = page("<p>three");
    mine["project"] = json!(first.id);
    assert!(call(&c, "studio_write", mine).unwrap_err().contains("has opened \"Loot table\""));
    let mut theirs = page("<p>four");
    theirs["project"] = json!(other.id);
    assert!(call(&c, "studio_write", theirs).unwrap().starts_with("index.html of Loot table is written"));
    assert_eq!((other.read("index.html").unwrap(), first.read("index.html").unwrap()), (b"<p>four".to_vec(), b"<p>one".to_vec()));
    assert!(call(&c, "studio_open", json!({})).unwrap().contains(&format!("Its id: {}.", other.id)));
    let _ = std::fs::remove_dir_all(dir);
}

/// A game for several is tried with pretend friends: who's there and who's asked is said, whose screen a picture is of, and what's pressed is pressed in whose it's to be.
#[test]
fn a_game_for_several_is_tried_alone() {
    let dir = temp_dir("studio-friends");
    let c = ctx(dir.clone());
    let (studio, _, _door) = a_studio(&dir);
    assert!(!call(&c, "studio_open", json!({})).unwrap().contains("pretend friends"));
    let said = call(&c, "studio_friends", json!({ "friends": 2 })).unwrap();
    assert!(said.starts_with("They have it open now: Blue (the person's own), Mara, Theo. Blue has had it open longest"), "{said}");
    assert!(call(&c, "studio_friends", json!({ "back": "me" })).unwrap().contains("Mara has had it open longest"));
    assert!(call(&c, "studio_open", json!({})).unwrap().contains("The person's trying it with pretend friends: Mara, Theo (studio_friends)."));
    let sees = |args: Value| {
        let a = tools::call(&c, "studio_look", &args).unwrap().unwrap();
        (a.pictures.len(), a.text)
    };
    let (one, all) = ("\nIt reads: Round 1 of 2", "\nThe person's own reads: Round 1 of 2\nMara's reads: Round 1 of 2");
    assert_eq!(sees(json!({})), (1, format!("As it is now, 300 × 200 pixels.{one}")));
    assert_eq!(sees(json!({ "as": "Mara" })), (1, "As it is now as Mara has it, 300 × 200 pixels.\nMara's reads: Round 1 of 2".into()));
    assert_eq!(sees(json!({ "as": "all" })), (3, format!("Everybody's at the same moment, 300 × 200 pixels each: the person's own, Mara's, Theo's.{all}")));
    assert_eq!(sees(json!({ "as": "all", "pictures": 2 })), (6, format!("Everybody's, 300 × 200 pixels each: the person's own, Mara's, Theo's; and all of them again, 100 ms after that.{all}")));
    // Only what it reads, for a word that's wanted.
    assert_eq!(sees(json!({ "no_picture": true })), (0, "It reads: Round 1 of 2".into()));
    call(&c, "studio_friends", json!({ "friends": 3 })).unwrap();
    assert!(sees(json!({ "as": "all" })).1.starts_with("Everybody's at the same moment, in pixels: the person's own (300 × 200), Mara's (300 × 200), Theo's (300 × 200), Juno's (150 × 200)."));
    assert!(sees(json!({ "pictures": 2 })).1.starts_with("2 pictures of it, 300 × 200 pixels, 0, 100 ms from the first."));
    // What's pressed is said, and by whom; everybody's is shown after it, if that's asked for.
    assert!(call(&c, "studio_press", json!({ "x": 4, "y": 5, "as": "Mara" })).unwrap().starts_with("Pressed button \"Start\", as Mara. As it is now as Mara has it"));
    assert!(call(&c, "studio_press", json!({ "x": 6, "y": 7, "path": [[8, 9]], "see": "all" })).unwrap().starts_with("Held down, taken through 1 more places and let go. Everybody's at the same moment"));
    // Words are words, keys are keys, and words with a key's name after them are said to have been typed as that.
    assert!(call(&c, "studio_keys", json!({ "text": "a cat!", "keys": "Enter wait:50 b", "as": "Theo" })).unwrap().starts_with("Typed \"a cat!\". Pressed Enter b. (As Theo.) As it is now"));
    assert!(call(&c, "studio_keys", json!({ "keys": "house Enter", "no_picture": true })).unwrap().starts_with("Typed \"house Enter\" as the words it is"));
    assert!(call(&c, "studio_keys", json!({ "text": "" })).unwrap_err().contains("Give `text`, `keys`, or both."));
    assert_eq!(studio.pressed.lock().unwrap()[..], ["4 5 Some(\"Mara\")", "6 7 > 8 9 None", "typed a cat! Some(\"Theo\")", "Enter Some(\"Theo\")", "b Some(\"Theo\")", "house Enter None"]);
    // One goes, by name.
    assert!(call(&c, "studio_friends", json!({ "leaves": "Theo" })).unwrap().starts_with("They have it open now: Blue (the person's own), Mara, Juno."));
    assert_eq!(call(&c, "studio_friends", json!({ "friends": 0 })).unwrap(), "Nobody else has it open now.");
    // What's been typed before anybody was there to hear it is known as it begins.
    studio.unheard.lock().unwrap().push("A drawing game\nfor my call".into());
    assert!(call(&c, "studio_open", json!({})).unwrap().contains("They've said something already, and wait for you to listen:\n\n> A drawing game\n> for my call\n\n"));
    // A file of several that need each other isn't run by itself.
    let said = call(&c, "studio_write", json!({ "path": "a.js", "text": "1", "more": true })).unwrap();
    assert!(said.contains("It isn't run yet"), "{said}");
    let _ = std::fs::remove_dir_all(dir);
}

/// A picture goes in as a drawing in words, or as a file that's left on the step, with all that's said of it; and what an AI's told of each thing it writes says that it's been
/// looked over. (What it drew never got to the Studio: the connector kept it to itself.)
#[test]
fn a_picture_goes_in_without_its_bytes_being_typed() {
    let dir = temp_dir("studio-draws");
    let c = ctx(dir.clone());
    let (studio, _, _door) = a_studio(&dir);
    // (Twenty minutes at something, and then it's listened for three quarters of one: "nothing for 21 minutes" had it say goodbye.)
    *c.heard.lock().unwrap() = (true, Instant::now().checked_sub(Duration::from_secs(1200)));
    call(&c, "studio_guide", json!({})).unwrap();
    assert_eq!(*c.heard.lock().unwrap(), (true, None));
    let said = call(&c, "studio_open", json!({})).unwrap();
    assert_eq!(*c.heard.lock().unwrap(), (false, None));
    let step = studio.open.lock().unwrap().door_step();
    assert!(said.contains(&format!("save it in {} and give studio_write its name as `file`", step.display())), "{said}");
    let said = call(&c, "studio_write", json!({ "path": "dot.png", "svg": "<svg viewBox='0 0 2 1'><g id='a'/></svg>", "size": 640 })).unwrap();
    assert!(said.starts_with(&format!("dot.png of Trivia Night is drawn: 2 × 1 pixels, {} bytes (2200 KB is the most). Its SVG is kept", DOT.len())) && said.contains("nothing to put right") && said.contains("Worth a look"), "{said}");
    assert_eq!(studio.open.lock().unwrap().read("dot.png").unwrap(), DOT);
    // A part of that's changed by a few words, and it's drawn again as big as it was. (All of a street was written out anew for a stall in it.)
    let said = call(&c, "studio_edit", json!({ "path": "dot.png", "old": "id='a'", "new": "id='b'" })).unwrap();
    assert!(said.starts_with("dot.png of Trivia Night is drawn") && !said.contains("SVG is kept") && !said.contains("Worth a look") && !said.contains("worth a look before"), "{said}");
    assert_eq!(studio.drew.lock().unwrap()[..], ["<svg viewBox='0 0 2 1'><g id='a'/></svg> dot.png Some(640)", "<svg viewBox='0 0 2 1'><g id='b'/></svg> dot.png Some(2)"]);
    assert_eq!(call(&c, "studio_read", json!({ "path": "dot.png", "svg": true })).unwrap(), "<svg viewBox='0 0 2 1'><g id='b'/></svg>");
    // It's looked at, whole, as it is.
    let a = tools::call(&c, "studio_read", &json!({ "path": "dot.png" })).unwrap().unwrap();
    assert!(a.text.starts_with("dot.png, whole: 2 × 1 pixels") && a.text.contains("It's drawn from SVG"), "{}", a.text);
    assert_eq!((a.pictures.len(), a.pictures[0].0.as_str()), (1, "image/png"));
    assert!(call(&c, "studio_open", json!({})).unwrap().contains(&format!("- dot.png ({} bytes, drawn here from SVG", DOT.len())));
    std::fs::write(step.join("made.png"), DOT).unwrap();
    call(&c, "studio_write", json!({ "path": "art/made.png", "file": "made.png" })).unwrap();
    assert_eq!(studio.open.lock().unwrap().read("art/made.png").unwrap(), DOT);
    assert!(call(&c, "studio_write", json!({ "path": "art/more.png", "file": "more.png" })).unwrap_err().contains("save it there first"));
    // Of a skin, the picture's there before skin.json names it: that's the next thing to do, and nothing that's wrong.
    *studio.open.lock().unwrap() = pyr_engine::studio::start(&dir, pyr_engine::studio::Sort::Skin, "Rain", "Blue").unwrap();
    call(&c, "studio_open", json!({})).unwrap();
    let said = call(&c, "studio_write", json!({ "path": "background.png", "svg": "<svg/>" })).unwrap();
    assert!(said.contains("(700 KB is the most)") && said.contains("Nothing in skin.json names it yet") && !said.contains("To put right"), "{said}");
    let _ = std::fs::remove_dir_all(dir);
}

/// An AI that's stopped while it listens listens no more, and what's typed after that is there for whoever comes next; and one whose program is gone is gone.
#[test]
fn a_wait_thats_called_off_takes_nobodys_words() {
    use std::io::Write as _;
    let dir = temp_dir("studio-off");
    let c = ctx(dir.clone());
    let (studio, _, _door) = a_studio(&dir);
    let at = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut asks = std::net::TcpStream::connect(at.local_addr().unwrap()).unwrap();
    let (hears, _) = at.accept().unwrap();
    let mut answers = std::io::BufReader::new(asks.try_clone().unwrap());
    let (c2, out) = (c.clone(), hears.try_clone().unwrap());
    let served = std::thread::spawn(move || serve(&c2, std::io::BufReader::new(hears), out));
    let mut say = |v: Value| writeln!(asks, "{v}").unwrap();
    let tool = |id: i64, name: &str| json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": {} } });
    let mut next = || {
        let mut l = String::new();
        answers.read_line(&mut l).unwrap();
        serde_json::from_str::<Value>(&l).unwrap()
    };
    let listens = || studio.listens.load(std::sync::atomic::Ordering::SeqCst);
    say(tool(1, "studio_open"));
    assert_eq!(next()["id"], 1);
    say(tool(2, "studio_listen"));
    wait_for("it to listen", 10, listens);
    let t = std::time::Instant::now();
    say(json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 2, "reason": "stopped" } }));
    wait_for("it to have stopped", 10, || !listens());
    assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
    studio.words.lock().unwrap().push("Make it blue".into());
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(studio.words.lock().unwrap().len(), 1, "nobody's taken it");
    // (The one that was called off isn't answered: what comes next is the next one's.)
    say(tool(3, "studio_listen"));
    let r = next();
    assert_eq!(r["id"], 3);
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("Make it blue"), "{r}");
    // Called off before it's begun: not begun at all.
    say(json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 4 } }));
    say(tool(4, "studio_listen"));
    say(json!({ "jsonrpc": "2.0", "id": 5, "method": "ping" }));
    assert_eq!(next()["id"], 5);
    // And its program gone, while it listens: it's over at once.
    say(tool(6, "studio_listen"));
    wait_for("it to listen again", 10, listens);
    let t = std::time::Instant::now();
    asks.shutdown(std::net::Shutdown::Write).unwrap();
    wait_for("it to be over", 10, || served.is_finished());
    assert!(t.elapsed() < Duration::from_secs(5) && !listens(), "{:?}", t.elapsed());
    let _ = std::fs::remove_dir_all(dir);
}
