//! Telling Firelit Games when the Keeper can't do its job by itself: its Claude API credits
//! ran out, its API key stopped working, or nothing can be put up. It says so once (until it works again) as a
//! report in the server's bug reports, where the owner's Pyr shows a red badge.

use std::path::Path;

use crate::store::Store;

/// What's wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The Claude API says the credit balance is too low.
    Credits,
    /// The Claude API turned the key down (expired, deleted, or not allowed).
    Key,
    /// What's been said yes to can't be put up: the disk's full, say, or the certificate the Keeper signs with has run out.
    PutUp,
    /// The certificate the Keeper signs with runs out in a few weeks, and the list with it: there'd be no Library for anybody.
    Certificate,
    /// Something that was sent in can't be built, for something about the machine. All else goes on.
    Build,
    /// There's no Claude by the name the Keeper asks for.
    Model,
}

impl Trouble {
    fn tag(self) -> &'static str {
        match self {
            Trouble::Credits => "credits",
            Trouble::Key => "key",
            Trouble::PutUp => "put-up",
            Trouble::Certificate => "certificate",
            Trouble::Build => "build",
            Trouble::Model => "model",
        }
    }

    fn report(self) -> (&'static str, &'static str) {
        match self {
            Trouble::Credits => (
                "Library Keeper: the Claude API credits ran out",
                "The Library Keeper's Claude API credits have run out, so new versions of Library plugins and skins wait \
                 instead of being checked (nothing goes up unchecked).\n\nAdd credits at console.anthropic.com \
                 (Settings, Billing). The Keeper carries on by itself within a minute: nothing to restart.",
            ),
            Trouble::Key => (
                "Library Keeper: the Claude API turned its key down",
                "The Claude API turned down the Library Keeper's API key (it may have expired or been deleted), so new \
                 versions of Library plugins and skins wait instead of being checked (nothing goes up unchecked).\n\n\
                 Make a new key at console.anthropic.com (Settings, API Keys), then on the VPS run:\n\
                 rm -f /etc/pyr-keeper/api-key && bash /root/pyr-keeper-setup/setup-keeper.sh\n\
                 and paste the new key when it asks.",
            ),
            Trouble::PutUp => (
                "Library Keeper: nothing can be put up",
                "For ten minutes the Library Keeper hasn't been able to put up what's been approved, or to sign the Library's list \
                 again. What's up already stays up, and it's tried again every minute.\n\nWhy is in its log, on the VPS:\n\
                 journalctl -u pyr-keeper -n 20\n\nThe likeliest: the disk is full (df -h /).",
            ),
            Trouble::Certificate => (
                "Library Keeper: its certificate runs out in a few weeks",
                "The Library Keeper signs the Library's list with a certificate from the release key, and that runs out in a few \
                 weeks. After that Pyr won't believe the list, and there's no Library.\n\nPublishing any new release of Pyr \
                 brings it a new one.",
            ),
            Trouble::Model => (
                "Library Keeper: the Claude it asks for isn't there",
                "The Claude API doesn't know the model the Library Keeper asks for, so new versions of Library plugins and skins wait \
                 instead of being checked (nothing goes up unchecked).\n\nIf its settings on the VPS name one (`model` in its \
                 config.json), take that out: it takes the newest there is by itself then.",
            ),
            Trouble::Build => (
                "Library Keeper: a plugin can't be built",
                "For ten minutes the Library Keeper hasn't been able to build a plugin that was sent in, for something about the VPS and \
                 not about the plugin. It waits, and is tried again by itself, less and less often. Everything else goes on as it did.\n\n\
                 Why is in its log, on the VPS:\njournalctl -u pyr-keeper -n 20\n\nThe likeliest: the disk is full (df -h /), or an \
                 update of the system took bubblewrap away (apt install bubblewrap).",
            ),
        }
    }
}

/// What a failed review or model lookup means for the owner, if anything (the API's own
/// wording: "Your credit balance is too low…", 401 for a bad key, 403 for one not allowed).
pub fn trouble(e: &anyhow::Error) -> Option<Trouble> {
    let m = format!("{e:#}").to_lowercase();
    let (_, said) = m.split_once("the claude api said ")?;
    // (By its code, which comes first. Looked for anywhere, the size of a picture had the owner told that the credits were gone: "5402340 bytes".)
    match said.chars().take_while(char::is_ascii_digit).collect::<String>().as_str() {
        "402" => Some(Trouble::Credits),
        "401" | "403" => Some(Trouble::Key),
        "404" => Some(Trouble::Model),
        "400" if ["credit balance", "usage limit", "spend limit"].iter().any(|w| said.contains(w)) => Some(Trouble::Credits),
        _ => None,
    }
}

fn marker(state_dir: &Path) -> std::path::PathBuf {
    state_dir.join("alerted")
}

/// Those that have been told of, and aren't over.
fn told(state_dir: &Path) -> Vec<String> {
    std::fs::read_to_string(marker(state_dir)).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

/// Says so in the bug reports, once for each new trouble. Whether it's been said (now, or before).
pub fn raise(store: &Store, state_dir: &Path, t: Trouble) -> bool {
    let mut all = told(state_dir);
    if all.iter().any(|a| a == t.tag()) {
        return true;
    }
    let (title, body) = t.report();
    match store.add_report(title, body) {
        Ok(()) => {
            tracing::warn!("{title}: said so in the bug reports");
            all.push(t.tag().to_string());
            let _ = std::fs::write(marker(state_dir), all.join("\n"));
            true
        }
        Err(e) => {
            tracing::warn!("{title}, and it couldn't be said in the bug reports: {e:#}");
            false
        }
    }
}

/// These are over: the next time there's one of them it's said again.
pub fn clear(state_dir: &Path, over: &[Trouble]) {
    let was = told(state_dir);
    let left: Vec<&String> = was.iter().filter(|a| !over.iter().any(|t| t.tag() == a.as_str())).collect();
    if left.len() == was.len() {
        return;
    }
    let _ = if left.is_empty() { std::fs::remove_file(marker(state_dir)) } else { std::fs::write(marker(state_dir), left.into_iter().cloned().collect::<Vec<_>>().join("\n")) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_apis_answers_are_told_apart() {
        let e = |m: &str| anyhow::anyhow!("{m}");
        assert_eq!(
            trouble(&e("the Claude API said 400 Bad Request: Your credit balance is too low to access the Anthropic API.")),
            Some(Trouble::Credits)
        );
        assert_eq!(trouble(&e("the Claude API said 401 Unauthorized: invalid x-api-key")), Some(Trouble::Key));
        assert_eq!(trouble(&e("the Claude API said 529: Overloaded")), None, "busy: tried again, not an alert");
        assert_eq!(trouble(&e("the Claude API said 404: model: claude-opus-3")), Some(Trouble::Model));
        assert_eq!(trouble(&e("connection refused")), None);
        assert_eq!(trouble(&e("the Claude API said 400: You have reached your specified API usage limits.")), Some(Trouble::Credits));
        assert_eq!(trouble(&e("the Claude API said 400: image exceeds 5 MB maximum: 5402340 bytes > 5242880 bytes")), None, "a size isn't a code");
    }

    /// Two troubles at once are told of once each, and one that's over is told of again the next time it comes.
    #[test]
    fn each_trouble_is_told_of_once() {
        let d = std::env::temp_dir().join(format!("pyr-keeper-told-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let store = Store::for_tests(&d.join("guild.db"));
        let n = || store.reports();
        for _ in 0..3 {
            assert!(raise(&store, &d, Trouble::Credits) && raise(&store, &d, Trouble::PutUp));
        }
        assert_eq!(n(), 2);
        clear(&d, &[Trouble::Credits, Trouble::Key]);
        assert!(raise(&store, &d, Trouble::PutUp));
        assert_eq!(n(), 2);
        assert!(raise(&store, &d, Trouble::Credits));
        assert_eq!(n(), 3);
        clear(&d, &[Trouble::PutUp]);
        clear(&d, &[Trouble::Credits]);
        assert!(told(&d).is_empty() && !marker(&d).exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
