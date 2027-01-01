//! The Controller tab: a connected controller's picture (its device plugin, mapped in the Input
//! viewer) with the game actions each of its controls drives through the profile, lit as the
//! controls are worked: a preview to check the bindings on the real stick. The cards can be
//! dragged elsewhere; where they go is kept in the profile (`<picture-cards>`), so a shared
//! profile shows them the same.

use gob_core::{CardSide, PictureCard, Press};
use gob_devices::{Control, Direction, Input, Inputs};

use super::bind::{Usage, bindings_with, outputs_with};
use super::capture::Pressed;
use super::state::State;
use super::*;

#[derive(Default)]
pub(super) struct DeviceTab {
    /// The device plugins, loaded when the tab is first shown.
    pictures: Option<crate::mapping::Mapper>,
    /// The controller shown (its id on this computer).
    device: Option<String>,
    view: String,
}

impl DeviceTab {
    /// Lets go of the pictures (tens of megabytes); they load again when the tab is shown.
    pub(super) fn release(&mut self) {
        if let Some(pictures) = &mut self.pictures {
            pictures.forget_pictures();
        }
    }
}

/// The press of the profile's input a control part stands for.
fn pressed_of(device: &DeviceState, input: Input) -> Pressed {
    let (kind, id, hat) = match input {
        Input::Button(n) => (InputType::Button, u32::from(n), None),
        Input::Axis(slot) => (InputType::Axis, u32::from(slot), None),
        Input::Hat(n) => (InputType::Hat, u32::from(n), None),
        Input::HatDirection(n, d) => (InputType::Hat, u32::from(n), Some(direction(d))),
    };
    Pressed {
        device: device.info.guid.clone(),
        device_name: device.info.name.clone(),
        kind,
        id,
        hat,
    }
}

fn direction(d: Direction) -> HatDirection {
    match d {
        Direction::Up => HatDirection::Up,
        Direction::Right => HatDirection::Right,
        Direction::Down => HatDirection::Down,
        Direction::Left => HatDirection::Left,
    }
}

/// A part's short name before its actions: arrows for directions, words for the rest.
pub(crate) fn part_label(i18n: &I18n, part: &str) -> String {
    match part {
        "" => String::new(),
        "up" => icon::ARROW_UP.into(),
        "right" => icon::ARROW_RIGHT.into(),
        "down" => icon::ARROW_DOWN.into(),
        "left" => icon::ARROW_LEFT.into(),
        "x" => "X".into(),
        "y" => "Y".into(),
        "push" => i18n.tr("map-part-push"),
        "twist" => i18n.tr("map-part-twist"),
        "first" | "second" | "fwd" | "back" | "mid" | "push2" => {
            i18n.tr(&format!("map-part-{part}"))
        }
        "cw" => icon::ARROW_CLOCKWISE.into(),
        "ccw" => icon::ARROW_COUNTER_CLOCKWISE.into(),
        other => other.to_string(),
    }
}

/// What the tab draws of the plugin.
struct Shown {
    id: String,
    views: Vec<(String, String)>,
    controls: Vec<Control>,
    inputs: Inputs,
    credit: Option<String>,
}

/// What the profile's inputs drive in the game, worked out once for all controls.
struct Driven<'a> {
    ctx: &'a Context<'a>,
    catalog: &'a Catalog,
    drives: HashMap<GameOutput, Vec<(&'a str, Option<Press>)>>,
    aliases: HashMap<String, String>,
    usage: Usage,
}

impl<'a> Driven<'a> {
    fn of(ctx: &'a Context<'a>, catalog: &'a Catalog, state: &'a State) -> Self {
        // What each output drives in the game, presses apart: what the game has after the next
        // export, or while the profile holds no bindings for it, what the game has now.
        let held = state
            .all()
            .any(|(_, list)| list.iter().any(|b| b.mark.profile()));
        let mut drives: HashMap<GameOutput, Vec<(&str, Option<Press>)>> = HashMap::new();
        for (action, bindings) in state.all() {
            for b in bindings.iter().filter(|b| b.mark.in_effect() || !held) {
                drives
                    .entry(b.output.base().clone())
                    .or_default()
                    .push((action, b.output.press()));
            }
        }
        for list in drives.values_mut() {
            list.sort_unstable();
            list.dedup();
        }
        Self {
            ctx,
            catalog,
            drives,
            aliases: crate::substitute_view::auto_aliases(ctx.profile, ctx.devices),
            usage: Usage::of(ctx),
        }
    }

    fn bindings(&self, p: &Pressed) -> Vec<usize> {
        bindings_with(self.ctx, &self.aliases, p).1
    }

    /// The actions some of the profile's `bindings` for a pressed input drive.
    fn actions(&self, i18n: &I18n, p: &Pressed, bindings: &[usize]) -> Vec<String> {
        let name_of = |id: &str| {
            self.catalog
                .action(id)
                .map_or_else(|| id.to_string(), |a| a.name.clone())
        };
        let mut names: Vec<String> = Vec::new();
        for o in outputs_with(self.ctx, &self.usage, p, bindings) {
            for (action, press) in self.drives.get(&o).into_iter().flatten() {
                let name = match press {
                    Some(press) => format!("{} ({})", name_of(action), press_name(i18n, *press)),
                    None => name_of(action),
                };
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        names
    }

    /// What `input` does, for the sheet to print: a line per mode, with the game's actions or
    /// else what the profile does with it.
    fn sheet_lines(&self, i18n: &I18n, device: &DeviceState, input: Input) -> Vec<String> {
        let profile = self.ctx.profile;
        let index = profile.action_index();
        // The first mode goes without its name: the controller starts in it.
        let base = profile.modes.first().map_or("", |m| m.name.as_str());
        let p = pressed_of(device, input);
        let mut lines = Vec::new();
        for n in self.bindings(&p) {
            let binding = &profile.inputs[n];
            let mut says = self.actions(i18n, &p, &[n]);
            if says.is_empty() {
                let roots = binding.configs.iter();
                let roots = roots.filter_map(|c| index.get(c.root_action.as_str()));
                says = roots
                    .filter_map(|root| {
                        crate::devices_view::root_text(i18n, root, &index, &HashMap::new())
                    })
                    .collect();
            }
            if says.is_empty() {
                continue;
            }
            let says = says.join(", ");
            lines.push(if binding.mode == base {
                says
            } else {
                format!("{}: {says}", binding.mode)
            });
        }
        lines
    }
}

impl GameView {
    pub(super) fn device_tab(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        ctx: &Context,
        catalog: &Catalog,
        state: &State,
        ops: &mut Vec<Op>,
    ) {
        let game = self.plugin().map(|p| p.manifest.name.clone());
        let tab = &mut self.device;
        let pictures = tab.pictures.get_or_insert_with(Default::default);
        pictures.update(ctx.devices);
        // The connected controllers with a picture.
        let fitting: Vec<(&DeviceState, Shown)> = ctx
            .devices
            .iter()
            .filter_map(|d| {
                let p = pictures.plugin_for(&d.info)?;
                let shown = Shown {
                    id: p.id().to_string(),
                    views: p
                        .manifest
                        .views
                        .iter()
                        .map(|v| (v.id.clone(), v.name.clone()))
                        .collect(),
                    controls: p.manifest.controls.clone(),
                    inputs: p.inputs.clone(),
                    credit: p.manifest.credit.clone(),
                };
                Some((d, shown))
            })
            .collect();
        if fitting.is_empty() {
            crate::app::empty_state(ui, icon::JOYSTICK, &i18n.tr("game-device-none"));
            return;
        }
        if !fitting
            .iter()
            .any(|(d, _)| tab.device.as_deref() == Some(d.info.guid.as_str()))
        {
            tab.device = Some(fitting[0].0.info.guid.clone());
        }
        let Some((device, shown)) = fitting
            .iter()
            .find(|(d, _)| tab.device.as_deref() == Some(d.info.guid.as_str()))
        else {
            return;
        };
        if !shown.views.iter().any(|(v, _)| *v == tab.view)
            && let Some((v, _)) = shown.views.first()
        {
            tab.view = v.clone();
        }
        let placed = ctx
            .profile
            .picture_cards
            .iter()
            .any(|c| c.plugin == shown.id && c.view == tab.view);
        if fitting.len() > 1 || shown.views.len() > 1 || placed {
            ui.horizontal_wrapped(|ui| {
                for (d, _) in &fitting {
                    let on = tab.device.as_deref() == Some(d.info.guid.as_str());
                    if style::tab(ui, on, icon::JOYSTICK, d.info.name.trim()).clicked() {
                        tab.device = Some(d.info.guid.clone());
                    }
                }
                if shown.views.len() > 1 {
                    ui.add_space(style::SPACE_L);
                    for (id, name) in &shown.views {
                        if style::tab(ui, tab.view == *id, icon::IMAGE, name).clicked() {
                            tab.view = id.clone();
                        }
                    }
                }
                if placed {
                    ui.add_space(style::SPACE_L);
                    if style::icon_button(
                        ui,
                        true,
                        icon::MAGIC_WAND,
                        &i18n.tr("game-device-arrange"),
                    )
                    .clicked()
                    {
                        ops.push(Op::ResetPictureCards {
                            plugin: shown.id.clone(),
                            view: tab.view.clone(),
                        });
                    }
                }
            });
            ui.add_space(style::SPACE_S);
        }

        let driven = Driven::of(ctx, catalog, state);
        // The actions of one input of the controller.
        let actions_of = |input: Input| -> Vec<String> {
            let p = pressed_of(device, input);
            driven.actions(i18n, &p, &driven.bindings(&p))
        };
        if crate::cheat_sheet::button(ui, i18n)
            && let Some(plugin) = pictures.store.get(&shown.id)
        {
            let game = game.unwrap_or_default();
            let title = format!("{game} - {}", plugin.manifest.name);
            let says = |input| driven.sheet_lines(i18n, device, input);
            if let Some(sheet) = crate::cheat_sheet::Sheet::new(i18n, plugin, &title, says) {
                crate::cheat_sheet::save(ui.ctx(), sheet, &title);
            }
        }
        let live = |input: Input| gob_devices::draw::Live {
            lit: gob_devices::is_active(device, input),
            value: gob_devices::axis_value(device, input),
        };
        let controls: Vec<&Control> = shown
            .controls
            .iter()
            .filter(|c| c.view == tab.view)
            .collect();
        let Some((texture, size)) = pictures.picture(ui.ctx(), &shown.id, &tab.view) else {
            return;
        };
        let callouts: Vec<style::Callout> = controls
            .iter()
            .map(|c| {
                let mut lines = Vec::new();
                let mut lit = false;
                for part in c.parts() {
                    let Some(input) = shown.inputs.get(&c.id, part) else {
                        continue;
                    };
                    lit |= live(input).lit;
                    let actions = actions_of(input);
                    if actions.is_empty() {
                        continue;
                    }
                    let label = part_label(i18n, part);
                    let text = actions.join(", ");
                    lines.push(if label.is_empty() {
                        text
                    } else {
                        format!("{label}  {text}")
                    });
                }
                if lines.is_empty() {
                    lines.push("—".into());
                }
                let placed = ctx.profile.picture_card(&shown.id, &tab.view, &c.id);
                let [x, y] = c.drawn();
                style::Callout {
                    // The card points at the control as drawn (off its spot when moved out).
                    at: Pos2::new(x, y),
                    side: match placed.map(|p| p.side) {
                        Some(side) => callout_side(side),
                        None => auto_side(c, size),
                    },
                    title: c.name.clone(),
                    lines,
                    group: None,
                    lit,
                    place: placed.map(|p| p.at),
                }
            })
            .collect();
        let pal = gob_devices::draw::Pal::new(ui.visuals(), style::accent(ui));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
        style::steady_scroll(
            ui,
            egui::ScrollArea::vertical()
                .id_salt("game-device")
                .auto_shrink(false),
            |ui| {
                let r = style::DevicePicture::new(
                    ("game-device", &shown.id, &tab.view),
                    egui::Image::new(&texture),
                    size,
                    &callouts,
                )
                .caption(shown.credit.as_deref())
                // Room for the controls drawn beside the picture, clear of the cards: they keep
                // their size when the picture is made smaller.
                .extent(gob_devices::draw::extent(
                    controls.iter().copied(),
                    size,
                    0.0,
                ))
                .margin(gob_devices::draw::room(controls.iter().copied(), size))
                // The same size as in the Input viewer (smaller only when it does not fit).
                .max_height(size.y * crate::mapping::picture_scale(size))
                .movable_cards(true)
                .show(ui);
                // A card dropped elsewhere stays there (in the profile).
                if let Some((i, side, at)) = r.moved
                    && let Some(c) = controls.get(i)
                {
                    ops.push(Op::PictureCard(PictureCard {
                        plugin: shown.id.clone(),
                        view: tab.view.clone(),
                        control: c.id.clone(),
                        side: match side {
                            style::CalloutSide::Left => CardSide::Left,
                            style::CalloutSide::Right => CardSide::Right,
                            style::CalloutSide::Top => CardSide::Top,
                            style::CalloutSide::Bottom => CardSide::Bottom,
                        },
                        at,
                    }));
                }
                // A card's whole text when it does not fit.
                for (c, response) in callouts.iter().zip(&r.callouts) {
                    if c.lines.len() > 1 || c.lines.first().is_some_and(|l| l.chars().count() > 24)
                    {
                        response.clone().on_hover_text(format!(
                            "{}
{}",
                            c.title,
                            c.lines.join(
                                "
"
                            )
                        ));
                    }
                }
                // The controls drawn over their spots, as in the Input viewer.
                let painter = ui.painter_at(r.response.rect.expand(48.0));
                let to_screen = |at: [f32; 2]| r.picture.min + Vec2::new(at[0], at[1]) * r.scale;
                for c in &controls {
                    gob_devices::draw::leader_of(
                        &painter,
                        &pal,
                        c,
                        &shown.inputs,
                        &to_screen,
                        &live,
                    );
                }
                for (n, c) in controls.iter().enumerate() {
                    let at = to_screen(c.drawn());
                    gob_devices::draw::control(
                        &painter,
                        &pal,
                        c,
                        &shown.inputs,
                        at,
                        None,
                        r.hovered == Some(n),
                        None,
                        &live,
                        &|n| n.to_string(),
                    );
                }
            },
        );
    }
}

fn callout_side(side: CardSide) -> style::CalloutSide {
    match side {
        CardSide::Left => style::CalloutSide::Left,
        CardSide::Right => style::CalloutSide::Right,
        CardSide::Top => style::CalloutSide::Top,
        CardSide::Bottom => style::CalloutSide::Bottom,
    }
}

/// Where a card goes until it is placed by hand: beside a control moved off the picture on the
/// side it was moved to (above or below it: a row there), else the side the plugin names (also
/// for a control moved a little within the picture), so its line stays short and does not cross
/// the picture.
fn auto_side(c: &Control, size: Vec2) -> style::CalloutSide {
    match c.glyph {
        Some([_, y]) if y < 0.0 => style::CalloutSide::Top,
        Some([_, y]) if y > size.y => style::CalloutSide::Bottom,
        Some([x, _]) if x < 0.0 => style::CalloutSide::Left,
        Some([x, _]) if x > size.x => style::CalloutSide::Right,
        _ => match c.side {
            gob_devices::Side::Left => style::CalloutSide::Left,
            gob_devices::Side::Right => style::CalloutSide::Right,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_keeps_the_plugins_side_unless_moved_off_the_picture() {
        let size = Vec2::new(400.0, 300.0);
        let control = |glyph: Option<[f32; 2]>| Control {
            id: "trigger".into(),
            name: "Trigger".into(),
            kind: gob_devices::Kind::Button,
            parts: None,
            view: "front".into(),
            at: [100.0, 100.0],
            glyph,
            side: gob_devices::Side::Left,
            group: None,
            look: None,
        };
        let side = |glyph| auto_side(&control(glyph), size);
        assert_eq!(side(None), style::CalloutSide::Left);
        // Moved a little, past the middle: still the plugin's side.
        assert_eq!(side(Some([220.0, 100.0])), style::CalloutSide::Left);
        assert_eq!(side(Some([420.0, 100.0])), style::CalloutSide::Right);
        assert_eq!(side(Some([-20.0, 100.0])), style::CalloutSide::Left);
        assert_eq!(side(Some([200.0, -10.0])), style::CalloutSide::Top);
        assert_eq!(side(Some([200.0, 320.0])), style::CalloutSide::Bottom);
    }

    /// `CHEAT_SHEET=<file>` keeps the PDF, to look at it.
    #[test]
    fn the_sheet_says_the_games_actions_and_the_modes() {
        let xml = include_str!("../../../../tests/fixtures/sample_x56.xml");
        let profile = gob_gremlin::from_str(xml).expect("profile");
        let device = DeviceState::new(gob_input::DeviceInfo {
            guid: "here".into(),
            name: "Saitek Pro Flight X-56 Rhino Throttle".into(),
            vendor_id: 0x0738,
            product_id: 0xA221,
            ..Default::default()
        });
        let ctx = Context {
            profile: &profile,
            profile_name: "",
            devices: std::slice::from_ref(&device),
            vjoy: &[],
            sent: None,
            mode: "M1",
            folders: &[],
        };
        let folder = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../plugins/export/star-citizen"
        );
        let plugin = gob_export::Plugin::load(std::path::Path::new(folder)).expect("plugin");
        let catalog = plugin.catalogs.pick(None).expect("catalog").0;
        let state = State::build(profile.game_bindings("star-citizen"), None);
        let driven = Driven::of(&ctx, catalog, &state);
        let i18n = I18n::new(crate::LANGUAGES, None);
        let lines = |button| driven.sheet_lines(&i18n, &device, Input::Button(button));
        // Button 15 is vJoy button 15 in M1, and 55 in M2 and 95 in S1, which the game does not use.
        let gear = lines(15);
        assert_eq!(gear.len(), 3, "{gear:?}");
        assert!(gear[0].contains("Landing"), "{gear:?}");
        assert!(gear[1].starts_with("M2: ") && gear[2].starts_with("S1: "));
        if let Some(file) = std::env::var_os("CHEAT_SHEET") {
            let pictures = crate::mapping::Mapper::default();
            let picture = pictures.plugin_for(&device.info).expect("picture");
            let says = |input| driven.sheet_lines(&i18n, &device, input);
            crate::cheat_sheet::Sheet::new(&i18n, picture, "Star Citizen - X56", says)
                .expect("sheet")
                .write_to(std::path::Path::new(&file))
                .expect("writes");
        }
    }
}
