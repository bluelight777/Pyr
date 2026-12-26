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
}

impl Trouble {
    fn tag(self) -> &'static str {
        match self {
            Trouble::Credits => "credits",
            Trouble::Key => "key",
            Trouble::PutUp => "put-up",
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
                "Something in the Library has been approved, and for ten minutes the Library Keeper hasn't been able to put it \
                 up. What's up already stays up, and it's tried again every minute.\n\nWhy is in its log, on the VPS:\n\
                 journalctl -u pyr-keeper -n 20\n\nThe likeliest: the disk is full (df -h /).",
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
        "400" if ["credit balance", "usage limit", "spend limit"].iter().any(|w| said.contains(w)) => Some(Trouble::Credits),
        _ => None,
    }
}

fn marker(state_dir: &Path) -> std::path::PathBuf {
    state_dir.join("alerted")
}

/// Says so in the bug reports, once for each new trouble.
pub fn raise(store: &Store, state_dir: &Path, t: Trouble) {
    let path = marker(state_dir);
    if std::fs::read_to_string(&path).is_ok_and(|s| s.trim() == t.tag()) {
        return;
    }
    let (title, body) = t.report();
    match store.add_report(title, body) {
        Ok(()) => {
            tracing::warn!("{title}: said so in the bug reports");
            let _ = std::fs::write(&path, t.tag());
        }
        Err(e) => tracing::warn!("{title}, and it couldn't be said in the bug reports: {e:#}"),
    }
}

/// Working again: the next trouble is said again.
pub fn clear(state_dir: &Path) {
    let _ = std::fs::remove_file(marker(state_dir));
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
        assert_eq!(trouble(&e("connection refused")), None);
        assert_eq!(trouble(&e("the Claude API said 400: You have reached your specified API usage limits.")), Some(Trouble::Credits));
        assert_eq!(trouble(&e("the Claude API said 400: image exceeds 5 MB maximum: 5402340 bytes > 5242880 bytes")), None, "a size isn't a code");
    }
}
