//! Signed update manifests: what `pyr.gg/latest.json` holds.
//!
//! The app only installs an update whose manifest is signed with the Firelit release key
//! (an Ed25519 key kept offline by whoever publishes releases) and whose download matches the
//! SHA-256 in that manifest. So someone who breaks into the website can't push their own
//! program to everyone's PC.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::b64;
use crate::crypto::{self, Identity};

/// Signed messages start with this, so a release signature can't be mistaken for anything else.
const CONTEXT: &[u8] = b"ingle release manifest v1\n";

/// Public half of the Firelit release key (the one since the rebuild), for what isn't the app's
/// updater: a server checking the props feed's certificate (`props_feed`). The updater has it
/// too (`update::RELEASE_KEY` in the app), and a test there holds the two the same.
pub const RELEASE_KEY: &str = "O_eZ7ZYewM395zMS-dFgHOFypniuEnfr02SCJAqtwJY";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Asset {
    pub url: String,
    /// Lowercase hex SHA-256 of the file.
    pub sha256: String,
    pub size: u64,
}

/// (0.16.26) Where the list of a version's files is, for each system, each file by itself (`pyr_parts::List`):
/// what a Pyr of the last few versions updates itself with, bringing only what changed. The list's SHA-256
/// is here, signed, and every file's is in the list.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Parts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows: Option<Asset>,
    /// Pyr in your home folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linux: Option<Asset>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    pub version: String,
    /// What's new, shown in the app.
    #[serde(default)]
    pub notes: String,
    /// The Windows setup (.exe, installed silently).
    #[serde(default)]
    pub windows: Option<Asset>,
    /// The Linux package (.deb).
    #[serde(default)]
    pub linux_deb: Option<Asset>,
    /// (0.16.7) Pyr for your home folder on any Linux (.tar.gz of its folder): what a Pyr
    /// installed there (`install.sh`), or on a PC without the Debian package, updates itself
    /// with, no password asked. Pyrs before 0.16.7 don't know it and take no notice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linux: Option<Asset>,
    /// (0.16.26) The same, file by file, for an update that brings only what changed. Pyrs before 0.16.26
    /// don't know it and bring the whole of the above; so does any Pyr this can't be done for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Parts>,
    /// Every version released so far (so an app can tell how many updates it's behind).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub released: Vec<String>,
    /// When it was signed, and when it stops counting (Unix seconds): an app takes no manifest
    /// that's past its date, or older than one it has already seen. So someone who breaks into
    /// the website can't keep serving an old one to hide a newer release (manifests before
    /// 0.8 have neither).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub issued: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub expires: i64,
}

fn is_zero(v: &i64) -> bool {
    *v == 0
}

/// How long a manifest counts for after it's signed, unless told otherwise (a release, or
/// `release refresh`, signs a new one).
pub const VALID_DAYS: i64 = 180;

impl Manifest {
    /// Whether to believe it now (`now`, Unix seconds), having already seen one signed at
    /// `newest_seen` (0: none yet): not past its date, and not older than that one.
    pub fn fresh(&self, now: i64, newest_seen: i64) -> Result<(), String> {
        if self.expires != 0 && now > self.expires {
            return Err("the update information is past its date (it should have been signed again)".into());
        }
        if self.issued < newest_seen {
            return Err("the update information is older than what this app has already seen".into());
        }
        Ok(())
    }

    /// How many released versions are newer than `current` (at least 1 when this one is).
    pub fn missed(&self, current: &str) -> usize {
        let n = self.released.iter().filter(|v| newer(v, current)).count();
        n.max(newer(&self.version, current) as usize)
    }
}

/// The file on the website: the manifest exactly as signed, and its signature.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Signed {
    pub manifest: String,
    pub sig: String,
}

fn message(manifest: &str) -> Vec<u8> {
    [CONTEXT, manifest.as_bytes()].concat()
}

pub fn sign(key: &Identity, manifest: &Manifest) -> Signed {
    let text = serde_json::to_string_pretty(manifest).expect("manifest serializes");
    let sig = key.sign(&message(&text));
    Signed { manifest: text, sig: b64::encode(&sig) }
}

/// Checks the signature against `release_key` (the public key, as a user id) and parses.
pub fn open(signed_json: &str, release_key: &str) -> Result<Manifest, String> {
    let signed: Signed = serde_json::from_str(signed_json).map_err(|e| format!("not a release file: {e}"))?;
    let sig = b64::decode(&signed.sig).map_err(|_| "bad signature encoding".to_string())?;
    if !crypto::verify(release_key, &message(&signed.manifest), &sig) {
        return Err("the release isn't signed with the Firelit release key".into());
    }
    serde_json::from_str(&signed.manifest).map_err(|e| format!("bad manifest: {e}"))
}

/// Whether version `a` is newer than `b` ("0.10.1" > "0.9.3"; missing parts count as 0).
pub fn newer(a: &str, b: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> {
        v.trim().trim_start_matches('v').split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect()
    };
    let (mut x, mut y) = (parse(a), parse(b));
    x.resize(3, 0);
    y.resize(3, 0);
    x > y
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_manifest_round_trips_and_rejects_tampering() {
        let key = Identity::generate();
        let m = Manifest {
            version: "0.2.1".into(),
            notes: "Fixes".into(),
            released: vec!["0.1.0".into(), "0.2.0".into(), "0.3.0".into()],
            windows: Some(Asset { url: "https://example.org/a.exe".into(), sha256: sha256_hex(b"x"), size: 1 }),
            linux_deb: None,
            linux: None,
            parts: None,
            issued: 1_000,
            expires: 2_000,
        };
        let signed = serde_json::to_string(&sign(&key, &m)).unwrap();
        assert_eq!(open(&signed, &key.user_id()).unwrap(), m);
        // Another key, or a changed manifest, is refused.
        assert!(open(&signed, &Identity::generate().user_id()).is_err());
        let evil = signed.replace("a.exe", "evil.exe");
        assert!(open(&evil, &key.user_id()).is_err());
    }

    /// (0.16.7) The home folder's Linux download: in the signed manifest, and a Pyr from before
    /// it (whose manifest has no such field) still reads the manifest; a manifest from before it
    /// reads with none.
    #[test]
    fn the_home_folder_download_is_signed_and_old_pyrs_still_read_the_manifest() {
        let key = Identity::generate();
        let tar = Asset { url: "https://example.org/pyr-0.16.7-linux-x86_64.tar.gz".into(), sha256: sha256_hex(b"t"), size: 1 };
        let m = Manifest {
            version: "0.16.7".into(),
            notes: String::new(),
            windows: None,
            linux_deb: Some(Asset { url: "https://example.org/pyr_0.16.7_amd64.deb".into(), sha256: sha256_hex(b"d"), size: 1 }),
            linux: Some(tar.clone()),
            parts: None,
            released: vec![],
            issued: 1_000,
            expires: 2_000,
        };
        let signed = serde_json::to_string(&sign(&key, &m)).unwrap();
        assert_eq!(open(&signed, &key.user_id()).unwrap().linux, Some(tar));
        assert!(open(&signed.replace("linux-x86_64", "linux-evil"), &key.user_id()).is_err());
        // 0.16.6's manifest, field for field.
        #[derive(Deserialize)]
        #[allow(dead_code)]
        struct Before {
            version: String,
            #[serde(default)]
            notes: String,
            #[serde(default)]
            windows: Option<Asset>,
            #[serde(default)]
            linux_deb: Option<Asset>,
            #[serde(default)]
            released: Vec<String>,
            #[serde(default)]
            issued: i64,
            #[serde(default)]
            expires: i64,
        }
        let inner: Signed = serde_json::from_str(&signed).unwrap();
        let old: Before = serde_json::from_str(&inner.manifest).unwrap();
        assert_eq!((old.version.as_str(), old.linux_deb.is_some()), ("0.16.7", true));
        // And the other way: no field, no home folder download.
        let before = r#"{"version":"0.16.6","linux_deb":{"url":"u","sha256":"s","size":1}}"#;
        assert_eq!(serde_json::from_str::<Manifest>(before).unwrap().linux, None);
        // (Not written at all when there's none, as the manifests before.)
        assert!(!serde_json::to_string(&Manifest { linux: None, ..m }).unwrap().contains("\"linux\""));
    }

    /// (0.16.26) Where the files by themselves are: signed with the rest; 0.16.25 reads the manifest all the
    /// same and has the whole setup from it; and a manifest without it is as it always was.
    #[test]
    fn the_parts_are_signed_and_older_pyrs_take_no_notice() {
        let key = Identity::generate();
        let a = |url: &str| Asset { url: url.into(), sha256: sha256_hex(url.as_bytes()), size: 3 };
        let m = Manifest {
            version: "0.16.27".into(),
            windows: Some(a("https://example.org/Pyr-Setup-0.16.27.exe")),
            linux: Some(a("https://example.org/pyr-0.16.27-linux-x86_64.tar.gz")),
            parts: Some(Parts { windows: Some(a("https://example.org/parts/0.16.27/windows/list.json")), linux: None }),
            issued: 1_000,
            expires: 2_000,
            ..Default::default()
        };
        let signed = serde_json::to_string(&sign(&key, &m)).unwrap();
        assert_eq!(open(&signed, &key.user_id()).unwrap(), m);
        assert!(open(&signed.replace("windows/list", "windows/evil"), &key.user_id()).is_err());
        // 0.16.25's manifest, field for field.
        #[derive(Deserialize)]
        #[allow(dead_code)]
        struct Before {
            version: String,
            #[serde(default)]
            notes: String,
            #[serde(default)]
            windows: Option<Asset>,
            #[serde(default)]
            linux_deb: Option<Asset>,
            #[serde(default)]
            linux: Option<Asset>,
            #[serde(default)]
            released: Vec<String>,
            #[serde(default)]
            issued: i64,
            #[serde(default)]
            expires: i64,
        }
        let inner: Signed = serde_json::from_str(&signed).unwrap();
        let old: Before = serde_json::from_str(&inner.manifest).unwrap();
        assert_eq!((old.version.as_str(), old.windows, old.linux), ("0.16.27", m.windows.clone(), m.linux.clone()));
        assert!(!serde_json::to_string(&Manifest { parts: None, ..m }).unwrap().contains("parts"));
    }

    #[test]
    fn old_or_stale_manifests_are_refused() {
        let m = |issued, expires| Manifest {
            version: "0.8.0".into(),
            notes: String::new(),
            windows: None,
            released: Vec::new(),
            issued,
            expires,
            ..Default::default()
        };
        // Fresh, and newer than (or the same as) what was seen.
        assert!(m(1_000, 5_000).fresh(2_000, 0).is_ok());
        assert!(m(1_000, 5_000).fresh(2_000, 1_000).is_ok());
        // Past its date: someone may be holding back a newer one.
        assert!(m(1_000, 5_000).fresh(6_000, 0).is_err());
        // Older than one already seen (a replayed manifest), or an old undated one after a
        // dated one.
        assert!(m(1_000, 5_000).fresh(2_000, 1_500).is_err());
        assert!(m(0, 0).fresh(2_000, 1_000).is_err());
        // Undated ones (before 0.8) still work for an app that has seen nothing newer.
        assert!(m(0, 0).fresh(2_000, 0).is_ok());
        // The dates are signed: changing them breaks the signature.
        let key = Identity::generate();
        let signed = serde_json::to_string(&sign(&key, &m(1_000, 5_000))).unwrap();
        assert!(open(&signed.replace("5000", "9000"), &key.user_id()).is_err());
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("0.2.0", "0.1.0"));
        assert!(newer("1.0", "0.99.99"));
        assert!(!newer("0.2.0", "0.2.0"));
        assert!(!newer("0.1.9", "0.2.0"));
    }

    #[test]
    fn counts_missed_updates() {
        let m = Manifest {
            version: "0.6.3".into(),
            notes: String::new(),
            windows: None,
            released: ["0.5.0", "0.6.0", "0.6.2", "0.6.3"].iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        assert_eq!(m.missed("0.6.3"), 0);
        assert_eq!(m.missed("0.6.2"), 1);
        assert_eq!(m.missed("0.6.1"), 2);
        assert_eq!(m.missed("0.5.0"), 3);
        // An older server list without the history still says "one".
        let old = Manifest { released: Vec::new(), ..m };
        assert_eq!(old.missed("0.5.0"), 1);
    }
}
