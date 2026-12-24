//! The cards of links in chat, end to end (0.16.25: gorpnostic's link previews, made by whoever writes the
//! link and sent in the message, so nobody who reads it asks the page anything): a real server and
//! headless clients. The words and the picture come with the message, sealed; what's written after a
//! message that waits for its card comes after it; an edit keeps them with their links; and the server
//! knows nothing of them but some ciphertext more.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pyr_engine::files::FileState;
use pyr_engine::sealed::{Cards, NewCard};
use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::{ChannelId, ChannelKind, Message};
use pyr_proto::sealed::LinkCard;

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-cards-{}-{}", name, pyr_proto::now_ms()));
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

fn online(e: &Engine) -> bool {
    e.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)
}

fn said(e: &Engine, ch: ChannelId) -> Vec<Message> {
    e.state().servers[0].logs.get(&ch).map(|l| l.messages.iter().cloned().collect()).unwrap_or_default()
}

fn one(e: &Engine, ch: ChannelId, text: &str) -> Option<Message> {
    said(e, ch).into_iter().find(|m| m.content == text)
}

const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0,
    0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0, 5, 0, 1, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

fn card(url: &str, title: &str, picture: bool) -> NewCard {
    let card = LinkCard { url: url.into(), site: "Example".into(), title: title.into(), about: "What it says".into(), color: Some(0x102030), wide: true, ..Default::default() };
    NewCard { card, picture: picture.then(|| Arc::new(PNG.to_vec())) }
}

/// Cards that take `ms` to make.
fn after(ms: u64, cards: Vec<NewCard>) -> Option<Cards> {
    Some(Box::new(move || {
        std::thread::sleep(Duration::from_millis(ms));
        cards
    }))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_links_card_comes_with_its_message() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Camp".into()),
    })
    .await
    .unwrap();
    let me = client("Me");
    me.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("me online", 10, || online(&me)).await;
    let them = client("Them");
    them.add_server(&server.invite_link()).unwrap();
    wait_for("them online", 10, || online(&them)).await;
    let (key, theirs) = (me.state().servers[0].key.clone(), them.state().servers[0].key.clone());
    let ch = me.state().servers[0].channels.iter().find(|c| c.kind == ChannelKind::Text).unwrap().id;

    // ---- its words, and its picture, which opens for who reads it
    let link = "https://example.com/a?b=c";
    let text = format!("look at {link}");
    me.send_message_with(&key, ch, &text, None, Vec::new(), after(0, vec![card(link, "A page", true)]));
    wait_for("it comes", 10, || one(&them, ch, &text).is_some()).await;
    let m = one(&them, ch, &text).unwrap();
    assert_eq!((m.links.len(), m.links[0].title.as_str(), m.links[0].about.as_str(), m.links[0].color), (1, "A page", "What it says", Some(0x102030)));
    let pic = m.links[0].picture.clone().expect("its picture");
    assert_eq!((pic.width, pic.height, pic.mime.as_str()), (1, 1, "image/png"));
    // (Not one that was sent: that's what a Pyr from before would show it as, or say was lost.)
    assert!(m.attachments.is_empty() && m.lost == 0);
    let there = || if let FileState::Ready(b) = them.file(&theirs, &pic.id) { b.bytes().map(|b| b.to_vec()) } else { None };
    wait_for("the picture", 10, || there().is_some()).await;
    assert_eq!(there().as_deref(), Some(PNG));
    // And for me, as it is for them.
    assert_eq!(one(&me, ch, &text).map(|m| m.links), Some(m.links.clone()));

    // ---- a link to a picture: that's all its card is
    let photo = "https://example.com/tent.png";
    me.send_message_with(&key, ch, photo, None, Vec::new(), after(0, vec![NewCard { card: LinkCard { url: photo.into(), wide: true, ..Default::default() }, picture: Some(Arc::new(PNG.to_vec())) }]));
    wait_for("the picture's link", 10, || one(&them, ch, photo).is_some()).await;
    let l = one(&them, ch, photo).unwrap().links;
    assert!(l.len() == 1 && l[0].title.is_empty() && l[0].wide && l[0].picture.as_ref().is_some_and(|p| p.id != pic.id), "{l:?}");

    // ---- in the order they're written, whatever one of them waits for
    let slow = "slow https://example.com/slow".to_string();
    me.send_message_with(&key, ch, &slow, None, Vec::new(), after(900, vec![card("https://example.com/slow", "Slow", false)]));
    for t in ["right after it", "and after that"] {
        me.send_message(&key, ch, t, None);
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    // (Another conversation doesn't wait for this one.)
    me.create_channel(&key, "elsewhere", ChannelKind::Text);
    wait_for("another channel", 5, || them.state().servers[0].channels.iter().any(|c| c.name == "elsewhere")).await;
    let other = me.state().servers[0].channels.iter().find(|c| c.name == "elsewhere").unwrap().id;
    me.send_message(&key, other, "meanwhile", None);
    wait_for("the other channel's", 5, || one(&them, other, "meanwhile").is_some()).await;
    assert!(one(&them, ch, &slow).is_none(), "still waiting for its card");
    wait_for("all of them", 10, || one(&them, ch, "and after that").is_some()).await;
    let order: Vec<String> = said(&them, ch).into_iter().map(|m| m.content).filter(|t| *t != text && t != photo).collect();
    assert_eq!(order, [slow.as_str(), "right after it", "and after that"]);
    assert_eq!(one(&them, ch, &slow).unwrap().links[0].title, "Slow");
    // Nothing's waiting: straight away again.
    let from = Instant::now();
    me.send_message(&key, ch, "quick", None);
    wait_for("it comes at once", 5, || one(&them, ch, "quick").is_some()).await;
    assert!(from.elapsed() < Duration::from_millis(500), "{:?}", from.elapsed());

    // ---- a card that breaks as it's made doesn't take the message with it
    me.send_message_with(&key, ch, "still sent https://example.com/x", None, Vec::new(), Some(Box::new(|| panic!("no card"))));
    wait_for("it's sent all the same", 5, || one(&them, ch, "still sent https://example.com/x").is_some_and(|m| m.links.is_empty())).await;

    // ---- an edit: the links still there keep theirs (the picture too), one gone loses it, a new one's
    // is its words
    let edited = format!("both {link} https://example.com/new");
    me.edit_message(&key, m.id, &edited, after(0, vec![card("https://example.com/new", "New", true), card(link, "Made again", true)]));
    wait_for("the edit", 5, || one(&them, ch, &edited).is_some()).await;
    let now = one(&them, ch, &edited).unwrap().links;
    assert_eq!((now.len(), &now[0], now[1].title.as_str(), now[1].wide, now[1].picture.is_none()), (2, &m.links[0], "New", false, true));
    me.edit_message(&key, m.id, "only https://example.com/new now", None);
    wait_for("another", 5, || one(&them, ch, "only https://example.com/new now").is_some()).await;
    assert_eq!(one(&them, ch, "only https://example.com/new now").unwrap().links, now[1..]);

    // ---- two edits, one soon after the other: the last is what it says, though the first waits for a card
    me.edit_message(&key, m.id, "first https://example.com/late", after(700, vec![card("https://example.com/late", "Late", false)]));
    me.edit_message(&key, m.id, "on second thoughts", None);
    wait_for("the second", 5, || one(&them, ch, "on second thoughts").is_some()).await;
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert!(one(&them, ch, "on second thoughts").is_some() && one(&them, ch, "first https://example.com/late").is_none(), "the first edit came last");

    // (No faster than the server takes messages from one person.)
    tokio::time::sleep(Duration::from_secs(3)).await;

    // ---- with ten pictures there's no room for the card's own: its words come
    let ten: Vec<(String, Vec<u8>)> = (0..10).map(|i| (format!("{i}.png"), PNG.to_vec())).collect();
    let full = format!("ten and {link}");
    me.send_message_with(&key, ch, &full, None, ten, after(0, vec![card(link, "A page", true)]));
    wait_for("ten pictures and a card", 15, || one(&them, ch, &full).is_some()).await;
    let m = one(&them, ch, &full).unwrap();
    assert_eq!((m.attachments.len(), m.lost, m.links.len(), m.links[0].picture.is_none()), (10, 0, 1, true));

    // ---- as long as a message may be, with as much on its cards as they hold: it goes, and what's sent
    // comes before the cards
    let big = |i: u32| {
        let url = format!("https://example.com/{i}/{}", "p".repeat(900));
        let mut c = card(&url, &"\u{1F525}".repeat(200), true);
        c.card.about = "\u{1F3D5}".repeat(400);
        c
    };
    let cards: Vec<NewCard> = (0..3).map(big).collect();
    let long = format!("{} {}", cards.iter().map(|c| c.card.url.clone()).collect::<Vec<_>>().join(" "), "\u{1F525}".repeat(1100));
    me.send_message_with(&key, ch, &long, None, Vec::new(), after(0, cards));
    wait_for("the longest there is", 10, || one(&them, ch, &long).is_some()).await;
    assert_eq!(one(&them, ch, &long).unwrap().links.len(), 3);

    // ---- someone who comes in later has them too
    let late = client("Late");
    late.add_server(&server.invite_link()).unwrap();
    wait_for("late online", 10, || online(&late)).await;
    let theirs = late.state().servers[0].key.clone();
    late.load_history(&theirs, ch, false);
    wait_for("the history, opened", 15, || one(&late, ch, &slow).is_some_and(|m| m.links.len() == 1)).await;

    // ---- Pyr's closed right after a link's sent: it goes first, card and all
    tokio::time::sleep(Duration::from_secs(2)).await;
    me.send_message_with(&key, ch, "bye https://example.com/bye", None, Vec::new(), after(700, vec![card("https://example.com/bye", "Bye", false)]));
    let from = Instant::now();
    tokio::task::spawn_blocking(move || me.shutdown()).await.unwrap();
    assert!((Duration::from_millis(600)..Duration::from_millis(3200)).contains(&from.elapsed()), "{:?}", from.elapsed());
    wait_for("the last one", 5, || one(&them, ch, "bye https://example.com/bye").is_some_and(|m| m.links.len() == 1)).await;
    // (With nothing on its way, it closes at once.)
    let from = Instant::now();
    tokio::task::spawn_blocking(move || late.shutdown()).await.unwrap();
    assert!(from.elapsed() < Duration::from_millis(500), "{:?}", from.elapsed());
}
