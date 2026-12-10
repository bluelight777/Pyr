# Pyr's copy of cpal 0.18.2

crates.io's cpal 0.18.2 (Apache-2.0), with one thing added (Pyr 0.16.19): ALSA's `device_by_id`
opens a device of the sound server's by its name through ALSA's PipeWire or PulseAudio plugin
(`pipewire:NODE=<name>`, `pulse:DEVICE=<name>`), so Pyr lists and opens the microphones and
speakers the server has, as Discord does, rather than ALSA's plugins (src/host/alsa/mod.rs,
`is_server_device`). Patched in by Pyr's Cargo.toml. Part of the voice call (locked, see CLAUDE.md).
