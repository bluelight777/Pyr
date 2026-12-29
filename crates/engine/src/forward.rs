//! Forwarding a message (0.16.26). Blue, Dec 22: "give me the ability to forward messages, make it work
//! similar to Discord for Pyr."
//!
//! What a message has (its words, pictures, files, and its links' cards) is sent again, by me, to up to five
//! places at once: channels, direct messages and groups of any of my servers, and friends I haven't written
//! to yet. It says that it was forwarded, when it was first written, and where, if that's on the same
//! server ([`Forwarded`]); who wrote it isn't said, as Discord doesn't. It pings nobody named in it.
//!
//! Everything's encrypted anew for each place, its pictures and files with keys of their own, so the servers
//! can't tell what's been forwarded from where. A file is taken from one conversation and put in the other a
//! part at a time, never whole in memory or on the disk.

use std::sync::Arc;

use pyr_proto::control::{Attachment, ChannelId, Event, MAX_ATTACHMENTS_PER_MESSAGE, Message, Request, UserId, server_gif_token, server_gif_tokens};
use pyr_proto::sealed::Forwarded;

use crate::Shared;
use crate::files::FileState;
use crate::sealed::{self, NewCard};
use crate::server::ServerHandle;
use crate::state::{Onward, PendingMessage};

/// Somewhere a message can go, on one of my servers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// A channel, a direct message or a group.
    Channel(ChannelId),
    /// Someone I've no conversation with yet: it's opened first.
    Person(UserId),
}

/// The most places one message goes at once.
pub const MOST_PLACES: usize = 5;

/// A message's own things, here, ready to go anywhere.
#[derive(Clone)]
struct Parcel {
    from: String,
    text: String,
    pictures: Vec<(String, Arc<Vec<u8>>)>,
    /// The server's own GIFs in it (their tokens, and the pictures): another server doesn't have them.
    gifs: Vec<(String, String, Arc<Vec<u8>>)>,
    files: Vec<Attachment>,
    cards: Vec<NewCard>,
    of: Forwarded,
}

/// Forwards `m`, of server `from`, to `to` (servers' keys and places there), with `note` after it if there's
/// one. What doesn't go says so where it was going, and in a toast.
pub(crate) fn start(shared: &Arc<Shared>, from: &str, m: Message, to: Vec<(String, Place)>, note: &str) {
    let (shared, from, note) = (shared.clone(), from.to_string(), note.trim().to_string());
    shared.rt.clone().spawn(async move {
        let parcel = match gather(&shared, &from, &m).await {
            Ok(p) => p,
            Err(e) => {
                shared.state.write().refused(format!("Couldn't forward that message: {e}"));
                (shared.repaint)();
                return;
            }
        };
        for (key, place) in to.into_iter().take(MOST_PLACES) {
            let (shared, parcel, note) = (shared.clone(), parcel.clone(), note.clone());
            shared.rt.clone().spawn(async move {
                if let Err((name, e)) = deliver(&shared, &key, place, parcel, note).await {
                    shared.state.write().refused(format!("Couldn't forward that message to {name}: {e}"));
                }
                (shared.repaint)();
            });
        }
    });
}

/// Everything the message has, brought here (what's been looked at is here already).
async fn gather(shared: &Arc<Shared>, from: &str, m: &Message) -> Result<Parcel, String> {
    let mut pictures = Vec::new();
    for a in m.attachments.iter().filter(|a| a.parts == 0) {
        pictures.push((a.name.clone(), bring(shared, from, &a.id).await?));
    }
    let mut cards = Vec::new();
    for c in &m.links {
        // (A card whose picture doesn't come goes without, if it has more to it.)
        let picture = match &c.picture {
            Some(p) => bring(shared, from, &p.id).await.ok(),
            None => None,
        };
        cards.push(NewCard { card: pyr_proto::sealed::LinkCard { picture: None, ..c.clone() }, picture });
    }
    let mut gifs = Vec::new();
    for (name, id) in server_gif_tokens(&m.content) {
        if let Ok(b) = bring(shared, from, &id).await {
            gifs.push((name, id, b));
        }
    }
    let private = shared.state.read_recursive().server(from).is_some_and(|s| s.is_private(m.channel_id));
    // (One that was forwarded already is still of the first.)
    let of = m.forward.clone().unwrap_or(Forwarded { at: m.created_at, channel: (!private).then_some(m.channel_id), message: (!private).then_some(m.id) });
    Ok(Parcel { from: from.to_string(), text: m.content.clone(), pictures, gifs, files: m.attachments.iter().filter(|a| a.parts > 0).cloned().collect(), cards, of })
}

/// A picture of server `key`'s, opened: the copy that's here, or fetched.
async fn bring(shared: &Arc<Shared>, key: &str, id: &str) -> Result<Arc<Vec<u8>>, String> {
    let here = match shared.files.lock().get(id) {
        FileState::Ready(k) => k.bytes(),
        _ => None,
    };
    if let Some(b) = here {
        return Ok(b);
    }
    let conn = shared.servers.lock().get(key).and_then(|h| h.connection()).ok_or("its server isn't connected")?;
    let (_, bytes) = crate::net::file_get(&conn, id).await.map_err(|e| format!("a picture of it didn't come ({e:#})"))?;
    let bytes = Arc::new(sealed::open_download(shared, id, bytes)?);
    shared.files.lock().insert(id.to_string(), bytes.clone());
    Ok(bytes)
}

/// The conversation with someone on a server, opened if there's none yet.
pub(crate) async fn conversation_with(shared: &Shared, key: &str, h: &ServerHandle, uid: &str) -> Result<ChannelId, String> {
    let known = shared.state.read_recursive().server(key).and_then(|s| s.dm_with(uid)).map(|d| d.id);
    if let Some(id) = known {
        return Ok(id);
    }
    match h.request(Request::OpenDm { user_id: uid.to_string() }).await {
        Ok(Event::DmOpened { dm }) => {
            let id = dm.id;
            if let Some(s) = shared.state.write().server_mut(key) {
                s.upsert_dm(dm);
            }
            Ok(id)
        }
        Ok(Event::Error { message, .. }) => Err(message),
        _ => Err("the server didn't open the conversation".to_string()),
    }
}

/// To one place: the message, its files after it, and the note last. An error names the place.
async fn deliver(shared: &Arc<Shared>, key: &str, place: Place, p: Parcel, note: String) -> Result<(), (String, String)> {
    let name = name_of(shared, key, &place);
    let Some(h) = shared.servers.lock().get(key).cloned() else { return Err((name, "not connected to that server".into())) };
    let channel = match place {
        Place::Channel(c) => c,
        Place::Person(uid) => conversation_with(shared, key, &h, &uid).await.map_err(|e| (name.clone(), e))?,
    };
    let home = p.from == key;
    // (Where it is is only said to those it can mean something to.)
    let of = if home { p.of.clone() } else { Forwarded { at: p.of.at, ..Default::default() } };
    let (text, mut pictures) = if home { (p.text.clone(), p.pictures.clone()) } else { away_from_home(&p) };
    pictures.truncate(MAX_ATTACHMENTS_PER_MESSAGE);
    let mut went = Ok(());
    if !text.trim().is_empty() || !pictures.is_empty() {
        went = say(shared, key, &h, channel, text, pictures, Some(Onward { of: of.clone(), cards: p.cards.clone() }), None).await;
    }
    for a in &p.files {
        if went.is_ok() {
            went = crate::dmfiles::forward(shared, &p.from, a, key, &h, channel, of.clone()).await;
        }
    }
    if !note.is_empty() {
        // (If the message didn't go, what was to be said of it waits with it, to be tried again.)
        let held = went.as_ref().err().map(|_| "the message it goes with didn't".to_string());
        let said = say(shared, key, &h, channel, note, Vec::new(), None, held).await;
        went = went.and(said);
    }
    went.map_err(|e| (name, e))
}

/// A message of mine in a conversation, shown there while it goes, and as not sent if it doesn't. `held`: it
/// isn't to go now, and why.
#[allow(clippy::too_many_arguments)]
async fn say(
    shared: &Arc<Shared>,
    key: &str,
    h: &ServerHandle,
    channel: ChannelId,
    text: String,
    files: Vec<(String, Arc<Vec<u8>>)>,
    forward: Option<Onward>,
    held: Option<String>,
) -> Result<(), String> {
    let nonce = pyr_proto::b64::encode(&pyr_proto::crypto::random_bytes::<9>());
    if let Some(s) = shared.state.write().server_mut(key) {
        s.logs.entry(channel).or_default().pending.push(PendingMessage {
            nonce: nonce.clone(),
            content: text.trim().to_string(),
            reply_to: None,
            created_at: pyr_proto::now_ms(),
            failed: held.clone(),
            files: files.clone(),
            progress: (held.is_none() && !files.is_empty()).then(|| "Uploading…".to_string()),
            forward: forward.clone(),
        });
    }
    (shared.repaint)();
    if held.is_some() {
        return Ok(());
    }
    let set = |progress: Option<String>, failed: Option<String>| {
        if let Some(p) = shared.state.write().server_mut(key).and_then(|s| s.logs.get_mut(&channel)).and_then(|l| l.pending.iter_mut().find(|p| p.nonce == nonce)) {
            p.progress = progress;
            p.failed = failed;
        }
        (shared.repaint)();
    };
    let (of, cards) = forward.map(|f| (f.of, f.cards)).unzip();
    let sent = sealed::send(shared, key, h, channel, text.trim().to_string(), None, nonce.clone(), files, cards.unwrap_or_default(), of, &|p| set(p, None)).await;
    if let Err(e) = &sent {
        set(None, Some(e.clone()));
    }
    sent
}

/// What a place is called, for saying that something didn't get there.
fn name_of(shared: &Shared, key: &str, place: &Place) -> String {
    let st = shared.state.read_recursive();
    let Some(s) = st.server(key) else { return "a server that's gone".into() };
    match place {
        Place::Person(uid) => s.member_name(uid),
        Place::Channel(c) => match (s.dm(*c), s.group(*c), s.channel(*c)) {
            (Some(d), ..) => s.member_name(&d.with),
            (_, Some(g), _) => s.group_name(g, &st.my_uid),
            (.., Some(ch)) => format!("#{}", ch.name),
            _ => "a channel that's gone".into(),
        },
    }
}

/// The message for another server than its own: that one has none of this one's emoji or GIFs, so the GIFs
/// go as pictures, and an emoji as its name.
fn away_from_home(p: &Parcel) -> (String, Vec<(String, Arc<Vec<u8>>)>) {
    let (mut text, mut pictures) = (p.text.clone(), p.pictures.clone());
    for (name, id, bytes) in &p.gifs {
        text = text.replace(&server_gif_token(name, id), "").replace(&format!("<g:{name}:{id}>"), "");
        let ext = pyr_proto::control::sniff_image(bytes).and_then(|m| m.strip_prefix("image/")).unwrap_or("gif");
        pictures.push((format!("{name}.{ext}"), bytes.clone()));
    }
    (emoji_by_name(&text).trim().to_string(), pictures)
}

/// `<:campfire:id>` and `<a:campfire:id>` as `:campfire:`.
pub(crate) fn emoji_by_name(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let name = rest[1..].find('>').and_then(|end| {
            let inner = &rest[1..=end];
            let (name, id) = inner.strip_prefix("a:").or_else(|| inner.strip_prefix(':'))?.split_once(':')?;
            let plain = |s: &str, more: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c));
            ((2..=32).contains(&name.len()) && plain(name, "_") && (8..=80).contains(&id.len()) && plain(id, "_-")).then_some((name, end + 2))
        });
        match name {
            Some((name, n)) => {
                out.push_str(&format!(":{name}:"));
                rest = &rest[n..];
            }
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_servers_own_emoji_and_gifs_stay_behind() {
        assert_eq!(emoji_by_name("hi <:campfire:abcdEFGH1234> and <a:dance_2:xyz-12345678>!"), "hi :campfire: and :dance_2:!");
        for same in ["", "a < b > c", "<:x:short>", "<b>bold</b>", "1 <2", "<", "<:nope", "caf\u{e9} <\u{1F525}>", "<g:party cat:abcd1234>"] {
            assert_eq!(emoji_by_name(same), same);
        }
        let gif = Arc::new(b"GIF89a....".to_vec());
        let p = Parcel {
            from: "a".into(),
            text: format!("look {} <:campfire:abcdEFGH1234>", server_gif_token("party cat", "abcd1234")),
            pictures: vec![("dot.png".into(), Arc::new(vec![1]))],
            gifs: vec![("party cat".into(), "abcd1234".into(), gif.clone())],
            files: Vec::new(),
            cards: Vec::new(),
            of: Forwarded::default(),
        };
        let (text, pictures) = away_from_home(&p);
        assert_eq!(text, "look  :campfire:");
        assert_eq!(pictures.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["dot.png", "party cat.gif"]);
        assert_eq!(pictures[1].1, gif);
    }
}
