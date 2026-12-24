//! The small arrows by the microphone and headphones buttons, like Discord's: what's chosen for my voice,
//! and how loud, without opening Settings. It's all Settings → Voice & Video's, only nearer.

use eframe::egui::{self, Color32, Rect, Sense, pos2, vec2};
use pyr_engine::config::{NoiseSuppression, Settings};
use pyr_engine::state::AppState;

use crate::app::{Act, Dialog, PyrApp};
use crate::settings::{Slid, percent, slide};
use crate::{icons, menu, theme};

/// How big the buttons by my name are, and how wide an arrow is.
pub(crate) const SIDE: f32 = 28.0;
const ARROW: f32 = 15.0;
/// How wide they all are together: three, two arrows, and the gaps.
pub(crate) const BUTTONS: f32 = 3.0 * SIDE + 2.0 * ARROW + 4.0;

/// What noise suppression can be, as Settings names it.
const NOISE: [(NoiseSuppression, &str); 4] = [
    (NoiseSuppression::Off, "Off"),
    (NoiseSuppression::Standard, "Standard"),
    (NoiseSuppression::Strong, "Strong (AI)"),
    (NoiseSuppression::Isolation, "Voice isolation"),
];

/// A row that says what's chosen under what it is, and opens the others beside it.
fn chosen(ui: &mut egui::Ui, icon: menu::Icon, what: &str, now: &str, rows: impl FnOnce(&mut egui::Ui)) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    let open = egui::containers::menu::MenuState::from_ui(ui, |s, _| s.open_item == Some(egui::containers::menu::SubMenu::id_from_widget_id(resp.id)));
    let hot = resp.hovered();
    let (fill, ink, small) = if hot {
        (theme::EMBER(), theme::on_ember(), theme::on_ember())
    } else {
        (if open { theme::mix(theme::EMBER(), theme::SIDE(), 0.45) } else { Color32::TRANSPARENT }, theme::TEXT(), if open { theme::TEXT() } else { theme::MUTED() })
    };
    let p = ui.painter();
    p.rect_filled(r, theme::r(6), fill);
    icon(p, Rect::from_center_size(pos2(r.left() + 19.0, r.center().y), vec2(18.0, 18.0)), small);
    p.text(pos2(r.left() + 38.0, r.top() + 14.5), egui::Align2::LEFT_CENTER, what, theme::font(14.0), ink);
    let mut job = egui::text::LayoutJob::simple_singleline(now.to_string(), theme::font(12.0), small);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 70.0);
    let g = p.layout_job(job);
    p.galley(pos2(r.left() + 38.0, r.top() + 32.0 - g.size().y / 2.0), g, small);
    icons::chevron(p, Rect::from_center_size(pos2(r.right() - 15.0, r.center().y), vec2(10.0, 10.0)), small, -std::f32::consts::FRAC_PI_2);
    egui::containers::menu::SubMenu::new().show(ui, &resp, |ui| {
        menu::style(ui);
        rows(ui);
    });
}

/// The devices to choose from, the one in use marked. Returns the one picked (None: the default).
fn devices(ui: &mut egui::Ui, all: &[(String, String)], default: &str, now: &Option<String>) -> Option<Option<String>> {
    let mut picked = None;
    if crate::chat::menu_check(ui, None, default, now.is_none(), true).clicked() {
        picked = Some(None);
    }
    for (id, name) in all {
        if crate::chat::menu_check(ui, None, name, now.as_ref() == Some(id), true).clicked() {
            picked = Some(Some(id.clone()));
        }
    }
    picked
}

impl PyrApp {
    /// The arrow by the microphone's button (`mic`) or the headphones', and what it opens.
    pub(crate) fn quick_voice(&mut self, ui: &mut egui::Ui, st: &AppState, mic: bool, acts: &mut Vec<Act>) {
        let id = egui::Id::new(("quick-voice", mic));
        let open = egui::Popup::is_id_open(ui.ctx(), id);
        let (r, resp) = ui.allocate_exact_size(vec2(ARROW, SIDE), Sense::click());
        let hot = resp.hovered() || open;
        if hot {
            ui.painter().rect_filled(r, theme::r(6), theme::ELEV());
        }
        // (Up, as that's where it opens; down once it has.)
        let turn = std::f32::consts::PI * (1.0 - ui.ctx().animate_bool_with_time(id.with("turn"), open, 0.12));
        icons::chevron(ui.painter(), Rect::from_center_size(r.center(), vec2(9.0, 9.0)), if hot { theme::TEXT() } else { theme::MUTED() }, turn);
        let resp = resp.on_hover_text(if mic { "Input options" } else { "Output options" });
        if resp.clicked() {
            acts.push(Act::RefreshDevices);
        }
        let popup = egui::Popup::menu(&resp).id(id).align(egui::RectAlign::TOP_START).gap(10.0).width(256.0);
        popup.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.voice_options(ui, st, mic, acts));
    }

    /// The same, right-clicking `button` itself (compact mode's, which have no arrows).
    pub(crate) fn quick_voice_on(&mut self, button: &egui::Response, st: &AppState, mic: bool, acts: &mut Vec<Act>) {
        if button.secondary_clicked() {
            acts.push(Act::RefreshDevices);
        }
        // (Over it, as the arrows' is, not where the pointer happens to be.)
        let popup = egui::Popup::menu(button).open_memory(button.secondary_clicked().then_some(egui::SetOpenCommand::Toggle)).align(egui::RectAlign::TOP_START).gap(12.0).width(256.0);
        popup.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.voice_options(ui, st, mic, acts));
    }

    /// What my voice (`mic`) or everyone's goes through, and how loud.
    fn voice_options(&mut self, ui: &mut egui::Ui, st: &AppState, mic: bool, acts: &mut Vec<Act>) {
        menu::style(ui);
        ui.set_width(256.0);
        let set = &st.settings;
        let (all, default, now) = if mic {
            (&st.devices.inputs, &st.devices.default_input, &set.input_device)
        } else {
            (&st.devices.outputs, &st.devices.default_output, &set.output_device)
        };
        let default = default.as_ref().map_or("Default".to_string(), |d| format!("Default: {d}"));
        let using = now.as_ref().and_then(|n| all.iter().find(|d| d.0 == *n)).map_or(default.as_str(), |d| d.1.as_str());
        let icon: menu::Icon = if mic { |p, r, c| icons::mic(p, r, c, false) } else { |p, r, c| icons::headphones(p, r, c, false) };
        chosen(ui, icon, if mic { "Input device" } else { "Output device" }, using, |ui| {
            if let Some(device) = devices(ui, all, &default, now) {
                let set = set.clone();
                acts.push(Act::Settings(if mic { Settings { input_device: device, ..set } } else { Settings { output_device: device, ..set } }));
                ui.close();
            }
        });
        if mic {
            let using = NOISE.iter().find(|n| n.0 == set.noise_suppression).map_or("", |n| n.1);
            chosen(ui, icons::waveform, "Noise suppression", using, |ui| {
                for (mode, name) in NOISE {
                    if crate::chat::menu_check(ui, None, name, mode == set.noise_suppression, true).clicked() {
                        acts.push(Act::Settings(Settings { noise_suppression: mode, ..set.clone() }));
                        ui.close();
                    }
                }
            });
        }
        ui.separator();
        let volume = if mic { set.input_gain } else { set.output_volume };
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(egui::RichText::new(if mic { "Input volume" } else { "Output volume" }).font(theme::font(14.0)).color(theme::TEXT()));
        });
        // (Heard as it's dragged, kept when let go of, as in Settings.)
        let (volume, save) = match slide(ui, ("quick-volume", mic), volume * 100.0, 0.0..=200.0, 1.0, Some(100.0), percent) {
            Slid::Live(v) => (v / 100.0, false),
            Slid::Done(v) => (v / 100.0, true),
            Slid::No => (-1.0, false),
        };
        if volume >= 0.0 {
            acts.push(if mic { Act::InputGain { gain: volume, save } } else { Act::OutputVolume { volume, save } });
            if save && !mic {
                acts.push(Act::TestOutput { beep: true });
            }
        }
        ui.separator();
        if menu::item(ui, icons::gear, "Voice settings").clicked() {
            self.ui.dialog = Some(Dialog::Settings { tab: 1 });
            ui.close();
        }
    }
}
