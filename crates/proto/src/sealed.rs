//! End-to-end encrypted messages (0.9): what's written in channels, direct messages and
//! groups, and the pictures sent with it, are encrypted by the sender's Pyr and opened only by
//! the Pyrs of the people who can read there. The server keeps and passes on ciphertext.
//!
//! ## Keys
//! * **Message key.** Every identity has a long-term X25519 key derived from its identity seed
//!   ([`MessageKeys::derive`]; the same on every PC that has the identity), published signed by
//!   the identity ([`MessageKey`]), so the server can't swap it for one of its own.
//! * **Conversation keys.** Each sender encrypts with a random 32-byte key of their own per
//!   conversation ([`KeyRef`]: whose, and a random id), made fresh each time their Pyr starts
//!   and whenever anyone stops being able to read there (left, removed, lost a role). It's
//!   given to everyone who can read there, themselves included (their other PCs), wrapped for
//!   each with X25519 between the giver's and the receiver's message keys ([`KeyShare`]): only
//!   those two can open it, and the receiver knows who gave it.
//! * **History.** Someone who joins later asks for the keys of what they scroll back to; the
//!   Pyr of anyone who has one and agrees they can read there wraps it for them.
//!
//! ## Messages
//! A message is a [`Body`] (its text, for each picture its name, size and own key, and the cards
//! of the pages it links to), encrypted with ChaCha20-Poly1305 under the sender's conversation key, and signed by the
//! sender's identity together with where it was sent and a commitment to the key ([`Sealed`]).
//! So the server can't read it, change it, put it in another conversation, or pass off another
//! key as the one it was written with. Pictures are encrypted with their own random key before
//! they're uploaded.
//!
//! ## What the server still sees
//! Who wrote when and where, which message a reply answers, reactions, how big messages and
//! pictures are, and who can read where (it decides that, as before: whoever the server lets
//! read a conversation gets its keys).

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey as XPublicKey, StaticSecret};

use crate::b64;
use crate::control::{ChannelId, MessageId, UserId};
use crate::crypto::{self, Identity};

/// What an older Pyr shows for an encrypted message (the server puts it in `content`).
pub const PLACEHOLDER: &str = "🔒 This message is end-to-end encrypted. Update Pyr to read it.";
/// The most ciphertext (base64) one message may carry: 4000 characters of text at up to 4
/// bytes each, ten pictures' names and keys, and room to spare.
pub const MAX_SEALED_CT: usize = 48 * 1024;
/// The most key shares sent in one `ShareKeys`.
pub const MAX_SHARES: usize = 500;
/// The most keys asked for at once (`GetKeys`).
pub const MAX_KEYS_ASKED: usize = 100;

const KEY_LABEL: &[u8] = b"pyr-message-key-v1\0";
const SHARE_LABEL: &[u8] = b"pyr-keyshare-v1\0";
const SEALED_LABEL: &[u8] = b"pyr-sealed-v1\0";
const COMMIT_LABEL: &[u8] = b"pyr-key-commit-v1\0";
const FILE_LABEL: &[u8] = b"pyr-sealed-file-v1";
const PART_LABEL: &[u8] = b"pyr-sealed-file-part-v1";

/// How much of a file sent in a direct message goes in each part (the last one has the rest).
pub const DM_FILE_PART_BYTES: u64 = 8 << 20;

/// A sender's conversation key: whose it is (only they write with it) and its id.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeyRef {
    pub owner: UserId,
    pub id: String,
}

impl KeyRef {
    pub fn well_formed(&self) -> bool {
        crypto::is_valid_user_id(&self.owner) && valid_key_id(&self.id)
    }
}

/// A new key id: 12 random bytes.
pub fn new_key_id() -> String {
    b64::encode(&crypto::random_bytes::<12>())
}

pub fn valid_key_id(id: &str) -> bool {
    id.len() == 16 && b64::decode_array::<12>(id).is_some()
}

/// A message as the server keeps it: ciphertext, and the author's signature.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Sealed {
    pub key: KeyRef,
    pub nonce: String,
    pub ct: String,
    pub sig: String,
}

impl Sealed {
    /// Sizes and encodings (what the server checks; it can't check more).
    pub fn well_formed(&self) -> bool {
        self.key.well_formed()
            && b64::decode_array::<12>(&self.nonce).is_some()
            && b64::decode_array::<64>(&self.sig).is_some()
            && !self.ct.is_empty()
            && self.ct.len() <= MAX_SEALED_CT
            && b64::decode(&self.ct).is_ok_and(|c| c.len() > 16)
    }
}

/// Someone's message key, signed by their identity.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct MessageKey {
    pub user: UserId,
    pub key: String,
    pub sig: String,
}

fn key_statement(public: &[u8; 32]) -> Vec<u8> {
    [KEY_LABEL, public.as_slice()].concat()
}

impl MessageKey {
    /// The key, if it's well formed and `user` signed it.
    pub fn verified(&self) -> Option<[u8; 32]> {
        let key = b64::decode_array::<32>(&self.key)?;
        let sig = b64::decode_array::<64>(&self.sig)?;
        crypto::verify(&self.user, &key_statement(&key), &sig).then_some(key)
    }
}

/// A conversation key given to someone (`ShareKeys`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NewShare {
    pub key: KeyRef,
    pub to: UserId,
    pub nonce: String,
    pub ct: String,
}

impl NewShare {
    pub fn well_formed(&self) -> bool {
        self.key.well_formed()
            && crypto::is_valid_user_id(&self.to)
            && b64::decode_array::<12>(&self.nonce).is_some()
            && b64::decode(&self.ct).is_ok_and(|c| c.len() == 32 + 16)
    }
}

/// A conversation key given to me, by `from`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct KeyShare {
    pub key: KeyRef,
    pub from: MessageKey,
    pub nonce: String,
    pub ct: String,
}

/// What's inside a message.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Body {
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<SealedFile>,
    /// (0.16.25) The cards of the pages it links to. An older Pyr shows the links alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "cards_leniently")]
    pub links: Vec<LinkCard>,
    /// (0.16.26) It's a message from somewhere else, forwarded here. An older Pyr shows it as one of the
    /// forwarder's own.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "forward_leniently")]
    pub forward: Option<Forwarded>,
}

/// (0.16.26) What a forwarded message says of the one it's of: when that was written, and where it is, if
/// that's a channel of the server this one is on (whoever can read there can go to it). Who wrote it isn't
/// said, as Discord doesn't: it's the forwarder who sends it, and only they are vouched for.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Forwarded {
    /// Unix ms.
    pub at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<ChannelId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<MessageId>,
}

/// One this Pyr can't make out (a newer Pyr's, say) is a message like any other.
fn forward_leniently<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Forwarded>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).ok())
}

/// (0.16.25) What shows under a message for a page it links to: what the page says of itself, read
/// there by its author's Pyr and sent inside the message. So reading a message asks nothing of the
/// pages in it, and whoever posts a link can't tell from their site who saw it, or where from.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct LinkCard {
    /// The link, as it's written in the message.
    pub url: String,
    /// What the site calls itself.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub site: String,
    /// Empty: the link is to a picture itself, which is all its card is.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// The page's own color (0xRRGGBB).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    /// There's something to watch there.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub video: bool,
    /// Its picture goes wide under the words, not small beside them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wide: bool,
    /// Its picture: one of the message's attachments, sealed as they all are, and named only here
    /// (an older Pyr would show one in `files` as a picture that was sent).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<SealedFile>,
}

/// The most links of one message that have a card.
pub const MAX_LINK_CARDS: usize = 3;
/// The longest link that has one.
pub const MAX_CARD_LINK: usize = 2000;

impl LinkCard {
    /// One as it may be shown, whoever wrote it: a link to a page on the web, each of its words on
    /// one line and no longer than a card has room for. None: it's no such link, or (`shows`) there's
    /// nothing to show.
    pub fn tidied(self) -> Option<LinkCard> {
        self.trimmed().filter(LinkCard::shows)
    }

    /// Whether there's anything on it.
    pub fn shows(&self) -> bool {
        !self.title.is_empty() || self.picture.is_some()
    }

    /// `tidied`, for one whose picture isn't up yet.
    pub fn trimmed(self) -> Option<LinkCard> {
        let web = ["https://", "http://"].iter().any(|p| self.url.strip_prefix(p).is_some_and(|rest| !rest.is_empty()));
        if !web || self.url.len() > MAX_CARD_LINK || self.url.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return None;
        }
        let side = 1..=crate::control::MAX_IMAGE_SIDE;
        Some(LinkCard {
            site: one_line(&self.site, 60),
            title: one_line(&self.title, 200),
            about: one_line(&self.about, 400),
            color: self.color.map(|c| c & 0xFF_FFFF),
            picture: self.picture.filter(|p| p.parts.is_empty() && side.contains(&p.width) && side.contains(&p.height)),
            ..self
        })
    }
}

/// Text from somewhere else as one line of a card holds it: nothing unseen in it or that turns the
/// writing around, an emoji made of several whole, and `max` characters at most, its last then a "…".
pub fn one_line(text: &str, max: usize) -> String {
    let line: String = text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
    let Some(line) = crate::control::clean_name_with_emoji(&line, usize::MAX) else { return String::new() };
    if line.chars().count() <= max {
        return line;
    }
    crate::control::clean_name_with_emoji(&line, max - 1).map_or(String::new(), |cut| cut.trim_end().to_string() + "…")
}

/// The cards in a message. Ones this Pyr can't make out (a newer Pyr's, say) are left out, and the
/// message still opens.
fn cards_leniently<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<LinkCard>, D::Error> {
    let serde_json::Value::Array(all) = serde_json::Value::deserialize(d)? else { return Ok(Vec::new()) };
    Ok(all.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

/// A picture sent with a message: what the server knew of it before (it now gets only
/// ciphertext), and the key it's encrypted with.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SealedFile {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub size: u64,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    pub key: String,
    /// A file sent in a direct message (`DM_FILES_FEATURE`), not a picture: the ids of its
    /// parts on the server, in order, each sealed with `key` (see [`seal_part`]). `id` is the
    /// first one's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<String>,
}

/// Why a message couldn't be opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Not signed by its author, for this conversation and key: someone changed it.
    Forged,
    /// Signed, but it doesn't decrypt or isn't a message.
    Damaged,
}

/// My message key pair.
pub struct MessageKeys {
    secret: StaticSecret,
    public: [u8; 32],
}

impl MessageKeys {
    /// From the identity (so every PC with it has the same one).
    pub fn derive(identity: &Identity) -> MessageKeys {
        let hk = Hkdf::<Sha256>::new(Some(KEY_LABEL), &identity.seed());
        let mut okm = [0u8; 32];
        hk.expand(b"x25519", &mut okm).expect("32 bytes is a valid HKDF length");
        let secret = StaticSecret::from(okm);
        let public = XPublicKey::from(&secret).to_bytes();
        MessageKeys { secret, public }
    }

    pub fn public(&self) -> [u8; 32] {
        self.public
    }

    /// What I publish (`PublishMessageKey`).
    pub fn publication(&self, identity: &Identity) -> MessageKey {
        MessageKey {
            user: identity.user_id(),
            key: b64::encode(&self.public),
            sig: b64::encode(&identity.sign(&key_statement(&self.public))),
        }
    }

    fn share_cipher(&self, their_pub: &[u8; 32], from: &str, to: &str, channel: ChannelId, key: &KeyRef) -> Option<(ChaCha20Poly1305, Vec<u8>)> {
        let shared = self.secret.diffie_hellman(&XPublicKey::from(*their_pub));
        if !shared.was_contributory() {
            return None;
        }
        let mut info = SHARE_LABEL.to_vec();
        for part in [from.as_bytes(), to.as_bytes(), &channel.to_be_bytes(), key.owner.as_bytes(), key.id.as_bytes()] {
            info.extend_from_slice(&(part.len() as u16).to_be_bytes());
            info.extend_from_slice(part);
        }
        let hk = Hkdf::<Sha256>::new(Some(SHARE_LABEL), shared.as_bytes());
        let mut okm = [0u8; 32];
        hk.expand(&info, &mut okm).ok()?;
        Some((ChaCha20Poly1305::new(Key::from_slice(&okm)), info))
    }

    /// Give conversation key `key` (`secret`) to `to` (whose message key I've checked).
    pub fn wrap(&self, me: &str, to: &str, their_pub: &[u8; 32], channel: ChannelId, key: &KeyRef, secret: &[u8; 32]) -> Option<NewShare> {
        let (cipher, aad) = self.share_cipher(their_pub, me, to, channel, key)?;
        let nonce = crypto::random_bytes::<12>();
        let ct = cipher.encrypt(Nonce::from_slice(&nonce), Payload { msg: secret, aad: &aad }).ok()?;
        Some(NewShare { key: key.clone(), to: to.to_string(), nonce: b64::encode(&nonce), ct: b64::encode(&ct) })
    }

    /// Open a conversation key given to me (`None`: not for me, or not from who it says).
    pub fn unwrap(&self, me: &str, channel: ChannelId, share: &KeyShare) -> Option<[u8; 32]> {
        let their_pub = share.from.verified()?;
        let nonce = b64::decode_array::<12>(&share.nonce)?;
        let ct = b64::decode(&share.ct).ok()?;
        let (cipher, aad) = self.share_cipher(&their_pub, &share.from.user, me, channel, &share.key)?;
        let pt = cipher.decrypt(Nonce::from_slice(&nonce), Payload { msg: &ct, aad: &aad }).ok()?;
        <[u8; 32]>::try_from(pt.as_slice()).ok()
    }
}

/// Commits to a conversation key: the author signs this, so nobody can hand out another key
/// that opens their message to something else.
fn commitment(key: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(COMMIT_LABEL);
    h.update(key);
    h.finalize().into()
}

/// What a message's encryption and signature are bound to.
fn header(channel: ChannelId, author: &str, key_ref: &KeyRef, key: &[u8; 32]) -> Vec<u8> {
    let mut h = SEALED_LABEL.to_vec();
    for part in [&channel.to_be_bytes()[..], author.as_bytes(), key_ref.owner.as_bytes(), key_ref.id.as_bytes(), &commitment(key)] {
        h.extend_from_slice(&(part.len() as u16).to_be_bytes());
        h.extend_from_slice(part);
    }
    h
}

fn signed_part(header: &[u8], nonce: &[u8; 12], ct: &[u8]) -> Vec<u8> {
    [header, nonce.as_slice(), ct].concat()
}

/// Encrypt and sign a message by `identity` in `channel`, with its own key `key_ref` (`key`).
pub fn seal(identity: &Identity, channel: ChannelId, key_ref: &KeyRef, key: &[u8; 32], body: &Body) -> Sealed {
    let author = identity.user_id();
    let header = header(channel, &author, key_ref, key);
    let nonce = crypto::random_bytes::<12>();
    let plain = serde_json::to_vec(body).expect("a body serializes");
    let ct = ChaCha20Poly1305::new(Key::from_slice(key))
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: &plain, aad: &header })
        .expect("sealing can't fail");
    let sig = identity.sign(&signed_part(&header, &nonce, &ct));
    Sealed { key: key_ref.clone(), nonce: b64::encode(&nonce), ct: b64::encode(&ct), sig: b64::encode(&sig) }
}

/// How long a message's ciphertext will be (base64), against [`MAX_SEALED_CT`].
pub fn sealed_len(body: &Body) -> usize {
    let plain = serde_json::to_vec(body).map_or(usize::MAX / 2, |b| b.len());
    (plain + 16).div_ceil(3) * 4
}

/// Open a message `author` wrote in `channel`, with the key its `Sealed::key` names.
pub fn open(channel: ChannelId, author: &str, key: &[u8; 32], s: &Sealed) -> Result<Body, OpenError> {
    // Only its author writes with a key.
    if s.key.owner != author {
        return Err(OpenError::Forged);
    }
    let nonce = b64::decode_array::<12>(&s.nonce).ok_or(OpenError::Damaged)?;
    let sig = b64::decode_array::<64>(&s.sig).ok_or(OpenError::Forged)?;
    let ct = b64::decode(&s.ct).map_err(|_| OpenError::Damaged)?;
    let header = header(channel, author, &s.key, key);
    if !crypto::verify(author, &signed_part(&header, &nonce, &ct), &sig) {
        return Err(OpenError::Forged);
    }
    let plain = ChaCha20Poly1305::new(Key::from_slice(key))
        .decrypt(Nonce::from_slice(&nonce), Payload { msg: &ct, aad: &header })
        .map_err(|_| OpenError::Damaged)?;
    let mut body: Body = serde_json::from_slice(&plain).map_err(|_| OpenError::Damaged)?;
    if body.text.chars().count() > crate::MAX_MESSAGE_CHARS || body.files.len() > crate::control::MAX_ATTACHMENTS_PER_MESSAGE {
        return Err(OpenError::Damaged);
    }
    body.text = clean_text(&body.text);
    for f in &mut body.files {
        f.name = f.name.chars().filter(|c| !c.is_control() && !matches!(c, '/' | '\\')).take(100).collect();
        if f.name.trim().is_empty() {
            f.name = "image".into();
        }
    }
    body.links = std::mem::take(&mut body.links).into_iter().filter_map(LinkCard::tidied).take(MAX_LINK_CARDS).collect();
    Ok(body)
}

/// Text as a message may hold it: trimmed, without control characters (but newlines and
/// tabs). What the server did to text before it couldn't read it.
pub fn clean_text(raw: &str) -> String {
    raw.trim().chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t').collect()
}

/// Encrypt a picture with its own new key: (key, ciphertext).
pub fn seal_file(bytes: &[u8]) -> ([u8; 32], Vec<u8>) {
    let key = crypto::random_bytes::<32>();
    // (A key used once, so a fixed nonce.)
    let ct = ChaCha20Poly1305::new(Key::from_slice(&key))
        .encrypt(Nonce::from_slice(&[0u8; 12]), Payload { msg: bytes, aad: FILE_LABEL })
        .expect("sealing can't fail");
    (key, ct)
}

pub fn open_file(key: &[u8; 32], ct: &[u8]) -> Option<Vec<u8>> {
    ChaCha20Poly1305::new(Key::from_slice(key)).decrypt(Nonce::from_slice(&[0u8; 12]), Payload { msg: ct, aad: FILE_LABEL }).ok()
}

/// A part's nonce: its number, and whether it's the last (so a file can't be cut short, or
/// its parts swapped, without it showing).
fn part_nonce(index: u64, last: bool) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[..8].copy_from_slice(&index.to_le_bytes());
    n[8] = last as u8;
    n
}

/// One part of a file sent in a direct message, encrypted with the file's key (one key for
/// all its parts; each part's number and whether it's the last are in its nonce).
pub fn seal_part(key: &[u8; 32], index: u64, last: bool, bytes: &[u8]) -> Vec<u8> {
    ChaCha20Poly1305::new(Key::from_slice(key))
        .encrypt(Nonce::from_slice(&part_nonce(index, last)), Payload { msg: bytes, aad: PART_LABEL })
        .expect("sealing can't fail")
}

pub fn open_part(key: &[u8; 32], index: u64, last: bool, ct: &[u8]) -> Option<Vec<u8>> {
    ChaCha20Poly1305::new(Key::from_slice(key)).decrypt(Nonce::from_slice(&part_nonce(index, last)), Payload { msg: ct, aad: PART_LABEL }).ok()
}

/// How many parts a file of `size` bytes is sent in.
pub fn part_count(size: u64) -> u64 {
    size.div_ceil(DM_FILE_PART_BYTES).max(1)
}

/// A new key for a file.
pub fn new_file_key() -> [u8; 32] {
    crypto::random_bytes::<32>()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (0.16.26) A forwarded message says so inside the encryption; a Pyr from before it reads the message all the
    /// same, one that isn't forwarded is as it always was, and a newer Pyr's way of saying it that this one
    /// can't make out leaves an ordinary message.
    #[test]
    fn a_forward_is_a_message_like_any_other_to_older_pyrs() {
        let f = Forwarded { at: 1_798_012_444_000, channel: Some(3), message: Some(41) };
        let body = Body { text: "meet at the fire".into(), forward: Some(f.clone()), ..Default::default() };
        let text = serde_json::to_string(&body).unwrap();
        assert_eq!(serde_json::from_str::<Body>(&text).unwrap(), body);
        #[derive(Deserialize)]
        struct Before {
            text: String,
            #[serde(default)]
            files: Vec<SealedFile>,
        }
        let old: Before = serde_json::from_str(&text).unwrap();
        assert_eq!((old.text.as_str(), old.files.len()), ("meet at the fire", 0));
        assert!(!serde_json::to_string(&Body { forward: None, ..body.clone() }).unwrap().contains("forward"));
        for (odd, reads) in [(r#""yes""#, None), ("null", None), (r#"{"at":5,"by":"a newer Pyr"}"#, Some(Forwarded { at: 5, ..Default::default() })), (r#"{"at":"then"}"#, None)] {
            let b: Body = serde_json::from_str(&format!(r#"{{"text":"hi","forward":{odd}}}"#)).unwrap();
            assert_eq!((b.text.as_str(), b.forward), ("hi", reads), "{odd}");
        }
        // Where it isn't said, nothing's written of it.
        assert_eq!(serde_json::to_string(&Forwarded { at: 5, ..Default::default() }).unwrap(), r#"{"at":5}"#);
    }

    /// A file's parts open with its key, each only as itself: not as another part, not as the
    /// last when it isn't (so a file can't be cut short), and not with another key.
    #[test]
    fn a_files_parts_open_only_as_themselves() {
        let key = new_file_key();
        let a = seal_part(&key, 0, false, b"first part");
        let b = seal_part(&key, 1, true, b"last part");
        assert_eq!(open_part(&key, 0, false, &a).as_deref(), Some(&b"first part"[..]));
        assert_eq!(open_part(&key, 1, true, &b).as_deref(), Some(&b"last part"[..]));
        assert!(open_part(&key, 1, false, &a).is_none(), "swapped");
        assert!(open_part(&key, 0, true, &a).is_none(), "said to be the last");
        assert!(open_part(&new_file_key(), 0, false, &a).is_none(), "another key");
        assert_eq!((part_count(0), part_count(1), part_count(DM_FILE_PART_BYTES), part_count(DM_FILE_PART_BYTES + 1)), (1, 1, 1, 2));
        assert_eq!(part_count(crate::control::MAX_DM_FILE_BYTES), crate::control::MAX_DM_FILE_PARTS as u64);
    }

    /// The nonce is the part's number (little-endian), then 1 for the last part: as 0.13.28
    /// sealed them, so its files open here and the other way round.
    #[test]
    fn a_parts_nonce_is_its_number_then_whether_its_the_last() {
        assert_eq!(part_nonce(0x0102, true), [0x02, 0x01, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(part_nonce(5, false), [5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    fn card(url: &str, title: &str) -> LinkCard {
        LinkCard { url: url.into(), title: title.into(), ..Default::default() }
    }

    fn picture(width: u32, height: u32) -> SealedFile {
        SealedFile { id: "p1".into(), name: String::new(), mime: "image/jpeg".into(), size: 9, width, height, key: b64::encode(&[7; 32]), parts: Vec::new() }
    }

    /// (0.16.25) A message's links have their cards in it. A Pyr from before reads the rest as ever,
    /// and a card this one can't read (or the whole of them) doesn't keep a message from opening.
    #[test]
    fn a_links_card_travels_in_its_message() {
        let id = Identity::generate();
        let (kref, key) = (KeyRef { owner: id.user_id(), id: new_key_id() }, [3u8; 32]);
        let there = LinkCard {
            site: "The Example".into(),
            about: "Three lines\nof it".into(),
            color: Some(0x1e2327),
            video: true,
            wide: true,
            picture: Some(picture(864, 454)),
            ..card("https://example.com/a?b=c", "A page")
        };
        let body = Body { text: "see https://example.com/a?b=c".into(), links: vec![there.clone()], ..Default::default() };
        let s = seal(&id, 1, &kref, &key, &body);
        assert_eq!(s.ct.len(), sealed_len(&body));
        let got = open(1, &id.user_id(), &key, &s).unwrap();
        assert_eq!(got.links, [LinkCard { about: "Three lines of it".into(), ..there }]);

        // As an older Pyr reads it: the text, and no picture that wasn't sent.
        #[derive(Deserialize)]
        struct Before {
            text: String,
            #[serde(default)]
            files: Vec<SealedFile>,
        }
        let old: Before = serde_json::from_slice(&serde_json::to_vec(&body).unwrap()).unwrap();
        assert_eq!((old.text.as_str(), old.files.len()), ("see https://example.com/a?b=c", 0));
        // One of its own has none, and none of a message without links says anything of them.
        assert_eq!(serde_json::from_str::<Body>(r#"{"text":"hi"}"#).unwrap().links, []);
        assert!(!serde_json::to_string(&Body { text: "hi".into(), ..Default::default() }).unwrap().contains("links"));
        // From a Pyr to come.
        let odd = r#"{"text":"hi","links":[{"url":"https://a.example","title":7},{"url":"https://b.example","title":"B","more":{"x":1}}]}"#;
        assert_eq!(serde_json::from_str::<Body>(odd).unwrap().links, [card("https://b.example", "B")]);
        assert_eq!(serde_json::from_str::<Body>(r#"{"text":"hi","links":"all of them"}"#).unwrap().links, []);
    }

    /// Whoever wrote it (a changed Pyr can write anything), a card is only ever a web page's, one
    /// line of each of its words, with a picture of a size there is.
    #[test]
    fn a_card_is_only_shown_as_one_may_be() {
        for no in ["", "example.com", "https://", "javascript:alert(1)", "file:///C:/x", "ftp://example.com", "https://example.com/a b", "https://example.com/\u{7}"] {
            assert_eq!(card(no, "T").tidied(), None, "{no:?}");
        }
        assert_eq!(card(&format!("https://example.com/{}", "a".repeat(MAX_CARD_LINK)), "T").tidied(), None);
        assert_eq!(card("https://example.com", " \u{200b} ").tidied(), None, "nothing to show");
        let long = LinkCard { site: "s".repeat(99), about: "é ".repeat(500), ..card("http://example.com", "a\u{202e}b\n\n c 👩‍💻") }.tidied().unwrap();
        assert_eq!((long.site.chars().count(), long.title.as_str()), (60, "ab c 👩‍💻"));
        assert!(long.about.chars().count() <= 400 && long.about.ends_with("é…"), "{}", long.about);
        let shown = |p: SealedFile| LinkCard { picture: Some(p), ..card("https://example.com/x.png", "") }.tidied();
        assert!(shown(picture(640, 480)).is_some(), "a picture is enough");
        for (w, h) in [(0, 480), (640, 0), (640, 9000)] {
            assert_eq!(shown(picture(w, h)), None);
        }
        assert_eq!(shown(SealedFile { parts: vec!["p1".into()], ..picture(640, 480) }), None, "a file isn't a picture");
        // No more of them than there's room for.
        let id = Identity::generate();
        let (kref, key) = (KeyRef { owner: id.user_id(), id: new_key_id() }, [3u8; 32]);
        let body = Body { text: "x".into(), links: (0..9).map(|i| card(&format!("https://{i}.example"), "T")).collect(), ..Default::default() };
        assert_eq!(open(1, &id.user_id(), &key, &seal(&id, 1, &kref, &key, &body)).unwrap().links.len(), MAX_LINK_CARDS);
    }

    fn key_of(id: &Identity) -> (MessageKeys, MessageKey) {
        let k = MessageKeys::derive(id);
        let p = k.publication(id);
        (k, p)
    }

    #[test]
    fn a_message_opens_only_for_who_was_given_its_key_and_only_as_written() {
        let (alice, bob, eve) = (Identity::generate(), Identity::generate(), Identity::generate());
        let ((ak, apub), (bk, bpub), (ek, _)) = (key_of(&alice), key_of(&bob), key_of(&eve));
        assert_eq!(MessageKeys::derive(&alice).public(), ak.public(), "the same on every PC");
        let ch = 7;
        let kref = KeyRef { owner: alice.user_id(), id: new_key_id() };
        let secret = crypto::random_bytes::<32>();
        let share = ak.wrap(&alice.user_id(), &bob.user_id(), &bpub.verified().unwrap(), ch, &kref, &secret).unwrap();
        assert!(share.well_formed());
        let given = KeyShare { key: share.key.clone(), from: apub.clone(), nonce: share.nonce.clone(), ct: share.ct.clone() };
        assert_eq!(bk.unwrap(&bob.user_id(), ch, &given), Some(secret));
        // Not for Eve, not in another conversation, not from someone else.
        assert_eq!(ek.unwrap(&eve.user_id(), ch, &given), None);
        assert_eq!(bk.unwrap(&bob.user_id(), ch + 1, &given), None);
        let mut forged_from = given.clone();
        forged_from.from = key_of(&eve).1;
        assert_eq!(bk.unwrap(&bob.user_id(), ch, &forged_from), None);
        // A message key someone else signed isn't theirs.
        let mut stolen = apub.clone();
        stolen.user = bob.user_id();
        assert_eq!(stolen.verified(), None);

        let body = Body { text: "meet at the fire".into(), ..Default::default() };
        let s = seal(&alice, ch, &kref, &secret, &body);
        assert!(s.well_formed());
        assert_eq!(open(ch, &alice.user_id(), &secret, &s), Ok(body.clone()));
        // Elsewhere, from someone else, or with another key: no.
        assert_eq!(open(ch + 1, &alice.user_id(), &secret, &s), Err(OpenError::Forged));
        assert_eq!(open(ch, &bob.user_id(), &secret, &s), Err(OpenError::Forged));
        assert_eq!(open(ch, &alice.user_id(), &crypto::random_bytes::<32>(), &s), Err(OpenError::Forged));
        // Changed in any way: no.
        let mut ct = b64::decode(&s.ct).unwrap();
        ct[3] ^= 1;
        let changed = Sealed { ct: b64::encode(&ct), ..s.clone() };
        assert_eq!(open(ch, &alice.user_id(), &secret, &changed), Err(OpenError::Forged));
        // Bob can't write with Alice's key, even knowing it.
        let as_bob = seal(&bob, ch, &kref, &secret, &body);
        assert_eq!(open(ch, &bob.user_id(), &secret, &as_bob), Err(OpenError::Forged));
    }

    #[test]
    fn pictures_open_with_their_own_key() {
        let (key, ct) = seal_file(b"\x89PNG not really");
        assert_eq!(open_file(&key, &ct).as_deref(), Some(&b"\x89PNG not really"[..]));
        assert_eq!(open_file(&crypto::random_bytes::<32>(), &ct), None);
    }

    #[test]
    fn text_is_cleaned_when_opened() {
        let id = Identity::generate();
        let kref = KeyRef { owner: id.user_id(), id: new_key_id() };
        let key = crypto::random_bytes::<32>();
        let s = seal(&id, 1, &kref, &key, &Body { text: "  hi\u{7}\nthere\t ".into(), ..Default::default() });
        assert_eq!(open(1, &id.user_id(), &key, &s).unwrap().text, "hi\nthere");
        let long = seal(&id, 1, &kref, &key, &Body { text: "x".repeat(crate::MAX_MESSAGE_CHARS + 1), ..Default::default() });
        assert_eq!(open(1, &id.user_id(), &key, &long), Err(OpenError::Damaged));
    }
}
