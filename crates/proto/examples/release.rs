//! Make a signed `latest.json` for the in-app updater.
//!
//!   cargo run -p pyr-proto --example release -- keygen release-key.txt
//!   cargo run -p pyr-proto --example release -- sign --key release-key.txt --version 0.2.0 \
//!       --notes "What's new" --base-url https://pyr.gg \
//!       --windows dist/Pyr-Setup-0.2.0.exe --deb dist/pyr_0.2.0_amd64.deb \
//!       --linux dist/pyr-0.2.0-linux-x86_64.tar.gz --out latest.json \
//!       [--windows-parts <site>/parts/0.2.0/windows/list.json] [--linux-parts <site>/parts/0.2.0/linux/list.json]
//!
//!   (`parts`, 0.16.26: the lists crates/parts' own example makes; each is at the same place on the website
//!   as under the folder latest.json goes in.)
//!
//!   cargo run -p pyr-proto --example release -- refresh --key release-key.txt --in latest.json --out latest.json
//!
//! A manifest counts for `--valid-days` (180 unless told) after it's signed: apps take no
//! manifest past its date, so someone who breaks into the website can't keep serving an old one
//! to hide a newer release. Every release signs a new one; `refresh` signs the same manifest
//! again with new dates, for when there's been no release for a while.
//!
//! The key file is the release key's secret. Keep it off the website and backed up: without
//! it you can't publish updates the app will accept.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use pyr_proto::b64;
use pyr_proto::crypto::Identity;
use pyr_proto::release::{self, Asset, Manifest, Parts};

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn load_key(path: &str) -> Result<Identity> {
    let key_text = std::fs::read_to_string(path)?;
    let seed = b64::decode_array::<32>(key_text.trim()).context("bad key file")?;
    Ok(Identity::from_seed(seed))
}

fn asset(path: &str, base_url: &str) -> Result<Asset> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {path}"))?;
    let name = Path::new(path).file_name().context("file name")?.to_string_lossy().to_string();
    Ok(Asset { url: format!("{}/{name}", base_url.trim_end_matches('/')), sha256: release::sha256_hex(&bytes), size: bytes.len() as u64 })
}

/// A list of a version's files, `path`: at the same place under `base_url` as it's under `site`.
fn list(path: &str, site: &Path, base_url: &str) -> Result<Asset> {
    let under = Path::new(path).strip_prefix(site).with_context(|| format!("{path} isn't in {}", site.display()))?;
    let under = under.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
    Ok(Asset { url: format!("{}/{under}", base_url.trim_end_matches('/')), ..asset(path, base_url)? })
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("keygen") => {
            let path = args.get(1).context("keygen <file>")?;
            let key = Identity::generate();
            // A new file only (never over an existing key), readable only by you.
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut f = match opts.open(path) {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => bail!("{path} already exists; not overwriting a release key"),
                Err(e) => return Err(e.into()),
            };
            use std::io::Write;
            f.write_all(b64::encode(&key.seed()).as_bytes())?;
            println!("public key (put in the app): {}", key.user_id());
        }
        Some("sign") => {
            let get = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
            let key = load_key(&get("--key").context("--key")?)?;
            let base = get("--base-url").context("--base-url")?;
            let days: i64 = get("--valid-days").map(|d| d.parse()).transpose()?.unwrap_or(release::VALID_DAYS);
            let out = get("--out").unwrap_or_else(|| "latest.json".into());
            let site = Path::new(&out).parent().unwrap_or(Path::new("")).to_path_buf();
            let parts = Parts {
                windows: get("--windows-parts").map(|p| list(&p, &site, &base)).transpose()?,
                linux: get("--linux-parts").map(|p| list(&p, &site, &base)).transpose()?,
            };
            let manifest = Manifest {
                issued: now(),
                expires: now() + days * 86_400,
                version: get("--version").context("--version")?,
                notes: get("--notes").unwrap_or_default(),
                released: get("--released").map(|r| r.split(',').map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect()).unwrap_or_default(),
                windows: get("--windows").map(|p| asset(&p, &base)).transpose()?,
                linux_deb: get("--deb").map(|p| asset(&p, &base)).transpose()?,
                linux: get("--linux").map(|p| asset(&p, &base)).transpose()?,
                parts: (parts != Parts::default()).then_some(parts),
            };
            std::fs::write(&out, serde_json::to_string_pretty(&release::sign(&key, &manifest))?)?;
            println!("wrote {out} for {} (signed by {})", manifest.version, key.user_id());
        }
        Some("refresh") => {
            let get = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
            let key = load_key(&get("--key").context("--key")?)?;
            let input = get("--in").context("--in")?;
            let days: i64 = get("--valid-days").map(|d| d.parse()).transpose()?.unwrap_or(release::VALID_DAYS);
            let text = std::fs::read_to_string(&input)?;
            // Only a manifest this key signed (the same release, signed again).
            let mut manifest = release::open(&text, &key.user_id()).map_err(anyhow::Error::msg)?;
            manifest.issued = now();
            manifest.expires = now() + days * 86_400;
            let out = get("--out").unwrap_or(input);
            std::fs::write(&out, serde_json::to_string_pretty(&release::sign(&key, &manifest))?)?;
            println!("wrote {out}: {} signed again, good for {days} days", manifest.version);
        }
        _ => bail!(
            "usage: release keygen <file> | release sign --key FILE --version V --base-url URL [--notes T] [--windows EXE] [--deb DEB] [--linux TAR.GZ] \
             [--windows-parts LIST] [--linux-parts LIST] [--valid-days N] [--out FILE] | release refresh --key FILE --in latest.json [--valid-days N] [--out FILE]"
        ),
    }
    Ok(())
}
