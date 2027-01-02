//! What the app does for the welcome (`welcome_view`), and how it takes it back.

use super::*;
use crate::welcome_view::{Do, Event, Seen, Welcome};

/// How things were before the welcome changed them.
pub(super) struct Before {
    auto_hide: bool,
    profile: Option<LoadedProfile>,
}

impl Before {
    /// Keeps what `settings` and `profile` are, before hiding is switched on (`hide`).
    fn keep(settings: &mut Settings, profile: &mut Option<LoadedProfile>, hide: bool) -> Self {
        let before = Self {
            auto_hide: settings.auto_hide,
            profile: profile.take(),
        };
        settings.auto_hide |= hide;
        before
    }

    fn put_back(self, settings: &mut Settings, profile: &mut Option<LoadedProfile>) {
        settings.auto_hide = self.auto_hide;
        *profile = self.profile;
    }
}

impl JoystickGobloonApp {
    pub(super) fn open_welcome(&mut self) {
        self.welcome = Some(Welcome::new(
            self.vjoy_view.gamepads_ready(),
            self.settings.advanced,
        ));
    }

    pub(super) fn show_welcome(&mut self, ctx: &egui::Context) {
        let Some(mut welcome) = self.welcome.take() else {
            return;
        };
        let devices = self.input.devices();
        #[cfg(debug_assertions)]
        let devices = match std::env::var("JOYSTICK_GOBLOON_TAB") {
            Ok(tab) if tab.starts_with("welcome") => sample(),
            _ => devices,
        };
        let hiding = self.hidhide_view.capabilities();
        let vjoy = self.vjoy_view.device_list();
        let (_, pads) = self.vjoy_view.gamepad_list();
        let caps = self.vjoy_view.capabilities();
        let changes = match (welcome.profile(), &caps) {
            (Some((profile, _)), Some(caps)) => crate::virtual_setup::changes(
                &crate::virtual_setup::wanted(profile),
                &vjoy,
                self.vjoy_view.configs(),
                &pads,
                caps,
            ),
            _ => Vec::new(),
        };
        let tap = self.activation.outputs();
        let seen = Seen {
            devices: &devices,
            vjoy: &vjoy,
            configs: self.vjoy_view.configs(),
            caps,
            missing: self.vjoy_view.missing(),
            enabled: self.vjoy_view.enabled(),
            busy: self.vjoy_view.busy(),
            hiding: hiding.is_some(),
            may_be_hidden: hiding.is_some_and(|c| c.app_list),
            changes: &changes,
            running: tap.as_ref(),
            active: self.activation.is_active(),
        };
        let wanted = welcome.show(ctx, &self.i18n, &seen);
        self.welcome = Some(welcome);
        if let Some(wanted) = wanted {
            self.do_for_welcome(wanted);
        }
    }

    pub(super) fn welcome_event(&mut self, event: Event) {
        if let Some(wanted) = self.welcome.as_mut().and_then(|w| w.event(event)) {
            self.do_for_welcome(wanted);
        }
    }

    /// Every frame: goes on once the virtual devices are there, and notices a stop.
    pub(super) fn drive_welcome(&mut self) {
        let Some(welcome) = &self.welcome else {
            return;
        };
        if let Some(since) = welcome.creating() {
            if self.vjoy_view.busy() {
                return;
            }
            if self.virtual_changes().is_empty() {
                self.welcome_event(Event::Made(Ok(())));
            } else if Welcome::too_long(since) && !self.virtual_setup {
                let why = self.i18n.tr("check-driver-lacking");
                self.welcome_event(Event::Made(Err(why)));
            }
        } else if welcome.testing() && self.before_welcome.is_some() && !self.activation.is_active()
        {
            let why = self.i18n.tr("welcome-stopped");
            self.welcome_event(Event::Stopped(why));
        }
    }

    fn do_for_welcome(&mut self, wanted: Do) {
        if matches!(wanted, Do::Finish | Do::Look)
            && let Some(advanced) = self.welcome.as_ref().map(|w| w.advanced)
        {
            self.set_advanced(advanced);
        }
        match wanted {
            Do::Prepare => {
                let Some(welcome) = &self.welcome else {
                    return;
                };
                let Some((profile, name)) = welcome.profile().cloned() else {
                    return;
                };
                self.activation.stop();
                let before = Before::keep(&mut self.settings, &mut self.profile, welcome.hide);
                self.before_welcome = Some(before);
                self.open_unsaved(profile, name);
                let changes = self.virtual_changes();
                if !changes.is_empty() {
                    self.virtual_setup = true;
                    self.vjoy_view.apply(changes);
                }
            }
            Do::Start => {
                // A stop on the way left nothing running: this starts.
                self.activation.stop();
                self.sync_activation();
                self.vjoy_view.release();
                self.activation.start(Job::Start);
            }
            Do::Undo => {
                // Stopping shows the controller to the games again.
                self.activation.stop();
                self.drop_autosave(true);
                if let Some(before) = self.before_welcome.take() {
                    before.put_back(&mut self.settings, &mut self.profile);
                }
                self.settings.save();
                self.devices_view.reset_mode();
                self.sync_activation();
            }
            Do::DriverOn => self
                .vjoy_view
                .apply(vec![gob_virtual::Change::Enable(true)]),
            Do::SeeHidden => {
                // The switch of Settings > General too: it stays so.
                self.settings.hidhide_whitelist_self = true;
                if let Some(Err(e)) = self.apps_view.whitelist_self() {
                    let text = self
                        .i18n
                        .trf("hidhide-whitelist-error", &[("error", e.into())]);
                    self.error(text);
                }
            }
            Do::Check => self.open_game_check(),
            Do::Finish => {
                self.before_welcome = None;
                self.settings.save();
                self.welcome = None;
                // Not saved now: asked again when another profile opens or the app closes.
                if !self.save()
                    && let Some(p) = &mut self.profile
                {
                    p.dirty = true;
                }
                self.start_tour(crate::tutorial::general());
            }
            Do::Look => {
                self.do_for_welcome(Do::Close);
                self.start_tour(crate::tutorial::general());
            }
            Do::Close => {
                // Not by itself again: the settings are there from now on.
                self.settings.save();
                self.welcome = None;
            }
        }
    }
}

/// Debug builds: controllers for screenshot checks (`JOYSTICK_GOBLOON_TAB=welcome...`).
#[cfg(debug_assertions)]
fn sample() -> Vec<gob_input::DeviceState> {
    let device = |name: &str, product_id, axes: &[u8], buttons, hats| {
        let mut d = gob_input::DeviceState::new(gob_input::DeviceInfo {
            guid: name.to_lowercase(),
            name: name.into(),
            vendor_id: 0x0738,
            product_id,
            axes: axes.to_vec(),
            buttons,
            hats,
            ..Default::default()
        });
        d.axes[0] = 0.4;
        d.axes[1] = -0.7;
        d.buttons[2] = product_id == 0x2221;
        d
    };
    vec![
        device("X-56 Rhino Stick", 0x2221, &[1, 2, 4, 5, 6], 17, 1),
        device(
            "X-56 Rhino Throttle",
            0xA221,
            &[1, 2, 3, 4, 5, 6, 7, 8],
            36,
            0,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_it_back_restores_the_profile_and_hiding() {
        let old = LoadedProfile::new(Default::default(), Some("mine.xml".into()));
        for hiding in [false, true] {
            let mut settings = Settings {
                auto_hide: hiding,
                ..Default::default()
            };
            let mut profile = Some(LoadedProfile::new(old.profile.clone(), old.path.clone()));
            let before = Before::keep(&mut settings, &mut profile, true);
            assert!(settings.auto_hide && profile.is_none());
            profile = Some(LoadedProfile::new(Default::default(), None));
            before.put_back(&mut settings, &mut profile);
            assert_eq!(settings.auto_hide, hiding);
            assert_eq!(profile.unwrap().path, old.path);
        }
    }
}
