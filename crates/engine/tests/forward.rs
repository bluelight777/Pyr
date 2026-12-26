//! Forwarding (0.16.26), end to end: two real servers and headless clients. A message goes to a channel, a
//! direct message and someone not written to yet at once, with its pictures, its links' cards and a note after
//! it; it says it was forwarded, when it was written, and where only on the server that's on; a file goes from
//! one conversation to another and is saved whole; it pings nobody named in it; and the servers can't tell
//! what was forwarded from where.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pyr_engine::files::FileState;
use pyr_engine::forward::Place;
use pyr_engine::sealed::NewCard;
use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::{ChannelId, ChannelKind, Message};
use pyr_proto::sealed::LinkCard;

fn temp_dir(name: &str) -> PathBuf {
    // (Both tests make a Camp, and may in the same moment.)
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("pyr-forward-{name}-{}-{n}", pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn client(name: &str) -> Engine {
    let dir = temp_dir(name);
    let cfg = pyr_engine::config::Config { display_name: name.to_string(), ..Default::default() };
    pyr_engine::config::save_config(&dir, &cfg).unwrap();
    Engine::start(EngineOptions { config_dir: Some(dir), push_to_talk: false, repaint: Arc::new(|| {}), ..Default::default() }).unwrap()
}

async fn wait_for(what: &str, secs: u64, mut cond: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("timed out waiting for: {what}");
}

async fn server(name: &str) -> (pyr_server::RunningServer, PathBuf) {
    let data = temp_dir(name);
    let s = pyr_server::start(pyr_server::ServerConfig { data_dir: data.clone(), bind: "127.0.0.1:0".parse().unwrap(), public_host: Some("127.0.0.1".into()), name: Some(name.into()) }).await.unwrap();
    (s, data)
}

fn online(e: &Engine, n: usize) -> bool {
    let st = e.state();
    st.servers.len() == n && st.servers.iter().all(|s| s.status == ConnStatus::Connected)
}

fn text_channel(e: &Engine, server: &str) -> (String, ChannelId) {
    let st = e.state();
    let s = st.servers.iter().find(|s| s.name == server).unwrap();
    (s.key.clone(), s.channels.iter().find(|c| c.kind == ChannelKind::Text).unwrap().id)
}

fn said(e: &Engine, server: &str, ch: ChannelId) -> Vec<Message> {
    e.state().servers.iter().find(|s| s.name == server).and_then(|s| s.logs.get(&ch)).map(|l| l.messages.clone()).unwrap_or_default()
}

fn waiting(e: &Engine, key: &str, ch: ChannelId) -> Vec<Option<String>> {
    e.state().server(key).and_then(|s| s.logs.get(&ch)).map(|l| l.pending.iter().map(|p| p.failed.clone()).collect()).unwrap_or_default()
}

/// A picture of an attachment, opened.
async fn picture(e: &Engine, server: &str, id: &str) -> Vec<u8> {
    let key = text_channel(e, server).0;
    let t = Instant::now();
    loop {
        match e.file(&key, id) {
            FileState::Ready(k) => return k.bytes().unwrap().to_vec(),
            FileState::Failed(why) => panic!("{why}"),
            _ if t.elapsed() > Duration::from_secs(10) => panic!("no picture"),
            _ => tokio::time::sleep(Duration::from_millis(20)).await,
        }
    }
}

fn all_bytes(dir: &std::path::Path) -> Vec<u8> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        match e.path() {
            p if p.is_dir() => out.extend(all_bytes(&p)),
            p => out.extend(std::fs::read(&p).unwrap_or_default()),
        }
    }
    out
}

fn has(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0,
    0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0, 5, 0, 1, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

/// Who's typing is seen to be, till what they typed is there; and then whoever else is.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn whoever_has_written_isnt_typing_any_more() {
    let (camp, _data) = server("Camp").await;
    let (me, ann, bob) = (client("Me"), client("Ann"), client("Bob"));
    me.add_server(&camp.owner_link().unwrap()).unwrap();
    ann.add_server(&camp.invite_link()).unwrap();
    bob.add_server(&camp.invite_link()).unwrap();
    wait_for("all three online", 10, || online(&me, 1) && online(&ann, 1) && online(&bob, 1)).await;
    let ch = text_channel(&me, "Camp").1;
    let ids = [ann.state().my_uid.clone(), bob.state().my_uid.clone()];
    let types = |i: usize| me.state().servers[0].typing.get(&ch).is_some_and(|t| t.contains_key(&ids[i]));
    ann.typing(&text_channel(&ann, "Camp").0, ch);
    bob.typing(&text_channel(&bob, "Camp").0, ch);
    wait_for("both typing", 5, || types(0) && types(1)).await;
    let t = Instant::now();
    ann.send_message(&text_channel(&ann, "Camp").0, ch, "there", None);
    wait_for("Ann's message", 5, || said(&me, "Camp", ch).iter().any(|m| m.content == "there")).await;
    assert!(!types(0) && (types(1) || t.elapsed() > Duration::from_secs(3)), "Ann isn't, and Bob is still");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_goes_on_to_other_places() {
    let ((camp, camp_data), (cove, _)) = (server("Camp").await, server("Cove").await);
    let me = client("Me");
    me.add_server(&camp.owner_link().unwrap()).unwrap();
    me.add_server(&cove.owner_link().unwrap()).unwrap();
    wait_for("me on both", 10, || online(&me, 2)).await;
    let (ann, bob) = (client("Ann"), client("Bob"));
    ann.add_server(&camp.invite_link()).unwrap();
    bob.add_server(&camp.invite_link()).unwrap();
    wait_for("ann and bob online", 10, || online(&ann, 1) && online(&bob, 1)).await;
    bob.add_server(&cove.invite_link()).unwrap();
    wait_for("bob on both", 10, || online(&bob, 2)).await;
    let ((ck, camp_ch), (vk, cove_ch)) = (text_channel(&me, "Camp"), text_channel(&me, "Cove"));
    for (k, c) in [(&ck, camp_ch), (&vk, cove_ch)] {
        me.set_active_channel(k, c);
        bob.set_active_channel(&text_channel(&bob, if k == &ck { "Camp" } else { "Cove" }).0, c);
    }
    let bob_uid = bob.state().my_uid.clone();
    let ann_uid = ann.state().my_uid.clone();

    // ---- one with a picture, a link's card (with its own picture) and Bob named in it, from Ann in Camp
    let ak = text_channel(&ann, "Camp").0;
    let link = "https://example.com/a";
    let text = format!("hey @Bob look at {link}");
    let card = NewCard { card: LinkCard { url: link.into(), title: "A page".into(), wide: true, ..Default::default() }, picture: Some(Arc::new(PNG.to_vec())) };
    ann.send_message_with(&ak, camp_ch, &text, None, vec![("dot.png".into(), PNG.to_vec())], Some(Box::new(move || vec![card])));
    wait_for("ann's message", 10, || said(&me, "Camp", camp_ch).iter().any(|m| m.content == text && m.attachments.len() == 1 && m.links.len() == 1)).await;
    let first = said(&me, "Camp", camp_ch).into_iter().find(|m| m.content == text).unwrap();
    assert_eq!(first.forward, None);
    let bob_camp = text_channel(&bob, "Camp").0;
    wait_for("bob's pinged by it", 10, || bob.state().server(&bob_camp).unwrap().logs.get(&camp_ch).is_some_and(|l| l.messages.iter().any(|m| m.content == text))).await;

    // ---- to Cove's channel, to Camp's own again, and to Bob, whom I've never written to; with a note
    assert!(me.state().server(&ck).unwrap().dm_with(&bob_uid).is_none());
    let to = vec![(vk.clone(), Place::Channel(cove_ch)), (ck.clone(), Place::Channel(camp_ch)), (ck.clone(), Place::Person(bob_uid.clone()))];
    me.forward(&ck, first.clone(), to, "  have a look  ");
    wait_for("in Cove, with the note", 15, || said(&bob, "Cove", cove_ch).len() >= 2).await;
    wait_for("in Camp again, with the note", 15, || said(&bob, "Camp", camp_ch).len() >= 3).await;
    wait_for("to Bob, with the note", 15, || bob.state().servers.iter().any(|s| s.dms.first().and_then(|d| s.logs.get(&d.id)).is_some_and(|l| l.messages.len() >= 2))).await;
    let dm = bob.state().servers.iter().find_map(|s| s.dms.first().map(|d| d.id)).unwrap();
    for (server, ch) in [("Cove", cove_ch), ("Camp", camp_ch), ("Camp", dm)] {
        let all = said(&bob, server, ch);
        let (f, note) = (&all[all.len() - 2], &all[all.len() - 1]);
        assert_eq!((f.content.as_str(), f.attachments.len(), f.links.len()), (text.as_str(), 1, 1), "{server}");
        assert_eq!(f.author, me.state().my_uid, "it's mine, sent by me");
        assert_eq!(picture(&bob, server, &f.attachments[0].id).await, PNG);
        assert_eq!(f.links[0].title, "A page");
        assert_eq!(picture(&bob, server, &f.links[0].picture.as_ref().unwrap().id).await, PNG);
        assert_ne!(f.attachments[0].id, first.attachments[0].id, "a picture of its own");
        let of = f.forward.as_ref().expect("it says it was forwarded");
        assert_eq!(of.at, first.created_at);
        // Where it is, only on the server it's on.
        assert_eq!((of.channel, of.message), if server == "Camp" { (Some(camp_ch), Some(first.id)) } else { (None, None) });
        assert_eq!((note.content.as_str(), note.forward.is_none()), ("have a look", true), "the note's an ordinary message, after it");
        // Named in it, but not pinged by it.
        let key = text_channel(&bob, server).0;
        let st = bob.state();
        let s = st.server(&key).unwrap();
        assert!(s.pings_me(&f.author, &f.content) && !s.message_pings_me(f));
    }

    // ---- forwarded again, it's still of the first (and a direct message is never said to be where it's from)
    let mine = said(&me, "Camp", camp_ch).into_iter().find(|m| m.forward.is_some()).unwrap();
    me.forward(&ck, mine, vec![(ck.clone(), Place::Person(ann_uid.clone()))], "");
    wait_for("to Ann", 15, || ann.state().servers[0].dms.first().and_then(|d| ann.state().servers[0].logs.get(&d.id).cloned()).is_some_and(|l| l.messages.len() == 1)).await;
    let ann_dm = ann.state().servers[0].dms[0].id;
    let of = said(&ann, "Camp", ann_dm)[0].forward.clone().unwrap();
    assert_eq!((of.at, of.message), (first.created_at, Some(first.id)));
    ann.send_message(&ak, ann_dm, "just us", None);
    wait_for("ann's words to me", 10, || said(&me, "Camp", ann_dm).iter().any(|m| m.content == "just us")).await;
    let private = said(&me, "Camp", ann_dm).into_iter().find(|m| m.content == "just us").unwrap();
    me.forward(&ck, private.clone(), vec![(ck.clone(), Place::Channel(camp_ch))], "");
    wait_for("out of a direct message", 10, || said(&bob, "Camp", camp_ch).iter().any(|m| m.content == "just us")).await;
    let of = said(&bob, "Camp", camp_ch).into_iter().find(|m| m.content == "just us").unwrap().forward.unwrap();
    assert_eq!((of.at, of.channel, of.message), (private.created_at, None, None));

    // ---- one that doesn't go (more of it than a server takes at once) is kept as what it is, and goes when it's
    // sent again: still forwarded, with its picture and its card
    let on = me.state().server(&ck).unwrap().logs[&camp_ch].messages.len();
    for _ in 0..14 {
        me.forward(&ck, first.clone(), vec![(ck.clone(), Place::Channel(camp_ch))], "");
    }
    wait_for("some refused, and the rest there", 20, || {
        let w = waiting(&me, &ck, camp_ch);
        !w.is_empty() && w.iter().all(|f| f.is_some()) && me.state().server(&ck).unwrap().logs[&camp_ch].messages.len() + w.len() == on + 14
    })
    .await;
    let left: Vec<String> = me.state().server(&ck).unwrap().logs[&camp_ch].pending.iter().map(|p| p.nonce.clone()).collect();
    let on = me.state().server(&ck).unwrap().logs[&camp_ch].messages.len();
    tokio::time::sleep(Duration::from_secs(2)).await;
    me.send_again(&ck, camp_ch, &left[0], None);
    wait_for("it, sent again", 10, || me.state().server(&ck).unwrap().logs[&camp_ch].messages.len() == on + 1).await;
    let again = said(&me, "Camp", camp_ch).pop().unwrap();
    assert_eq!((again.content.as_str(), again.attachments.len(), again.links.len()), (text.as_str(), 1, 1));
    assert_eq!(again.forward.map(|f| (f.at, f.message)), Some((first.created_at, Some(first.id))));

    // ---- the server knows nothing of any of it: not the words, nor that anything's forwarded
    let kept = all_bytes(&camp_data);
    assert!(!has(&kept, b"look at https") && !has(&kept, b"forward\":") && !has(&kept, b"just us"));
}

/// A file (12 MB, so in parts) out of one direct message into another, on another server; and not into a
/// channel, which takes none.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_goes_on_whole() {
    let ((camp, _), (cove, cove_data)) = (server("Camp").await, server("Cove").await);
    let (me, bob) = (client("Me"), client("Bob"));
    me.add_server(&camp.owner_link().unwrap()).unwrap();
    me.add_server(&cove.owner_link().unwrap()).unwrap();
    bob.add_server(&camp.invite_link()).unwrap();
    wait_for("both online", 10, || online(&me, 2) && online(&bob, 1)).await;
    let cat = client("Cat");
    cat.add_server(&cove.invite_link()).unwrap();
    wait_for("cat online", 10, || online(&cat, 1)).await;
    let ((ck, _), (vk, cove_ch)) = (text_channel(&me, "Camp"), text_channel(&me, "Cove"));
    let bk = text_channel(&bob, "Camp").0;
    bob.open_dm(&bk, &me.state().my_uid.clone());
    wait_for("bob's conversation with me", 10, || !bob.state().servers[0].dms.is_empty()).await;
    let dm = bob.state().servers[0].dms[0].id;
    let mut film: Vec<u8> = (0..12_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    film[..16].copy_from_slice(b"FILE-MARKER-2718");
    let dir = temp_dir("film");
    std::fs::write(dir.join("holiday.bin"), &film).unwrap();
    bob.send_dm_file(&bk, dm, dir.join("holiday.bin")).unwrap();
    wait_for("bob's file", 30, || said(&me, "Camp", dm).iter().any(|m| m.attachments.iter().any(|a| a.parts == 2))).await;
    let m = said(&me, "Camp", dm).pop().unwrap();
    let cat_uid = cat.state().my_uid.clone();
    me.forward(&ck, m.clone(), vec![(vk.clone(), Place::Person(cat_uid)), (vk.clone(), Place::Channel(cove_ch))], "for you");
    let at_cat = || cat.state().servers[0].dms.first().map(|d| d.id);
    wait_for("the file with Cat, and the note", 40, || at_cat().is_some_and(|c| said(&cat, "Cove", c).len() == 2)).await;
    let got = said(&cat, "Cove", at_cat().unwrap());
    let a = got[0].attachments[0].clone();
    assert_eq!((a.name.as_str(), a.size, a.parts), ("holiday.bin", film.len() as u64, 2));
    assert_eq!(got[0].forward.as_ref().map(|f| (f.at, f.message)), Some((m.created_at, None)));
    assert_eq!(got[1].content, "for you");
    assert_ne!(a.id, m.attachments[0].id);
    cat.save_dm_file(&text_channel(&cat, "Cove").0, &a.id, dir.join("saved.bin")).unwrap();
    wait_for("saved whole", 30, || std::fs::read(dir.join("saved.bin")).is_ok_and(|b| b == film)).await;
    assert!(!has(&all_bytes(&cove_data), b"FILE-MARKER-2718"));
    // The channel takes no files: said, with the note kept there to send or drop.
    wait_for("the channel's refusal", 10, || me.state().toasts.iter().any(|t| t.text.contains("Files can only be sent in direct messages and groups"))).await;
    assert_eq!(waiting(&me, &vk, cove_ch).len(), 1);
    assert!(waiting(&me, &vk, cove_ch)[0].is_some());
    assert!(said(&cat, "Cove", cove_ch).is_empty());
    // (Sent again from there, it goes, as what it was.)
    let nonce = me.state().server(&vk).unwrap().logs[&cove_ch].pending[0].nonce.clone();
    me.send_again(&vk, cove_ch, &nonce, None);
    wait_for("the note after all", 10, || said(&me, "Cove", cove_ch).iter().any(|m| m.content == "for you" && m.forward.is_none())).await;
    assert!(waiting(&me, &vk, cove_ch).is_empty());
    // Nothing's left in the strip of what went.
    assert!(me.state().servers.iter().all(|s| s.dm_sends.is_empty()));
}
