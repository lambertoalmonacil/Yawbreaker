//! The welcome at the first start: check the controller, say what you play, see what will change,
//! one button that sets it all up, and a last look at what the game receives. It only leads: the
//! profile comes from `ready_profiles` or the wizard's automapping, the virtual devices from
//! `virtual_setup`, hiding from `auto_hide` (only while the profile runs, so it always ends).
//! The app does the work ([`Do`]) and tells how it went ([`Event`]); whatever goes wrong or is
//! cancelled on the way asks for [`Do::Undo`].

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use gob_core::{InputLayout, PadRole, Profile};
use gob_engine::{InputKind, OutputTap, Sent, Value};
use gob_i18n::I18n;
use gob_input::{AXIS_SLOTS, DeviceState};
use gob_virtual::{Capabilities, Change, DeviceConfig, DeviceInfo, GamepadControl};

use crate::ready_profiles::{PROFILES, ReadyProfile};
use crate::style::{self, icon};
use crate::wizard_view::{Mapping, PadMapping, Plan, layout_of};

/// How long new virtual devices may take to appear.
const APPEAR: Duration = Duration::from_secs(10);
/// An axis moved this far was moved by a hand.
const MOVED: f32 = 0.2;

/// Whether the welcome opens by itself: only for somebody new. `known`: settings are there
/// already (from any earlier start); `at_logon`: started in the tray, not by the user.
pub fn at_first_start(known: bool, at_logon: bool) -> bool {
    !known && !at_logon
}

#[derive(Clone, Copy, PartialEq)]
enum Goal {
    Ready(usize),
    Joystick,
    Xbox,
}

#[derive(Clone, PartialEq, Debug)]
enum Step {
    Controller,
    Game,
    Prepare,
    /// The virtual devices are being made, since then.
    Creating(Instant),
    Starting,
    Test,
    /// Simple or advanced, the last question; `true`: only to look at the controller.
    Mode(bool),
    Failed(String),
}

/// What the app does for the welcome.
#[derive(Debug, PartialEq)]
pub enum Do {
    /// Keep what was there, open [`Welcome::profile`] and make the virtual devices it lacks.
    Prepare,
    /// Activate the profile.
    Start,
    /// Stop it and put back what [`Do::Prepare`] kept.
    Undo,
    /// Switch vJoy on.
    DriverOn,
    /// Let this program see hidden controllers.
    SeeHidden,
    /// Done: the new profile stays; save it.
    Finish,
    /// "Why doesn't my game see the controller?"
    Check,
    /// Only look at the controller: the Input viewer.
    Look,
    Close,
}

/// How the app's work went.
pub enum Event {
    /// The virtual devices are there, or why not.
    Made(Result<(), String>),
    Started(Result<(), String>),
    /// The running profile stopped by itself.
    Stopped(String),
}

/// What the app knows, every frame.
pub struct Seen<'a> {
    pub devices: &'a [DeviceState],
    pub vjoy: &'a [DeviceInfo],
    pub configs: &'a [DeviceConfig],
    /// `None` without virtual devices: then why, as a text key.
    pub caps: Option<Capabilities>,
    pub missing: Option<&'static str>,
    /// Switched on (vJoy can be off).
    pub enabled: bool,
    /// The configuration is being read or changed.
    pub busy: bool,
    /// Devices can be hidden.
    pub hiding: bool,
    /// Programs need leave to see hidden devices: this one may lack it.
    pub may_be_hidden: bool,
    /// What the virtual devices lack for [`Welcome::profile`].
    pub changes: &'a [Change],
    pub running: Option<&'a OutputTap>,
    /// A profile runs now, from before the welcome.
    pub active: bool,
}

pub struct Welcome {
    step: Step,
    /// How each controller was at first and whether it was worked since.
    seen: HashMap<String, ([f32; AXIS_SLOTS], bool)>,
    /// Controllers left out of the profile.
    left_out: Vec<String>,
    goal: Goal,
    profile: Option<(Profile, String)>,
    pub hide: bool,
    /// Hiding failed while the rest works.
    pub hide_error: Option<String>,
    /// What the game got first per output: changes from there are the user's.
    first: HashMap<Sent, Value>,
    received: bool,
    /// The driver of virtual Xbox controllers answers.
    gamepads: bool,
    /// The program's mode picked last: everything is shown.
    pub advanced: bool,
}

/// The installer's answers and this page's: the drivers a goal needs are the same in both
/// (`installer/Yawbreaker.iss`, checked by a test).
fn needs_gamepad(goal: Goal) -> bool {
    !matches!(goal, Goal::Joystick)
}

/// Which part of an Xbox controller each controller plays: the first stick and the first throttle.
fn roles(used: &[&DeviceState]) -> Vec<Option<PadRole>> {
    let throttle = |d: &DeviceState| {
        let name = d.info.name.to_lowercase();
        name.contains("throttle") || name.contains("quadrant")
    };
    let lever = used.iter().position(|d| throttle(d));
    let stick = (used.iter())
        .position(|d| !throttle(d) && d.info.axes.contains(&1) && d.info.axes.contains(&2))
        .or((lever.is_none() && !used.is_empty()).then_some(0));
    (0..used.len())
        .map(|n| match Some(n) {
            n if n == stick => Some(PadRole::Stick),
            n if n == lever => Some(PadRole::Throttle),
            _ => None,
        })
        .collect()
}

/// A basic profile: each controller onto its own virtual joystick, with room for all it has, or
/// as parts of one Xbox controller. Joysticks other programs hold are left alone.
fn basic(name: String, used: &[&DeviceState], xbox: bool, vjoy: &[DeviceInfo], max: u32) -> Plan {
    let mut plan = Plan {
        name,
        maps: Vec::new(),
        pads: Vec::new(),
        reverse: false,
    };
    if xbox {
        plan.pads = (used.iter().zip(roles(used)))
            .filter_map(|(d, role)| Some(PadMapping::new(d, role?)))
            .collect();
        return plan;
    }
    let free = |v: &&DeviceInfo| v.status != gob_virtual::Status::Busy;
    let mut ids: Vec<u32> = vjoy.iter().filter(free).map(|v| v.id).collect();
    ids.extend((1..=max).filter(|id| !vjoy.iter().any(|v| v.id == *id)));
    for (d, id) in used.iter().zip(ids) {
        let from = layout_of(d);
        let mut to = match vjoy.iter().find(|v| v.id == id) {
            Some(v) => InputLayout {
                axes: v.axes.clone(),
                buttons: v.buttons,
                hats: v.hats(),
            },
            None => InputLayout::default(),
        };
        to.axes.extend(&from.axes);
        to.axes.sort_unstable();
        to.axes.dedup();
        to.buttons = to.buttons.max(from.buttons);
        to.hats = to.hats.max(from.hats);
        plan.maps.push(Mapping {
            device: d.info.guid.clone(),
            device_name: d.info.name.clone(),
            from,
            vjoy: id,
            to,
        });
    }
    plan
}

impl Welcome {
    pub fn new(gamepads: bool, advanced: bool) -> Self {
        Self {
            step: Step::Controller,
            seen: HashMap::new(),
            left_out: Vec::new(),
            goal: Goal::Joystick,
            profile: None,
            hide: true,
            hide_error: None,
            first: HashMap::new(),
            received: false,
            gamepads,
            advanced,
        }
    }

    /// The profile it is about to open, once the game is chosen.
    pub fn profile(&self) -> Option<&(Profile, String)> {
        self.profile.as_ref()
    }

    /// Waiting for the virtual devices: since when.
    pub fn creating(&self) -> Option<Instant> {
        match self.step {
            Step::Creating(since) => Some(since),
            _ => None,
        }
    }

    /// The virtual devices took too long to appear.
    pub fn too_long(since: Instant) -> bool {
        since.elapsed() > APPEAR
    }

    /// Errors of the activation belong to the welcome now.
    pub fn starting(&self) -> bool {
        self.step == Step::Starting
    }

    pub fn testing(&self) -> bool {
        matches!(self.step, Step::Test | Step::Mode(false))
    }

    /// Something was changed that an end on the way must put back.
    fn under_way(&self) -> bool {
        matches!(self.step, Step::Creating(_) | Step::Starting) || self.testing()
    }

    /// The user wants it set up.
    fn prepare(&mut self) -> Do {
        self.hide_error = None;
        self.first.clear();
        self.received = false;
        self.step = Step::Creating(Instant::now());
        Do::Prepare
    }

    /// One step further, or back to how it was.
    pub fn event(&mut self, event: Event) -> Option<Do> {
        let result = match (event, &self.step) {
            (Event::Made(Ok(())), Step::Creating(_)) => {
                self.step = Step::Starting;
                return Some(Do::Start);
            }
            (Event::Started(Ok(())), Step::Starting) => {
                self.step = Step::Test;
                return None;
            }
            (Event::Made(Err(e)), Step::Creating(_))
            | (Event::Started(Err(e)), Step::Starting)
            | (Event::Stopped(e), Step::Test | Step::Mode(false)) => e,
            // Something else's result, or one that comes after the user cancelled.
            _ => return None,
        };
        self.step = Step::Failed(result);
        Some(Do::Undo)
    }

    /// The user wants out of what is under way.
    fn cancel(&mut self) -> Option<Do> {
        let undo = self.under_way();
        self.step = Step::Prepare;
        undo.then_some(Do::Undo)
    }

    fn used<'a>(&self, devices: &'a [DeviceState]) -> Vec<&'a DeviceState> {
        (devices.iter())
            .filter(|d| !d.info.is_own() && !self.left_out.contains(&d.info.guid))
            .collect()
    }

    fn choose(&mut self, goal: Goal, i18n: &I18n, seen: &Seen) {
        let used = self.used(seen.devices);
        let max = seen.caps.as_ref().map_or(0, |c| c.max_devices);
        self.profile = Some(match goal {
            Goal::Ready(n) => {
                let used: Vec<DeviceState> = used.into_iter().cloned().collect();
                (PROFILES[n].profile(&used), PROFILES[n].name())
            }
            Goal::Joystick | Goal::Xbox => {
                let xbox = goal == Goal::Xbox;
                let name = i18n.tr(if xbox {
                    "welcome-name-xbox"
                } else {
                    "welcome-name-joystick"
                });
                let plan = basic(name.clone(), &used, xbox, seen.vjoy, max);
                (plan.profile(), name)
            }
        });
        self.goal = goal;
        self.step = Step::Prepare;
    }

    pub fn show(&mut self, ctx: &egui::Context, i18n: &I18n, seen: &Seen) -> Option<Do> {
        #[cfg(debug_assertions)]
        self.open_at_step(i18n, seen);
        let mut wanted = None;
        style::modal(ctx, "welcome").show(ctx, |ui| {
            ui.set_width(640.0);
            style::dialog_title(
                ui,
                Some((icon::HAND_WAVING, None)),
                &i18n.tr("welcome-title"),
            );
            let n = match self.step {
                Step::Controller => 1,
                Step::Game => 2,
                Step::Prepare | Step::Creating(_) | Step::Starting | Step::Failed(_) => 3,
                Step::Test => 4,
                Step::Mode(_) => 5,
            };
            ui.label(RichText::new(i18n.trf("welcome-step", &[("n", n.into())])).weak());
            ui.add_space(style::SPACE_S);
            wanted = match self.step.clone() {
                Step::Controller => self.controller(ui, i18n, seen),
                Step::Game => self.game(ui, i18n, seen),
                Step::Prepare => self.summary(ui, i18n, seen),
                Step::Creating(_) | Step::Starting => self.working(ui, i18n),
                Step::Test => self.test(ui, i18n, seen),
                Step::Mode(look) => self.mode(ui, i18n, look),
                Step::Failed(why) => self.failed(ui, i18n, &why),
            };
        });
        // What is shown moves with the controller.
        ctx.request_repaint_after(Duration::from_millis(50));
        wanted
    }

    /// Debug builds: a later step for screenshot checks (`JOYSTICK_GOBLOON_TAB` = welcome-game |
    /// welcome-joystick | welcome-xbox | welcome-test | welcome-mode), once the controllers are there.
    #[cfg(debug_assertions)]
    fn open_at_step(&mut self, i18n: &I18n, seen: &Seen) {
        if self.step != Step::Controller || self.used(seen.devices).is_empty() {
            return;
        }
        match std::env::var("JOYSTICK_GOBLOON_TAB").as_deref() {
            Ok("welcome-game") => self.step = Step::Game,
            Ok("welcome-joystick") => self.choose(Goal::Joystick, i18n, seen),
            Ok("welcome-xbox") => self.choose(Goal::Xbox, i18n, seen),
            Ok("welcome-test") => self.step = Step::Test,
            Ok("welcome-mode") => self.step = Step::Mode(false),
            _ => {}
        }
    }

    fn controller(&mut self, ui: &mut egui::Ui, i18n: &I18n, seen: &Seen) -> Option<Do> {
        let physical: Vec<&DeviceState> =
            seen.devices.iter().filter(|d| !d.info.is_own()).collect();
        style::section(ui, &i18n.tr("welcome-controller"));
        if physical.is_empty() {
            let text = format!("{}  {}", icon::PLUGS, i18n.tr("welcome-no-controller"));
            ui.colored_label(ui.visuals().warn_fg_color, text);
            if seen.may_be_hidden {
                ui.label(i18n.tr("welcome-hidden"));
                let text = format!("{}  {}", icon::EYE, i18n.tr("welcome-see-hidden"));
                if ui.button(text).clicked() {
                    return Some(Do::SeeHidden);
                }
            }
        } else {
            ui.label(i18n.tr("welcome-move"));
            if physical.len() > 1 {
                ui.label(RichText::new(i18n.tr("welcome-several")).weak());
            }
        }
        ui.add_space(style::SPACE_S);
        let room = (ui.ctx().content_rect().height() - 320.0).max(120.0);
        egui::ScrollArea::vertical()
            .max_height(room)
            .show(ui, |ui| {
                for d in &physical {
                    self.device(ui, i18n, d, physical.len() > 1);
                }
            });
        let can = !self.used(seen.devices).is_empty();
        let buttons = [
            style::DialogButton::primary(i18n.tr("welcome-next")).enabled(can),
            style::DialogButton::secondary(i18n.tr("welcome-skip")),
        ];
        match style::dialog_buttons(ui, &buttons) {
            Some(0) if can => self.step = Step::Game,
            Some(1) => return Some(Do::Close),
            _ => {}
        }
        None
    }

    /// A controller with what it does now, and whether it is part of the profile.
    fn device(&mut self, ui: &mut egui::Ui, i18n: &I18n, d: &DeviceState, several: bool) {
        let (rest, worked) = self
            .seen
            .entry(d.info.guid.clone())
            .or_insert((d.axes, false));
        let moved = d.axes.iter().zip(rest.iter());
        *worked |= moved.into_iter().any(|(a, b)| (a - b).abs() > MOVED)
            || d.buttons.contains(&true)
            || d.hats.iter().any(Option::is_some);
        let worked = *worked;
        ui.horizontal(|ui| {
            let name = d.info.name.trim();
            if several {
                let mut on = !self.left_out.contains(&d.info.guid);
                if ui.add(style::switch(&mut on, name)).changed() {
                    self.left_out.retain(|g| *g != d.info.guid);
                    if !on {
                        self.left_out.push(d.info.guid.clone());
                    }
                }
            } else {
                ui.label(RichText::new(format!("{}  {name}", icon::JOYSTICK)).strong());
            }
            if worked {
                let text = format!("{}  {}", icon::CHECK_CIRCLE, i18n.tr("welcome-works"));
                ui.colored_label(style::accent(ui), text);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for &slot in &d.info.axes {
                let value = d.axes[usize::from(slot) - 1];
                let name = crate::devices_view::axis_name(i18n, slot.into());
                bar(ui, value).on_hover_text(name);
            }
            let pressed = d.buttons.iter().enumerate().filter(|(_, on)| **on);
            for (n, _) in pressed {
                let text = i18n.trf("vjoy-button-n", &[("n", (n + 1).into())]);
                ui.colored_label(style::accent(ui), text);
            }
            for (n, _) in d.hats.iter().enumerate().filter(|(_, h)| h.is_some()) {
                let text = i18n.trf("vjoy-hat-n", &[("n", (n + 1).into())]);
                ui.colored_label(style::accent(ui), text);
            }
        });
        ui.add_space(style::SPACE_M);
    }

    fn game(&mut self, ui: &mut egui::Ui, i18n: &I18n, seen: &Seen) -> Option<Do> {
        style::section(ui, &i18n.tr("welcome-game"));
        let used: Vec<DeviceState> = (self.used(seen.devices).into_iter().cloned()).collect();
        let mut picked = None;
        let fits = |p: &&ReadyProfile| p.fits(&used);
        for (n, p) in PROFILES.iter().enumerate().filter(|(_, p)| fits(p)) {
            let hint = i18n.tr(if p.tested() {
                "welcome-ready-tested"
            } else {
                "welcome-ready-untested"
            });
            if choice(ui, icon::STAR, p.game(), &hint, false) {
                picked = Some(Goal::Ready(n));
            }
        }
        for (goal, glyph, key) in [
            (Goal::Joystick, icon::AIRPLANE_TILT, "welcome-simulator"),
            (Goal::Xbox, icon::GAME_CONTROLLER, "welcome-xbox"),
        ] {
            if choice(
                ui,
                glyph,
                &i18n.tr(key),
                &i18n.tr(&format!("{key}-hint")),
                false,
            ) {
                picked = Some(goal);
            }
        }
        let look = choice(
            ui,
            icon::EYE,
            &i18n.tr("welcome-look"),
            &i18n.tr("welcome-look-hint"),
            false,
        );
        if look {
            self.step = Step::Mode(true);
        }
        let buttons = [
            style::DialogButton::secondary(i18n.tr("welcome-back")),
            style::DialogButton::secondary(i18n.tr("welcome-skip")),
        ];
        match style::dialog_buttons(ui, &buttons) {
            Some(0) => self.step = Step::Controller,
            Some(1) => return Some(Do::Close),
            _ => {}
        }
        if let Some(goal) = picked {
            self.choose(goal, i18n, seen);
        }
        None
    }

    /// Why it cannot be set up yet: a text, and whether switching vJoy on solves it.
    fn obstacle(&self, i18n: &I18n, seen: &Seen) -> Option<(String, bool)> {
        let caps = seen.caps.as_ref();
        if needs_gamepad(self.goal) {
            let none = caps.is_none_or(|c| c.max_gamepads == 0) || !self.gamepads;
            return none.then(|| (i18n.tr("welcome-no-gamepads"), false));
        }
        if caps.is_none_or(|c| c.max_devices == 0) {
            // No access is another thing than no driver.
            let key = seen.missing.filter(|k| *k != "vjoy-missing");
            return Some((i18n.tr(key.unwrap_or("check-driver-missing")), false));
        }
        // Off, its devices do not show: they could not be told from missing ones.
        let off = !seen.enabled && !seen.configs.is_empty();
        off.then(|| (i18n.tr("check-driver-off"), true))
    }

    fn summary(&mut self, ui: &mut egui::Ui, i18n: &I18n, seen: &Seen) -> Option<Do> {
        let mut wanted = None;
        let warn = ui.visuals().warn_fg_color;
        let obstacle = self.obstacle(i18n, seen);
        if let Some((why, off)) = &obstacle {
            style::section(ui, &i18n.tr("welcome-first"));
            ui.colored_label(warn, format!("{}  {why}", icon::WARNING));
            ui.add_space(style::SPACE_S);
            if *off {
                let text = format!("{}  {}", icon::POWER, i18n.tr("check-fix-driver"));
                let button = ui.add_enabled(!seen.busy, egui::Button::new(text));
                let tip = i18n.tr("check-fix-driver-what");
                if button.on_hover_text(tip).clicked() {
                    wanted = Some(Do::DriverOn);
                }
            } else if gob_virtual::capabilities().gamepad_driver.is_some() {
                // Drivers come with the installer here.
                let get = i18n.tr("welcome-get-installer");
                let button = ui.button(format!("{}  {get}", icon::DOWNLOAD_SIMPLE));
                if button.on_hover_text(crate::update::PAGES).clicked() {
                    ui.ctx()
                        .open_url(egui::OpenUrl::new_tab(crate::update::PAGES));
                }
            }
        } else {
            style::section(ui, &i18n.tr("welcome-summary"));
            let name = (self.profile.as_ref()).map_or(String::new(), |(_, name)| name.clone());
            line(
                ui,
                icon::FILE_PLUS,
                &i18n.trf("welcome-will-profile", &[("name", name.into())]),
            );
            if seen.active {
                line(ui, icon::STOP, &i18n.tr("welcome-will-stop"));
            }
            for change in seen.changes {
                let (text, grows) = describe(i18n, change, seen.vjoy);
                if grows {
                    ui.colored_label(warn, format!("{}  {text}", icon::WARNING));
                } else {
                    line(ui, icon::PLUS_CIRCLE, &text);
                }
            }
            let joysticks = seen.changes.iter().any(|c| matches!(c, Change::Set(_)));
            if joysticks && seen.caps.as_ref().is_some_and(|c| c.needs_admin) {
                line(ui, icon::SHIELD_CHECK, &i18n.tr("welcome-will-admin"));
            }
            line(ui, icon::PLAY, &i18n.tr("welcome-will-start"));
            ui.add_space(style::SPACE_S);
            if seen.hiding {
                ui.add(style::switch(&mut self.hide, i18n.tr("welcome-hide")));
                ui.label(RichText::new(i18n.tr("welcome-hide-hint")).weak());
            } else {
                let text = format!("{}  {}", icon::WARNING, i18n.tr("welcome-no-hiding"));
                ui.colored_label(warn, text);
            }
        }
        // While the configuration is read, what has to change is not known yet.
        let can = obstacle.is_none() && !seen.busy;
        let buttons = [
            style::DialogButton::primary(i18n.tr("welcome-prepare")).enabled(can),
            style::DialogButton::secondary(i18n.tr("welcome-back")),
            style::DialogButton::secondary(i18n.tr("welcome-skip")),
        ];
        match style::dialog_buttons(ui, &buttons) {
            Some(0) if can => wanted = Some(self.prepare()),
            Some(1) => self.step = Step::Game,
            Some(2) => wanted = Some(Do::Close),
            _ => {}
        }
        wanted
    }

    fn working(&mut self, ui: &mut egui::Ui, i18n: &I18n) -> Option<Do> {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(i18n.tr(if self.starting() {
                "welcome-starting"
            } else {
                "welcome-creating"
            }));
        });
        let buttons = [style::DialogButton::secondary(i18n.tr("cancel"))];
        style::dialog_buttons(ui, &buttons).and_then(|_| self.cancel())
    }

    fn test(&mut self, ui: &mut egui::Ui, i18n: &I18n, seen: &Seen) -> Option<Do> {
        style::section(ui, &i18n.tr("welcome-test"));
        ui.label(i18n.tr("welcome-test-hint"));
        ui.add_space(style::SPACE_S);
        let now = Instant::now();
        let mut outputs: Vec<(Sent, Value, bool)> = Vec::new();
        if let Some(tap) = seen.running {
            tap.read(|map| {
                for (sent, t) in map {
                    let first = *self.first.entry(*sent).or_insert(t.value);
                    self.received |= t.on_at.is_some() || differs(first, t.value);
                    outputs.push((*sent, t.value, t.lit(now) > 0.0));
                }
            });
        }
        #[cfg(debug_assertions)]
        if std::env::var("JOYSTICK_GOBLOON_TAB").as_deref() == Ok("welcome-test") {
            self.received = true;
            outputs = vec![
                (
                    Sent::Gamepad(1, GamepadControl::LeftX),
                    Value::Axis(0.6),
                    true,
                ),
                (
                    Sent::Gamepad(1, GamepadControl::LeftY),
                    Value::Axis(-0.3),
                    true,
                ),
                (Sent::Gamepad(1, GamepadControl::Rt), Value::Axis(0.8), true),
                (
                    Sent::Gamepad(1, GamepadControl::A),
                    Value::Button(true),
                    true,
                ),
            ];
        }
        outputs.sort_by_key(|(sent, ..)| order(*sent));
        egui::ScrollArea::vertical()
            .max_height((ui.ctx().content_rect().height() - 420.0).max(120.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (sent, value, lit) in &outputs {
                        let Some(name) = output_name(i18n, *sent) else {
                            continue;
                        };
                        if let Value::Axis(v) = value {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&name).small());
                                bar(ui, *v);
                            });
                        } else if *lit {
                            ui.colored_label(style::accent(ui), name);
                        }
                    }
                });
            });
        ui.add_space(style::SPACE_M);
        if self.received {
            let text = format!("{}  {}", icon::CHECK_CIRCLE, i18n.tr("welcome-received"));
            ui.colored_label(style::accent(ui), text);
        } else {
            ui.label(RichText::new(i18n.tr("welcome-waiting")).weak());
        }
        if let Some(e) = &self.hide_error {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("{}  {e}", icon::WARNING),
            );
        }
        let check = format!("{}  {}", icon::STETHOSCOPE, i18n.tr("check-open"));
        if ui.button(check).clicked() {
            return Some(Do::Check);
        }
        let buttons = [
            style::DialogButton::primary(i18n.tr("welcome-next")),
            style::DialogButton::secondary(i18n.tr("welcome-undo")),
        ];
        match style::dialog_buttons(ui, &buttons) {
            Some(0) => self.step = Step::Mode(false),
            Some(_) => return self.cancel(),
            None => {}
        }
        None
    }

    /// The last question: how much of the program to show.
    fn mode(&mut self, ui: &mut egui::Ui, i18n: &I18n, look: bool) -> Option<Do> {
        style::section(ui, &i18n.tr("welcome-mode"));
        for (advanced, glyph, key) in [
            (false, icon::JOYSTICK, "view-simple"),
            (true, icon::SLIDERS_HORIZONTAL, "view-advanced"),
        ] {
            let hint = i18n.tr(&format!("{key}-hint"));
            if choice(ui, glyph, &i18n.tr(key), &hint, self.advanced == advanced) {
                self.advanced = advanced;
            }
        }
        ui.label(i18n.tr("welcome-mode-change"));
        let (done, wanted, back) = if look {
            ("welcome-done", Do::Look, Step::Game)
        } else {
            ("welcome-finish", Do::Finish, Step::Test)
        };
        let buttons = [
            style::DialogButton::primary(i18n.tr(done)),
            style::DialogButton::secondary(i18n.tr("welcome-back")),
        ];
        match style::dialog_buttons(ui, &buttons) {
            Some(0) => return Some(wanted),
            Some(_) => self.step = back,
            None => {}
        }
        None
    }

    fn failed(&mut self, ui: &mut egui::Ui, i18n: &I18n, why: &str) -> Option<Do> {
        style::section(ui, &i18n.tr("welcome-failed"));
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!("{}  {why}", icon::WARNING),
        );
        ui.add_space(style::SPACE_S);
        ui.label(i18n.tr("welcome-undone"));
        let buttons = [
            style::DialogButton::primary(i18n.tr("welcome-again")),
            style::DialogButton::secondary(i18n.tr("welcome-skip")),
        ];
        match style::dialog_buttons(ui, &buttons) {
            Some(0) => self.step = Step::Prepare,
            Some(_) => return Some(Do::Close),
            None => {}
        }
        None
    }
}

/// What a change does, and whether it touches a device that is there already.
fn describe(i18n: &I18n, change: &Change, vjoy: &[DeviceInfo]) -> (String, bool) {
    match change {
        Change::Set(c) => {
            let grows = vjoy.iter().any(|v| v.id == c.id);
            let key = if grows {
                "welcome-will-grow"
            } else {
                "welcome-will-joystick"
            };
            let n = [("n", c.id.into()), ("buttons", c.buttons.into())];
            (i18n.trf(key, &n), grows)
        }
        _ => (i18n.tr("welcome-will-xbox"), false),
    }
}

fn differs(a: Value, b: Value) -> bool {
    match (a, b) {
        (Value::Axis(a), Value::Axis(b)) => (a - b).abs() > MOVED,
        _ => a != b,
    }
}

/// Axes first, then by device and number.
fn order(sent: Sent) -> (u8, u32, usize) {
    match sent {
        Sent::Joystick(id, InputKind::Axis, n) => (0, id, n as usize),
        Sent::Joystick(id, _, n) => (1, id, n as usize),
        Sent::Gamepad(id, c) => {
            let n = GamepadControl::ALL.iter().position(|a| *a == c);
            let axis = matches!(
                c.kind(),
                gob_virtual::ControlKind::Stick | gob_virtual::ControlKind::Trigger
            );
            (u8::from(!axis), id, n.unwrap_or_default())
        }
        Sent::Key(..) | Sent::Mouse(_) => (2, 0, 0),
    }
}

fn output_name(i18n: &I18n, sent: Sent) -> Option<String> {
    match sent {
        Sent::Joystick(id, kind, n) => {
            let name = match kind {
                InputKind::Axis => crate::devices_view::axis_name(i18n, n),
                InputKind::Button => i18n.trf("vjoy-button-n", &[("n", n.into())]),
                InputKind::Hat => i18n.trf("vjoy-hat-n", &[("n", n.into())]),
            };
            Some(format!("{id}: {name}"))
        }
        Sent::Gamepad(_, c) => Some(i18n.tr(&format!("pad-{}", c.name()))),
        Sent::Key(..) | Sent::Mouse(_) => None,
    }
}

/// An axis from -1 to 1.
fn bar(ui: &mut egui::Ui, value: f32) -> egui::Response {
    let size = egui::vec2(96.0, style::SPACE_S);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    let at = |v: f32| rect.left() + rect.width() * (v.clamp(-1.0, 1.0) + 1.0) / 2.0;
    let (from, to) = (at(0.0), at(value));
    let fill = egui::Rect::from_x_y_ranges(
        egui::Rangef::new(from.min(to) - 1.0, from.max(to) + 1.0),
        rect.y_range(),
    );
    p.rect_filled(fill, 2.0, style::accent(ui));
    response
}

fn line(ui: &mut egui::Ui, glyph: &str, text: &str) {
    ui.label(format!("{glyph}  {text}"));
}

/// A wide button with a hint under its title; `on`: it is the one picked.
fn choice(ui: &mut egui::Ui, glyph: &str, title: &str, hint: &str, on: bool) -> bool {
    let button = ui.add_sized(
        [ui.available_width(), 40.0],
        egui::Button::new(RichText::new(format!("{glyph}  {title}")).strong()).selected(on),
    );
    ui.label(RichText::new(hint).weak());
    ui.add_space(style::SPACE_S);
    button.clicked()
}

#[cfg(test)]
mod tests;
