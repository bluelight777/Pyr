//! (0.16.25) A notice from the desktop itself on Linux (GNOME's, KDE's, mako's on Hyprland...), for what's
//! worth saying when Pyr isn't in front: a new Pyr out. By the freedesktop notifications every desktop has,
//! over the session's bus; a desktop with nothing to show them says nothing, and nor does Pyr.

use ashpd::zbus;

/// Shows it, or says in the log why it couldn't.
pub async fn show(title: String, text: String) {
    let sent = async {
        let bus = zbus::Connection::session().await?;
        let hints: std::collections::HashMap<&str, zbus::zvariant::Value<'_>> = [("desktop-entry", zbus::zvariant::Value::from(pyr_proto::APP_ID))].into();
        bus.call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            // (whose, in place of none, its icon, what it says, no buttons, whose it is again, the
            // desktop's own time)
            &(pyr_proto::APP_NAME, 0u32, pyr_proto::APP_ID, title.as_str(), text.as_str(), Vec::<&str>::new(), hints, -1i32),
        )
        .await?;
        Ok::<(), zbus::Error>(())
    };
    match tokio::time::timeout(std::time::Duration::from_secs(5), sent).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::info!("no notice from the desktop: {e}"),
        Err(_) => tracing::info!("no notice from the desktop: it didn't answer"),
    }
}
