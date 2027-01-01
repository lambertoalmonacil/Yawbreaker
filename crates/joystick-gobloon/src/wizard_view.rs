//! New profile wizard, one screen: a name and which virtual joystick each attached controller
//! maps to; "Create" automaps every input (gob-core's `automap`). Controllers sharing a virtual
//! joystick fill it in list order. Or a controller is the stick or the throttle of a virtual Xbox
//! controller (`automap_gamepad`), for games that take no joystick. Above it, ready
//! profiles (`ready_profiles`).

use eframe::egui::{self, RichText};
use gob_core::{InputLayout, PadRole};
use gob_i18n::I18n;
use gob_input::DeviceState;

use crate::style::{self, icon};

pub struct Wizard {
    name: String,
    /// Per attached controller (GUID): what it maps to.
    targets: Vec<(String, Option<Target>)>,
    /// The throttle of the Xbox controller the other way round than usual for the controller.
    reverse: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Vjoy(u32),
    Pad(PadRole),
}

/// What the user chose.
pub enum Choice {
    Map(Plan),
    Ready(&'static crate::ready_profiles::ReadyProfile),
}

/// What "Create" asks for: the profile name, and each controller with its vJoy device or its
/// part of the Xbox controller.
pub struct Plan {
    pub name: String,
    pub maps: Vec<Mapping>,
    pub pads: Vec<PadMapping>,
    pub reverse: bool,
}

pub struct PadMapping {
    pub device: String,
    pub device_name: String,
    pub usb: (u16, u16),
    pub from: InputLayout,
    pub role: PadRole,
}

impl PadMapping {
    pub fn new(d: &DeviceState, role: PadRole) -> Self {
        Self {
            device: d.info.guid.clone(),
            device_name: d.info.name.clone(),
            usb: (d.info.vendor_id, d.info.product_id),
            from: layout_of(d),
            role,
        }
    }
}

impl Plan {
    /// Every controller automapped onto its virtual joystick (those sharing one fill it in
    /// order) or its part of the Xbox controller.
    pub fn profile(&self) -> gob_core::Profile {
        let mut profile = gob_core::Profile::default();
        profile.set_startup_mode("Default");
        let mut used: std::collections::HashMap<u32, InputLayout> =
            std::collections::HashMap::new();
        for m in &self.maps {
            let missing = profile.automap(
                &m.device,
                &m.device_name,
                &m.from,
                m.vjoy,
                &m.to,
                used.entry(m.vjoy).or_default(),
                "Default",
            );
            log::info!(
                "wizard: {} -> vJoy {}, unmapped: {} axes, {} buttons, {} hats",
                m.device,
                m.vjoy,
                missing.axes.len(),
                missing.buttons,
                missing.hats
            );
        }
        let pads: Vec<gob_core::PadSource> = (self.pads.iter())
            .map(|m| gob_core::PadSource {
                device: &m.device,
                name: &m.device_name,
                usb: m.usb,
                from: &m.from,
                role: m.role,
            })
            .collect();
        profile.automap_gamepad(&pads, 1, self.reverse, "Default");
        profile
    }
}

pub struct Mapping {
    pub device: String,
    pub device_name: String,
    pub from: InputLayout,
    pub vjoy: u32,
    pub to: InputLayout,
}

pub fn layout_of(d: &DeviceState) -> InputLayout {
    InputLayout {
        axes: d.info.axes.clone(),
        buttons: d.info.buttons as u32,
        hats: d.info.hats as u32,
    }
}

fn vjoy_layout(d: &gob_virtual::DeviceInfo) -> InputLayout {
    InputLayout {
        axes: d.axes.clone(),
        buttons: d.buttons,
        hats: d.hats(),
    }
}

/// Axis, button and hat counts as icons, like the vJoy device tabs.
fn counts(l: &InputLayout) -> String {
    format!(
        "{} {}   {} {}   {} {}",
        icon::ARROWS_OUT_LINE_HORIZONTAL,
        l.axes.len(),
        icon::RADIO_BUTTON,
        l.buttons,
        icon::ARROWS_OUT_CARDINAL,
        l.hats
    )
}

impl Wizard {
    pub fn new() -> Self {
        Self {
            name: String::new(),
            targets: Vec::new(),
            reverse: false,
        }
    }

    /// Shows the wizard; `Some` when "Create" was clicked or a ready profile opened. `open` turns false on Cancel. `pads`:
    /// this system has virtual gamepads.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        i18n: &I18n,
        devices: &[DeviceState],
        vjoy: &[gob_virtual::DeviceInfo],
        pads: bool,
        open: &mut bool,
    ) -> Option<Choice> {
        let physical: Vec<&DeviceState> = devices.iter().filter(|d| !d.info.is_own()).collect();
        // New controllers get the next vJoy device nobody has yet; unplugged ones drop out.
        self.targets
            .retain(|(g, _)| physical.iter().any(|d| &d.info.guid == g));
        for d in &physical {
            if !self.targets.iter().any(|(g, _)| *g == d.info.guid) {
                let free = vjoy
                    .iter()
                    .map(|v| Target::Vjoy(v.id))
                    .find(|v| !self.targets.iter().any(|(_, t)| *t == Some(*v)));
                self.targets.push((d.info.guid.clone(), free));
            }
        }

        let mut choice = None;
        style::modal(ctx, "wizard").show(ctx, |ui| {
            ui.set_width(640.0);
            style::dialog_title(ui, Some((icon::MAGIC_WAND, None)), &i18n.tr("wizard-title"));
            if pads {
                style::section(ui, &i18n.tr("ready-title"));
                ui.label(RichText::new(i18n.tr("ready-hint")).weak());
                // The rest of the dialog needs about this much of a small window.
                let room = (ctx.content_rect().height() - 440.0).max(96.0);
                egui::ScrollArea::vertical()
                    .id_salt("ready-profiles")
                    .max_height(room)
                    .show(ui, |ui| {
                        choice = crate::ready_profiles::show(ui, i18n, devices).map(Choice::Ready);
                    });
                ui.add_space(style::SPACE_M);
                style::section(ui, &i18n.tr("wizard-own"));
            }
            ui.label(i18n.tr("wizard-name"));
            let r = ui.add(
                style::text_field(&mut self.name)
                    .desired_width(f32::INFINITY)
                    .hint_text(i18n.tr("wizard-name-hint")),
            );
            // The name field has the focus when the wizard opens.
            if ui.memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
            ui.add_space(style::SPACE_M);
            if let Some(plan) = self.devices(ui, i18n, &physical, vjoy, pads, open) {
                choice = Some(Choice::Map(plan));
            }
        });
        choice
    }

    fn devices(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        physical: &[&DeviceState],
        vjoy: &[gob_virtual::DeviceInfo],
        pads: bool,
        open: &mut bool,
    ) -> Option<Plan> {
        ui.label(i18n.tr("wizard-devices"));
        ui.add_space(style::SPACE_XS);
        if physical.is_empty() {
            ui.label(RichText::new(i18n.tr("no-devices-attached")).weak());
        }
        if vjoy.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, i18n.tr("wizard-no-vjoy"));
        }
        let none = i18n.tr("wizard-none");
        let pad_name = |role| {
            let key = match role {
                PadRole::Stick => "wizard-pad-stick",
                PadRole::Throttle => "wizard-pad-throttle",
            };
            format!("{}  {}", icon::GAME_CONTROLLER, i18n.tr(key))
        };
        let vjoy_name = |v: &gob_virtual::DeviceInfo| crate::vjoy_view::device_name(i18n, v);
        // What does not fit, per row: shown as ⚠ there and in words under the list.
        let mut warnings = Vec::new();
        // Per virtual joystick: what the rows above took (gob-core `automap`'s `used`).
        let mut used: std::collections::HashMap<u32, InputLayout> =
            std::collections::HashMap::new();
        egui::Grid::new("wizard-devices")
            .num_columns(4)
            .spacing([style::SPACE_M, style::SPACE_S])
            .show(ui, |ui| {
                for d in physical {
                    let from = layout_of(d);
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        let name = format!("{}  {}", icon::JOYSTICK, d.info.name.trim());
                        ui.add(egui::Label::new(name).truncate())
                            .on_hover_text(d.info.name.trim());
                        ui.label(RichText::new(counts(&from)).small().weak());
                    });
                    ui.label(RichText::new(icon::ARROW_RIGHT).size(style::ICON_SIZE));
                    let Some((_, target)) =
                        self.targets.iter_mut().find(|(g, _)| *g == d.info.guid)
                    else {
                        continue;
                    };
                    let chosen = vjoy.iter().find(|v| *target == Some(Target::Vjoy(v.id)));
                    let selected = match (chosen, *target) {
                        (Some(v), _) => format!("{}  {}", icon::JOYSTICK, vjoy_name(v)),
                        (None, Some(Target::Pad(role))) => pad_name(role),
                        _ => none.clone(),
                    };
                    ui.vertical(|ui| {
                        egui::ComboBox::from_id_salt(("wizard-target", &d.info.guid))
                            .selected_text(selected)
                            .width(200.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(target, None, &none);
                                for v in vjoy {
                                    let text = format!(
                                        "{}  {}    {}",
                                        icon::JOYSTICK,
                                        vjoy_name(v),
                                        counts(&vjoy_layout(v))
                                    );
                                    ui.selectable_value(target, Some(Target::Vjoy(v.id)), text);
                                }
                                if pads {
                                    for role in [PadRole::Stick, PadRole::Throttle] {
                                        let pad = Some(Target::Pad(role));
                                        ui.selectable_value(target, pad, pad_name(role));
                                    }
                                }
                            });
                        if let Some(v) = chosen {
                            ui.label(RichText::new(counts(&vjoy_layout(v))).small().weak());
                        }
                    });
                    let missing = chosen
                        .map(|v| {
                            let taken = used.entry(v.id).or_default();
                            (v, fewer(i18n, &from.take(&vjoy_layout(v), taken)))
                        })
                        .filter(|(_, m)| !m.is_empty());
                    match missing {
                        Some((v, missing)) => {
                            ui.label(
                                RichText::new(icon::WARNING)
                                    .size(style::ICON_SIZE)
                                    .color(ui.visuals().warn_fg_color),
                            )
                            .on_hover_text(&missing);
                            warnings.push(i18n.trf(
                                "wizard-fewer",
                                &[
                                    ("device", d.info.name.trim().to_string().into()),
                                    ("vjoy", vjoy_name(v).into()),
                                    ("missing", missing.into()),
                                ],
                            ));
                        }
                        None => {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
        for text in warnings {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("{}  {text}", icon::WARNING),
            );
        }
        if (self.targets.iter()).any(|(_, t)| matches!(t, Some(Target::Pad(_)))) {
            ui.add_space(style::SPACE_S);
            ui.label(RichText::new(i18n.tr("wizard-pad-about")).weak());
            ui.add(style::switch(
                &mut self.reverse,
                i18n.tr("wizard-pad-reverse"),
            ))
            .on_hover_text(i18n.tr("wizard-pad-reverse-tip"));
        }
        let ready = !self.name.trim().is_empty() && self.targets.iter().any(|(_, t)| t.is_some());
        let buttons = [
            style::DialogButton::primary(i18n.tr("wizard-create")).enabled(ready),
            style::DialogButton::secondary(i18n.tr("cancel")),
        ];
        let clicked = style::dialog_buttons(ui, &buttons);
        if clicked == Some(1) {
            *open = false;
        }
        let create = clicked == Some(0);
        (create && ready).then(|| Plan {
            name: self.name.trim().to_string(),
            // In list order, the order the rows above fill shared virtual joysticks in.
            maps: physical
                .iter()
                .filter_map(|d| {
                    let (_, t) = self.targets.iter().find(|(g, _)| *g == d.info.guid)?;
                    let v = vjoy.iter().find(|v| *t == Some(Target::Vjoy(v.id)))?;
                    Some(Mapping {
                        device: d.info.guid.clone(),
                        device_name: d.info.name.clone(),
                        from: layout_of(d),
                        vjoy: v.id,
                        to: vjoy_layout(v),
                    })
                })
                .collect(),
            pads: physical
                .iter()
                .filter_map(|d| {
                    let (_, t) = self.targets.iter().find(|(g, _)| *g == d.info.guid)?;
                    let Some(Target::Pad(role)) = *t else {
                        return None;
                    };
                    Some(PadMapping::new(d, role))
                })
                .collect(),
            reverse: self.reverse,
        })
    }
}

/// "2 axes, 8 buttons" that do not fit.
fn fewer(i18n: &I18n, missing: &InputLayout) -> String {
    let mut parts = Vec::new();
    if !missing.axes.is_empty() {
        parts.push(i18n.trf("wizard-axes", &[("n", missing.axes.len().into())]));
    }
    if missing.buttons > 0 {
        parts.push(i18n.trf("wizard-buttons", &[("n", missing.buttons.into())]));
    }
    if missing.hats > 0 {
        parts.push(i18n.trf("wizard-hats", &[("n", missing.hats.into())]));
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::*;

    #[test]
    fn a_controller_can_be_part_of_an_xbox_controller_without_virtual_joysticks() {
        let device = |guid: &str, name: &str| {
            DeviceState::new(gob_input::DeviceInfo {
                guid: guid.into(),
                name: name.into(),
                vendor_id: 0x0738,
                product_id: 0x2221,
                axes: vec![1, 2, 6],
                buttons: 12,
                hats: 1,
                ..Default::default()
            })
        };
        let devices = [device("s", "Stick"), device("o", "Other")];
        let mut wizard = Wizard::new();
        wizard.name = "Test".into();
        wizard.targets = vec![("s".into(), Some(Target::Pad(PadRole::Stick)))];
        let i18n = I18n::new(crate::LANGUAGES, None);
        let mut h = Harness::builder()
            .with_size(egui::vec2(960.0, 700.0))
            .with_accessibility_check(false)
            .with_context_setup(|ctx| crate::style::install_fonts(ctx, false))
            .build_ui_state(
                move |ui, (wizard, got): &mut (Wizard, Option<Choice>)| {
                    let plan = wizard.show(ui.ctx(), &i18n, &devices, &[], true, &mut true);
                    if plan.is_some() {
                        *got = plan;
                    }
                },
                (wizard, None),
            );
        h.run_steps(3);
        h.get_by_label_contains("Reverse the throttle");
        h.get_by_label("Create").click_accesskit();
        h.run_steps(3);
        let Some(Choice::Map(plan)) = &h.state().1 else {
            panic!("no plan");
        };
        assert!(plan.maps.is_empty() && !plan.reverse);
        let pads: Vec<_> = plan.pads.iter().map(|p| (&*p.device, p.role)).collect();
        assert_eq!(pads, [("s", PadRole::Stick)]);
    }
}
