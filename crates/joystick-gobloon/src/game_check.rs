//! "Why doesn't my game see the controller?": looks at what stands between a controller and the
//! game (the profile, the virtual joysticks, device hiding, administrator rights), says in plain
//! words what is wrong and offers a fix for each. Nothing changes without a click on its button,
//! which has what it changes written beside it.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, RichText};
use gob_core::Profile;
use gob_hide::{Backend, same_path};
use gob_i18n::I18n;
use gob_input::DeviceInfo;

use crate::stuck_throttle::{self, State as Throttle};
use crate::style::{self, icon};

/// Our virtual joysticks' vendor id in the device hiding's list.
const VIRTUAL: u16 = gob_virtual::VENDOR;

/// What the window knows already.
#[derive(Clone, Default)]
pub struct Known {
    pub profile: bool,
    pub active: bool,
    /// Names of the profile's controllers that are not connected.
    pub missing: Vec<String>,
    /// The connected controllers the profile reads.
    pub used: Vec<DeviceInfo>,
    /// The profile writes to virtual joysticks.
    pub writes_virtual: bool,
    /// The profile types keys or moves the mouse.
    pub types_keys: bool,
    pub driver: Driver,
    /// The profile's controllers are hidden while it runs (Settings).
    pub auto_hide: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Driver {
    Missing,
    Off,
    /// Virtual joysticks the profile needs are missing or too small.
    Lacking,
    /// One the profile needs is held by another program.
    Busy,
    #[default]
    Ready,
}

/// Whether a profile types keys or moves the mouse.
pub fn types_keys(profile: &Profile) -> bool {
    let kinds = ["map-to-keyboard", "map-to-mouse", "macro"];
    (profile.library.iter()).any(|a| kinds.contains(&a.kind.as_str()))
}

/// What had to be read from the system.
struct Found {
    hiding: Hiding,
    /// The game runs as administrator and this program does not.
    above: bool,
    /// Ace Combat 8's throttle entries, and whether that game runs.
    throttle: Result<Throttle, String>,
    throttle_busy: bool,
}

#[derive(Default)]
enum Hiding {
    #[default]
    Missing,
    Failed(String),
    Read {
        on: bool,
        /// This program sees hidden devices.
        sees_self: bool,
        /// The game sees hidden devices.
        sees_game: bool,
        /// Connected devices the profile reads, other controllers, and virtual ones.
        used: Vec<(String, bool)>,
        others: Vec<(String, bool)>,
        virtuals: Vec<(String, bool)>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fix {
    OpenProfile,
    MapControls,
    DriverOn,
    SetUpVirtual,
    Activate,
    /// Puts this program among those that see hidden devices.
    AllowSelf,
    AllowGame,
    /// Takes the game off them.
    BlockGame,
    /// Hides the profile's controllers and turns hiding on.
    Hide,
    /// Shows every hidden controller the game should see.
    Show,
    /// Empties the entries that hold Ace Combat 8's throttle.
    Throttle,
    ThrottleUndo,
}

impl Fix {
    /// Its button, and with `-what` behind it what it changes.
    fn key(self) -> &'static str {
        match self {
            Self::OpenProfile => "check-fix-profile",
            Self::MapControls => "check-fix-map",
            Self::DriverOn => "check-fix-driver",
            Self::SetUpVirtual => "check-fix-virtual",
            Self::Activate => "check-fix-activate",
            Self::AllowSelf => "check-fix-self",
            Self::AllowGame => "check-fix-allow",
            Self::BlockGame => "check-fix-block",
            Self::Hide => "check-fix-hide",
            Self::Show => "check-fix-show",
            Self::Throttle => "check-fix-throttle",
            Self::ThrottleUndo => "check-fix-throttle-undo",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct Finding {
    /// Its text's key.
    text: &'static str,
    /// The devices or the error it is about.
    about: String,
    /// The game cannot work like this; otherwise only worth knowing.
    bad: bool,
    fix: Option<Fix>,
}

fn names<'a>(list: impl IntoIterator<Item = &'a (String, bool)>) -> String {
    let names: Vec<&str> = list.into_iter().map(|(n, _)| n.trim()).collect();
    names.join(", ")
}

/// What is wrong, the first to fix first.
fn findings(known: &Known, found: &Found, game: bool) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut add = |text, about: String, bad, fix| {
        out.push(Finding {
            text,
            about,
            bad,
            fix,
        });
    };
    let busy = found.throttle_busy;
    let when_closed = |fix| (!busy).then_some(fix);
    match &found.throttle {
        Ok(Throttle::Fine) => {}
        Ok(Throttle::Stuck(names)) => {
            let text = if busy {
                "check-throttle-busy"
            } else {
                "check-throttle"
            };
            add(text, names.join(", "), true, when_closed(Fix::Throttle));
        }
        Ok(Throttle::Repaired(names)) => {
            let fix = when_closed(Fix::ThrottleUndo);
            add("check-throttle-done", names.join(", "), false, fix);
        }
        Err(e) => add("check-throttle-error", e.clone(), false, None),
    }
    // Hidden from this program too: then it does not know which ones are connected.
    let mut blind = false;
    let (mut hidden_used, mut sees_game) = (false, false);
    match &found.hiding {
        Hiding::Missing if known.writes_virtual => {
            add("check-no-hiding", String::new(), false, None);
        }
        Hiding::Missing => {}
        Hiding::Failed(e) => add("check-hiding-error", e.clone(), false, None),
        Hiding::Read {
            on,
            sees_self,
            sees_game: game_sees,
            used,
            others,
            virtuals,
        } => {
            let hidden = |list: &[(String, bool)]| -> Vec<(String, bool)> {
                list.iter().filter(|(_, h)| *on && *h).cloned().collect()
            };
            sees_game = *game_sees;
            hidden_used = !used.is_empty() && hidden(used).len() == used.len();
            let all = [hidden(used), hidden(others)].concat();
            blind = !all.is_empty() && !sees_self;
            if blind {
                add("check-self-blind", names(&all), true, Some(Fix::AllowSelf));
            }
            // Virtual ones hidden, or controllers that nothing passes on.
            let mut lost = hidden(virtuals);
            if !blind {
                lost.extend(if known.writes_virtual {
                    hidden(others)
                } else {
                    all
                });
            }
            if !lost.is_empty() && !sees_game {
                // With a profile that passes the others on, the game must not see them all.
                let fix = if game && !known.writes_virtual {
                    Fix::AllowGame
                } else {
                    Fix::Show
                };
                add("check-hidden", names(&lost), true, Some(fix));
            }
        }
    }
    if !known.profile {
        add(
            "check-no-profile",
            String::new(),
            false,
            Some(Fix::OpenProfile),
        );
        return out;
    }
    if !blind && !known.missing.is_empty() {
        let about = known.missing.join(", ");
        add("check-missing", about, true, Some(Fix::MapControls));
    }
    let mut ready = true;
    if known.writes_virtual {
        let (text, fix) = match known.driver {
            Driver::Missing => ("check-driver-missing", None),
            Driver::Off => ("check-driver-off", Some(Fix::DriverOn)),
            Driver::Lacking => ("check-driver-lacking", Some(Fix::SetUpVirtual)),
            Driver::Busy => ("check-driver-busy", None),
            Driver::Ready => ("", None),
        };
        if !text.is_empty() {
            ready = false;
            add(text, String::new(), true, fix);
        }
    }
    if !known.active && ready {
        add("check-inactive", String::new(), true, Some(Fix::Activate));
    }
    // Both the controller and the virtual joystick reach the game.
    if known.writes_virtual && !blind && !known.used.is_empty() {
        if sees_game {
            add(
                "check-game-sees",
                String::new(),
                false,
                Some(Fix::BlockGame),
            );
        }
        let will_hide = known.auto_hide && !known.active;
        if matches!(&found.hiding, Hiding::Read { .. }) && !hidden_used && !will_hide {
            add("check-double", String::new(), false, Some(Fix::Hide));
        }
    }
    if known.types_keys && found.above {
        add("check-admin", String::new(), true, None);
    }
    out
}

/// Reads the device hiding; blocking.
fn read(hh: &dyn Backend, game: Option<&Path>, used: &[DeviceInfo]) -> Result<Hiding, String> {
    let error = |e: gob_hide::Error| e.to_string();
    let listed = hh.capabilities().app_list;
    let (apps, inverse) = if listed {
        (
            hh.apps().map_err(error)?,
            hh.apps_inverted().map_err(error)?,
        )
    } else {
        (Vec::new(), false)
    };
    let sees = |exe: &Path| listed && apps.iter().any(|a| same_path(a, exe)) != inverse;
    let own = std::env::current_exe().ok();
    let devices = hh.devices(true).map_err(error)?;
    let used: Vec<usize> = used
        .iter()
        .filter_map(|i| gob_hide::find_device(&devices, (i.vendor_id, i.product_id), &i.name))
        .collect();
    let pick = |wanted: &dyn Fn(usize, bool) -> bool| -> Vec<(String, bool)> {
        devices
            .iter()
            .enumerate()
            .filter(|(n, d)| d.present && wanted(*n, is_virtual(d)))
            .map(|(_, d)| (d.name.clone(), d.hidden))
            .collect()
    };
    Ok(Hiding::Read {
        on: hh.enabled().map_err(error)?,
        // Without a list of programs the one that hides them goes on reading them.
        sees_self: !listed || own.as_deref().is_some_and(sees),
        sees_game: game.is_some_and(sees),
        used: pick(&|n, own| !own && used.contains(&n)),
        others: pick(&|n, own| !own && !used.contains(&n)),
        virtuals: pick(&|_, own| own),
    })
}

fn is_virtual(d: &gob_hide::Device) -> bool {
    (d.parts.iter()).any(|p| p.vid_pid.is_some_and(|(vendor, _)| vendor == VIRTUAL))
}

/// Does one of the fixes that change the device hiding.
fn apply(
    hh: &dyn Backend,
    fix: Fix,
    game: Option<&Path>,
    known: &Known,
) -> Result<(), gob_hide::Error> {
    // Whether `exe` is to see hidden devices; inverted, the list names those that do not.
    let allow = |exe: &Path, sees: bool| hh.set_app(exe, sees != hh.apps_inverted()?);
    match (fix, game) {
        (Fix::AllowSelf, _) => crate::auto_hide::see_hidden(hh),
        (Fix::AllowGame, Some(game)) => allow(game, true),
        (Fix::BlockGame, Some(game)) => allow(game, false),
        (Fix::Hide, _) => {
            let devices = hh.devices(true)?;
            crate::auto_hide::see_hidden(hh)?;
            for i in &known.used {
                let ids = (i.vendor_id, i.product_id);
                if let Some(n) = gob_hide::find_device(&devices, ids, &i.name) {
                    hh.set_hidden(&devices[n], true)?;
                }
            }
            hh.set_enabled(true)
        }
        (Fix::Show, _) => {
            let devices = hh.devices(true)?;
            let used: Vec<usize> = (known.used.iter())
                .filter_map(|i| {
                    gob_hide::find_device(&devices, (i.vendor_id, i.product_id), &i.name)
                })
                .collect();
            for (n, d) in devices.iter().enumerate() {
                let passed_on = known.writes_virtual && used.contains(&n);
                if d.present && d.hidden && !passed_on {
                    hh.set_hidden(d, false)?;
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Does `fix` if it is about Ace Combat 8's throttle and tells how that stands, and whether the
/// game runs; blocking. Another game chosen: nothing.
fn throttle(fix: Option<Fix>, game: Option<&Path>) -> (Result<Throttle, String>, bool) {
    let file = stuck_throttle::file();
    let Some(file) = file.filter(|_| game.is_none_or(stuck_throttle::is_game)) else {
        return (Ok(Throttle::Fine), false);
    };
    let busy = stuck_throttle::game_runs();
    let done = match fix {
        Some(Fix::Throttle) if !busy => stuck_throttle::repair(&file),
        Some(Fix::ThrottleUndo) if !busy => stuck_throttle::undo(&file),
        _ => Ok(()),
    };
    let state = done.and_then(|()| stuck_throttle::read(&file));
    (
        state.map_err(|e| {
            log::error!("{}: {e}", file.display());
            e.to_string()
        }),
        busy,
    )
}

/// The open window.
pub struct GameCheck {
    game: Option<PathBuf>,
    /// The programs offered: read when the window opens.
    programs: Vec<(String, PathBuf)>,
    reading: Option<Receiver<Found>>,
    found: Option<Found>,
    error: Option<String>,
    /// What the window knew when the system was last read: read again once it changes.
    seen: Option<(bool, usize)>,
}

impl GameCheck {
    /// `apps`: the programs of the Applications page.
    pub fn new(apps: impl Iterator<Item = PathBuf>) -> Self {
        let own = std::env::current_exe().ok();
        let running = crate::platform::running_programs();
        let mut programs: Vec<(String, PathBuf)> = Vec::new();
        for path in apps.chain(running.into_iter().map(|p| p.path)) {
            let known = own.as_deref().is_some_and(|o| same_path(o, &path))
                || programs.iter().any(|(_, p)| same_path(p, &path));
            if !known && let Some(name) = path.file_stem() {
                programs.push((name.to_string_lossy().into_owned(), path));
            }
        }
        programs.sort_by_key(|(name, _)| name.to_lowercase());
        Self {
            game: None,
            programs,
            reading: None,
            found: None,
            error: None,
            seen: None,
        }
    }

    /// Reads the system on a thread of its own, after `fix`.
    fn look(&mut self, ctx: &egui::Context, known: &Known, fix: Option<Fix>) {
        let (tx, rx) = channel();
        let (ctx, known, game) = (ctx.clone(), known.clone(), self.game.clone());
        self.seen = Some((known.active, known.used.len()));
        self.reading = Some(rx);
        let spawned = std::thread::Builder::new()
            .name("game-check".into())
            .spawn(move || {
                let (throttle, throttle_busy) = throttle(fix, game.as_deref());
                let hiding = match gob_hide::load() {
                    Err(_) => Hiding::Missing,
                    Ok(hh) => {
                        let fixed = fix.map_or(Ok(()), |f| {
                            log::info!("game check: {f:?}");
                            apply(hh.as_ref(), f, game.as_deref(), &known)
                        });
                        fixed
                            .map_err(|e| e.to_string())
                            .and_then(|()| read(hh.as_ref(), game.as_deref(), &known.used))
                            .unwrap_or_else(|e| {
                                log::error!("game check: {e}");
                                Hiding::Failed(e)
                            })
                    }
                };
                let above = game.is_some_and(|game| {
                    let elevated = crate::platform::elevated;
                    elevated(std::process::id()) != Some(true)
                        && crate::platform::running_programs()
                            .iter()
                            .any(|p| same_path(&p.path, &game) && elevated(p.pid) == Some(true))
                });
                let _ = tx.send(Found {
                    hiding,
                    above,
                    throttle,
                    throttle_busy,
                });
                ctx.request_repaint();
            });
        if let Err(e) = spawned {
            self.reading = None;
            self.error = Some(e.to_string());
        }
    }

    /// Shows the window; returns a fix only the app can do, and `open` cleared on Close.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        i18n: &I18n,
        known: &Known,
        open: &mut bool,
    ) -> Option<Fix> {
        if let Some(found) = self.reading.as_ref().and_then(|r| r.try_recv().ok()) {
            self.found = Some(found);
            self.reading = None;
        }
        if self.reading.is_none() && self.seen != Some((known.active, known.used.len())) {
            self.look(ctx, known, None);
        }
        let mut wanted = None;
        let mut again = false;
        let modal = style::modal(ctx, "game-check").show(ctx, |ui| {
            ui.set_width(620.0);
            let title = i18n.tr("check-title");
            style::dialog_title(ui, Some((icon::STETHOSCOPE, None)), &title);
            again |= self.pick_game(ui, i18n);
            ui.add_space(style::SPACE_M);
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 360.0).max(120.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(found) = &self.found {
                        wanted = list(ui, i18n, &findings(known, found, self.game.is_some()));
                    } else if self.error.is_none() {
                        ui.spinner();
                    }
                });
            if let Some(e) = &self.error {
                ui.colored_label(ui.visuals().warn_fg_color, e);
            }
            ui.add_space(style::SPACE_S);
            ui.label(RichText::new(i18n.tr("check-tips")).weak());
            let refresh = format!("{}  {}", icon::ARROWS_CLOCKWISE, i18n.tr("check-again"));
            let buttons = [
                style::DialogButton::secondary(refresh).enabled(self.reading.is_none()),
                style::DialogButton::primary(i18n.tr("ok")),
            ];
            match style::dialog_buttons(ui, &buttons) {
                Some(0) => again = true,
                Some(_) => *open = false,
                None => {}
            }
        });
        if modal.should_close() {
            *open = false;
        }
        let own = matches!(
            wanted,
            Some(
                Fix::AllowSelf
                    | Fix::AllowGame
                    | Fix::BlockGame
                    | Fix::Hide
                    | Fix::Show
                    | Fix::Throttle
                    | Fix::ThrottleUndo
            )
        );
        if (again || own) && self.reading.is_none() {
            self.look(ctx, known, wanted.filter(|_| own));
        }
        // The window's own state shows what it did; hiding is read again by the app too.
        wanted
    }

    /// The game's choice; whether it changed.
    fn pick_game(&mut self, ui: &mut egui::Ui, i18n: &I18n) -> bool {
        let before = self.game.clone();
        ui.horizontal(|ui| {
            ui.label(i18n.tr("check-game"));
            let name = |p: &Path| p.file_stem().map(|n| n.to_string_lossy().into_owned());
            let any = i18n.tr("check-game-any");
            let shown = self.game.as_deref().and_then(name).unwrap_or(any.clone());
            egui::ComboBox::from_id_salt("check-game")
                .selected_text(shown)
                .width(260.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.game, None, any);
                    for (name, path) in &self.programs {
                        ui.selectable_value(&mut self.game, Some(path.clone()), name)
                            .on_hover_text(path.display().to_string());
                    }
                });
            if ui.button(i18n.tr("apps-add-file")).clicked()
                && let Some(path) = crate::apps_view::program_dialog().pick_file()
            {
                self.game = Some(path);
            }
        });
        self.game != before
    }
}

/// The findings with their fixes; the one clicked.
fn list(ui: &mut egui::Ui, i18n: &I18n, findings: &[Finding]) -> Option<Fix> {
    let mut clicked = None;
    // What was repaired is no news.
    if findings.iter().all(|f| f.text == "check-throttle-done") {
        ui.horizontal_wrapped(|ui| {
            let good = RichText::new(icon::CHECK_CIRCLE).size(style::ICON_SIZE);
            ui.label(good.color(style::accent(ui)));
            ui.label(i18n.tr("check-good"));
        });
    }
    for f in findings {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (glyph, color) = if f.bad {
                    (icon::WARNING, ui.visuals().warn_fg_color)
                } else {
                    (icon::INFO, style::accent(ui))
                };
                ui.label(RichText::new(glyph).size(style::ICON_SIZE).color(color));
                ui.vertical(|ui| {
                    ui.label(i18n.trf(f.text, &[("about", f.about.clone().into())]));
                    let Some(fix) = f.fix else { return };
                    let what = i18n.tr(&format!("{}-what", fix.key()));
                    ui.label(RichText::new(what).weak());
                    let text = format!("{}  {}", icon::WRENCH, i18n.tr(fix.key()));
                    if ui.button(text).clicked() {
                        clicked = Some(fix);
                    }
                });
            });
        });
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stick() -> DeviceInfo {
        DeviceInfo {
            name: "Stick".into(),
            ..Default::default()
        }
    }

    /// A profile that runs onto a virtual joystick, its controller hidden: all is well.
    fn good() -> (Known, Found) {
        let known = Known {
            profile: true,
            active: true,
            used: vec![stick()],
            writes_virtual: true,
            ..Default::default()
        };
        let found = Found {
            hiding: Hiding::Read {
                on: true,
                sees_self: true,
                sees_game: false,
                used: vec![("Stick".into(), true)],
                others: vec![("Pedals".into(), false)],
                virtuals: vec![("vJoy".into(), false)],
            },
            above: false,
            throttle: Ok(Throttle::Fine),
            throttle_busy: false,
        };
        (known, found)
    }

    fn fixes(known: &Known, found: &Found) -> Vec<(&'static str, Option<Fix>)> {
        let all = findings(known, found, true);
        all.iter().map(|f| (f.text, f.fix)).collect()
    }

    #[test]
    fn says_what_is_wrong() {
        let (known, found) = good();
        assert_eq!(fixes(&known, &found), []);

        // Each thing that can go wrong, alone.
        let case = |change: &dyn Fn(&mut Known, &mut Found),
                    wanted: &[(&'static str, Option<Fix>)]| {
            let (mut known, mut found) = good();
            change(&mut known, &mut found);
            assert_eq!(fixes(&known, &found), wanted);
        };
        case(
            &|k, _| k.active = false,
            &[("check-inactive", Some(Fix::Activate))],
        );
        case(
            &|k, _| {
                k.active = false;
                k.driver = Driver::Lacking;
            },
            &[("check-driver-lacking", Some(Fix::SetUpVirtual))],
        );
        case(
            &|_, f| f.hiding = Hiding::Missing,
            &[("check-no-hiding", None)],
        );
        case(
            &|k, _| k.missing = vec!["Throttle".into()],
            &[("check-missing", Some(Fix::MapControls))],
        );
        case(
            &|k, f| {
                k.types_keys = true;
                f.above = true;
            },
            &[("check-admin", None)],
        );
        let read = |on, sees_self, sees_game, stick, pedals, vjoy| Hiding::Read {
            on,
            sees_self,
            sees_game,
            used: vec![("Stick".into(), stick)],
            others: vec![("Pedals".into(), pedals)],
            virtuals: vec![("vJoy".into(), vjoy)],
        };
        case(
            &|_, f| f.hiding = read(false, true, false, true, true, true),
            &[("check-double", Some(Fix::Hide))],
        );
        case(
            &|_, f| f.hiding = read(true, true, true, true, false, false),
            &[("check-game-sees", Some(Fix::BlockGame))],
        );
        case(
            &|_, f| f.hiding = read(true, true, false, true, true, false),
            &[("check-hidden", Some(Fix::Show))],
        );
        case(
            &|_, f| f.hiding = read(true, true, false, true, false, true),
            &[("check-hidden", Some(Fix::Show))],
        );
        let stuck = || Ok(Throttle::Stuck(vec!["vJoy".into()]));
        case(
            &|_, f| f.throttle = stuck(),
            &[("check-throttle", Some(Fix::Throttle))],
        );
        case(
            &|_, f| {
                f.throttle = stuck();
                f.throttle_busy = true;
            },
            &[("check-throttle-busy", None)],
        );
        case(
            &|_, f| f.throttle = Ok(Throttle::Repaired(vec!["vJoy".into()])),
            &[("check-throttle-done", Some(Fix::ThrottleUndo))],
        );
        // Hidden from this program too: the controllers missing are no news then.
        case(
            &|k, f| {
                k.missing = vec!["Stick".into()];
                k.used.clear();
                f.hiding = read(true, false, false, true, false, false);
            },
            &[("check-self-blind", Some(Fix::AllowSelf))],
        );
        // Without a virtual joystick the game has to see the controller itself.
        case(
            &|k, _| k.writes_virtual = false,
            &[("check-hidden", Some(Fix::AllowGame))],
        );
    }

    #[test]
    fn every_text_is_translated() {
        let i18n = I18n::new(crate::LANGUAGES, None);
        for fix in [
            Fix::OpenProfile,
            Fix::MapControls,
            Fix::DriverOn,
            Fix::SetUpVirtual,
            Fix::Activate,
            Fix::AllowSelf,
            Fix::AllowGame,
            Fix::BlockGame,
            Fix::Hide,
            Fix::Show,
            Fix::Throttle,
            Fix::ThrottleUndo,
        ] {
            for key in [fix.key().to_string(), format!("{}-what", fix.key())] {
                assert_ne!(i18n.tr(&key), key);
            }
        }
        for key in [
            "check-no-hiding",
            "check-hiding-error",
            "check-self-blind",
            "check-hidden",
            "check-no-profile",
            "check-missing",
            "check-driver-missing",
            "check-driver-off",
            "check-driver-lacking",
            "check-driver-busy",
            "check-inactive",
            "check-game-sees",
            "check-double",
            "check-admin",
            "check-throttle",
            "check-throttle-busy",
            "check-throttle-done",
            "check-throttle-error",
        ] {
            assert_ne!(i18n.tr(key), key);
        }
    }
}
