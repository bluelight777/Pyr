//! (0.16.25) A notice from the desktop itself on Linux (GNOME's, KDE's, mako's on Hyprland...), for what's
//! worth saying when Pyr isn't in front: a new Pyr out. By the freedesktop notifications every desktop has,
//! over the session's bus; a desktop with nothing to show them says nothing, and nor does Pyr.

use ashpd::zbus;

/// What the desktop has up by each title, by the number it gave it: another by the same one goes in its place. (Somebody who writes ten lines in a row had ten notices up, one over
/// the other: 0.17.1.)
static UP: parking_lot::Mutex<Vec<(String, u32)>> = parking_lot::Mutex::new(Vec::new());

fn instead_of(title: &str) -> u32 {
    UP.lock().iter().find(|u| u.0 == title).map_or(0, |u| u.1)
}

fn is_up(title: String, number: u32) {
    let mut up = UP.lock();
    up.retain(|u| u.0 != title);
    up.insert(0, (title, number));
    up.truncate(30);
}

/// Whether this desktop reads a little HTML in what a notice says (asked once).
async fn reads_markup(bus: &zbus::Connection) -> bool {
    static READS: tokio::sync::OnceCell<bool> = tokio::sync::OnceCell::const_new();
    *READS
        .get_or_init(|| async {
            let at = "org.freedesktop.Notifications";
            let r = bus.call_method(Some(at), "/org/freedesktop/Notifications", Some(at), "GetCapabilities", &()).await;
            // (One that doesn't say is taken for one that does: then what somebody wrote is only words whatever it is.)
            r.ok().and_then(|r| r.body().deserialize::<Vec<String>>().ok()).is_none_or(|c| c.iter().any(|c| c == "body-markup"))
        })
        .await
}

/// Shows it, or says in the log why it couldn't.
pub async fn show(title: String, text: String) {
    let sent = async {
        let bus = zbus::Connection::session().await?;
        let text = if reads_markup(&bus).await { plain(&text) } else { text };
        let hints: std::collections::HashMap<&str, zbus::zvariant::Value<'_>> = [("desktop-entry", zbus::zvariant::Value::from(pyr_proto::APP_ID))].into();
        let r = bus.call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            // (whose, in place of which, its icon, what it says, no buttons, whose it is again, the
            // desktop's own time)
            &(pyr_proto::APP_NAME, instead_of(&title), pyr_proto::APP_ID, title.as_str(), text.as_str(), Vec::<&str>::new(), hints, -1i32),
        )
        .await?;
        if let Ok(number) = r.body().deserialize::<u32>() {
            is_up(title.clone(), number);
        }
        Ok::<(), zbus::Error>(())
    };
    match tokio::time::timeout(std::time::Duration::from_secs(5), sent).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::info!("no notice from the desktop: {e}"),
        Err(_) => tracing::info!("no notice from the desktop: it didn't answer"),
    }
}

/// Most desktops read a little HTML in what a notice says, and what somebody wrote is only words: a link of theirs that said something else than where it goes is none.
fn plain(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_somebody_wrote_is_only_words() {
        assert_eq!(plain(r#"<a href="https://x">5 < 6 & up</a>"#), r#"&lt;a href="https://x"&gt;5 &lt; 6 &amp; up&lt;/a&gt;"#);
    }

    #[test]
    fn one_by_the_same_title_goes_in_its_place() {
        assert_eq!(instead_of("Mara in #trial"), 0);
        is_up("Mara in #trial".into(), 7);
        is_up("Theo".into(), 8);
        is_up("Mara in #trial".into(), 9);
        assert_eq!((instead_of("Mara in #trial"), instead_of("Theo")), (9, 8));
        (0..40).for_each(|n| is_up(format!("trial {n}"), n));
        assert!(instead_of("Theo") == 0 && UP.lock().len() == 30);
    }
}
