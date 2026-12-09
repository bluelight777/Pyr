//! (0.16.19) Linux: the microphones and speakers as the sound server has them, by its names for
//! them, the way Discord lists them. Blue, with Prog's Omarchy beside Discord: "please make Pyr
//! work the same way as Discord, as you can see on Prog's Omarchy he see's too many virtual
//! devices. Make it work more like Discord, it should use the same input devices as Discord".
//! ALSA's list (cpal's) named ALSA's plugins: "Discard all samples (playback) or generate zero
//! samples (capture)", three rate converters, JACK, OSS, PipeWire, PulseAudio, Speex; not one
//! of the microphones behind them. So the server (PulseAudio, or PipeWire through its PulseAudio
//! side, as on Omarchy) is asked for its sinks and its sources (not a sink's monitor: Discord
//! leaves those out too), and each is opened through ALSA's plugin for the server, by name
//! (`pipewire:NODE=<name>` where PipeWire's plugin is there, else `pulse:DEVICE=<name>`, which
//! vendor/cpal opens as asked): the plugin the default device goes through, aimed at one device.
//! Where there's no server to ask, ALSA's list stays, without its plugins that aren't devices.

use std::ffi::CString;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::time::Duration;

/// The server's devices: (id, name) for its microphones and its speakers, and the names of its
/// default ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerDevices {
    pub inputs: Vec<(String, String)>,
    pub outputs: Vec<(String, String)>,
    pub default_input: Option<String>,
    pub default_output: Option<String>,
}

/// Which of ALSA's plugins reaches the server's devices one by one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    PipeWire,
    Pulse,
}

/// What the server said: its name, its default sink and source, and its sinks (name,
/// description) and sources (name, description, the monitor of a sink).
#[derive(Clone, Debug, Default)]
pub struct Said {
    pub server: String,
    pub default_sink: Option<String>,
    pub default_source: Option<String>,
    pub sinks: Vec<(String, Option<String>)>,
    pub sources: Vec<(String, Option<String>, bool)>,
}

/// cpal's id ("alsa:" and the PCM ALSA opens) for the server's device `name` through `via`; none
/// for a name ALSA's arguments can't carry (a quote or a backslash in it).
pub fn device_id(via: Via, name: &str) -> Option<String> {
    if name.is_empty() || name.contains(['"', '\\']) {
        return None;
    }
    let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    let value = if plain { name.to_string() } else { format!("\"{name}\"") };
    Some(match via {
        Via::PipeWire => format!("alsa:pipewire:NODE={value}"),
        Via::Pulse => format!("alsa:pulse:DEVICE={value}"),
    })
}

/// The lists from what the server said, through ALSA's PipeWire plugin when the server is
/// PipeWire and the plugin's there (`alsa_has`: ALSA has a PCM of that name), else its PulseAudio
/// one; none when ALSA has neither (nothing could open the server's devices one by one).
pub fn from_said(said: &Said, alsa_has: impl Fn(&str) -> bool) -> Option<ServerDevices> {
    let via = if said.server.contains("PipeWire") && alsa_has("pipewire") {
        Via::PipeWire
    } else if alsa_has("pulse") {
        Via::Pulse
    } else {
        return None;
    };
    let shown = |name: &str, desc: &Option<String>| desc.clone().filter(|d| !d.trim().is_empty()).unwrap_or_else(|| name.to_string());
    let outputs: Vec<(String, String)> = said.sinks.iter().filter_map(|(name, desc)| Some((device_id(via, name)?, shown(name, desc)))).collect();
    let inputs: Vec<(String, String)> =
        said.sources.iter().filter(|(_, _, monitor)| !monitor).filter_map(|(name, desc, _)| Some((device_id(via, name)?, shown(name, desc)))).collect();
    let default_output = said.default_sink.as_ref().and_then(|d| said.sinks.iter().find(|(n, _)| n == d)).map(|(n, desc)| shown(n, desc));
    let default_input = said.default_source.as_ref().and_then(|d| said.sources.iter().find(|(n, _, _)| n == d)).map(|(n, desc, _)| shown(n, desc));
    Some(ServerDevices { inputs, outputs, default_input, default_output })
}

/// Asked of the server, if there's one: a second and a half at most (one that doesn't answer
/// leaves ALSA's list), on a connection of its own that's closed after, answer or not. (Closing
/// it is what ends the client's thread, which would otherwise wait on it for good, holding one
/// of the server's connections each time the devices are looked for.)
pub fn ask() -> Option<Said> {
    let path = pulseaudio::socket_path_from_env()?;
    let socket = UnixStream::connect(&path).map_err(|e| tracing::debug!("devices: no sound server at {} ({e})", path.display())).ok()?;
    let closer = socket.try_clone().ok()?;
    let (tx, rx) = std::sync::mpsc::channel();
    let asked = std::thread::Builder::new().name("pyr-devices".into()).spawn(move || {
        let _ = tx.send(ask_on(socket));
    });
    let said = match asked.map(|_| rx.recv_timeout(Duration::from_millis(1500))) {
        Ok(Ok(said)) => said,
        Ok(Err(_)) => {
            tracing::warn!("devices: the sound server didn't answer; ALSA's list instead");
            None
        }
        Err(_) => None,
    };
    let _ = closer.shutdown(Shutdown::Both);
    said
}

fn ask_on(socket: UnixStream) -> Option<Said> {
    use futures::executor::block_on;
    let text = |s: &CString| s.to_string_lossy().into_owned();
    let cookie = pulseaudio::cookie_path_from_env().and_then(|p| std::fs::read(p).ok());
    let client = pulseaudio::Client::new_unix(c"Pyr", socket, cookie).map_err(|e| tracing::debug!("devices: the sound server didn't let Pyr in ({e})")).ok()?;
    let info = block_on(client.server_info()).ok()?;
    let sinks = block_on(client.list_sinks()).ok()?;
    let sources = block_on(client.list_sources()).ok()?;
    Some(Said {
        server: info.server_name.as_ref().map(text).unwrap_or_default(),
        default_sink: info.default_sink_name.as_ref().map(text),
        default_source: info.default_source_name.as_ref().map(text),
        sinks: sinks.iter().map(|s| (text(&s.name), s.description.as_ref().map(text))).collect(),
        sources: sources.iter().map(|s| (text(&s.name), s.description.as_ref().map(text), s.monitor_of_sink_index.is_some())).collect(),
    })
}

/// ALSA's plugins that aren't microphones or speakers (cpal lists every PCM ALSA has a hint
/// for): discarding everything (null), rate converters, Speex's processing, mixing up or down,
/// AC3 encoding, USB streams, OSS.
pub fn not_a_device(id: &str) -> bool {
    let pcm = id.strip_prefix("alsa:").unwrap_or(id);
    let name = pcm.split(':').next().unwrap_or(pcm);
    matches!(name, "null" | "lavrate" | "samplerate" | "speexrate" | "speex" | "upmix" | "vdownmix" | "a52" | "usb_stream" | "oss")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said() -> Said {
        Said {
            server: "PulseAudio (on PipeWire 1.4.9)".into(),
            default_sink: Some("alsa_output.usb-AB13X_USB_Audio-00.analog-stereo".into()),
            default_source: Some("alsa_input.pci-0000_0b_00.6.analog-stereo".into()),
            sinks: vec![
                ("alsa_output.pci-0000_0b_00.6.analog-stereo".into(), Some("Ryzen HD Audio Controller Analog Stereo".into())),
                ("alsa_output.usb-AB13X_USB_Audio-00.analog-stereo".into(), Some("AB13X USB Audio Analog Stereo".into())),
            ],
            sources: vec![
                ("alsa_output.pci-0000_0b_00.6.analog-stereo.monitor".into(), Some("Monitor of Ryzen HD Audio Controller Analog Stereo".into()), true),
                ("alsa_input.pci-0000_0b_00.6.analog-stereo".into(), Some("Ryzen HD Audio Controller Analog Stereo".into()), false),
                ("alsa_input.usb-Brooklyn_DAC-00.analog-surround-40".into(), Some("Brooklyn DAC Analog Surround 4.0".into()), false),
                ("effect_output.dictation filtered".into(), Some("Dictation-filtered".into()), false),
                ("alsa_input.usb-AB13X_USB_Audio-00.analog-stereo".into(), None, false),
            ],
        }
    }

    /// Prog's Omarchy as Discord shows it: its microphones by their names (a sink's monitor left
    /// out, a filter's own source in), its speakers, and which are the defaults; each opened
    /// through PipeWire's ALSA plugin by its name.
    #[test]
    fn the_servers_devices_as_discord_lists_them() {
        let d = from_said(&said(), |pcm| pcm == "pipewire" || pcm == "pulse").unwrap();
        let names: Vec<&str> = d.inputs.iter().map(|(_, n)| n.as_str()).collect();
        assert_eq!(names, ["Ryzen HD Audio Controller Analog Stereo", "Brooklyn DAC Analog Surround 4.0", "Dictation-filtered", "alsa_input.usb-AB13X_USB_Audio-00.analog-stereo"]);
        assert_eq!(d.inputs[0].0, "alsa:pipewire:NODE=alsa_input.pci-0000_0b_00.6.analog-stereo");
        assert_eq!(d.inputs[2].0, "alsa:pipewire:NODE=\"effect_output.dictation filtered\"", "a name with a space in quotes");
        assert_eq!(d.outputs.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>(), ["Ryzen HD Audio Controller Analog Stereo", "AB13X USB Audio Analog Stereo"]);
        assert_eq!(d.default_input.as_deref(), Some("Ryzen HD Audio Controller Analog Stereo"));
        assert_eq!(d.default_output.as_deref(), Some("AB13X USB Audio Analog Stereo"));
    }

    /// PulseAudio itself, or PipeWire without its ALSA plugin: through PulseAudio's; neither
    /// plugin, no list (ALSA's stays).
    #[test]
    fn through_whichever_plugin_alsa_has() {
        let mut s = said();
        let d = from_said(&s, |pcm| pcm == "pulse").unwrap();
        assert_eq!(d.outputs[0].0, "alsa:pulse:DEVICE=alsa_output.pci-0000_0b_00.6.analog-stereo");
        s.server = "pulseaudio".into();
        let d = from_said(&s, |pcm| pcm == "pipewire" || pcm == "pulse").unwrap();
        assert!(d.outputs[0].0.starts_with("alsa:pulse:DEVICE="), "PulseAudio: its own plugin");
        assert_eq!(from_said(&s, |_| false), None);
        assert_eq!(device_id(Via::Pulse, "has\"quote"), None);
        assert_eq!(device_id(Via::Pulse, ""), None);
    }

    #[test]
    fn alsas_plugins_that_arent_devices() {
        for id in ["alsa:null", "alsa:lavrate", "alsa:samplerate", "alsa:speexrate", "alsa:speex", "alsa:upmix", "alsa:vdownmix", "alsa:oss", "alsa:a52"] {
            assert!(not_a_device(id), "{id}");
        }
        for id in ["alsa:default", "alsa:pipewire", "alsa:pulse", "alsa:jack", "alsa:sysdefault:CARD=PCH", "alsa:hw:CARD=0,DEV=0", "alsa:plughw:CARD=0,DEV=0"] {
            assert!(!not_a_device(id), "{id}");
        }
    }
}
