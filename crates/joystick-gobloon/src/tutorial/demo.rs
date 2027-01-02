//! What the tours show where the user may have nothing yet: a controller that moves by itself and
//! a profile with one of each kind of action. Nothing done with them reaches the user's profile.

use eframe::egui;
use gob_core::curve::CurveType;
use gob_core::{
    Action, InputType, Item, Key, MacroStep, NewAction, Profile, Property, ScriptSource,
};
use gob_i18n::I18n;
use gob_input::{DeviceInfo, DeviceState};

use crate::devices_view::DevicesView;
use crate::profile_view::LoadedProfile;
use crate::settings::{DeviceLayout, Settings};

const GUID: &str = "tutorial-stick";
const MODE: &str = "Default";

pub struct Demo {
    profile: LoadedProfile,
    view: DevicesView,
    calibration: crate::calibration_view::CalibrationView,
    scripts: crate::scripts_view::ScriptsView,
    /// The input the view was last told to show.
    shown: Option<(&'static str, u32)>,
}

/// A T.16000M: it has a picture, and all kinds of controls.
pub fn stick(time: f64) -> DeviceState {
    let mut d = DeviceState::new(DeviceInfo {
        guid: GUID.into(),
        name: "T.16000M".into(),
        vendor_id: 0x044F,
        product_id: 0xB10A,
        axes: vec![1, 2, 6, 7],
        buttons: 16,
        hats: 1,
        ..Default::default()
    });
    for (axis, speed, far) in [(0, 0.9, 0.75), (1, 0.6, 0.6), (5, 0.4, 0.4), (6, 0.25, 0.9)] {
        d.axes[axis] = ((time * speed).sin() * far) as f32;
        d.raw[axis] = (d.axes[axis] * 32767.0) as i32;
    }
    d
}

fn key(scan_code: u16) -> Key {
    Key {
        scan_code,
        extended: false,
    }
}

fn profile() -> Profile {
    let mut p = Profile::default();
    if p.modes.is_empty() {
        p.add_mode(MODE, None);
    }
    let mode = p.modes[0].name.clone();
    let vjoy = |input_type, input_id| NewAction::MapToVjoy {
        input_type,
        device: 1,
        input_id,
    };
    let mut add = |ty: &str, id: &str, kinds: &[NewAction]| -> Vec<String> {
        let root = p.bind(GUID, ty, id, &mode);
        (kinds.iter())
            .filter_map(|k| p.add_child(&root, "actions", Action::new(k)))
            .collect()
    };
    let axis = [NewAction::ResponseCurve, vjoy(InputType::Axis, 1)];
    let curve = add("axis", "1", &axis).remove(0);
    add("axis", "2", &[vjoy(InputType::Axis, 2)]);
    add("button", "1", &[vjoy(InputType::Button, 1)]);
    let keys = add("button", "2", &[NewAction::MapToKeyboard]).remove(0);
    let steps = add("button", "3", &[NewAction::Macro]).remove(0);
    let tempo = add("button", "4", &[NewAction::Tempo]).remove(0);
    let target = mode.clone();
    add("button", "5", &[NewAction::ChangeMode { target }]);
    add("hat", "1", &[vjoy(InputType::Hat, 1)]);

    if let Some(a) = p.action_mut(&curve) {
        // Gentle around the middle, whole at the ends, with a small deadzone.
        a.set("curve-type", "string", CurveType::MonotoneCubic.name());
        let points = [
            (-1.0, -1.0),
            (-0.5, -0.25),
            (0.0, 0.0),
            (0.5, 0.25),
            (1.0, 1.0),
        ];
        *a.group_mut("control-points") = (points.iter())
            .map(|(x, y)| {
                Item::Property(Property {
                    ty: "point2d".into(),
                    name: "point".into(),
                    value: format!("{x:?},{y:?}"),
                })
            })
            .collect();
        for item in a.group_mut("deadzone") {
            if let Item::Property(p) = item {
                match p.name.as_str() {
                    "center-low" => p.value = "-0.05".into(),
                    "center-high" => p.value = "0.05".into(),
                    _ => {}
                }
            }
        }
    }
    // G, and a macro: 1, a pause, 2.
    p.set_keys(&keys, &[key(0x22)]);
    let press = |scan_code, pressed| MacroStep::Key {
        scan_code,
        extended: false,
        pressed,
    };
    let pause = MacroStep::Pause(0.1);
    let all = [
        press(0x02, true),
        press(0x02, false),
        pause,
        press(0x03, true),
        press(0x03, false),
    ];
    p.insert_macro_steps(&steps, 0, &all);
    for (group, code) in [("short-actions", 0x22), ("long-actions", 0x31)] {
        let child = p.add_child(&tempo, group, Action::new(&NewAction::MapToKeyboard));
        if let Some(child) = child {
            p.set_keys(&child, &[key(code)]);
        }
    }
    let code = "-- Button 1 held: key F\nlocal f = script.key{ name = \"F\" }\n";
    p.add_script("Script 1", ScriptSource::Code(code.into()));
    p
}

impl Demo {
    pub fn new() -> Self {
        Self {
            profile: LoadedProfile::new(profile(), None),
            view: DevicesView::default(),
            calibration: Default::default(),
            scripts: Default::default(),
            shown: None,
        }
    }

    /// The Profile page with the sample; `input` = the one whose actions show, else the picture.
    pub fn profile(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        settings: &Settings,
        input: Option<(&'static str, u32)>,
    ) {
        self.view.advanced = settings.advanced;
        self.view.layout = match input {
            Some(_) => DeviceLayout::List,
            None => DeviceLayout::Both,
        };
        if self.shown != input || input.is_none() {
            self.shown = input;
            let (ty, id) = input.unwrap_or(("axis", 1));
            self.view.select(GUID, ty, id);
        }
        let devices = [stick(ui.input(|i| i.time))];
        let mut ops = Vec::new();
        self.view
            .show(ui, i18n, Some(&self.profile), &devices, &mut ops, &[]);
    }

    pub fn calibration(&mut self, ui: &mut egui::Ui, i18n: &I18n) {
        let devices = [stick(ui.input(|i| i.time))];
        let (saved, settings) = Default::default();
        self.calibration
            .show(ui, i18n, &devices, &saved, &settings, false);
    }

    pub fn scripts(&mut self, ui: &mut egui::Ui, i18n: &I18n) {
        let devices = [stick(0.0)];
        let p = &self.profile.profile;
        self.scripts
            .show(ui, i18n, p, None, &devices, &[], &mut Vec::new());
    }
}
