//! End-to-end encrypted messages, on this side (see `pyr_proto::sealed` for the design).
//!
//! Every message that comes in (as an event, or in a reply to a request) is opened here
//! before anything else sees it ([`on_frame`]), so the rest of the engine, the app and the
//! Claude connector only ever deal with what was written. What goes out is sealed here
//! ([`send`], [`edit`]). The keys live in memory only: they're kept on the server, wrapped for
//! each person who can read there (me included), and fetched again as needed.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pyr_proto::b64;
use pyr_proto::control::{Attachment, ChannelId, Event, FileKind, Lock, Message, MessageId, Request, SEALED_FEATURE, UserId};
use pyr_proto::crypto::Identity;
use pyr_proto::control::MAX_ATTACHMENTS_PER_MESSAGE;
use pyr_proto::sealed::{self, Body, Forwarded, KeyRef, KeyShare, LinkCard, MAX_KEYS_ASKED, MAX_LINK_CARDS, MAX_SEALED_CT, MAX_SHARES, MessageKey, MessageKeys, NewShare, OpenError, SealedFile};

use crate::Shared;
use crate::net;
use crate::server::ServerHandle;

/// How an encrypted picture is uploaded (the server isn't told what it is).
const SEALED_MIME: &str = "application/octet-stream";
/// Keys asked for and not given aren't asked for again for this long (someone who has them
/// gives them when they can; the server keeps the asking).
const ASK_AGAIN: Duration = Duration::from_secs(20);
/// What's said where something wasn't answered because there's no line to the server.
pub(crate) const DROPPED: &str = "The connection to the server dropped.";
/// A key given to someone isn't given again for this long, however often they ask.
const GIVE_AGAIN: Duration = Duration::from_secs(60);

/// (0.16.25) A link's card on its way out: what it says, and its picture (a PNG or JPEG no bigger than
/// a card shows it).
#[derive(Clone, Debug, Default)]
pub struct NewCard {
    pub card: LinkCard,
    pub picture: Option<Arc<Vec<u8>>>,
}

/// Makes the cards of a message's links. It may wait a moment for the pages they're read from, on a
/// thread of its own; the message goes once it's done.
pub type Cards = Box<dyn FnOnce() -> Vec<NewCard> + Send>;

/// The key I write with in one conversation, and who I've given it to.
struct Outbound {
    key_ref: KeyRef,
    key: [u8; 32],
    given: HashSet<UserId>,
}

/// What this Pyr knows of end-to-end encryption (in memory only).
pub struct Book {
    mine: MessageKeys,
    me: UserId,
    /// Conversation keys I was given or made: (server, conversation, key) → what it might be
    /// (more than one when someone gave a wrong one too; the one that opened a message first).
    keys: HashMap<(String, ChannelId, KeyRef), Vec<[u8; 32]>>,
    /// Encrypted pictures' keys, by file id (and files' in direct messages, by their first
    /// part's).
    files: HashMap<String, [u8; 32]>,
    /// Files sent in direct messages: their parts' ids, in order, by the first's.
    docs: HashMap<String, Vec<String>>,
    outbound: HashMap<(String, ChannelId), Outbound>,
    /// Who can read each conversation, with their message keys (checked): forgotten whenever
    /// who's where might have changed.
    readers: HashMap<(String, ChannelId), Vec<(UserId, [u8; 32])>>,
    asked: HashMap<(String, ChannelId, KeyRef), Instant>,
    given: HashMap<(String, ChannelId, UserId, KeyRef), Instant>,
}

impl Book {
    pub fn new(identity: &Identity) -> Book {
        Book {
            mine: MessageKeys::derive(identity),
            me: identity.user_id(),
            keys: HashMap::new(),
            files: HashMap::new(),
            docs: HashMap::new(),
            outbound: HashMap::new(),
            readers: HashMap::new(),
            asked: HashMap::new(),
            given: HashMap::new(),
        }
    }

    fn add_key(&mut self, server: &str, channel: ChannelId, key_ref: &KeyRef, key: [u8; 32]) {
        let v = self.keys.entry((server.to_string(), channel, key_ref.clone())).or_default();
        if !v.contains(&key) {
            v.push(key);
        }
    }

    fn key(&self, server: &str, channel: ChannelId, key_ref: &KeyRef) -> Option<[u8; 32]> {
        self.keys.get(&(server.to_string(), channel, key_ref.clone())).and_then(|v| v.first().copied())
    }

    fn take_shares(&mut self, server: &str, channel: ChannelId, shares: &[KeyShare]) {
        for s in shares {
            if let Some(k) = self.mine.unwrap(&self.me, channel, s) {
                self.add_key(server, channel, &s.key, k);
            }
        }
    }

    /// The key an encrypted picture opens with.
    pub fn file_key(&self, id: &str) -> Option<[u8; 32]> {
        self.files.get(id).copied()
    }

    /// A file sent in a direct message: its key and its parts' ids, in order.
    pub fn doc(&self, id: &str) -> Option<([u8; 32], Vec<String>)> {
        Some((self.files.get(id).copied()?, self.docs.get(id)?.clone()))
    }

    /// One of mine, sent: so it can be saved here too without asking anyone.
    pub(crate) fn add_doc(&mut self, key: [u8; 32], parts: Vec<String>) {
        if let Some(first) = parts.first().cloned() {
            self.files.insert(first.clone(), key);
            self.docs.insert(first, parts);
        }
    }

    fn forget_readers(&mut self, server: &str) {
        self.readers.retain(|(s, _), _| s != server);
    }
}

/// Opens one message in place: its text and pictures, and whether it could be (`Lock`).
/// The key it needs, when this Pyr doesn't have it.
fn open_message(book: &mut Book, server: &str, m: &mut Message) -> Option<KeyRef> {
    m.links.clear();
    m.forward = None;
    let Some(s) = m.sealed.clone() else {
        m.lock = Lock::Plain;
        return None;
    };
    let candidates = book.keys.get(&(server.to_string(), m.channel_id, s.key.clone())).cloned().unwrap_or_default();
    if candidates.is_empty() {
        m.lock = Lock::Waiting;
        m.content.clear();
        // The server's pictures wait with it (they're still ciphertext): once the key comes,
        // they're the ones it opens with. (Clearing them lost a message's pictures for good.)
        let held = std::mem::take(&mut m.attachments);
        if !held.is_empty() {
            m.held = held;
        }
        return Some(s.key);
    }
    let mut result = Err(OpenError::Forged);
    for (i, k) in candidates.iter().enumerate() {
        result = sealed::open(m.channel_id, &m.author, k, &s);
        if result.is_ok() {
            if i > 0 {
                // The right one: first from now on.
                if let Some(v) = book.keys.get_mut(&(server.to_string(), m.channel_id, s.key.clone())) {
                    v.swap(0, i);
                }
            }
            break;
        }
    }
    let mut from_server = std::mem::take(&mut m.attachments);
    if from_server.is_empty() {
        from_server = std::mem::take(&mut m.held);
    }
    m.held.clear();
    match result {
        Ok(body) => {
            m.content = body.text;
            m.forward = body.forward;
            // Its links' cards. A picture of one is among the message's on the server, or there's none.
            m.links = body
                .links
                .into_iter()
                .map(|mut c| {
                    c.picture = c.picture.filter(|p| from_server.iter().any(|a| a.id == p.id)).filter(|p| match b64::decode_array::<32>(&p.key) {
                        Some(key) => {
                            book.files.insert(p.id.clone(), key);
                            true
                        }
                        None => false,
                    });
                    c
                })
                .filter(LinkCard::shows)
                .collect();
            let sent_with = body.files.len();
            m.attachments = body
                .files
                .into_iter()
                // Only what was sent with it here (the server links pictures to messages).
                .filter_map(|f| {
                    let side = |v: u32| if v <= pyr_proto::control::MAX_IMAGE_SIDE { v } else { 0 };
                    if !f.parts.is_empty() {
                        // A file (in a direct message): there while the server has all its
                        // parts, and expired (it keeps them 7 days) once it doesn't.
                        let key = b64::decode_array::<32>(&f.key)?;
                        if f.parts.len() > pyr_proto::control::MAX_DM_FILE_PARTS || f.parts.len() as u64 != sealed::part_count(f.size) {
                            return None;
                        }
                        let first = f.parts[0].clone();
                        let expired = !f.parts.iter().all(|p| from_server.iter().any(|a| &a.id == p));
                        book.files.insert(first.clone(), key);
                        book.docs.insert(first.clone(), f.parts.clone());
                        let parts = f.parts.len() as u32;
                        // (A film's size, from 0.16.25 on: see `dmfiles::film_size`.)
                        return Some(Attachment { id: first, name: f.name, mime: f.mime, size: f.size, width: side(f.width), height: side(f.height), parts, expired });
                    }
                    let on_server = from_server.iter().find(|a| a.id == f.id)?;
                    if f.key.is_empty() {
                        // A picture sent before messages were encrypted (kept by an edit).
                        return Some(on_server.clone());
                    }
                    let key = b64::decode_array::<32>(&f.key)?;
                    book.files.insert(f.id.clone(), key);
                    Some(Attachment { id: f.id, name: f.name, mime: f.mime, size: f.size, width: side(f.width), height: side(f.height), parts: 0, expired: false })
                })
                .collect();
            m.lost = sent_with.saturating_sub(m.attachments.len()) as u32;
            if m.lost > 0 {
                tracing::warn!(message = m.id, sent_with, on_server = from_server.len(), shown = m.attachments.len(), "a message's pictures aren't all on the server");
            }
            m.lock = Lock::Open;
        }
        Err(e) => {
            m.content.clear();
            // (Kept for a key that does open it, as for one that's still to come.)
            m.held = from_server;
            m.lock = if e == OpenError::Forged { Lock::Forged } else { Lock::Damaged };
        }
    }
    None
}

/// Opens what a frame from the server carries, and takes the keys it brings; the keys still
/// missing (conversation, key). Also notes when who can read where might have changed.
pub(crate) fn on_frame(shared: &Shared, server: &str, ev: &mut Event) -> Vec<(ChannelId, KeyRef)> {
    let mut missing = Vec::new();
    // (Before the book's lock: the state's is always taken first.)
    let roles_changed = match ev {
        Event::MemberUpserted { member } => {
            let st = shared.state.read_recursive();
            !st.server(server).and_then(|s| s.members.get(&member.user_id)).is_some_and(|m| m.role == member.role && m.roles == member.roles)
        }
        _ => false,
    };
    let mut book = shared.sealed.lock();
    match ev {
        Event::MessageCreated { message, .. } | Event::MessageUpdated { message } => {
            if let Some(k) = open_message(&mut book, server, message) {
                missing.push((message.channel_id, k));
            }
        }
        Event::History { messages, .. } => {
            for m in messages.iter_mut() {
                if let Some(k) = open_message(&mut book, server, m) {
                    missing.push((m.channel_id, k));
                }
            }
        }
        Event::KeyShares { channel_id, shares } => book.take_shares(server, *channel_id, shares),
        // (Coming and going doesn't change who reads where; joining and roles do.)
        Event::MemberUpserted { .. } if roles_changed => book.forget_readers(server),
        Event::MemberRemoved { .. }
        | Event::ChannelUpserted { .. }
        | Event::ChannelDeleted { .. }
        | Event::RoleDeleted { .. }
        | Event::GroupUpserted { .. }
        | Event::GroupRemoved { .. }
        | Event::DmOpened { .. } => book.forget_readers(server),
        _ => {}
    }
    missing.sort();
    missing.dedup();
    missing
}

/// A new connection to a server: publish my message key there (if it encrypts), and find out
/// again who reads where.
pub(crate) fn start(shared: &Shared, server: &str) {
    let on = shared.state.read_recursive().server(server).is_some_and(|s| s.has(SEALED_FEATURE));
    let key = {
        let mut book = shared.sealed.lock();
        book.forget_readers(server);
        book.mine.publication(&shared.identity)
    };
    if on {
        if let Some(h) = shared.servers.lock().get(server).cloned() {
            h.notify(Request::PublishMessageKey { key });
        }
    }
}

/// Opens again what's waiting in a conversation (after keys came).
pub(crate) fn reopen(shared: &Shared, server: &str, channel: ChannelId) {
    {
        let mut st = shared.state.write();
        let mut book = shared.sealed.lock();
        if let Some(log) = st.server_mut(server).and_then(|s| s.logs.get_mut(&channel)) {
            for m in log.messages.iter_mut().filter(|m| m.sealed.is_some() && m.lock != Lock::Open) {
                open_message(&mut book, server, m);
            }
        }
    }
    crate::judge::opened(shared, server, channel, None);
    (shared.repaint)();
}

async fn ask(h: &ServerHandle, req: Request) -> Result<Event, String> {
    match h.request(req).await {
        Ok(Event::Error { message, .. }) => Err(message),
        Ok(ev) => Ok(ev),
        Err(_) => Err(DROPPED.into()),
    }
}

/// Asks the server for keys I don't have (it asks whoever has them, if nobody's given them to
/// me yet), then opens what was waiting for them.
pub(crate) async fn fetch_keys(shared: &Arc<Shared>, server: &str, h: &ServerHandle, channel: ChannelId, refs: Vec<KeyRef>) {
    let refs: Vec<KeyRef> = {
        let mut book = shared.sealed.lock();
        let now = Instant::now();
        book.asked.retain(|_, t| now.duration_since(*t) < ASK_AGAIN);
        let mut out = Vec::new();
        for r in refs {
            let id = (server.to_string(), channel, r.clone());
            if book.key(server, channel, &r).is_none() && !book.asked.contains_key(&id) {
                book.asked.insert(id, now);
                out.push(r);
            }
        }
        out
    };
    if refs.is_empty() {
        return;
    }
    for chunk in refs.chunks(MAX_KEYS_ASKED) {
        // (The reply's keys are taken as it comes in: see `on_frame`.)
        let _ = ask(h, Request::GetKeys { channel_id: channel, keys: chunk.to_vec() }).await;
    }
    reopen(shared, server, channel);
}

/// Whether, as far as this Pyr can tell, `uid` can read a conversation. Direct messages and
/// groups: exactly their people. Channels: everyone here, or for a private one, who its
/// roles let in (someone this Pyr hasn't heard of yet in a very big server: as the server says).
fn may_read(shared: &Shared, server: &str, channel: ChannelId, uid: &str) -> bool {
    let me = shared.identity.user_id();
    let st = shared.state.read_recursive();
    let Some(s) = st.server(server) else { return false };
    if let Some(d) = s.dm(channel) {
        return uid == me || d.with == uid;
    }
    if let Some(g) = s.group(channel) {
        return g.members.iter().any(|m| m == uid);
    }
    match s.channel(channel) {
        None => false,
        Some(ch) if !ch.private => true,
        Some(ch) => s.members.get(uid).is_none_or(|m| ch.visible_to(m.role.is_admin(), &m.roles)),
    }
}

/// Someone asked for keys I have: given, if they can read there.
pub(crate) async fn give(shared: Arc<Shared>, server: String, channel: ChannelId, by: MessageKey, refs: Vec<KeyRef>) {
    let Some(their_pub) = by.verified() else { return };
    if !may_read(&shared, &server, channel, &by.user) {
        return;
    }
    let Some(h) = shared.servers.lock().get(&server).cloned() else { return };
    let unknown: Vec<KeyRef> = {
        let book = shared.sealed.lock();
        refs.iter().filter(|r| book.key(&server, channel, r).is_none()).cloned().collect()
    };
    if !unknown.is_empty() {
        fetch_keys(&shared, &server, &h, channel, unknown).await;
    }
    let shares: Vec<NewShare> = {
        let mut book = shared.sealed.lock();
        let now = Instant::now();
        book.given.retain(|_, t| now.duration_since(*t) < GIVE_AGAIN);
        let mut out = Vec::new();
        for r in &refs {
            let id = (server.clone(), channel, by.user.clone(), r.clone());
            let Some(k) = book.key(&server, channel, r) else { continue };
            if book.given.contains_key(&id) {
                continue;
            }
            if let Some(s) = book.mine.wrap(&book.me, &by.user, &their_pub, channel, r, &k) {
                book.given.insert(id, now);
                out.push(s);
            }
        }
        out
    };
    for chunk in shares.chunks(MAX_SHARES) {
        if let Err(e) = ask(&h, Request::ShareKeys { channel_id: channel, shares: chunk.to_vec() }).await {
            tracing::debug!("couldn't give keys: {e}");
        }
    }
}

/// Who can read a conversation, with their message keys (checked), me among them.
async fn readers(shared: &Shared, server: &str, h: &ServerHandle, channel: ChannelId) -> Result<Vec<(UserId, [u8; 32])>, String> {
    if let Some(r) = shared.sealed.lock().readers.get(&(server.to_string(), channel)) {
        return Ok(r.clone());
    }
    let mut out = Vec::new();
    let mut after: Option<UserId> = None;
    loop {
        let Event::Readers { readers, keyless, more, .. } = ask(h, Request::ChannelReaders { channel_id: channel, after: after.clone() }).await? else {
            return Err("The server answered something else.".into());
        };
        let last = readers.iter().map(|r| &r.user).chain(keyless.iter()).max().cloned();
        for r in readers {
            if let Some(k) = r.verified() {
                out.push((r.user, k));
            }
        }
        if !more || last.is_none() {
            break;
        }
        after = last;
    }
    out.retain(|(u, _)| may_read(shared, server, channel, u));
    let mut book = shared.sealed.lock();
    if !out.iter().any(|(u, _)| *u == book.me) {
        out.push((book.me.clone(), book.mine.public()));
    }
    book.readers.insert((server.to_string(), channel), out.clone());
    Ok(out)
}

/// The key I write with in a conversation, given to everyone who can read there now: a new
/// one if anyone it was given to can't anymore.
async fn outbound(shared: &Shared, server: &str, h: &ServerHandle, channel: ChannelId) -> Result<(KeyRef, [u8; 32]), String> {
    let readers = readers(shared, server, h, channel).await?;
    let now: HashSet<UserId> = readers.iter().map(|(u, _)| u.clone()).collect();
    let (key_ref, key, shares) = {
        let book = shared.sealed.lock();
        let (key_ref, key, given) = match book.outbound.get(&(server.to_string(), channel)) {
            Some(o) if o.given.is_subset(&now) => (o.key_ref.clone(), o.key, o.given.clone()),
            _ => (KeyRef { owner: book.me.clone(), id: sealed::new_key_id() }, pyr_proto::crypto::random_bytes::<32>(), HashSet::new()),
        };
        let shares: Vec<NewShare> =
            readers.iter().filter(|(u, _)| !given.contains(u)).filter_map(|(u, k)| book.mine.wrap(&book.me, u, k, channel, &key_ref, &key)).collect();
        (key_ref, key, shares)
    };
    for chunk in shares.chunks(MAX_SHARES) {
        ask(h, Request::ShareKeys { channel_id: channel, shares: chunk.to_vec() }).await?;
    }
    let mut book = shared.sealed.lock();
    book.add_key(server, channel, &key_ref, key);
    let o = book.outbound.entry((server.to_string(), channel)).or_insert_with(|| Outbound { key_ref: key_ref.clone(), key, given: HashSet::new() });
    if o.key_ref != key_ref {
        *o = Outbound { key_ref: key_ref.clone(), key, given: HashSet::new() };
    }
    o.given.extend(shares.into_iter().map(|s| s.to));
    Ok((key_ref, key))
}

/// Whether a server encrypts messages.
pub fn on_for(shared: &Shared, server: &str) -> bool {
    shared.state.read_recursive().server(server).is_some_and(|s| s.has(SEALED_FEATURE))
}

/// `body` with as many of `cards` as it has room for (the last left out first: the words and the
/// pictures sent come before them). A picture of theirs isn't up yet, so room is kept for its name; one
/// that's nothing but its picture has only that to come.
fn with_cards<'a>(body: &mut Body, cards: impl Iterator<Item = &'a NewCard>) {
    const PICTURE: usize = 500;
    let cards = cards.filter_map(|n| n.card.clone().trimmed().filter(|c| c.shows() || n.picture.is_some()));
    body.links.extend(cards.take(MAX_LINK_CARDS.saturating_sub(body.links.len())));
    while !body.links.is_empty() && sealed::sealed_len(body) + PICTURE * body.links.len() > MAX_SEALED_CT {
        body.links.pop();
    }
}

/// Sends a message (with pictures: file name, bytes, and its links' `cards`), encrypted where the
/// server encrypts. `forward`: it's one from somewhere else. `progress` hears "Uploading 1 of 2…" and
/// such.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn send(
    shared: &Arc<Shared>,
    server: &str,
    h: &ServerHandle,
    channel: ChannelId,
    text: String,
    reply_to: Option<MessageId>,
    nonce: String,
    files: Vec<(String, Arc<Vec<u8>>)>,
    cards: Vec<NewCard>,
    forward: Option<Forwarded>,
    progress: &(dyn Fn(Option<String>) + Send + Sync),
) -> Result<(), String> {
    let on = on_for(shared, server);
    // Pictures only. (The server can't look inside an encrypted one, so it's checked here, the
    // way the server checks one that isn't; the app checks before it gets this far.)
    if files.iter().any(|(_, bytes)| pyr_proto::control::sniff_image(bytes).is_none()) {
        return Err("Only PNG, JPEG, GIF and WebP images can be sent.".into());
    }
    let conn = if files.is_empty() { None } else { Some(h.connection().ok_or("not connected")?) };
    let key = if on { Some(outbound(shared, server, h, channel).await?) } else { None };
    let mut ids = Vec::new();
    let mut body = Body { text: text.clone(), forward, ..Default::default() };
    for (i, (name, bytes)) in files.iter().enumerate() {
        progress(Some(format!("Uploading {} of {}…", i + 1, files.len())));
        let conn = conn.as_ref().expect("connected for files");
        let mime = pyr_proto::control::sniff_image(bytes).unwrap_or(SEALED_MIME);
        let id = if on {
            let (fkey, ct) = sealed::seal_file(bytes);
            let id = net::file_put(conn, FileKind::Sealed, "", SEALED_MIME, &ct).await.map_err(|e| format!("Couldn't upload {name}: {e:#}"))?;
            shared.sealed.lock().files.insert(id.clone(), fkey);
            let (width, height) = pyr_proto::control::image_size(bytes).unwrap_or((0, 0));
            body.files.push(SealedFile { id: id.clone(), name: name.clone(), mime: mime.to_string(), size: bytes.len() as u64, width, height, key: b64::encode(&fkey), parts: Vec::new() });
            id
        } else {
            net::file_put(conn, FileKind::Attachment, name, mime, bytes).await.map_err(|e| format!("Couldn't upload {name}: {e:#}"))?
        };
        // We have the bytes already: no need to download our own upload.
        shared.files.lock().insert(id.clone(), bytes.clone());
        ids.push(id);
    }
    if on {
        with_cards(&mut body, cards.iter());
        for c in &mut body.links {
            // (A card whose picture there's no room for, or that doesn't go up, does without.)
            let Some(bytes) = cards.iter().find(|n| n.card.url == c.url).and_then(|n| n.picture.clone()) else { continue };
            let (Some(mime), Some((width, height))) = (pyr_proto::control::sniff_image(&bytes), pyr_proto::control::image_size(&bytes)) else { continue };
            let Some(conn) = h.connection().filter(|_| ids.len() < MAX_ATTACHMENTS_PER_MESSAGE) else { continue };
            let (fkey, ct) = sealed::seal_file(&bytes);
            match net::file_put(&conn, FileKind::Sealed, "", SEALED_MIME, &ct).await {
                Ok(id) => {
                    shared.sealed.lock().files.insert(id.clone(), fkey);
                    c.picture = Some(SealedFile { id: id.clone(), name: String::new(), mime: mime.to_string(), size: bytes.len() as u64, width, height, key: b64::encode(&fkey), parts: Vec::new() });
                    shared.files.lock().insert(id.clone(), bytes);
                    ids.push(id);
                }
                Err(e) => tracing::warn!("a link's picture didn't go up: {e:#}"),
            }
        }
        body.links.retain(LinkCard::shows);
    }
    progress(None);
    let req = match key {
        Some((key_ref, key)) => {
            let s = sealed::seal(&shared.identity, channel, &key_ref, &key, &body);
            Request::SendMessage { channel_id: channel, content: String::new(), reply_to, nonce, attachments: ids, sealed: Some(s) }
        }
        None => Request::SendMessage { channel_id: channel, content: text, reply_to, nonce, attachments: ids, sealed: None },
    };
    ask(h, req).await.map(|_| ())
}

/// Sends a file whose parts are on the server already (see `dmfiles`), in a direct message or
/// group: the message says what it is and lists its parts, which go as its attachments. `forward`: it's one
/// from somewhere else.
pub(crate) async fn send_file(shared: &Arc<Shared>, server: &str, h: &ServerHandle, channel: ChannelId, file: SealedFile, forward: Option<Forwarded>, nonce: String) -> Result<(), String> {
    if !on_for(shared, server) {
        return Err("This server doesn't encrypt messages, so files can't be sent on it.".into());
    }
    let (key_ref, key) = outbound(shared, server, h, channel).await?;
    let ids = file.parts.clone();
    let body = Body { files: vec![file], forward, ..Default::default() };
    let s = sealed::seal(&shared.identity, channel, &key_ref, &key, &body);
    ask(h, Request::SendMessage { channel_id: channel, content: String::new(), reply_to: None, nonce, attachments: ids, sealed: Some(s) }).await.map(|_| ())
}

/// Changes a message of mine, encrypted where the server encrypts. Its pictures stay, and the cards of
/// the links still in it. One that's new has a card from `cards`, without its picture: nothing is
/// attached to a message that's there.
pub(crate) async fn edit(shared: &Arc<Shared>, server: &str, h: &ServerHandle, message_id: MessageId, text: String, cards: Vec<NewCard>) -> Result<(), String> {
    if !on_for(shared, server) {
        return ask(h, Request::EditMessage { message_id, content: text, sealed: None }).await.map(|_| ());
    }
    let found = {
        let st = shared.state.read_recursive();
        st.server(server).and_then(|s| s.logs.values().find_map(|l| l.find(message_id).cloned()))
    };
    let Some(m) = found else { return Err("That message isn't loaded here.".into()) };
    if m.sealed.is_some() && m.lock != Lock::Open {
        return Err("That message hasn't been opened here, so it can't be changed.".into());
    }
    let (key_ref, key) = outbound(shared, server, h, m.channel_id).await?;
    let files = {
        let book = shared.sealed.lock();
        m.attachments
            .iter()
            .map(|a| SealedFile {
                id: a.id.clone(),
                name: a.name.clone(),
                mime: a.mime.clone(),
                size: a.size,
                width: a.width,
                height: a.height,
                // (Empty: a picture from before messages were encrypted.)
                key: book.file_key(&a.id).map(|k| b64::encode(&k)).unwrap_or_default(),
                parts: if a.parts > 0 { book.docs.get(&a.id).cloned().unwrap_or_default() } else { Vec::new() },
            })
            .collect()
    };
    let mut links = m.links.clone();
    links.retain(|c| text.contains(&c.url));
    let new: Vec<NewCard> = cards.into_iter().filter(|n| !links.iter().any(|l| l.url == n.card.url)).map(|n| NewCard { card: LinkCard { wide: false, ..n.card }, picture: None }).collect();
    let mut body = Body { text, files, links, forward: m.forward.clone() };
    with_cards(&mut body, new.iter());
    let s = sealed::seal(&shared.identity, m.channel_id, &key_ref, &key, &body);
    ask(h, Request::EditMessage { message_id, content: String::new(), sealed: Some(s) }).await.map(|_| ())
}

/// A page of history with everything opened that can be (waiting for keys first, for up to
/// `wait`): for the Claude connector, which reads without a window, and for what came while there was no line to the server (what's `after` a message, that is).
pub(crate) async fn history(
    shared: &Arc<Shared>,
    server: &str,
    h: &ServerHandle,
    channel: ChannelId,
    (before, after): (Option<MessageId>, MessageId),
    limit: u32,
    wait: Duration,
) -> Result<(Vec<Message>, bool), String> {
    let Event::History { mut messages, complete, .. } = ask(h, Request::FetchHistory { channel_id: channel, before, limit }).await? else {
        return Err("The server answered something else.".into());
    };
    messages.retain(|m| m.id > after);
    let missing: Vec<KeyRef> = messages.iter().filter(|m| m.lock == Lock::Waiting).filter_map(|m| m.sealed.as_ref().map(|s| s.key.clone())).collect();
    if !missing.is_empty() {
        // Asked for (unless that's under way already), then given as the Pyrs that have them
        // answer: until they're all here, or it's been `wait`.
        let deadline = Instant::now() + wait;
        loop {
            fetch_keys(shared, server, h, channel, missing.clone()).await;
            let all = {
                let book = shared.sealed.lock();
                missing.iter().all(|r| book.key(server, channel, r).is_some())
            };
            if all || Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        let mut book = shared.sealed.lock();
        for m in messages.iter_mut().filter(|m| m.lock == Lock::Waiting) {
            open_message(&mut book, server, m);
        }
    }
    Ok((messages, complete))
}

/// A downloaded picture, opened if it's an encrypted one, and checked to be a picture Pyr
/// can show.
pub(crate) fn open_download(shared: &Shared, id: &str, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let Some(key) = shared.sealed.lock().file_key(id) else { return Ok(bytes) };
    let plain = sealed::open_file(&key, &bytes).ok_or("That picture doesn't open: it was changed on the way.")?;
    if pyr_proto::control::sniff_image(&plain).is_none() || !pyr_proto::control::image_dimensions_ok(&plain) {
        return Err("That isn't a picture Pyr shows.".into());
    }
    Ok(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (0.16.25) The longest message there is, with ten pictures and its links' cards as long as they come,
    /// just goes. One longer on the way than it looks (characters nobody sees, six bytes each there) still
    /// goes whole, and the cards there's no room for are left out.
    #[test]
    fn cards_take_only_the_room_there_is() {
        let file = |i: u32| SealedFile { id: format!("{i:022}"), name: "\u{1F525}".repeat(100), mime: "image/jpeg".into(), size: 8 << 20, width: 8192, height: 8192, key: b64::encode(&[7; 32]), parts: Vec::new() };
        let card = |i: u32| NewCard {
            card: LinkCard {
                url: format!("https://example.com/{i}{}", "p".repeat(1900)),
                site: "\u{1F525}".repeat(60),
                title: "\u{1F525}".repeat(200),
                about: "\u{1F525}".repeat(400),
                ..Default::default()
            },
            picture: None,
        };
        let cards: Vec<NewCard> = (0..5).map(card).collect();
        for (c, fit) in [('\u{1F525}', 3), ('\u{1}', 1)] {
            let full = Body { text: c.to_string().repeat(pyr_proto::MAX_MESSAGE_CHARS), files: (0..10).map(file).collect(), ..Default::default() };
            assert!(sealed::sealed_len(&full) < MAX_SEALED_CT);
            let mut body = full.clone();
            with_cards(&mut body, cards.iter());
            assert_eq!(body.links.len(), fit);
            for l in &mut body.links {
                l.picture = Some(SealedFile { name: String::new(), ..file(99) });
            }
            assert!(sealed::sealed_len(&body) <= MAX_SEALED_CT, "with their pictures named too");
            assert_eq!((&body.text, &body.files), (&full.text, &full.files));
        }
        // With room, as many as a message has; and none of what isn't a card.
        let mut body = Body { text: "hi".into(), ..Default::default() };
        let link = |url: &str, picture: bool| NewCard { card: LinkCard { url: url.into(), ..Default::default() }, picture: picture.then(|| Arc::new(vec![1])) };
        let odd = [link("", true), link("https://example.com/nothing", false), link("https://example.com/a.png", true)];
        with_cards(&mut body, odd.iter().chain(&cards));
        assert_eq!(body.links.len(), MAX_LINK_CARDS);
        assert_eq!(body.links[0].url, "https://example.com/a.png", "one that's all picture, still to come");
        assert!(body.links[1].url.starts_with("https://example.com/0"));
    }

    /// A message that comes before its key keeps its pictures, and shows them once the key
    /// comes (0.13.4: they were lost, and the message showed no picture for good).
    #[test]
    fn a_picture_that_comes_before_its_key_shows_when_it_comes() {
        let alice = Identity::generate();
        let me = Identity::generate();
        let channel: ChannelId = 7;
        let key_ref = KeyRef { owner: alice.user_id(), id: sealed::new_key_id() };
        let secret = [9u8; 32];
        let file = SealedFile { id: "f1".into(), name: "dot.png".into(), mime: "image/png".into(), size: 70, width: 1, height: 1, key: b64::encode(&[3u8; 32]), parts: Vec::new() };
        let body = Body { text: "look".into(), files: vec![file], ..Default::default() };
        let on_server = Attachment { id: "f1".into(), name: String::new(), mime: SEALED_MIME.into(), size: 86, width: 0, height: 0, parts: 0, expired: false };
        let mut m = Message {
            id: 1,
            channel_id: channel,
            author: alice.user_id(),
            content: String::new(),
            created_at: 0,
            edited_at: None,
            reply_to: None,
            reactions: Vec::new(),
            attachments: vec![on_server],
            sealed: Some(sealed::seal(&alice, channel, &key_ref, &secret, &body)),
            lock: Lock::Plain,
            held: Vec::new(),
            lost: 0,
            links: Vec::new(),
            forward: None,
        };
        let mut book = Book::new(&me);
        // No key yet: waiting, nothing shown.
        assert_eq!(open_message(&mut book, "srv", &mut m), Some(key_ref.clone()));
        assert_eq!((m.lock, m.attachments.len()), (Lock::Waiting, 0));
        // Opened again before it comes (another frame, a reopen): still waiting, still kept.
        open_message(&mut book, "srv", &mut m);
        assert_eq!(m.lock, Lock::Waiting);
        // The key comes: the text and the picture.
        book.add_key("srv", channel, &key_ref, secret);
        assert_eq!(open_message(&mut book, "srv", &mut m), None);
        assert_eq!((m.lock, m.content.as_str(), m.attachments.len(), m.lost), (Lock::Open, "look", 1, 0));
        assert_eq!((m.attachments[0].name.as_str(), m.attachments[0].mime.as_str()), ("dot.png", "image/png"));
        assert!(book.file_key("f1").is_some(), "and the picture's key, to open it with");
        assert!(m.held.is_empty());
    }

    /// A picture the server doesn't have (it was sent with the message, but isn't there) is
    /// counted, so the message can say so.
    #[test]
    fn a_picture_the_server_lacks_is_counted() {
        let alice = Identity::generate();
        let channel: ChannelId = 7;
        let key_ref = KeyRef { owner: alice.user_id(), id: sealed::new_key_id() };
        let secret = [5u8; 32];
        let file = SealedFile { id: "f2".into(), name: "a.png".into(), mime: "image/png".into(), size: 70, width: 1, height: 1, key: b64::encode(&[4u8; 32]), parts: Vec::new() };
        let body = Body { files: vec![file], ..Default::default() };
        let mut m = Message {
            id: 2,
            channel_id: channel,
            author: alice.user_id(),
            content: String::new(),
            created_at: 0,
            edited_at: None,
            reply_to: None,
            reactions: Vec::new(),
            attachments: Vec::new(),
            sealed: Some(sealed::seal(&alice, channel, &key_ref, &secret, &body)),
            lock: Lock::Plain,
            held: Vec::new(),
            lost: 0,
            links: Vec::new(),
            forward: None,
        };
        let mut book = Book::new(&alice);
        book.add_key("srv", channel, &key_ref, secret);
        open_message(&mut book, "srv", &mut m);
        assert_eq!((m.lock, m.attachments.len(), m.lost), (Lock::Open, 0, 1));
    }
}
