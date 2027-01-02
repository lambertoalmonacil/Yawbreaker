//! The tours: what each step points at, shows and says. Parts are i18n keys of texts on screen,
//! or "@..." marks; the texts said are i18n keys too, some of them the tooltips of what is shown.

use crate::app::Page;
use crate::settings_view::SettingsTab;
use crate::style::icon;

/// What the window shows during a step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    Page(Page),
    Settings(SettingsTab),
    /// The Profile page with the sample controller's picture.
    Profile,
    /// The sample's input (type, id) with its actions.
    Input(&'static str, u32),
    /// The sample on the Calibration page.
    Calibration,
    /// The sample's script.
    Script,
}

pub struct Tour {
    pub name: &'static str,
    pub glyph: &'static str,
    pub page: Page,
    /// Over the whole program, not for `page` alone.
    pub general: bool,
    pub advanced: bool,
    pub steps: &'static [Step],
}

pub struct Step {
    title: Option<&'static str>,
    pub text: &'static [&'static str],
    pub at: &'static [&'static str],
    /// Room to light to the right of and under what `at` finds.
    pub more: (f32, f32),
    /// Changes what is shown from this step on.
    pub scene: Option<Scene>,
    /// Only in the advanced mode.
    pub advanced: bool,
}

const fn step(at: &'static [&'static str], text: &'static [&'static str]) -> Step {
    Step {
        title: None,
        text,
        at,
        more: (0.0, 0.0),
        scene: None,
        advanced: false,
    }
}

impl Step {
    const fn title_is(mut self, title: &'static str) -> Self {
        self.title = Some(title);
        self
    }

    const fn more(mut self, right: f32, under: f32) -> Self {
        self.more = (right, under);
        self
    }

    const fn on(mut self, scene: Scene) -> Self {
        self.scene = Some(scene);
        self
    }

    const fn advanced(mut self) -> Self {
        self.advanced = true;
        self
    }

    /// The name of what it points at, unless it has a title of its own.
    pub fn title(&self) -> &'static str {
        self.title.or(self.at.first().copied()).unwrap_or_default()
    }
}

const fn tour(name: &'static str, glyph: &'static str, page: Page, steps: &'static [Step]) -> Tour {
    Tour {
        name,
        glyph,
        page,
        general: false,
        advanced: false,
        steps,
    }
}

#[rustfmt::skip]
pub static TOURS: [Tour; 13] = [
    Tour {
        general: true,
        advanced: false,
        ..tour("tour-general", icon::COMPASS, Page::Devices, &[
            step(&[], &["tour-hello-text"]).title_is("tour-hello"),
            step(&["nav-label-devices", "nav-label-settings"], &["tour-pages-text"]).title_is("tour-pages"),
            step(&["nav-label-devices"], &["help-page-devices", "tour-devices-text"]).on(Scene::Profile),
            step(&["nav-label-apps"], &["help-page-apps"]).on(Scene::Page(Page::Apps)).advanced(),
            step(&["nav-label-vjoy"], &["help-page-vjoy"]).on(Scene::Page(Page::VJoy)),
            step(&["nav-label-viewer"], &["help-page-viewer"]).on(Scene::Page(Page::Viewer)),
            step(&["nav-label-gallery"], &["help-page-gallery"]).on(Scene::Page(Page::Gallery)),
            step(&["nav-label-calibration"], &["help-page-calibration"]).on(Scene::Calibration),
            step(&["nav-label-scripts"], &["help-page-scripts"]).on(Scene::Script).advanced(),
            step(&["nav-label-game"], &["help-page-game"]).on(Scene::Page(Page::Game)),
            step(&["nav-label-settings"], &["help-page-settings"]).on(Scene::Page(Page::Settings)),
            step(&["view-simple", "view-advanced"], &["tour-mode-text"]).title_is("tour-mode").on(Scene::Profile),
            step(&["tb-check"], &["tour-check-text"]),
            step(&["tb-hiding"], &["help-hiding"]),
            step(&["tb-activate"], &["help-activate", "tour-activate-text"]),
            step(&["@status"], &["tour-status-text"]).title_is("tour-status"),
            step(&["tb-tutorial"], &["tour-again-text"]),
        ])
    },
    Tour {
        general: false,
        advanced: false,
        ..tour("tour-profile", icon::JOYSTICK, Page::Devices, &[
            step(&["nav-label-devices"], &["help-page-devices"]).on(Scene::Profile),
            step(&["tb-wizard"], &["tour-wizard-text"]),
            step(&["tb-new", "tb-open", "tb-save", "tb-save-as"], &["tour-files-text"]).title_is("tour-files"),
            step(&["tb-share"], &["tour-share-text"]),
            step(&["tb-undo", "tb-redo"], &["tour-undo-text"]).title_is("tour-undo"),
            step(&["@tabs"], &["tour-tabs-text"]).title_is("tour-tabs"),
            step(&["devices-as-both", "devices-as-picture", "devices-as-list"], &["tour-layout-text"]).title_is("tour-layout"),
            step(&["@inputs"], &["help-inputs", "tour-inputs-text"]).title_is("section-inputs"),
            step(&["@picture"], &["tour-picture-text"]).title_is("tour-picture"),
            step(&["sheet-make"], &["sheet-make-tip"]),
            step(&["@actions"], &["help-actions", "tour-actions-text"]).title_is("section-actions").on(Scene::Input("button", 1)),
            step(&["modifiers-edit"], &["help-modifiers", "tour-modifiers-text"]).advanced(),
            step(&["modes-edit"], &["help-modes", "tour-modes-text"]).advanced(),
        ])
    },
    Tour {
        general: false,
        advanced: false,
        ..tour("tour-buttons", icon::TARGET, Page::Devices, &[
            step(&["kind-map-to-vjoy"], &["help-act-vjoy", "tour-output-text"]).on(Scene::Input("button", 1)),
            step(&["edit-on-press", "edit-on-release", "edit-on-both"], &["tour-when-text"]).title_is("tour-when"),
            step(&["send-hold"], &["tour-send-text"]).title_is("tour-send"),
            step(&["send-state"], &["send-state-tip"]),
            step(&["kind-map-to-keyboard"], &["help-act-keyboard", "tour-keys-text"]).on(Scene::Input("button", 2)),
            step(&["kind-tempo"], &["help-act-tempo", "help-long-threshold"]).on(Scene::Input("button", 4)),
            step(&["kind-change-mode"], &["help-act-mode", "tour-change-mode-text"]).on(Scene::Input("button", 5)).advanced(),
            step(&["kind-map-to-vjoy"], &["help-hat", "tour-hat-text"]).title_is("tour-hat").on(Scene::Input("hat", 1)),
            step(&["edit-add"], &["tour-add-text"]).on(Scene::Input("button", 2)),
            step(&["edit-copy", "edit-remove"], &["tour-copy-text"]).title_is("tour-copy"),
            step(&["edit-binding-description"], &["tour-note-text"]).title_is("tour-note"),
        ])
    },
    Tour {
        general: false,
        advanced: false,
        ..tour("tour-axes", icon::CHART_LINE, Page::Devices, &[
            step(&["kind-response-curve"], &["help-axis", "help-act-curve"]).on(Scene::Input("axis", 1)),
            step(&["@curve"], &["tour-curve-text"]).title_is("tour-curve"),
            step(&["curve-point"], &["tour-point-text"]).more(90.0, 70.0),
            step(&["curve-type"], &["tour-curve-type-text"]).more(210.0, 0.0),
            step(&["edit-invert"], &["help-invert"]),
            step(&["curve-preset"], &["tour-preset-text"]),
            step(&["curve-symmetric"], &["curve-symmetric-tip"]),
            step(&["@deadzone"], &["help-deadzone", "tour-deadzone-text"]).title_is("edit-deadzone"),
            step(&["kind-map-to-vjoy"], &["tour-axis-output-text"]),
        ])
    },
    Tour {
        general: false,
        advanced: true,
        ..tour("tour-macros", icon::KEYBOARD, Page::Devices, &[
            step(&["kind-macro"], &["help-act-macro"]).on(Scene::Input("button", 3)),
            step(&["macro-repeat-single", "macro-repeat-count"], &["tour-macro-kind-text"]).title_is("tour-macro-kind"),
            step(&["@strip"], &["tour-macro-steps-text"]).title_is("tour-macro-steps"),
            step(&["@add-step"], &["tour-macro-add-text"]).title_is("tour-macro-add"),
            step(&["macro-standard-delay"], &["macro-standard-delay-tip"]),
            step(&["macro-show-releases"], &["tour-macro-releases-text"]),
        ])
    },
    Tour {
        general: false,
        advanced: true,
        ..tour("tour-apps", icon::APP_WINDOW, Page::Apps, &[
            step(&["nav-label-apps"], &["help-page-apps"]),
            step(&["tb-add"], &["tour-apps-add-text"]),
            step(&["apps-sees"], &["tour-apps-sees-text"]).title_is("tour-apps-sees"),
            step(&["apps-profile-none"], &["apps-profile-tip"]).title_is("tour-apps-profile"),
            step(&["apps-mode-start"], &["apps-mode-tip"]),
            step(&["apps-other"], &["apps-other-tip"]),
            step(&["tb-inverse"], &["apps-inverse-tip"]),
        ])
    },
    Tour {
        general: false,
        advanced: false,
        ..tour("tour-vjoy", icon::GAME_CONTROLLER, Page::VJoy, &[
            step(&["nav-label-vjoy"], &["help-page-vjoy", "help-vjoy"]),
            step(&["tb-add"], &["tour-vjoy-add-text"]),
            step(&["tb-gamepad"], &["gamepad-tip", "help-gamepad"]),
            step(&["vjoy-axes"], &["tour-vjoy-axes-text"]).more(890.0, 0.0),
            step(&["vjoy-buttons"], &["tour-vjoy-buttons-text"]).more(90.0, 0.0),
            step(&["vjoy-hats"], &["help-hat-continuous", "help-hat-discrete"]).more(280.0, 0.0),
            step(&["vjoy-ffb"], &["help-ffb"]).more(1100.0, 32.0),
            step(&["vjoy-config-apply"], &["tour-vjoy-apply-text"]),
            step(&["vjoy-lock"], &["tour-vjoy-test-text"]),
            step(&["output-legend-used", "output-legend-conflict"], &["tour-vjoy-used-text"]).title_is("tour-vjoy-used"),
            step(&["tb-remove"], &["vjoy-remove-text"]),
        ])
    },
    Tour {
        general: false,
        advanced: false,
        ..tour("tour-viewer", icon::CHART_LINE, Page::Viewer, &[
            step(&["nav-label-viewer"], &["help-page-viewer", "tour-viewer-text"]),
            step(&["viewer-history"], &["tour-viewer-history-text"]),
            step(&["viewer-current"], &["tour-viewer-current-text"]),
            step(&["viewer-buttons"], &["tour-viewer-buttons-text"]),
            step(&["viewer-picture"], &["tour-viewer-picture-text"]),
            step(&["map-edit"], &["tour-viewer-map-text"]),
            step(&["map-import", "map-export"], &["tour-viewer-share-text"]).title_is("tour-viewer-share"),
            step(&["viewer-detach"], &["tour-detach-text"]),
        ])
    },
    Tour {
        general: false,
        advanced: false,
        ..tour("tour-gallery", icon::IMAGES, Page::Gallery, &[
            step(&["nav-label-gallery"], &["help-page-gallery"]),
            step(&["gallery-search"], &["tour-gallery-search-text"]).title_is("tour-gallery-search"),
            step(&["@card"], &["tour-gallery-card-text"]).title_is("tour-gallery-card"),
        ])
    },
    Tour {
        general: false,
        advanced: false,
        ..tour("tour-calibration", icon::CROSSHAIR, Page::Calibration, &[
            step(&["nav-label-calibration"], &["help-page-calibration", "tour-calibration-text"]).on(Scene::Calibration),
            step(&["calibration-device"], &["tour-cal-device-text"]).more(300.0, 0.0),
            step(&["@bar"], &["tour-cal-bars-text"]).title_is("tour-cal-bars").more(0.0, 58.0),
            step(&["calibration-with-center"], &["help-with-center"]),
            step(&["calibration-center"], &["calibration-center-tip"]),
            step(&["calibration-extrema"], &["calibration-extrema-tip"]),
            step(&["calibration-reset", "calibration-save"], &["tour-cal-save-text"]).title_is("tour-cal-save"),
            step(&["calibration-jitter"], &["calibration-jitter-tip", "tour-cal-jitter-text"]).more(290.0, 0.0),
            step(&["calibration-jump"], &["calibration-jump-tip"]).more(290.0, 0.0),
            step(&["calibration-debounce"], &["calibration-debounce-tip"]).more(70.0, 0.0),
            step(&["calibration-min-press"], &["calibration-min-press-tip"]).more(70.0, 0.0),
            step(&["calibration-recenter"], &["calibration-recenter-tip"]),
        ])
    },
    Tour {
        general: false,
        advanced: true,
        ..tour("tour-scripts", icon::CODE, Page::Scripts, &[
            step(&["nav-label-scripts"], &["help-page-scripts", "tour-scripts-text"]).on(Scene::Script),
            step(&["tb-script", "tb-file"], &["tour-scripts-add-text"]).title_is("scripts-new"),
            step(&["@code"], &["tour-scripts-code-text"]).title_is("tour-scripts-code"),
            step(&["scripts-variables"], &["help-variables"]).more(260.0, 40.0),
        ])
    },
    Tour {
        general: false,
        advanced: false,
        ..tour("tour-game", icon::GAME_CONTROLLER, Page::Game, &[
            step(&["nav-label-game"], &["help-page-game", "tour-game-text"]),
            step(&["game-rescan", "game-folder"], &["tour-game-find-text"]).title_is("tour-game-find"),
            step(&["game-import"], &["tour-game-import-text"]),
            step(&["@game-sticks"], &["tour-game-sticks-text"]).title_is("game-devices"),
            step(&["game-tab-list"], &["help-in-game", "tour-game-list-text"]),
            step(&["game-tab-wiring"], &["help-wiring"]),
            step(&["game-tab-device"], &["tour-game-device-text"]),
            step(&["game-press-find"], &["tour-game-press-text"]),
            step(&["game-filter-all"], &["tour-game-filter-text"]),
            step(&["game-export"], &["tour-game-export-text"]),
        ])
    },
    Tour {
        general: false,
        advanced: false,
        ..tour("tour-settings", icon::GEAR_SIX, Page::Settings, &[
            step(&["settings-appearance"], &["tour-look-text"]).on(Scene::Settings(SettingsTab::Appearance)),
            step(&["theme-light", "theme-dark", "theme-system"], &["tour-theme-text"]).title_is("tour-theme"),
            step(&["settings-toolbar-labels"], &["settings-toolbar-labels-tip"]),
            step(&["settings-lane-editor"], &["settings-lane-editor-tip"]),
            step(&["settings-radar"], &["settings-radar-tip"]),
            step(&["settings-animations"], &["settings-animations-tip"]),
            step(&["settings-tray-title"], &["tour-tray-text"]).more(150.0, 130.0),
            step(&["settings-group-startup"], &["tour-startup-text"]).more(330.0, 130.0).on(Scene::Settings(SettingsTab::General)),
            step(&["settings-input-events"], &["settings-input-events-tip"]),
            step(&["settings-see-hidden"], &["settings-see-hidden-tip"]),
            step(&["settings-auto-hide"], &["settings-auto-hide-tip"]),
            step(&["settings-focus-input"], &["settings-focus-input-tip"]),
            step(&["settings-monotonic-curves"], &["settings-monotonic-curves-tip"]),
            step(&["settings-profile-shortcut"], &["settings-profile-shortcut-tip"]),
            step(&["settings-keep-alive"], &["help-keep-alive"]),
            step(&["settings-log-level"], &["help-log"]),
            step(&["settings-voice-on"], &["tour-voice-text"]).on(Scene::Settings(SettingsTab::Voice)).advanced(),
            step(&["settings-tts"], &["tour-tts-text"]).advanced(),
            step(&["settings-overlay-on"], &["help-overlay", "settings-overlay-hint"]).on(Scene::Settings(SettingsTab::Overlay)).advanced(),
            step(&["settings-osc-on"], &["help-osc", "settings-osc-hint"]).on(Scene::Settings(SettingsTab::Panels)).advanced(),
            step(&["update-check"], &["tour-update-text"]).on(Scene::Settings(SettingsTab::About)),
        ])
    },
];
