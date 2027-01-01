//! Simple and advanced mode: what the simple one leaves out. It is only about what is shown:
//! profiles keep and run everything in both, and [`in_use`] tells what is out of sight.

use eframe::egui::{self, RichText};
use gob_core::Profile;
use gob_i18n::I18n;

use crate::style;

/// Whether the simple mode offers this kind of action (its id in profiles).
pub fn basic_action(kind: &str) -> bool {
    matches!(
        kind,
        "root"
            | "map-to-vjoy"
            | "map-to-gamepad"
            | "map-to-keyboard"
            | "map-to-mouse"
            | "response-curve"
            // The welcome's Xbox controllers have a throttle on both triggers.
            | "split-axis"
            | "hat-buttons"
            | "description"
    )
}

/// Names of what `profile` has that only the advanced mode shows.
pub fn in_use(profile: &Profile, i18n: &I18n) -> Vec<String> {
    let events =
        (profile.inputs.iter()).any(|b| gob_core::is_event_binding(&b.device_id, &b.input_type));
    let parts = [
        (profile.modes.len() > 1, "modes-title"),
        (!profile.modifiers.is_empty(), "modifiers-edit"),
        (!profile.scripts.children.is_empty(), "nav-label-scripts"),
        (!profile.voice_commands.is_empty(), "voice-device"),
        (!profile.osc_inputs.is_empty(), "osc-device"),
        (events, "events-device"),
        (!profile.logical_inputs().is_empty(), "logical-device"),
    ];
    let mut names: Vec<String> = (parts.iter())
        .filter(|(used, _)| *used)
        .map(|(_, key)| i18n.tr(key))
        .collect();
    for a in profile.library.iter().filter(|a| !basic_action(&a.kind)) {
        let name = crate::action_editor::kind_name(i18n, &a.kind);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// "Simple [lever] Advanced", for a right-to-left row: the mode clicked, if any.
pub fn switch(ui: &mut egui::Ui, i18n: &I18n, advanced: bool) -> Option<bool> {
    let tip = ["simple", "advanced"].map(|m| {
        let (name, hint) = (format!("view-{m}"), format!("view-{m}-hint"));
        format!("{}: {}", i18n.tr(&name), i18n.tr(&hint))
    });
    let mut on = advanced;
    let lever = ui.add(style::switch(&mut on, i18n.tr("view-advanced")));
    lever.on_hover_text(tip.join("\n"));
    let mut text = RichText::new(i18n.tr("view-simple"));
    if !advanced {
        text = text.color(style::accent(ui));
    }
    let simple = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
    if simple.on_hover_text(&tip[0]).clicked() {
        on = false;
    }
    (on != advanced).then_some(on)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gob_core::{Action, NewAction};

    #[test]
    fn a_profile_says_what_the_simple_mode_hides_and_stays_as_it_is() {
        let i18n = I18n::new(crate::LANGUAGES, None);
        let mut p = Profile::default();
        assert!(in_use(&p, &i18n).is_empty());
        for kind in [NewAction::MapToKeyboard, NewAction::Macro, NewAction::Macro] {
            p.library.push(Action::new(&kind));
        }
        p.modes.push(gob_core::Mode {
            name: "Landing".into(),
            parent: None,
            color: None,
        });
        assert_eq!(in_use(&p, &i18n), ["Modes", "Macro"]);
        assert_eq!((p.library.len(), p.modes.len()), (3, 2));
    }
}
