//! Editor of the macro action: the kind of macro, its delays and its steps as chips.

use std::ops::Range;

use eframe::egui::{self, RichText};
use gob_core::{
    Action, InputType, Key, MacroPart, MacroRepeat, MacroStep, MouseButton, macro_parts,
};
use gob_virtual::{ControlKind, GamepadControl};

use crate::action_editor::{Editor, Op, kind_icon, kind_name, py_float, vjoy_outputs};
use crate::devices_view::hat_glyph;
use crate::style::{self, icon};

const DIRECTIONS: [Option<u16>; 9] = [
    Some(0),
    Some(4500),
    Some(9000),
    Some(13500),
    Some(18000),
    Some(22500),
    Some(27000),
    Some(31500),
    None,
];

impl Editor<'_> {
    pub(crate) fn macro_editor(
        &mut self,
        ui: &mut egui::Ui,
        action: &Action,
        steps: &[MacroStep],
        repeat: MacroRepeat,
        standard_delay: Option<f64>,
    ) {
        let id = action.id.clone();
        self.type_row(ui, &id, steps, repeat);
        let standard = standard_delay.is_some();
        self.delay_row(ui, action, standard);
        let releases = show_releases(ui);
        let parts = macro_parts(steps);
        let sequence = matches!(repeat, MacroRepeat::Sequence { .. });
        let titles = ["macro-part-press", "macro-part-hold", "macro-part-release"];
        for (part, title) in parts
            .into_iter()
            .zip(titles)
            .take(if sequence { 3 } else { 1 })
        {
            if sequence {
                ui.add_space(style::SPACE_S);
                ui.label(RichText::new(self.i18n.tr(title)).strong());
            }
            self.step_strip(ui, &id, steps, part, standard, releases);
        }
        if !steps.is_empty() {
            let note = if standard {
                "macro-delays-standard"
            } else {
                "macro-delays-own"
            };
            ui.label(RichText::new(self.i18n.tr(note)).weak());
        }
        let mut pads: Vec<u32> = steps
            .iter()
            .filter_map(|s| match *s {
                MacroStep::GamepadButton { gamepad, .. }
                | MacroStep::GamepadAxis { gamepad, .. }
                | MacroStep::GamepadDpad { gamepad, .. } => Some(gamepad),
                _ => None,
            })
            .collect();
        pads.sort_unstable();
        pads.dedup();
        for pad in pads {
            self.gamepad_missing(ui, pad);
        }
        if let Some((index, steps)) = crate::macro_recorder::show(ui.ctx(), &id, self.i18n)
            && !steps.is_empty()
        {
            self.ops.push(Op::InsertMacroSteps {
                action: id,
                index,
                steps,
            });
        }
    }

    /// The kinds of macro as big buttons, and the settings of the one picked.
    fn type_row(&mut self, ui: &mut egui::Ui, id: &str, steps: &[MacroStep], repeat: MacroRepeat) {
        let (mode, count, delay) = match repeat {
            MacroRepeat::Single => ("Single", None, None),
            MacroRepeat::Count { count, delay } => ("Count", Some(count), Some(delay)),
            MacroRepeat::Hold { delay } => ("Hold", None, Some(delay)),
            MacroRepeat::Toggle { delay } => ("Toggle", None, Some(delay)),
            MacroRepeat::Sequence { delay } => ("Sequence", None, Some(delay)),
        };
        ui.horizontal_wrapped(|ui| {
            for (m, glyph) in [
                ("Single", icon::ARROW_RIGHT),
                ("Hold", icon::REPEAT),
                ("Toggle", icon::TOGGLE_LEFT),
                ("Sequence", icon::STACK),
                ("Count", icon::HASH),
            ] {
                let key = format!("macro-repeat-{}", m.to_lowercase());
                let r = type_tile(ui, m == mode, glyph, &self.i18n.tr(&key))
                    .on_hover_text(self.i18n.tr(&format!("{key}-tip")));
                if r.clicked() && m != mode {
                    self.set(id, "repeat-mode", "string", m);
                    if m == "Sequence" {
                        self.sequence_parts(id, steps);
                    }
                }
            }
        });
        if count.is_none() && delay.is_none() {
            return;
        }
        ui.horizontal(|ui| {
            if let Some(mut n) = count {
                ui.add(style::Spin::new(&mut n).range(1..=1000).suffix(" ×"))
                    .on_hover_text(self.i18n.tr("macro-repeat-count-tip"));
                if Some(n) != count {
                    self.set(id, "repeat-count", "int", n.to_string());
                }
            }
            if let Some(d) = delay {
                ui.label(self.i18n.tr("macro-repeat-delay"));
                let mut v = (d * 1000.0) as f32;
                if ui.add(ms_field(&mut v, 60_000.0)).changed() {
                    self.set(id, "repeat-delay", "float", py_float(v / 1000.0));
                }
            }
        });
    }

    /// Marks where a sequence's held and released parts start, where the macro has no marks yet.
    fn sequence_parts(&mut self, id: &str, steps: &[MacroStep]) {
        let find = |part| steps.iter().position(|s| *s == MacroStep::Part(part));
        let released = find(MacroPart::Released);
        let at = released.unwrap_or(steps.len());
        for (missing, part) in [
            (released.is_none(), MacroPart::Released),
            (find(MacroPart::Held).is_none(), MacroPart::Held),
        ] {
            if missing {
                self.ops.push(Op::InsertMacroSteps {
                    action: id.to_string(),
                    index: at,
                    steps: vec![MacroStep::Part(part)],
                });
            }
        }
    }

    /// The standard delay between all steps, and whether releases show as chips of their own.
    fn delay_row(&mut self, ui: &mut egui::Ui, action: &Action, standard: bool) {
        ui.horizontal_wrapped(|ui| {
            let mut on = standard;
            let switch = style::switch(&mut on, self.i18n.tr("macro-standard-delay"));
            if ui
                .add(switch)
                .on_hover_text(self.i18n.tr("macro-standard-delay-tip"))
                .changed()
            {
                let value = if on { "True" } else { "False" };
                self.set(&action.id, "use-standard-delay", "bool", value);
            }
            if standard {
                let mut v = (action.macro_standard_delay() * 1000.0) as f32;
                if ui.add(ms_field(&mut v, 60_000.0)).changed() {
                    self.set(&action.id, "standard-delay", "float", py_float(v / 1000.0));
                }
            }
            ui.add_space(style::SPACE_M);
            let mut releases = show_releases(ui);
            let switch = style::switch(&mut releases, self.i18n.tr("macro-show-releases"));
            if ui.add(switch).changed() {
                ui.data_mut(|d| d.insert_temp(releases_id(), releases));
            }
        });
    }

    /// The steps of one part as chips in wrapping rows, the menu adding to it, and the fields of
    /// the chip clicked.
    fn step_strip(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        steps: &[MacroStep],
        part: Range<usize>,
        standard: bool,
        releases: bool,
    ) {
        let selected_id = egui::Id::unique(("macro-selected", id));
        let selected: Option<usize> = ui.data(|d| d.get_temp(selected_id));
        let mut pick = None;
        let hidden = |i: usize| {
            (standard && matches!(steps[i], MacroStep::Pause(_)))
                || (!releases && is_release_of_shown(steps, i))
        };
        let shown: Vec<usize> = part.clone().filter(|&i| !hidden(i)).collect();
        let strip = ui.horizontal_wrapped(|ui| {
            for &i in &shown {
                if step_chip(ui, &steps[i], selected == Some(i), self.i18n).clicked() {
                    pick = Some((selected != Some(i)).then_some(i));
                }
            }
            if let Some(at) = self.add_step_menu(ui, id, part.end, icon::PLUS) {
                pick = Some(Some(at));
            }
        });
        crate::tutorial::mark(ui, "@strip", strip.response.rect);
        if let Some(place) = shown.iter().position(|&i| Some(i) == selected) {
            let next = self.selected_step(ui, id, steps, &shown, place);
            pick = pick.or(next);
        }
        if let Some(pick) = pick {
            ui.data_mut(|d| match pick {
                Some(i) => {
                    d.insert_temp(selected_id, i);
                }
                None => d.remove::<usize>(selected_id),
            });
        }
    }

    /// The fields of the chip at `shown[place]`, moving and removing it; what to select next.
    fn selected_step(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        steps: &[MacroStep],
        shown: &[usize],
        place: usize,
    ) -> Option<Option<usize>> {
        let index = shown[place];
        let step = &steps[index];
        let mut next = None;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(step_icon(step)).size(style::ICON_SIZE))
                    .on_hover_text(self.i18n.tr(step_key(step)));
                let mut edited = step.clone();
                self.step_fields(ui, id, index, &mut edited);
                if edited != *step {
                    // A press and its release stay the same key.
                    if let Some(other) = partner(steps, index)
                        && is_pressed(&edited) == is_pressed(step)
                        && let Some(step) = flipped(&edited)
                    {
                        self.ops.push(Op::SetMacroStep {
                            action: id.to_string(),
                            index: other,
                            step,
                        });
                    }
                    self.ops.push(Op::SetMacroStep {
                        action: id.to_string(),
                        index,
                        step: edited,
                    });
                }
                ui.separator();
                let to = |place: Option<usize>| place.and_then(|p| shown.get(p)).copied();
                let left = to(place.checked_sub(1));
                let right = to(Some(place + 1));
                for (glyph, key, to) in [
                    (icon::CARET_LEFT, "macro-move-left", left),
                    (icon::CARET_RIGHT, "macro-move-right", right),
                ] {
                    if style::icon_button(ui, to.is_some(), glyph, &self.i18n.tr(key)).clicked()
                        && let Some(to) = to
                    {
                        // Neighbor by neighbor, past the steps not shown.
                        let swaps: Vec<usize> = if to < index {
                            (to..index).rev().collect()
                        } else {
                            (index..to).collect()
                        };
                        self.ops
                            .extend(swaps.into_iter().map(|index| Op::SwapMacroSteps {
                                action: id.to_string(),
                                index,
                            }));
                        next = Some(Some(to));
                    }
                }
                if let Some(at) = self.add_step_menu(ui, id, index + 1, icon::PLUS_CIRCLE) {
                    next = Some(Some(at));
                }
                if style::icon_button(ui, true, icon::TRASH, &self.i18n.tr("edit-remove")).clicked()
                {
                    // With its other half: a press alone would leave the key held.
                    let mut gone: Vec<usize> =
                        partner(steps, index).into_iter().chain([index]).collect();
                    gone.sort_unstable();
                    self.ops
                        .extend(gone.into_iter().rev().map(|index| Op::RemoveMacroStep {
                            action: id.to_string(),
                            index,
                        }));
                    next = Some(None);
                }
            });
        });
        next
    }

    fn step_fields(&mut self, ui: &mut egui::Ui, id: &str, index: usize, step: &mut MacroStep) {
        match step {
            MacroStep::Pause(d) => {
                let mut v = (*d * 1000.0) as f32;
                if ui.add(ms_field(&mut v, 600_000.0)).changed() {
                    *d = f64::from(v.round()) / 1000.0;
                }
            }
            MacroStep::Key {
                scan_code,
                extended,
                pressed,
            } => {
                let key = Key {
                    scan_code: *scan_code,
                    extended: *extended,
                };
                let field = egui::Id::unique(("macro-key", id, index));
                if let Some(keys) = crate::key_capture::keys_field(ui, field, &[key], self.i18n)
                    && let Some(k) = keys.first()
                {
                    *scan_code = k.scan_code;
                    *extended = k.extended;
                }
                press_toggle(ui, self, pressed);
            }
            MacroStep::MouseButton { button, pressed } => {
                egui::ComboBox::from_id_salt(("macro-mouse", id, index))
                    .selected_text(self.i18n.tr(mouse_key(*button)))
                    .show_ui(ui, |ui| {
                        for b in MouseButton::ALL {
                            ui.selectable_value(button, b, self.i18n.tr(mouse_key(b)));
                        }
                    });
                if !matches!(button, MouseButton::WheelUp | MouseButton::WheelDown) {
                    press_toggle(ui, self, pressed);
                }
            }
            MacroStep::MouseMotion { dx, dy } => {
                ui.add(style::Spin::new(dx).range(-2000..=2000).prefix("dx "));
                ui.add(style::Spin::new(dy).range(-2000..=2000).prefix("dy "));
            }
            MacroStep::VjoyButton {
                device,
                id: button,
                pressed,
            } => {
                self.vjoy_step(ui, id, index, InputType::Button, device, button);
                press_toggle(ui, self, pressed);
            }
            MacroStep::VjoyAxis {
                device,
                id: axis,
                value,
                relative,
            } => {
                self.vjoy_step(ui, id, index, InputType::Axis, device, axis);
                axis_value(ui, value, -1.0);
                ui.add(style::switch(relative, self.i18n.tr("vjoy-relative")));
            }
            MacroStep::VjoyHat {
                device,
                id: hat,
                direction,
            } => {
                self.vjoy_step(ui, id, index, InputType::Hat, device, hat);
                hat_directions(ui, self, direction);
            }
            MacroStep::GamepadButton {
                gamepad,
                control,
                pressed,
            } => {
                self.gamepad_step(ui, id, index, ControlKind::Button, gamepad, control);
                press_toggle(ui, self, pressed);
            }
            MacroStep::GamepadAxis {
                gamepad,
                control,
                value,
            } => {
                self.gamepad_step(ui, id, index, ControlKind::Stick, gamepad, control);
                let trigger = GamepadControl::parse(control)
                    .is_some_and(|c| c.kind() == ControlKind::Trigger);
                axis_value(ui, value, if trigger { 0.0 } else { -1.0 });
            }
            MacroStep::GamepadDpad { gamepad, direction } => {
                let mut control = GamepadControl::Dpad.name().to_string();
                self.gamepad_step(ui, id, index, ControlKind::Dpad, gamepad, &mut control);
                hat_directions(ui, self, direction);
            }
            MacroStep::LogicalButton { id: input, pressed } => {
                self.logical_step(ui, id, index, InputType::Button, input);
                press_toggle(ui, self, pressed);
            }
            MacroStep::LogicalAxis {
                id: input,
                value,
                relative,
            } => {
                self.logical_step(ui, id, index, InputType::Axis, input);
                axis_value(ui, value, -1.0);
                ui.add(style::switch(relative, self.i18n.tr("vjoy-relative")));
            }
            MacroStep::LogicalHat {
                id: input,
                direction,
            } => {
                self.logical_step(ui, id, index, InputType::Hat, input);
                hat_directions(ui, self, direction);
            }
            MacroStep::RunAction { action } => self.run_action_step(ui, id, index, action),
            MacroStep::Text(text) => {
                ui.add(
                    egui::TextEdit::multiline(text)
                        .hint_text(self.i18n.tr("macro-text-hint"))
                        .desired_rows(2)
                        .desired_width(320.0),
                );
            }
            MacroStep::Launch {
                executable,
                arguments,
            } => {
                ui.add(
                    style::text_field(executable)
                        .hint_text(self.i18n.tr("run-executable"))
                        .desired_width(240.0),
                );
                if style::icon_button(ui, true, icon::FOLDER_OPEN, &self.i18n.tr("run-browse"))
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new().pick_file()
                {
                    *executable = path.display().to_string();
                }
                ui.add(
                    style::text_field(arguments)
                        .hint_text(self.i18n.tr("run-arguments"))
                        .desired_width(160.0),
                );
            }
            MacroStep::Part(_) | MacroStep::Other => {
                ui.label(RichText::new(self.i18n.tr("edit-not-editable")).weak());
            }
        }
    }

    /// The named action a run-action step runs: every action with a name that takes a button
    /// press, except the ones that use the macro (they would run themselves).
    fn run_action_step(&self, ui: &mut egui::Ui, id: &str, index: usize, action: &mut String) {
        let selected = match self.profile.action(action) {
            Some(a) => action_name(a).unwrap_or_else(|| kind_name(self.i18n, &a.kind)),
            None if action.is_empty() => self.i18n.tr("macro-run-pick"),
            None => self.i18n.tr("macro-run-missing"),
        };
        let missing = self.profile.action(action).is_none();
        let text = if missing {
            RichText::new(selected).color(ui.visuals().warn_fg_color)
        } else {
            RichText::new(selected)
        };
        egui::ComboBox::from_id_salt(("macro-run", id, index))
            .selected_text(text)
            .show_ui(ui, |ui| {
                // Once per frame while open: every action that uses this macro, also through
                // other macros' run-action steps.
                let users = self.profile.reaching(id);
                let mut named: Vec<(&Action, String)> = self
                    .profile
                    .library
                    .iter()
                    .filter(|a| a.runs_on_button() && !users.contains(a.id.as_str()))
                    .filter_map(|a| Some((a, action_name(a)?)))
                    .collect();
                named.sort_by_cached_key(|(_, n)| n.to_lowercase());
                if named.is_empty() {
                    ui.label(RichText::new(self.i18n.tr("macro-run-none")).weak());
                }
                for (a, name) in named {
                    let text = format!("{}  {name}", kind_icon(&a.kind));
                    if ui.selectable_label(*action == a.id, text).clicked() {
                        *action = a.id.clone();
                    }
                }
            })
            .response
            .on_hover_text(self.i18n.tr("macro-run-tip"));
    }

    /// Virtual stick and output of type `ty` of a step.
    fn vjoy_step(
        &self,
        ui: &mut egui::Ui,
        id: &str,
        index: usize,
        ty: InputType,
        device: &mut u32,
        output: &mut u32,
    ) {
        let salt = index.to_string();
        if let Some(picked) = self.vjoy_target(ui, id, &salt, *device, ty, *output) {
            (*device, *output) = picked;
        }
    }

    /// Logical device input of type `ty` a step sets.
    fn logical_step(
        &self,
        ui: &mut egui::Ui,
        id: &str,
        index: usize,
        ty: InputType,
        input: &mut u32,
    ) {
        let inputs: Vec<gob_core::LogicalInput> = self
            .profile
            .logical_inputs()
            .into_iter()
            .filter(|i| i.input_type == ty)
            .collect();
        ui.label(RichText::new(icon::CPU).size(style::ICON_SIZE))
            .on_hover_text(self.i18n.tr("logical-device"));
        let shown = inputs
            .iter()
            .find(|i| i.id == *input)
            .map_or_else(|| format!("#{input} ?"), |i| i.label.clone());
        egui::ComboBox::from_id_salt(("macro-logical", id, index))
            .selected_text(shown)
            .width(180.0)
            .show_ui(ui, |ui| {
                for i in &inputs {
                    ui.selectable_value(input, i.id, i.label.clone());
                }
            });
    }

    /// Gamepad and control of a step: buttons for `ControlKind::Button`, sticks and triggers
    /// for `ControlKind::Stick`, only the gamepad for the d-pad.
    fn gamepad_step(
        &self,
        ui: &mut egui::Ui,
        id: &str,
        index: usize,
        kind: ControlKind,
        gamepad: &mut u32,
        control: &mut String,
    ) {
        let controls: Vec<GamepadControl> = GamepadControl::ALL
            .into_iter()
            .filter(|c| match kind {
                ControlKind::Button => c.kind() == ControlKind::Button,
                ControlKind::Stick | ControlKind::Trigger => {
                    matches!(c.kind(), ControlKind::Stick | ControlKind::Trigger)
                }
                ControlKind::Dpad => false,
            })
            .collect();
        let salt = index.to_string();
        if let Some((pad, c)) = self.gamepad_target(ui, id, &salt, *gamepad, control, &controls) {
            *gamepad = pad;
            if let Some(c) = c {
                *control = c.name().to_string();
            }
        }
    }

    /// The menu adding steps at place `at`; the step to select once one was added.
    fn add_step_menu(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        at: usize,
        glyph: &str,
    ) -> Option<usize> {
        // New steps take the first virtual stick and gamepad, and the stick's first axis.
        let devices = self.vjoy_devices();
        let device = devices.first().map_or(1, |d| d.id);
        let axis = vjoy_outputs(devices.first(), InputType::Axis)
            .first()
            .copied()
            .unwrap_or(1);
        let pad = self.gamepad_ids().first().copied().unwrap_or(1);
        let i18n = self.i18n;
        let named = |glyph: &str, key: &str| format!("{glyph}  {}", i18n.tr(key));
        let mut add: Option<Vec<MacroStep>> = None;
        let mut record = false;
        let button = egui::Button::new(RichText::new(glyph).size(style::ICON_SIZE))
            .min_size(egui::vec2(CHIP_HEIGHT, CHIP_HEIGHT));
        let button = egui::containers::menu::MenuButton::from_button(button);
        let (response, _) = button.ui(ui, |ui| {
            let text = RichText::new(named(icon::RECORD, "macro-record")).color(style::RED);
            if ui
                .add_enabled(self.recording.is_some(), egui::Button::new(text))
                .clicked()
            {
                record = true;
                ui.close();
            }
            if ui.button(named(icon::TEXT_T, "macro-step-text")).clicked() {
                add = Some(vec![MacroStep::Text(String::new())]);
            }
            ui.menu_button(named(icon::LIGHTNING, "macro-add-action"), |ui| {
                let mut choices = vec![
                    MacroStep::Key {
                        scan_code: 0x1E,
                        extended: false,
                        pressed: true,
                    },
                    MacroStep::MouseButton {
                        button: MouseButton::Left,
                        pressed: true,
                    },
                    MacroStep::MouseMotion { dx: 0, dy: 0 },
                    MacroStep::VjoyButton {
                        device,
                        id: 1,
                        pressed: true,
                    },
                    MacroStep::VjoyAxis {
                        device,
                        id: axis,
                        value: 0.0,
                        relative: false,
                    },
                    MacroStep::VjoyHat {
                        device,
                        id: 1,
                        direction: None,
                    },
                ];
                if self.max_gamepads > 0 {
                    choices.extend([
                        MacroStep::GamepadButton {
                            gamepad: pad,
                            control: GamepadControl::A.name().into(),
                            pressed: true,
                        },
                        MacroStep::GamepadAxis {
                            gamepad: pad,
                            control: GamepadControl::LeftX.name().into(),
                            value: 0.0,
                        },
                        MacroStep::GamepadDpad {
                            gamepad: pad,
                            direction: None,
                        },
                    ]);
                }
                // Logical device steps once the profile has inputs of that type there.
                let logical = self.profile.logical_inputs();
                let first =
                    |ty: InputType| logical.iter().find(|i| i.input_type == ty).map(|i| i.id);
                if let Some(id) = first(InputType::Button) {
                    choices.push(MacroStep::LogicalButton { id, pressed: true });
                }
                if let Some(id) = first(InputType::Axis) {
                    choices.push(MacroStep::LogicalAxis {
                        id,
                        value: 0.0,
                        relative: false,
                    });
                }
                if let Some(id) = first(InputType::Hat) {
                    choices.push(MacroStep::LogicalHat {
                        id,
                        direction: None,
                    });
                }
                choices.push(MacroStep::RunAction {
                    action: String::new(),
                });
                for step in choices {
                    if ui
                        .button(named(step_icon(&step), step_key(&step)))
                        .clicked()
                    {
                        // A press comes with its release.
                        let release = flipped(&step);
                        add = Some([step].into_iter().chain(release).collect());
                    }
                }
            });
            if ui
                .button(named(icon::ROCKET_LAUNCH, "macro-step-launch"))
                .clicked()
            {
                add = Some(vec![MacroStep::Launch {
                    executable: String::new(),
                    arguments: String::new(),
                }]);
            }
            ui.menu_button(named(icon::GEAR_SIX, "macro-add-system"), |ui| {
                for key in SYSTEM_KEYS {
                    if ui.button(crate::key_capture::name(key, i18n)).clicked() {
                        add = Some(press_keys(&[key]));
                    }
                }
                ui.separator();
                for (name, keys) in SYSTEM_SHORTCUTS {
                    if ui.button(i18n.tr(name)).clicked() {
                        add = Some(press_keys(keys));
                    }
                }
            });
            if ui.button(named(icon::TIMER, "macro-step-pause")).clicked() {
                add = Some(vec![MacroStep::Pause(0.05)]);
            }
            if add.is_some() {
                ui.close();
            }
        });
        crate::tutorial::mark(ui, "@add-step", response.rect);
        response.on_hover_text(i18n.tr("macro-add-step"));
        if record && let Some(input) = self.recording {
            crate::macro_recorder::start(ui.ctx(), input.subscribe_timed(), id, at);
        }
        let steps = add?;
        self.ops.push(Op::InsertMacroSteps {
            action: id.to_string(),
            index: at,
            steps,
        });
        Some(at)
    }
}

/// Side of the add button and height of a chip's box.
const CHIP_HEIGHT: f32 = 32.0;
/// Room under a chip's box for its down or up mark.
const CHIP_MARK: f32 = 12.0;

const fn system_key(scan_code: u16, extended: bool) -> Key {
    Key {
        scan_code,
        extended,
    }
}

const SYSTEM_KEYS: [Key; 8] = [
    system_key(0x20, true), // mute
    system_key(0x2e, true), // volume down
    system_key(0x30, true), // volume up
    system_key(0x22, true), // play / pause
    system_key(0x10, true), // previous track
    system_key(0x19, true), // next track
    system_key(0x24, true), // stop
    system_key(0x21, true), // calculator
];

const WIN: Key = system_key(0x5b, true);
const SHIFT: Key = system_key(0x2a, false);
const SYSTEM_SHORTCUTS: [(&str, &[Key]); 3] = [
    ("macro-system-desktop", &[WIN, system_key(0x20, false)]),
    (
        "macro-system-screenshot",
        &[WIN, SHIFT, system_key(0x1f, false)],
    ),
    (
        "macro-system-tasks",
        &[system_key(0x1d, false), SHIFT, system_key(0x01, false)],
    ),
];

/// The steps pressing `keys` together: down in order, up the other way round.
fn press_keys(keys: &[Key]) -> Vec<MacroStep> {
    let step = |k: &Key, pressed| MacroStep::Key {
        scan_code: k.scan_code,
        extended: k.extended,
        pressed,
    };
    let down = keys.iter().map(|k| step(k, true));
    down.chain(keys.iter().rev().map(|k| step(k, false)))
        .collect()
}

/// Whether a step presses (`Some(true)`) or releases something; `None` for the others and for
/// the wheel, whose notches have no release.
fn is_pressed(step: &MacroStep) -> Option<bool> {
    match *step {
        MacroStep::MouseButton {
            button: MouseButton::WheelUp | MouseButton::WheelDown,
            ..
        } => None,
        MacroStep::Key { pressed, .. }
        | MacroStep::MouseButton { pressed, .. }
        | MacroStep::VjoyButton { pressed, .. }
        | MacroStep::GamepadButton { pressed, .. }
        | MacroStep::LogicalButton { pressed, .. } => Some(pressed),
        _ => None,
    }
}

/// The release of a press and the other way round.
pub(crate) fn flipped(step: &MacroStep) -> Option<MacroStep> {
    is_pressed(step)?;
    let mut step = step.clone();
    if let MacroStep::Key { pressed, .. }
    | MacroStep::MouseButton { pressed, .. }
    | MacroStep::VjoyButton { pressed, .. }
    | MacroStep::GamepadButton { pressed, .. }
    | MacroStep::LogicalButton { pressed, .. } = &mut step
    {
        *pressed = !*pressed;
    }
    Some(step)
}

/// The release that ends the press at `index`, or the press the release there ends.
fn partner(steps: &[MacroStep], index: usize) -> Option<usize> {
    let step = &steps[index];
    let other = flipped(step)?;
    // The next step of the same key must be the other half, else this one has none.
    let same = |s: &&MacroStep| **s == other || *s == step;
    let found = if is_pressed(step)? {
        let after = &steps[index + 1..];
        index + 1 + after.iter().position(|s| same(&s))?
    } else {
        steps[..index].iter().rposition(|s| same(&s))?
    };
    (steps[found] == other).then_some(found)
}

/// With releases not shown: the release of a press that is, or the pause while it was held.
fn is_release_of_shown(steps: &[MacroStep], index: usize) -> bool {
    let ends = |i: usize| is_pressed(&steps[i]) == Some(false) && partner(steps, i).is_some();
    match steps[index] {
        MacroStep::Pause(_) => index + 1 < steps.len() && ends(index + 1),
        _ => ends(index),
    }
}

fn releases_id() -> egui::Id {
    egui::Id::unique("macro-show-releases")
}

fn show_releases(ui: &egui::Ui) -> bool {
    ui.data(|d| d.get_temp(releases_id())).unwrap_or(true)
}

fn ms_field(value: &mut f32, max: f32) -> style::Spin<'_, f32> {
    style::Spin::new(value)
        .range(0.0..=max)
        .step(10.0)
        .decimals(0)
        .suffix(" ms")
}

/// A kind of macro: a big button with its icon over its name.
fn type_tile(ui: &mut egui::Ui, selected: bool, glyph: &str, name: &str) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(116.0, 72.0), egui::Sense::click());
    crate::tutorial::mark(ui, name, rect);
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, name)
    });
    let visuals = ui.style().interact(&r);
    let (stroke, color) = if selected {
        let accent = style::accent(ui);
        (egui::Stroke::new(2.0, accent), accent)
    } else {
        (visuals.bg_stroke, ui.visuals().text_color())
    };
    ui.painter().rect(
        rect,
        style::RADIUS,
        visuals.weak_bg_fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let at = |y: f32| egui::pos2(rect.center().x, rect.top() + y);
    let font = egui::FontId::proportional(26.0);
    ui.painter()
        .text(at(22.0), egui::Align2::CENTER_CENTER, glyph, font, color);
    let mut job = egui::text::LayoutJob::simple(
        name.to_string(),
        egui::TextStyle::Small.resolve(ui.style()),
        color,
        rect.width() - 12.0,
    );
    job.halign = egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let top = at(53.0 - galley.size().y / 2.0);
    ui.painter().galley(top, galley, color);
    r
}

/// One step as a chip: a key or button in a box with a mark below, pointing down for a press and
/// up for a release; a delay as plain text.
pub(crate) fn step_chip(
    ui: &mut egui::Ui,
    step: &MacroStep,
    selected: bool,
    i18n: &gob_i18n::I18n,
) -> egui::Response {
    let text = chip_text(step, i18n);
    let mut font = egui::TextStyle::Button.resolve(ui.style());
    // The mouse with its button lit, big enough to tell which.
    let mouse = match step {
        MacroStep::MouseButton { button, .. } => mouse_glyph(*button),
        _ => None,
    };
    if mouse.is_some() {
        font.size = 22.0;
    }
    let color = ui.visuals().strong_text_color();
    let galley = ui.painter().layout_no_wrap(
        mouse.map_or_else(|| text.clone(), String::from),
        font,
        color,
    );
    let size = egui::vec2(
        (galley.size().x + 16.0).max(CHIP_HEIGHT),
        CHIP_HEIGHT + CHIP_MARK,
    );
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
    let pressed = is_pressed(step);
    let name = match pressed {
        Some(true) => format!("{text} ({})", i18n.tr("macro-press")),
        Some(false) => format!("{text} ({})", i18n.tr("macro-release")),
        None => text,
    };
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, &name)
    });
    let accent = style::accent(ui);
    let boxed = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), CHIP_HEIGHT));
    let delay = matches!(step, MacroStep::Pause(_));
    let stroke = match (selected, delay) {
        (true, _) => egui::Stroke::new(2.0, accent),
        (false, false) => egui::Stroke::new(1.0, accent),
        (false, true) if r.hovered() => ui.visuals().widgets.hovered.bg_stroke,
        (false, true) => egui::Stroke::NONE,
    };
    let fill = if delay {
        egui::Color32::TRANSPARENT
    } else if r.hovered() {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        ui.visuals().faint_bg_color
    };
    ui.painter()
        .rect(boxed, 4, fill, stroke, egui::StrokeKind::Inside);
    let at = boxed.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, color);
    if let Some(down) = pressed {
        let c = egui::pos2(rect.center().x, boxed.bottom() + CHIP_MARK / 2.0);
        let (base, tip) = if down { (-3.0, 3.0) } else { (3.0, -3.0) };
        let points = vec![
            c + egui::vec2(-5.0, base),
            c + egui::vec2(5.0, base),
            c + egui::vec2(0.0, tip),
        ];
        let color = if down {
            accent
        } else {
            ui.visuals().weak_text_color()
        };
        ui.painter().add(egui::Shape::convex_polygon(
            points,
            color,
            egui::Stroke::NONE,
        ));
    }
    r.on_hover_text(name)
}

/// The buttons that have a picture of their own.
fn mouse_glyph(button: MouseButton) -> Option<&'static str> {
    match button {
        MouseButton::Left => Some(icon::MOUSE_LEFT_CLICK),
        MouseButton::Right => Some(icon::MOUSE_RIGHT_CLICK),
        MouseButton::Middle => Some(icon::MOUSE_MIDDLE_CLICK),
        _ => None,
    }
}

pub(crate) fn chip_text(step: &MacroStep, i18n: &gob_i18n::I18n) -> String {
    let glyph = step_icon(step);
    let arrow = |d: Option<u16>| hat_glyph(d);
    match step {
        MacroStep::Pause(s) if *s < 1.0 => format!("{:.0} ms", s * 1000.0),
        MacroStep::Pause(s) => format!("{} s", (s * 100.0).round() / 100.0),
        MacroStep::Key {
            scan_code,
            extended,
            ..
        } => crate::key_capture::name(system_key(*scan_code, *extended), i18n),
        MacroStep::MouseButton { button, .. } => {
            format!("{glyph} {}", i18n.tr(mouse_key(*button)))
        }
        MacroStep::MouseMotion { dx, dy } => format!("{glyph} {dx}, {dy}"),
        MacroStep::VjoyButton { id, .. } | MacroStep::LogicalButton { id, .. } => {
            format!("{glyph} {id}")
        }
        MacroStep::VjoyAxis { value, .. }
        | MacroStep::GamepadAxis { value, .. }
        | MacroStep::LogicalAxis { value, .. } => format!("{glyph} {:.0} %", value * 100.0),
        MacroStep::VjoyHat { direction, .. }
        | MacroStep::GamepadDpad { direction, .. }
        | MacroStep::LogicalHat { direction, .. } => format!("{glyph} {}", arrow(*direction)),
        MacroStep::GamepadButton { control, .. } => format!("{glyph} {}", control.to_uppercase()),
        MacroStep::Text(text) => {
            let line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut short: String = line.chars().take(24).collect();
            if short.len() < line.len() {
                short.push('…');
            }
            format!("{glyph} {short}")
        }
        MacroStep::Launch { executable, .. } => {
            let name = std::path::Path::new(executable)
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| i18n.tr(step_key(step)));
            format!("{glyph} {name}")
        }
        MacroStep::RunAction { .. } | MacroStep::Part(_) | MacroStep::Other => {
            format!("{glyph} {}", i18n.tr(step_key(step)))
        }
    }
}

/// Axis value of a step, `low..=1`.
fn axis_value(ui: &mut egui::Ui, value: &mut f64, low: f32) {
    let mut v = (*value as f32).clamp(low, 1.0);
    if ui
        .add(
            style::Spin::new(&mut v)
                .range(low..=1.0)
                .step(0.01)
                .decimals(2),
        )
        .changed()
    {
        *value = f64::from(v);
    }
}

fn hat_directions(ui: &mut egui::Ui, editor: &Editor<'_>, direction: &mut Option<u16>) {
    for d in DIRECTIONS {
        let tip = editor.i18n.tr(hat_key(d));
        if style::icon_toggle(ui, *direction == d, hat_glyph(d), &tip).clicked() {
            *direction = d;
        }
    }
}

fn press_toggle(ui: &mut egui::Ui, editor: &Editor<'_>, pressed: &mut bool) {
    for (value, glyph, key) in [
        (true, icon::ARROW_LINE_DOWN, "macro-press"),
        (false, icon::ARROW_LINE_UP, "macro-release"),
    ] {
        if style::icon_toggle(ui, *pressed == value, glyph, &editor.i18n.tr(key)).clicked() {
            *pressed = value;
        }
    }
}

fn step_icon(step: &MacroStep) -> &'static str {
    match step {
        MacroStep::Pause(_) => icon::TIMER,
        MacroStep::Key { .. } => icon::KEYBOARD,
        MacroStep::MouseButton { .. } => icon::MOUSE,
        MacroStep::MouseMotion { .. } => icon::ARROWS_OUT_CARDINAL,
        MacroStep::VjoyButton { .. } | MacroStep::VjoyAxis { .. } | MacroStep::VjoyHat { .. } => {
            icon::JOYSTICK
        }
        MacroStep::GamepadButton { .. }
        | MacroStep::GamepadAxis { .. }
        | MacroStep::GamepadDpad { .. } => icon::GAME_CONTROLLER,
        MacroStep::LogicalButton { .. }
        | MacroStep::LogicalAxis { .. }
        | MacroStep::LogicalHat { .. } => icon::CPU,
        MacroStep::RunAction { .. } => icon::PERSON_SIMPLE_RUN,
        MacroStep::Text(_) => icon::TEXT_T,
        MacroStep::Launch { .. } => icon::ROCKET_LAUNCH,
        MacroStep::Part(_) | MacroStep::Other => icon::PUZZLE_PIECE,
    }
}

/// Name of a step's type, as in the add menu.
fn step_key(step: &MacroStep) -> &'static str {
    match step {
        MacroStep::Pause(_) => "macro-step-pause",
        MacroStep::Key { .. } => "macro-step-key",
        MacroStep::MouseButton { .. } => "macro-step-mouse-button",
        MacroStep::MouseMotion { .. } => "macro-step-mouse-motion",
        MacroStep::VjoyButton { .. } => "macro-step-vjoy-button",
        MacroStep::VjoyAxis { .. } => "macro-step-vjoy-axis",
        MacroStep::VjoyHat { .. } => "macro-step-vjoy-hat",
        MacroStep::GamepadButton { .. } => "macro-step-pad-button",
        MacroStep::GamepadAxis { .. } => "macro-step-pad-axis",
        MacroStep::GamepadDpad { .. } => "macro-step-pad-dpad",
        MacroStep::LogicalButton { .. } => "macro-step-logical-button",
        MacroStep::LogicalAxis { .. } => "macro-step-logical-axis",
        MacroStep::LogicalHat { .. } => "macro-step-logical-hat",
        MacroStep::RunAction { .. } => "macro-step-run-action",
        MacroStep::Text(_) => "macro-step-text",
        MacroStep::Launch { .. } => "macro-step-launch",
        MacroStep::Part(_) | MacroStep::Other => "edit-not-editable",
    }
}

/// The name the user gave an action (its card title), if any.
fn action_name(a: &Action) -> Option<String> {
    a.label()
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != "None")
        .map(String::from)
}

/// The i18n key of a mouse button's name.
pub(crate) fn mouse_key(b: MouseButton) -> &'static str {
    match b {
        MouseButton::Left => "mouse-left",
        MouseButton::Right => "mouse-right",
        MouseButton::Middle => "mouse-middle",
        MouseButton::Forward => "mouse-forward",
        MouseButton::Back => "mouse-back",
        MouseButton::WheelUp => "mouse-wheel-up",
        MouseButton::WheelDown => "mouse-wheel-down",
    }
}

fn hat_key(d: Option<u16>) -> &'static str {
    match d {
        None => "hat-center",
        Some(0) => "hat-north",
        Some(4500) => "hat-north-east",
        Some(9000) => "hat-east",
        Some(13500) => "hat-south-east",
        Some(18000) => "hat-south",
        Some(22500) => "hat-south-west",
        Some(27000) => "hat-west",
        _ => "hat-north-west",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::mpsc::Sender;
    use std::time::{Duration, Instant};

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use gob_core::{ActionKind, NewAction, Profile};
    use gob_input::{InputEvent, Timed};

    use super::*;

    const DEV: &str = "11111111-0000-0000-0000-000000000001";

    struct State {
        profile: Profile,
        id: String,
        ops: Vec<Op>,
        /// Starts a recording fed by the test.
        record: Option<std::sync::mpsc::Receiver<Timed>>,
    }

    fn harness(language: &str) -> Harness<'static, State> {
        let mut profile = Profile::default();
        let root = profile.bind(DEV, "button", "1", "Default");
        let id = profile
            .add_child(&root, "actions", Action::new(&NewAction::Macro))
            .unwrap();
        let mut i18n = gob_i18n::I18n::new(crate::LANGUAGES, None);
        i18n.set_language(language);
        let state = State {
            profile,
            id,
            ops: Vec::new(),
            record: None,
        };
        Harness::builder()
            .with_size(egui::vec2(760.0, 620.0))
            .with_accessibility_check(false)
            .with_context_setup(|ctx| crate::style::install_fonts(ctx, false))
            .build_ui_state(
                move |ui, s: &mut State| {
                    if let Some(events) = s.record.take() {
                        crate::macro_recorder::start(ui.ctx(), events, &s.id, 0);
                    }
                    let mut editor = Editor {
                        profile: &s.profile,
                        i18n: &i18n,
                        ops: &mut s.ops,
                        behavior: InputType::Button,
                        vjoy: &[],
                        gamepads: &[],
                        max_gamepads: 0,
                        inputs: &[],
                        recording: None,
                        input: Some((DEV, 1)),
                        place: None,
                        roots: Vec::new(),
                        leds: &HashSet::new(),
                        experimental: false,
                        voice_on: false,
                        osc_on: false,
                        advanced: true,
                        monotonic_curves: true,
                        curve_right_click_invert: false,
                        curve_presets: &[],
                        voice_links: Default::default(),
                        use_counts: Default::default(),
                        lane: None,
                    };
                    let action = s.profile.action(&s.id).unwrap();
                    let ActionKind::Macro {
                        steps,
                        repeat,
                        standard_delay,
                        ..
                    } = action.kind()
                    else {
                        panic!("not a macro");
                    };
                    editor.macro_editor(ui, action, &steps, repeat, standard_delay);
                    for op in s.ops.drain(..) {
                        crate::action_editor::apply(&mut s.profile, op);
                    }
                },
                state,
            )
    }

    fn steps(h: &Harness<'_, State>) -> Vec<MacroStep> {
        let s = h.state();
        match s.profile.action(&s.id).unwrap().kind() {
            ActionKind::Macro { steps, .. } => steps,
            _ => panic!("not a macro"),
        }
    }

    /// Presses and releases of the keys (scan code) at these times (ms).
    fn play(events: &Sender<Timed>, keys: &[(u16, bool, u64)]) {
        let start = Instant::now();
        for &(scan_code, pressed, ms) in keys {
            let event = InputEvent::Key {
                scan_code,
                extended: false,
                pressed,
            };
            let read = start + Duration::from_millis(ms);
            events.send(Timed { event, read }).unwrap();
        }
    }

    #[test]
    fn a_virtual_button_is_picked_from_a_grid() {
        let mut h = harness("en");
        let id = h.state().id.clone();
        let step = MacroStep::VjoyButton {
            device: 1,
            id: 58,
            pressed: true,
        };
        let p = &mut h.state_mut().profile;
        p.insert_macro_steps(&id, 0, &[step]);
        h.set_size(egui::vec2(1100.0, 620.0));
        h.run_steps(3);
        h.get_by_label_contains("58").click();
        h.run_steps(3);
        h.get_by_value("Button 58").click();
        h.run_steps(3);
        let at = |label: &str| h.get_by_label(label).rect().min;
        assert_eq!(at("1").y, at("16").y, "16 buttons in a row");
        assert_eq!(at("1").x, at("113").x);
        h.get_by_label("60").click();
        h.run_steps(3);
        assert!(matches!(
            steps(&h)[..],
            [MacroStep::VjoyButton { id: 60, .. }]
        ));
    }

    #[test]
    fn records_edits_and_removes_steps() {
        let mut h = harness("en");
        let (tx, rx) = std::sync::mpsc::channel();
        h.state_mut().record = Some(rx);
        h.step();
        play(&tx, &[(30, true, 0), (30, false, 117), (48, true, 1317)]);
        h.step();
        h.get_by_label_contains("Stop recording").click();
        h.step();
        h.run_steps(3);
        let key = |scan_code, pressed| MacroStep::Key {
            scan_code,
            extended: false,
            pressed,
        };
        let recorded = [
            key(30, true),
            MacroStep::Pause(0.117),
            key(30, false),
            MacroStep::Pause(1.2),
            key(48, true),
            key(48, false),
        ];
        assert_eq!(steps(&h), recorded);

        // Standard delays: the recorded ones are kept, out of sight.
        h.get_by_label("117 ms");
        h.get_by_label("Use standard delays").click();
        h.run_steps(3);
        assert!(h.query_by_label("117 ms").is_none());
        assert_eq!(steps(&h), recorded);

        // Releases hidden: removing a press removes its release too.
        h.get_by_label("Show key down / key up").click();
        h.run_steps(3);
        let name = crate::platform::key_name(system_key(30, false));
        assert!(h.query_by_label(&format!("{name} (Release)")).is_none());
        h.get_by_label(&format!("{name} (Press)")).click();
        h.run_steps(3);
        h.get_by_label(icon::TRASH).click();
        h.run_steps(3);
        assert_eq!(
            steps(&h),
            [
                MacroStep::Pause(0.117),
                MacroStep::Pause(1.2),
                key(48, true),
                key(48, false)
            ]
        );

        // A sequence gets its three parts, once.
        for kind in ["Sequence", "Toggle", "Sequence"] {
            h.get_by_label(kind).click();
            h.run_steps(3);
        }
        h.get_by_label("While held");
        assert_eq!(
            steps(&h)[4..],
            [
                MacroStep::Part(MacroPart::Held),
                MacroStep::Part(MacroPart::Released)
            ]
        );
    }

    #[test]
    fn halves_of_a_press() {
        let mut steps = press_keys(&[WIN, SHIFT]);
        steps.extend(press_keys(&[WIN]));
        assert_eq!(partner(&steps, 0), Some(3));
        assert_eq!(partner(&steps, 2), Some(1));
        assert_eq!(partner(&steps, 5), Some(4));
        // Pressed again before it was let go: the first press has no release.
        steps.remove(3);
        assert_eq!(partner(&steps, 0), None);
    }
}
