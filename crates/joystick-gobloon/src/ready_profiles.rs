//! Ready profiles the new profile wizard offers: one game with one set of controllers each. They
//! are made on the spot (`automap_gamepad`) for the controllers attached, and open like a shared
//! profile: not running, not saved.

use eframe::egui::{self, RichText};
use gob_core::{InputLayout, PadRole, PadSource, Profile};
use gob_i18n::I18n;
use gob_input::DeviceState;

use crate::style::{self, icon};

pub struct ReadyProfile {
    game: &'static str,
    controllers: &'static str,
    /// Played with in the game on the real controllers.
    tested: bool,
    parts: &'static [Part],
}

/// A controller of the profile. What it has is used when it is not attached: "Map controls" gives
/// it a place later.
struct Part {
    name: &'static str,
    usb: &'static [(u16, u16)],
    role: PadRole,
    axes: &'static [u8],
    buttons: u32,
    hats: u32,
}

const ACE_COMBAT: &str = "Ace Combat 8";

pub static PROFILES: [ReadyProfile; 5] = [
    ReadyProfile {
        game: ACE_COMBAT,
        controllers: "Logitech / Saitek X-56",
        tested: true,
        parts: &[
            Part {
                name: "Saitek Pro Flight X-56 Rhino Stick",
                usb: &[(0x0738, 0x2221)],
                role: PadRole::Stick,
                axes: &[1, 2, 4, 5, 6],
                buttons: 17,
                hats: 1,
            },
            Part {
                name: "Saitek Pro Flight X-56 Rhino Throttle",
                usb: &[(0x0738, 0xA221)],
                role: PadRole::Throttle,
                axes: &[1, 2, 3, 4, 5, 6, 7, 8],
                buttons: 36,
                hats: 0,
            },
        ],
    },
    ReadyProfile {
        game: ACE_COMBAT,
        controllers: "Thrustmaster T.16000M FCS HOTAS",
        tested: false,
        parts: &[
            Part {
                name: "T.16000M",
                usb: &[(0x044F, 0xB10A)],
                role: PadRole::Stick,
                axes: &[1, 2, 6, 7],
                buttons: 16,
                hats: 1,
            },
            Part {
                name: "TWCS Throttle",
                usb: &[(0x044F, 0xB687)],
                role: PadRole::Throttle,
                axes: &[1, 2, 3, 6, 8],
                buttons: 14,
                hats: 1,
            },
        ],
    },
    ReadyProfile {
        game: ACE_COMBAT,
        controllers: "Thrustmaster T.Flight Hotas X / 4 / One",
        tested: false,
        parts: &[Part {
            name: "T.Flight Hotas X",
            usb: &[(0x044F, 0xB108), (0x044F, 0xB67C), (0x044F, 0xB68D)],
            role: PadRole::Stick,
            axes: &[1, 2, 3, 6, 7],
            buttons: 12,
            hats: 1,
        }],
    },
    ReadyProfile {
        game: ACE_COMBAT,
        controllers: "Logitech / Saitek X52, X52 Pro",
        tested: false,
        parts: &[Part {
            name: "Saitek X52 Flight Control System",
            usb: &[(0x06A3, 0x075C), (0x06A3, 0x0255), (0x06A3, 0x0762)],
            role: PadRole::Stick,
            axes: &[1, 2, 3, 4, 5, 6, 7],
            buttons: 32,
            hats: 1,
        }],
    },
    ReadyProfile {
        game: ACE_COMBAT,
        controllers: "Logitech Extreme 3D Pro",
        tested: false,
        parts: &[Part {
            name: "Logitech Extreme 3D",
            usb: &[(0x046D, 0xC215)],
            role: PadRole::Stick,
            axes: &[1, 2, 6, 7],
            buttons: 12,
            hats: 1,
        }],
    },
];

impl ReadyProfile {
    pub fn name(&self) -> String {
        format!("{} - {}", self.game, self.controllers.replace(" / ", " "))
    }

    pub fn game(&self) -> &'static str {
        self.game
    }

    pub fn tested(&self) -> bool {
        self.tested
    }

    /// All its controllers are attached.
    pub fn fits(&self, devices: &[DeviceState]) -> bool {
        self.attached(devices).iter().all(Option::is_some)
    }

    /// The controllers attached for each part.
    fn attached<'a>(&self, devices: &'a [DeviceState]) -> Vec<Option<&'a DeviceState>> {
        let is = |d: &DeviceState, p: &Part| {
            !d.info.is_own() && p.usb.contains(&(d.info.vendor_id, d.info.product_id))
        };
        let find = |p| devices.iter().find(|d| is(d, p));
        self.parts.iter().map(find).collect()
    }

    pub fn profile(&self, devices: &[DeviceState]) -> Profile {
        let found: Vec<(String, String, (u16, u16), InputLayout)> = (self.parts.iter())
            .zip(self.attached(devices))
            .enumerate()
            .map(|(n, (p, d))| match d {
                Some(d) => (
                    d.info.guid.clone(),
                    d.info.name.trim().to_string(),
                    (d.info.vendor_id, d.info.product_id),
                    crate::wizard_view::layout_of(d),
                ),
                None => (
                    format!("00000000-0000-4000-8000-{:012}", n + 1),
                    p.name.to_string(),
                    p.usb[0],
                    InputLayout {
                        axes: p.axes.to_vec(),
                        buttons: p.buttons,
                        hats: p.hats,
                    },
                ),
            })
            .collect();
        let sources: Vec<PadSource> = (self.parts.iter().zip(&found))
            .map(|(p, (device, name, usb, from))| PadSource {
                device,
                name,
                usb: *usb,
                from,
                role: p.role,
            })
            .collect();
        let mut profile = Profile::default();
        profile.automap_gamepad(&sources, 1, false, "Default");
        profile
    }
}

/// The list; `Some` when the user opens one. Those for attached controllers come first.
pub fn show(
    ui: &mut egui::Ui,
    i18n: &I18n,
    devices: &[DeviceState],
) -> Option<&'static ReadyProfile> {
    let mut picked = None;
    let mut list: Vec<_> = PROFILES.iter().map(|p| (p, p.fits(devices))).collect();
    list.sort_by_key(|(_, attached)| !attached);
    for (p, attached) in list {
        ui.horizontal(|ui| {
            let (glyph, color, key) = if p.tested {
                (icon::CHECK_CIRCLE, style::accent(ui), "ready-tested")
            } else {
                (icon::WARNING, ui.visuals().warn_fg_color, "ready-untested")
            };
            ui.colored_label(color, glyph).on_hover_text(i18n.tr(key));
            ui.label(RichText::new(p.game).strong());
            let name = RichText::new(p.controllers);
            ui.label(if attached { name } else { name.weak() });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button = ui.button(format!("{}  {}", icon::FOLDER_OPEN, i18n.tr("ready-open")));
                button
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, p.name()));
                if button.clicked() {
                    picked = Some(p);
                }
                ui.label(RichText::new(i18n.tr(key)).small().color(color));
            });
        });
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ready_profile_has_its_controls_and_takes_the_attached_controllers() {
        for p in &PROFILES {
            let profile = p.profile(&[]);
            assert_eq!(profile.devices.len(), p.parts.len(), "{}", p.controllers);
            let used = profile.output_usage(None);
            for control in ["left-x", "left-y", "lb", "rb", "lt", "rt", "a", "b", "dpad"] {
                let out = gob_core::profile::VirtualOutput::Gamepad {
                    gamepad: 1,
                    control: control.into(),
                };
                assert!(used.contains_key(&out), "{} {control}", p.controllers);
            }
            // It survives a file, and nothing in it runs programs or presses keys.
            let xml = gob_gremlin::to_string(&profile);
            let read = gob_gremlin::from_str(&xml).expect("reads");
            let i18n = I18n::new(crate::LANGUAGES, None);
            assert!(crate::share::review(&read, &i18n).risks.is_empty());
        }
        let stick = DeviceState::new(gob_input::DeviceInfo {
            guid: "mine".into(),
            name: "Logitech Extreme 3D ".into(),
            vendor_id: 0x046D,
            product_id: 0xC215,
            axes: vec![1, 2, 6, 7],
            buttons: 12,
            hats: 1,
            ..Default::default()
        });
        let profile = PROFILES[4].profile(&[stick]);
        assert_eq!(profile.devices[0].id, "mine");
        assert!(profile.inputs.iter().all(|i| i.device_id == "mine"));
    }
}
