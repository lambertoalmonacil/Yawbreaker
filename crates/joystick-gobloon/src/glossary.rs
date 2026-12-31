//! Explains the app's words: the pointer resting on a known one, in any window, shows what it
//! means. Found by the text on screen, so no label has to ask for it; a widget's own tooltip wins.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui;
use egui::{Rect, Shape};
use gob_i18n::I18n;

/// The explanation (`help-<name>`) and the labels it explains.
const TERMS: &[(&str, &[&str])] = &[
    ("hiding", &["nav-hidhide"]),
    ("activate", &["action-activate", "switch-activate"]),
    ("deactivate", &["action-deactivate"]),
    ("active", &["title-active"]),
    ("inactive", &["title-inactive"]),
    ("modifiers", &["modifiers-edit"]),
    ("modes", &["modes-edit", "modes-title", "label-mode"]),
    ("inherits", &["modes-parent"]),
    ("inputs", &["section-inputs"]),
    ("actions", &["section-actions"]),
    (
        "axis",
        &["input-axis-kind", "vjoy-axes", "device-info-axes"],
    ),
    (
        "button",
        &["input-button-kind", "vjoy-buttons", "device-info-buttons"],
    ),
    ("hat", &["input-hat-kind", "vjoy-hats", "device-info-hats"]),
    ("axis-x", &["vjoy-axis-1"]),
    ("axis-y", &["vjoy-axis-2"]),
    ("axis-z", &["vjoy-axis-3"]),
    (
        "axis-rotation",
        &["vjoy-axis-4", "vjoy-axis-5", "vjoy-axis-6"],
    ),
    ("axis-slider", &["vjoy-axis-7"]),
    ("axis-dial", &["vjoy-axis-8"]),
    ("vjoy", &["lane-type-vjoy"]),
    ("gamepad", &["lane-type-gamepad", "game-gamepad"]),
    ("logical", &["logical-device", "game-logical"]),
    ("act-vjoy", &["kind-map-to-vjoy"]),
    ("act-gamepad", &["kind-map-to-gamepad"]),
    ("act-logical", &["kind-map-to-logical-device"]),
    ("act-keyboard", &["kind-map-to-keyboard"]),
    ("act-mouse", &["kind-map-to-mouse"]),
    ("act-curve", &["kind-response-curve"]),
    ("act-mode", &["kind-change-mode"]),
    ("act-tempo", &["kind-tempo"]),
    ("act-double-tap", &["kind-double-tap"]),
    ("act-chain", &["kind-chain"]),
    ("act-toggle", &["kind-smart-toggle"]),
    ("act-delay", &["kind-delay"]),
    ("act-macro", &["kind-macro"]),
    ("act-condition", &["kind-condition"]),
    ("act-split", &["kind-split-axis"]),
    ("act-zones", &["kind-axis-zones"]),
    ("act-merge", &["kind-merge-axis"]),
    ("act-delta", &["kind-axis-delta"]),
    ("act-dual-deadzone", &["kind-dual-axis-deadzone"]),
    ("act-hat", &["kind-hat-buttons"]),
    ("act-button-axis", &["kind-button-axis"]),
    ("act-pause", &["kind-pause-resume"]),
    ("act-run", &["kind-run-command"]),
    ("act-load", &["kind-load-profile"]),
    ("act-sound", &["kind-play-sound"]),
    ("act-speech", &["kind-text-to-speech"]),
    ("act-voice", &["kind-voice-input"]),
    ("act-led", &["kind-light-led"]),
    ("act-osc", &["kind-send-osc"]),
    ("act-description", &["kind-description"]),
    ("deadzone", &["edit-deadzone"]),
    ("invert", &["edit-inverted", "edit-invert"]),
    ("long-threshold", &["edit-threshold"]),
    ("absolute", &["vjoy-absolute"]),
    ("relative", &["vjoy-relative"]),
    ("mouse-ramp", &["mouse-time-to-max"]),
    ("merge-deflection", &["merge-maximum-deflection"]),
    ("merge-center", &["merge-closest-to-center"]),
    ("curve-type", &["curve-type"]),
    ("curve-linear", &["curve-linear"]),
    ("curve-cubic", &["curve-cubic"]),
    ("curve-monotone", &["curve-monotone"]),
    ("curve-bezier", &["curve-bezier"]),
    ("curve-point", &["curve-point"]),
    ("curve-handle", &["curve-handle"]),
    ("hat-continuous", &["vjoy-hat-continuous"]),
    ("hat-discrete", &["vjoy-hat-discrete"]),
    ("ffb", &["vjoy-ffb"]),
    ("ffb-constant", &["vjoy-ffb-const"]),
    ("ffb-ramp", &["vjoy-ffb-ramp"]),
    (
        "ffb-wave",
        &[
            "vjoy-ffb-sq",
            "vjoy-ffb-sine",
            "vjoy-ffb-tr",
            "vjoy-ffb-stup",
            "vjoy-ffb-stdn",
        ],
    ),
    ("ffb-spring", &["vjoy-ffb-spr"]),
    ("ffb-damper", &["vjoy-ffb-dm"]),
    ("ffb-inertia", &["vjoy-ffb-inr"]),
    ("ffb-friction", &["vjoy-ffb-fric"]),
    ("driver", &["vjoy-enabled", "vjoy-disabled"]),
    ("vid", &["device-info-vid"]),
    ("pid", &["device-info-pid", "vjoy-product"]),
    ("joystick-id", &["device-info-joystick-id"]),
    ("guid", &["device-info-guid"]),
    ("raw", &["calibration-raw"]),
    ("with-center", &["calibration-with-center"]),
    ("keep-alive", &["settings-group-keep-alive"]),
    ("log", &["settings-group-log"]),
    ("speech-model", &["settings-voice-model"]),
    ("overlay", &["settings-overlay"]),
    ("latency", &["settings-overlay-latency"]),
    ("usage", &["settings-overlay-usage"]),
    ("osc", &["settings-group-osc"]),
    ("event-start", &["event-start"]),
    ("event-stop", &["event-stop"]),
    ("event-enter", &["event-enter"]),
    ("event-leave", &["event-leave"]),
    ("wiring", &["game-tab-wiring"]),
    ("in-game", &["game-tab-list"]),
    ("game-outputs", &["game-col-outputs"]),
    ("game-actions", &["game-col-actions"]),
    ("variables", &["scripts-variables"]),
    ("map-controls", &["subst-title"]),
];

/// Label (as [`plain`] makes it) -> explanation, in the language of the app.
#[derive(Clone, Default)]
struct Words {
    language: String,
    help: Arc<HashMap<String, String>>,
}

impl Words {
    fn new(i18n: &I18n) -> Self {
        let mut help = HashMap::new();
        for (name, labels) in TERMS {
            let text = i18n.tr(&format!("help-{name}"));
            for label in *labels {
                help.entry(plain(&i18n.tr(label)))
                    .or_insert_with(|| text.clone());
            }
        }
        Self {
            language: i18n.language().to_owned(),
            help: Arc::new(help),
        }
    }

    /// The whole of `text`, or what stands before its number ("vJoy #1 B5", "Button 3").
    fn find(&self, text: &str) -> Option<&String> {
        let text = plain(text);
        self.help.get(&text).or_else(|| {
            let number = text.find(|c: char| c.is_ascii_digit())?;
            self.help.get(&plain(&text[..number]))
        })
    }
}

/// Lower case, without the icon, colon or dots around it.
fn plain(text: &str) -> String {
    text.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

fn words_id() -> egui::Id {
    egui::Id::unique("glossary-words")
}

fn words(ctx: &egui::Context) -> Words {
    ctx.data(|d| d.get_temp(words_id())).unwrap_or_default()
}

/// Once per frame: follows the language.
pub fn update(ctx: &egui::Context, i18n: &I18n) {
    // Added once: egui skips a plugin it has.
    ctx.add_plugin(Explain::default());
    if words(ctx).language != i18n.language() {
        ctx.data_mut(|d| d.insert_temp(words_id(), Words::new(i18n)));
    }
}

/// A tooltip that only names a thing, with its explanation under the name.
pub fn explain(ctx: &egui::Context, tooltip: &str) -> String {
    match words(ctx).help.get(&plain(tooltip)) {
        Some(help) => format!("{tooltip}\n{help}"),
        None => tooltip.to_owned(),
    }
}

#[derive(Default)]
struct Explain {
    /// The word explained now, and when that was last drawn (egui's clock).
    open: Option<Rect>,
    drawn: f64,
}

impl egui::Plugin for Explain {
    fn debug_name(&self) -> &'static str {
        "glossary"
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let (now, pos, still, down) = ctx.input(|i| {
            let p = &i.pointer;
            (
                i.time,
                p.hover_pos(),
                p.time_since_last_movement(),
                p.any_down(),
            )
        });
        let open = self.open.take();
        // A tooltip drawn in this pass by a widget (not by an earlier pass of this frame).
        let taken = egui::Tooltip::seconds_since_last_tooltip(&ctx) == 0.0 && self.drawn != now;
        let Some(pos) = pos.filter(|_| !down && !taken) else {
            return;
        };
        let delay = ctx.global_style().interaction.tooltip_delay;
        if !open.is_some_and(|r| r.contains(pos)) && still < delay {
            let left = std::time::Duration::from_secs_f32(delay - still);
            ctx.request_repaint_after(left);
            return;
        }
        let Some(layer) = ctx.layer_id_at(pos) else {
            return;
        };
        let words = words(&ctx);
        // The last one painted is on top.
        let found = ctx.graphics(|g| {
            g.get(layer)?
                .all_entries()
                .filter(|s| s.clip_rect.contains(pos))
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) => Some((t.visual_bounding_rect().expand(2.0), t)),
                    _ => None,
                })
                .filter(|(rect, _)| rect.contains(pos))
                .last()
                .and_then(|(rect, t)| Some((rect, words.find(t.galley.text())?.clone())))
        });
        if let Some((rect, help)) = found {
            egui::Tooltip::always_open(ctx, layer, egui::Id::unique("glossary"), rect)
                .show(|ui| ui.label(help));
            self.open = Some(rect);
            self.drawn = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn every_label_has_one_meaning_in_every_language() {
        for (code, _) in crate::LANGUAGES {
            let mut i18n = I18n::new(crate::LANGUAGES, None);
            i18n.set_language(code);
            let mut seen = HashMap::new();
            for (name, labels) in TERMS {
                assert_ne!(i18n.tr(&format!("help-{name}")), format!("help-{name}"));
                for label in *labels {
                    let text = i18n.tr(label);
                    assert_ne!(&text, label);
                    let other = seen.insert(plain(&text), name);
                    assert!(
                        other.is_none_or(|o| o == name),
                        "{code}: {text} = {name}, {other:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_word_under_the_pointer_is_explained_unless_it_has_a_tooltip() {
        let i18n = I18n::new(crate::LANGUAGES, None);
        let help = i18n.tr("help-deadzone");
        let shown = |own_tooltip: bool, word: &'static str| {
            let i18n = I18n::new(crate::LANGUAGES, None);
            let mut h = egui_kittest::Harness::new_ui(move |ui| {
                update(ui.ctx(), &i18n);
                let r = ui.label(word);
                if own_tooltip {
                    r.on_hover_text("own");
                }
            });
            h.run_steps(2);
            h.get_by_label(word).hover();
            h.run_steps(60);
            h.query_by_label(&help).is_some()
        };
        assert!(shown(false, "- DEADZONE:"));
        assert!(!shown(true, "Deadzone"));
        assert!(!shown(false, "Landing gear"));
        let words = Words::new(&i18n);
        assert_eq!(
            words.find("vJoy #1 B5"),
            Some(&i18n.tr("help-vjoy")),
            "a number after the word"
        );
        assert!(words.find("7").is_none());
    }
}
