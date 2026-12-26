//! The Pyr Library's list of plugins: fetched from pyr.gg, believed only with
//! Firelit Games' signature (the release key) and within its dates, and kept on this PC so
//! the Plugins page has something to show offline.

use std::path::Path;
use std::time::Duration;

use pyr_proto::library::{self, Library};
use serde::{Deserialize, Serialize};

/// (`index4.json` since the rebuild: the list the Library Keeper keeps, signed with its key as
/// the new release key certifies it; `index3.json`, as the release key before it certified it,
/// is what 0.13.28 and older read, and since 0.9. `index2.json` until the Keeper is running.
/// `index2.json` since 0.8.1: it has skins with shapes of their own, which `index.json`, the
/// list older Pyrs read, leaves out.)
const DEFAULT_URL: &str = "https://pyr.gg/library/index4.json";
const BEFORE_KEEPER_URL: &str = "https://pyr.gg/library/index2.json";
/// The newest list seen (Unix seconds it was signed), so an older one is never believed again.
const SEEN_FILE: &str = "library-seen.json";
/// The last list believed, as signed (shown when the website can't be reached).
const CACHE_FILE: &str = "library.json";

/// A test copy built with the `test-old-library` feature reads the list 0.13.28 reads
/// (`index3.json`, believed with the release key before: its public half), so it can install
/// from the live Library before the new key's list is up. Never in a release.
#[cfg(feature = "test-old-library")]
const OLD_LIBRARY: Option<(&str, &str)> = Some(("https://pyr.gg/library/index3.json", "J0EGQDSoDplSzp3aFrK7EA8C5Of4w4D40kaO-g7iJcE"));
#[cfg(not(feature = "test-old-library"))]
const OLD_LIBRARY: Option<(&str, &str)> = None;

/// The key the list is believed with.
fn list_key() -> String {
    OLD_LIBRARY.map(|o| o.1.to_string()).unwrap_or_else(crate::update::release_key)
}

/// Where the list is (`PYR_LIBRARY_URL` overrides it, for testing).
pub fn index_url() -> String {
    pyr_proto::env_var("LIBRARY_URL").unwrap_or_else(|| OLD_LIBRARY.map(|o| o.0).unwrap_or(DEFAULT_URL).to_string())
}

/// Where a file in the list is: its address is relative to the list's own.
pub fn file_url(index_url: &str, rel: &str) -> String {
    if rel.starts_with("https://") || rel.starts_with("http://") {
        return rel.to_string();
    }
    match index_url.rfind('/') {
        Some(i) => format!("{}/{}", &index_url[..i], rel.trim_start_matches('/')),
        None => rel.to_string(),
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Seen {
    issued: i64,
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Opens a signed list and checks its dates against what's been seen in `dir`; believed, it
/// becomes the newest seen.
pub fn believe(text: &str, dir: &Path, now: i64) -> Result<Library, String> {
    believe_with(text, &list_key(), dir, now)
}

/// `believe`, with the key to check it against (tests sign with a key of their own).
pub fn believe_with(text: &str, key: &str, dir: &Path, now: i64) -> Result<Library, String> {
    let lib = library::open(text, key)?;
    let path = dir.join(SEEN_FILE);
    let seen: Seen = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    lib.fresh(now, seen.issued)?;
    if lib.issued > seen.issued {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(&path, serde_json::to_vec(&Seen { issued: lib.issued }).unwrap_or_default());
    }
    Ok(lib)
}

/// What the list that was got last was called where it came from (its `ETag`), by its address: asked with that, the answer to "is there anything new?" is a no of a few letters
/// and not a quarter of a megabyte. (Only since Pyr started, so each start gets it whole.)
static LAST: parking_lot::Mutex<Option<(String, String)>> = parking_lot::Mutex::new(None);

/// Fetches the list (and keeps a copy); none if it's the one that was fetched last. Run off the UI thread.
pub fn fetch(dir: &Path) -> Result<Option<Library>, String> {
    fetch_from(&index_url(), dir, |t| believe(t, dir, now_secs()))
}

fn fetch_from(url: &str, dir: &Path, believe: impl Fn(&str) -> Result<Library, String>) -> Result<Option<Library>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(None)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_body(Some(Duration::from_secs(60)))
        .build()
        .into();
    let had = LAST.lock().as_ref().filter(|l| l.0 == url).map(|l| l.1.clone());
    let get = |url: &str| {
        let ask = agent.get(url).header("Cache-Control", "no-cache");
        if let Some(tag) = &had { ask.header("If-None-Match", tag) } else { ask }.call()
    };
    let mut resp = match get(url) {
        // No Keeper's list there yet: the one before it.
        Err(ureq::Error::StatusCode(404)) if url == DEFAULT_URL => get(BEFORE_KEEPER_URL),
        r => r,
    }
    .map_err(|e| format!("couldn't reach the Pyr Library: {e}"))?;
    if resp.status() == 304 {
        return Ok(None);
    }
    let tag = resp.headers().get("etag").and_then(|t| t.to_str().ok()).map(str::to_string);
    let text = resp
        .body_mut()
        .with_config()
        .limit(4 << 20)
        .read_to_string()
        .map_err(|e| format!("couldn't read the app list: {e}"))?;
    let lib = believe(&text)?;
    let _ = std::fs::write(dir.join(CACHE_FILE), &text);
    *LAST.lock() = tag.map(|t| (url.to_string(), t));
    Ok(Some(lib))
}

/// The last list believed, if it still is (for showing before, or without, a fetch).
pub fn cached(dir: &Path) -> Option<Library> {
    let text = std::fs::read_to_string(dir.join(CACHE_FILE)).ok()?;
    let lib = library::open(&text, &list_key()).ok()?;
    let seen: Seen = std::fs::read(dir.join(SEEN_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    lib.fresh(now_secs(), seen.issued).ok()?;
    Some(lib)
}

/// For tests: a folder of its own.
#[cfg(test)]
pub fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-lib-{name}-{}-{}", std::process::id(), pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_found_next_to_the_list() {
        let idx = "https://pyr.gg/library/index.json";
        assert_eq!(file_url(idx, "files/dice/1.0.0/dice.wasm"), "https://pyr.gg/library/files/dice/1.0.0/dice.wasm");
        assert_eq!(file_url(idx, "https://example.com/x"), "https://example.com/x");
    }

    /// (0.17.1) It's had whole once, and then it's only asked whether there's another: every minute, that's a few letters. A new one comes the next time it's asked for.
    #[test]
    fn its_asked_only_whether_theres_another() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/library/index4.json", listener.local_addr().unwrap());
        let sent = std::sync::Arc::new(parking_lot::Mutex::new((1, Vec::<usize>::new())));
        let s2 = sent.clone();
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let Ok(mut s) = s else { continue };
                let mut req = [0u8; 2048];
                let n = s.read(&mut req).unwrap_or(0);
                let has = String::from_utf8_lossy(&req[..n]).lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("if-none-match:").map(|t| t.trim().to_string()));
                let mut g = s2.lock();
                let tag = format!("\"v{}\"", g.0);
                let body = if has.as_deref() == Some(tag.as_str()) { String::new() } else { format!("list {}", g.0) };
                g.1.push(body.len());
                let how = if body.is_empty() { "304 Not Modified".to_string() } else { format!("200 OK\r\nContent-Length: {}", body.len()) };
                let _ = write!(s, "HTTP/1.1 {how}\r\nETag: {tag}\r\nConnection: close\r\n\r\n{body}");
            }
        });
        let dir = temp_dir("asked");
        let get = || fetch_from(&url, &dir, |t| t.strip_prefix("list ").and_then(|n| n.parse().ok()).map(|issued| Library { issued, ..Default::default() }).ok_or("not a list".to_string())).unwrap().map(|l| l.issued);
        assert_eq!((get(), get(), get()), (Some(1), None, None));
        sent.lock().0 = 2;
        assert_eq!((get(), get()), (Some(2), None));
        assert_eq!(sent.lock().1, [6, 0, 0, 6, 0]);
        assert_eq!(std::fs::read_to_string(dir.join(CACHE_FILE)).unwrap(), "list 2");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_older_list_is_never_believed_again() {
        let dir = temp_dir("seen");
        let key = pyr_proto::crypto::Identity::generate();
        let list = |issued| serde_json::to_string(&library::sign(&key, &Library { issued, expires: 10_000, ..Default::default() })).unwrap();
        assert!(believe_with(&list(100), &key.user_id(), &dir, 500).is_ok());
        assert!(believe_with(&list(200), &key.user_id(), &dir, 500).is_ok());
        assert!(believe_with(&list(100), &key.user_id(), &dir, 500).unwrap_err().contains("older"));
        assert!(believe_with(&list(300), &key.user_id(), &dir, 20_000).unwrap_err().contains("past its date"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_list_not_signed_by_firelit_is_not_believed() {
        let dir = temp_dir("sig");
        let other = pyr_proto::crypto::Identity::generate();
        let lib = Library { issued: 10, expires: now_secs() + 1000, ..Default::default() };
        let text = serde_json::to_string(&library::sign(&other, &lib)).unwrap();
        assert!(believe(&text, &dir, now_secs()).unwrap_err().contains("isn't signed by Firelit"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
