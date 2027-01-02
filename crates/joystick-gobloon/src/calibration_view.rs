//! Device calibration (like Gremlin's): per axis low / center / high in raw DirectInput
//! units, captured by moving the axis or typed in. Also the filters for worn hardware: a jitter
//! threshold per axis (saved with its calibration) and a debounce time for the device's buttons
//! and hats. Both are applied by gob-input, so every page and the engine see the result.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Vec2};
use gob_i18n::I18n;
use gob_input::{Calibration, Calibrations, DeviceState};

use crate::settings::Settings;
use crate::style::{self, icon};

const RAW_MIN: i32 = -32768;
const RAW_MAX: i32 = 32767;
/// What the switches start at: 1 % of the travel, 20 ms.
const DEFAULT_JITTER: u16 = 10;
/// Milliseconds to begin with: an X-56 mini-stick reports false jumps of up to 40 ms.
const DEFAULT_JUMP: u16 = 60;
const DEFAULT_DEBOUNCE_MS: u16 = 20;
/// Recentering watches the resting device this long.
const REST_TIME: Duration = Duration::from_secs(1);
/// More movement than this (raw units, 2 % of the travel) means a hand is on the device.
const REST_MOVE: i32 = 1300;
/// Only axes resting this near their center (10 % of the travel to either side) are recentered: a
/// throttle lever left anywhere is not off center.
const REST_NEAR: i32 = 3300;
/// Width of the button column on the right.
const BUTTONS: f32 = 170.0;

#[derive(Clone, Copy, PartialEq)]
enum Capture {
    /// Moving the stick around its rest position records the center band.
    Center { min: i32, max: i32 },
    /// Moving the axis to both ends records the extremes.
    Extrema { min: i32, max: i32 },
}

/// Recentering a device: its rest position is watched, then offered as the center.
enum Recenter {
    Watching {
        since: Instant,
        /// Lowest and highest raw value per axis (slot, low, high).
        seen: Vec<(u8, i32, i32)>,
    },
    /// The new calibrations by axis slot, waiting for the user's yes.
    Offered(Vec<(u8, Calibration)>),
    /// Nothing to offer: the i18n key of the reason.
    Failed(&'static str),
}

/// The calibration with its center moved to where the axis rested (`min..=max`), its center band
/// as wide as before; `None` when the axis has no center or rested elsewhere.
fn recentered(cal: Calibration, min: i32, max: i32) -> Option<Calibration> {
    let rest = (min + max) / 2;
    let center = (cal.center_low + cal.center_high) / 2;
    if !cal.with_center || (rest - center).abs() > REST_NEAR {
        return None;
    }
    let half = ((cal.center_high - cal.center_low) / 2).max((max - min + 1) / 2);
    Some(Calibration {
        center_low: rest - half,
        center_high: rest + half,
        ..cal
    })
}

#[derive(Default)]
pub struct CalibrationView {
    device: Option<String>,
    /// Edited calibrations, by (device, axis slot); `true` = not saved yet.
    edits: HashMap<(String, u8), (Calibration, bool)>,
    capture: Option<((String, u8), Capture)>,
    recenter: Option<Recenter>,
}

/// What the app has to do after a frame.
#[derive(Default)]
pub struct Output {
    /// Switch between the page and the separate window.
    pub toggle_window: bool,
    /// Calibrations to save and apply.
    pub save: Vec<(String, u8, Calibration)>,
    /// A device's new debounce time (ms), applied and saved at once.
    pub debounce: Option<(String, u16)>,
    /// A device's new shortest press (ms), applied and saved at once.
    pub min_press: Option<(String, u16)>,
}

impl CalibrationView {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        devices: &[DeviceState],
        saved: &Calibrations,
        settings: &Settings,
        detached: bool,
    ) -> Output {
        let mut out = Output::default();
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
        let physical: Vec<&DeviceState> = devices.iter().filter(|d| !d.info.is_own()).collect();

        ui.horizontal(|ui| {
            ui.label(RichText::new(i18n.tr("nav-calibration")).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (glyph, key) = if detached {
                    (icon::ARROW_SQUARE_IN, "viewer-attach")
                } else {
                    (icon::ARROW_SQUARE_OUT, "viewer-detach")
                };
                out.toggle_window = style::icon_button(ui, true, glyph, &i18n.tr(key)).clicked();
            });
        });
        ui.separator();
        if physical.is_empty() {
            crate::app::empty_state(ui, icon::JOYSTICK, &i18n.tr("no-devices-attached"));
            return out;
        }
        if !self
            .device
            .as_ref()
            .is_some_and(|g| physical.iter().any(|d| &d.info.guid == g))
        {
            self.device = Some(physical[0].info.guid.clone());
        }
        let guid = self.device.clone().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(i18n.tr("calibration-device"));
            let name = physical
                .iter()
                .find(|d| d.info.guid == guid)
                .map_or(String::new(), |d| d.info.name.trim().to_string());
            egui::ComboBox::from_id_salt("calibration-device")
                .selected_text(name)
                .width(260.0)
                .show_ui(ui, |ui| {
                    for d in &physical {
                        if ui
                            .selectable_label(d.info.guid == guid, d.info.name.trim())
                            .clicked()
                        {
                            self.device = Some(d.info.guid.clone());
                            self.capture = None;
                            self.recenter = None;
                        }
                    }
                });
            ui.separator();
            // Buttons and hats of the whole device.
            let saved = settings.debounce.get(&guid).copied().unwrap_or(0);
            let mut on = saved > 0;
            let mut ms = if on { saved } else { DEFAULT_DEBOUNCE_MS };
            ui.label(RichText::new(icon::WAVEFORM).size(style::ICON_SIZE))
                .on_hover_text(i18n.tr("calibration-debounce-tip"));
            let switched = ui
                .add(style::switch(&mut on, i18n.tr("calibration-debounce")))
                .on_hover_text(i18n.tr("calibration-debounce-tip"))
                .changed();
            let value = style::Spin::new(&mut ms)
                .range(1..=gob_input::MAX_DEBOUNCE_MS)
                .suffix(" ms");
            let edited = ui
                .add_enabled(on, value)
                .on_hover_text(i18n.tr("calibration-debounce-tip"))
                .changed();
            if switched || edited {
                out.debounce = Some((guid.clone(), if on { ms } else { 0 }));
            }
        });
        ui.add_space(4.0);
        let Some(device) = physical.iter().find(|d| d.info.guid == guid) else {
            return out;
        };
        ui.horizontal_wrapped(|ui| {
            let tip = i18n.tr("calibration-min-press-tip");
            let kept = settings.min_press.get(&guid).copied().unwrap_or(0);
            let mut on = kept > 0;
            let mut ms = if on {
                kept
            } else {
                gob_input::DEFAULT_MIN_PRESS_MS
            };
            let switched = ui
                .add(style::switch(&mut on, i18n.tr("calibration-min-press")))
                .on_hover_text(&tip)
                .changed();
            let value = style::Spin::new(&mut ms)
                .range(1..=gob_input::MAX_MIN_PRESS_MS)
                .suffix(" ms");
            let edited = ui.add_enabled(on, value).on_hover_text(&tip).changed();
            if switched || edited {
                out.min_press = Some((guid.clone(), if on { ms } else { 0 }));
            }
            if device.info.repaired {
                ui.weak(format!(
                    "{}  {}",
                    icon::WRENCH,
                    i18n.tr("calibration-repaired")
                ))
                .on_hover_text(i18n.tr("calibration-repaired-tip"));
            }
            if device.phantom_presses > 0 {
                let count = [("count", device.phantom_presses.into())];
                if on {
                    ui.weak(i18n.trf("calibration-phantoms-ignored", &count));
                } else {
                    let color = ui.visuals().warn_fg_color;
                    ui.colored_label(color, i18n.trf("calibration-phantoms", &count));
                }
            }
        });
        self.recenter(ui, i18n, device, saved, &mut out);
        ui.add_space(4.0);

        // One width for every block, measured once: blocks sized from what is left after
        // the previous one would creep wider down the list.
        let width = ui.available_width() - 24.0;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for &slot in &device.info.axes {
                    let key = (guid.clone(), slot);
                    let raw = device.raw[usize::from(slot) - 1];
                    self.track(&key, raw);
                    let (mut cal, mut unsaved) = self
                        .edits
                        .get(&key)
                        .copied()
                        .unwrap_or((saved.get(&key).copied().unwrap_or_default(), false));
                    let before = cal;
                    let capture = self
                        .capture
                        .as_ref()
                        .filter(|(k, _)| *k == key)
                        .map(|(_, c)| *c);
                    let mut action = None;
                    let sent = device.axes[usize::from(slot) - 1];
                    axis_block(
                        ui,
                        i18n,
                        width,
                        slot,
                        raw,
                        sent,
                        &mut cal,
                        unsaved,
                        capture,
                        &mut action,
                    );
                    match action {
                        Some(Action::Reset) => cal = Calibration::default(),
                        Some(Action::Save) => {
                            out.save.push((guid.clone(), slot, cal));
                            unsaved = false;
                        }
                        Some(Action::Center) => {
                            self.capture = match capture {
                                Some(Capture::Center { .. }) => None,
                                _ => Some((key.clone(), Capture::Center { min: raw, max: raw })),
                            };
                        }
                        Some(Action::Extrema) => {
                            self.capture = match capture {
                                Some(Capture::Extrema { .. }) => None,
                                _ => Some((key.clone(), Capture::Extrema { min: raw, max: raw })),
                            };
                        }
                        None => {}
                    }
                    if cal != before {
                        unsaved = true;
                    }
                    self.edits.insert(key, (cal, unsaved));
                    ui.add_space(8.0);
                }
            });
        out
    }

    /// The recenter button and what it found; the calibrations change only on the user's yes.
    fn recenter(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        device: &DeviceState,
        saved: &Calibrations,
        out: &mut Output,
    ) {
        let guid = &device.info.guid;
        if let Some(Recenter::Watching { since, seen }) = &mut self.recenter {
            for (slot, min, max) in seen.iter_mut() {
                let raw = device.raw[usize::from(*slot) - 1];
                (*min, *max) = ((*min).min(raw), (*max).max(raw));
            }
            if since.elapsed() >= REST_TIME {
                let found: Vec<_> = seen
                    .iter()
                    .filter_map(|&(slot, min, max)| {
                        let key = (guid.clone(), slot);
                        let edited = self.edits.get(&key).map(|(c, _)| *c);
                        let cal = edited.or(saved.get(&key).copied()).unwrap_or_default();
                        recentered(cal, min, max).map(|c| (slot, c))
                    })
                    .collect();
                self.recenter = Some(if seen.iter().any(|(_, a, b)| b - a > REST_MOVE) {
                    Recenter::Failed("calibration-recenter-moved")
                } else if found.is_empty() {
                    Recenter::Failed("calibration-recenter-none")
                } else {
                    Recenter::Offered(found)
                });
            }
        }
        ui.horizontal_wrapped(|ui| {
            let watching = matches!(self.recenter, Some(Recenter::Watching { .. }));
            let button =
                egui::Button::new(i18n.tr("calibration-recenter")).corner_radius(style::RADIUS);
            if ui
                .add_enabled(!watching, button)
                .on_hover_text(i18n.tr("calibration-recenter-tip"))
                .clicked()
            {
                self.capture = None;
                self.recenter = Some(Recenter::Watching {
                    since: Instant::now(),
                    seen: (device.info.axes.iter())
                        .map(|&slot| {
                            let raw = device.raw[usize::from(slot) - 1];
                            (slot, raw, raw)
                        })
                        .collect(),
                });
            }
            match &self.recenter {
                None => {}
                Some(Recenter::Watching { .. }) => {
                    ui.spinner();
                    ui.label(i18n.tr("calibration-recenter-wait"));
                }
                Some(Recenter::Failed(key)) => {
                    ui.colored_label(ui.visuals().warn_fg_color, i18n.tr(key));
                }
                Some(Recenter::Offered(found)) => {
                    let axes: Vec<String> = found
                        .iter()
                        .map(|(slot, c)| {
                            let center = (c.center_low + c.center_high) / 2;
                            format!("{}: {center}", i18n.tr(&format!("vjoy-axis-{slot}")))
                        })
                        .collect();
                    ui.label(i18n.tr("calibration-recenter-text"));
                    ui.weak(axes.join(", "));
                    let yes = ui.button(i18n.tr("calibration-recenter-apply")).clicked();
                    let no = ui.button(i18n.tr("cancel")).clicked();
                    if yes {
                        for (slot, cal) in found {
                            self.edits.insert((guid.clone(), *slot), (*cal, false));
                            out.save.push((guid.clone(), *slot, *cal));
                        }
                    }
                    if yes || no {
                        self.recenter = None;
                    }
                }
            }
        });
    }

    /// While capturing, widens the recorded range with the current raw value.
    fn track(&mut self, key: &(String, u8), raw: i32) {
        let Some((k, capture)) = &mut self.capture else {
            return;
        };
        if k != key {
            return;
        }
        let entry = self
            .edits
            .entry(key.clone())
            .or_insert((Calibration::default(), true));
        match capture {
            Capture::Center { min, max } => {
                *min = (*min).min(raw);
                *max = (*max).max(raw);
                entry.0.center_low = *min;
                entry.0.center_high = *max;
            }
            Capture::Extrema { min, max } => {
                *min = (*min).min(raw);
                *max = (*max).max(raw);
                entry.0.low = *min;
                entry.0.high = *max;
            }
        }
        entry.1 = true;
    }
}

enum Action {
    Reset,
    Save,
    Center,
    Extrema,
}

#[allow(clippy::too_many_arguments)]
fn axis_block(
    ui: &mut egui::Ui,
    i18n: &I18n,
    width: f32,
    slot: u8,
    raw: i32,
    sent: f32,
    cal: &mut Calibration,
    unsaved: bool,
    capture: Option<Capture>,
    action: &mut Option<Action>,
) {
    let frame = egui::Frame::new()
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(6)
        .inner_margin(8);
    frame.show(ui, |ui| {
        // `width` is the block's outer width; the frame adds 8 px margins on both sides.
        let inner = width - 16.0;
        ui.set_width(inner);
        // Two columns: bars and values on the left, buttons on the right (same width).
        let gap = ui.spacing().item_spacing.x;
        let bar_w = (inner - BUTTONS - gap).max(160.0);
        let h = ui.spacing().interact_size.y;
        let accent = style::accent(ui);
        let text_color = ui.visuals().text_color();
        let weak = ui.visuals().weak_text_color();

        // Name on the left, "Raw <value>" centered over the bars; "With center" starts
        // where the button column starts.
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, h), Sense::hover());
            let painter = ui.painter();
            let body = egui::TextStyle::Body.resolve(ui.style());
            painter.text(
                rect.left_center(),
                egui::Align2::LEFT_CENTER,
                i18n.tr(&format!("vjoy-axis-{slot}")),
                egui::FontId::new(body.size, body.family.clone()),
                text_color,
            );
            let raw_text = format!("{}  {raw}", i18n.tr("calibration-raw"));
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                raw_text,
                body,
                weak,
            );
            ui.add(style::switch(
                &mut cal.with_center,
                i18n.tr("calibration-with-center"),
            ));
        });
        // Raw position with the calibration marks | Reset + Save.
        ui.horizontal(|ui| {
            let raw_t = |v: i32| (v - RAW_MIN) as f32 / (RAW_MAX - RAW_MIN) as f32;
            bar(ui, bar_w, raw_t(raw), Some(cal), accent.gamma_multiply(0.6));
            let reset =
                egui::Button::new(i18n.tr("calibration-reset")).corner_radius(style::RADIUS);
            // Save keeps its natural width (icon + padding); Reset takes the rest of the column.
            let tip = i18n.tr("calibration-save");
            let name = style::short_name(&tip).filter(|_| style::toolbar_labels(ui.ctx()));
            let save_w = if name.is_some() {
                84.0
            } else {
                34.0_f32.max(h)
            };
            if ui.add_sized([BUTTONS - save_w - gap, h], reset).clicked() {
                *action = Some(Action::Reset);
            }
            let save = egui::Button::new(name.unwrap_or(icon::FLOPPY_DISK))
                .truncate()
                .corner_radius(style::RADIUS);
            if ui
                .add_enabled_ui(unsaved, |ui| ui.add_sized([save_w, h], save))
                .inner
                .on_hover_text(&tip)
                .clicked()
            {
                *action = Some(Action::Save);
            }
        });
        // Calibrated output, with what the jitter threshold lets through | Calibrate center.
        ui.horizontal(|ui| {
            let r = bar(ui, bar_w, (cal.apply(raw) + 1.0) / 2.0, None, accent);
            if cal.jitter > 0 {
                let x = r.left() + r.width() * ((sent + 1.0) / 2.0).clamp(0.0, 1.0);
                ui.painter().line_segment(
                    [Pos2::new(x, r.top() - 2.0), Pos2::new(x, r.bottom() + 2.0)],
                    egui::Stroke::new(2.0_f32, ui.visuals().text_color()),
                );
            }
            let on = matches!(capture, Some(Capture::Center { .. }));
            let center = egui::Button::new(i18n.tr("calibration-center"))
                .selected(on)
                .corner_radius(style::RADIUS);
            let r = ui
                .add_enabled_ui(cal.with_center, |ui| ui.add_sized([BUTTONS, h], center))
                .inner
                .on_hover_text(i18n.tr("calibration-center-tip"));
            if r.clicked() {
                *action = Some(Action::Center);
            }
        });
        // Values under the bars | Calibrate extrema.
        ui.horizontal(|ui| {
            let (row, _) = ui.allocate_exact_size(Vec2::new(bar_w, h), Sense::hover());
            let w = 72.0;
            let mid = row.center().x;
            let mut fields: Vec<(f32, &mut i32)> = vec![(row.left(), &mut cal.low)];
            if cal.with_center {
                fields.push((mid - w - gap / 2.0, &mut cal.center_low));
                fields.push((mid + gap / 2.0, &mut cal.center_high));
            }
            fields.push((row.right() - w, &mut cal.high));
            for (left, v) in fields {
                let rect = Rect::from_min_size(Pos2::new(left, row.top()), Vec2::new(w, h));
                ui.put(
                    rect,
                    style::Spin::new(v)
                        .range(RAW_MIN..=RAW_MAX)
                        .step(16.0)
                        .width(w),
                );
            }
            let on = matches!(capture, Some(Capture::Extrema { .. }));
            let extrema = egui::Button::new(i18n.tr("calibration-extrema"))
                .selected(on)
                .corner_radius(style::RADIUS);
            if ui
                .add_sized([BUTTONS, h], extrema)
                .on_hover_text(i18n.tr("calibration-extrema-tip"))
                .clicked()
            {
                *action = Some(Action::Extrema);
            }
        });
        // Jitter threshold: 0 = off .. MAX_JITTER tenths of a percent.
        ui.horizontal(|ui| {
            ui.label(RichText::new(icon::WAVE_SINE).size(style::ICON_SIZE))
                .on_hover_text(i18n.tr("calibration-jitter-tip"));
            let mut on = cal.jitter > 0;
            let tip = i18n.tr("calibration-jitter-tip");
            if ui
                .add(style::switch(&mut on, i18n.tr("calibration-jitter")))
                .on_hover_text(&tip)
                .changed()
            {
                cal.jitter = if on { DEFAULT_JITTER } else { 0 };
            }
            let mut pct = f32::from(if on { cal.jitter } else { DEFAULT_JITTER }) / 10.0;
            let max = f32::from(gob_input::MAX_JITTER) / 10.0;
            ui.spacing_mut().slider_width = 200.0;
            let r = ui.add_enabled_ui(on, |ui| style::slider(ui, &mut pct, 0.1..=max, 0.1, " %"));
            if r.inner.on_hover_text(&tip).changed() {
                cal.jitter = (pct * 10.0).round() as u16;
            }
        });
        // How long a sudden jump has to last to count.
        ui.horizontal(|ui| {
            let tip = i18n.tr("calibration-jump-tip");
            ui.label(RichText::new(icon::LIGHTNING).size(style::ICON_SIZE))
                .on_hover_text(&tip);
            let mut on = cal.jump_ms > 0;
            if ui
                .add(style::switch(&mut on, i18n.tr("calibration-jump")))
                .on_hover_text(&tip)
                .changed()
            {
                cal.jump_ms = if on { DEFAULT_JUMP } else { 0 };
            }
            let mut ms = if on { cal.jump_ms } else { DEFAULT_JUMP };
            ui.spacing_mut().slider_width = 200.0;
            let max = gob_input::MAX_JUMP_MS;
            let r = ui.add_enabled_ui(on, |ui| style::slider(ui, &mut ms, 5..=max, 1.0, " ms"));
            if r.inner.on_hover_text(&tip).changed() {
                cal.jump_ms = ms;
            }
        });
    });
}

/// Horizontal bar filled to `t` (0..1); `range` marks the calibration on the raw scale.
fn bar(ui: &mut egui::Ui, width: f32, t: f32, range: Option<&Calibration>, color: Color32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    crate::tutorial::mark(ui, "@bar", rect);
    let painter = ui.painter();
    painter.rect_filled(rect, 4, ui.visuals().extreme_bg_color);
    let fill = Rect::from_min_max(
        rect.min,
        Pos2::new(
            rect.left() + rect.width() * t.clamp(0.0, 1.0),
            rect.bottom(),
        ),
    );
    painter.rect_filled(fill, 4, color);
    if let Some(c) = range {
        let x =
            |v: i32| rect.left() + rect.width() * (v - RAW_MIN) as f32 / (RAW_MAX - RAW_MIN) as f32;
        let marks = if c.with_center {
            vec![c.low, c.center_low, c.center_high, c.high]
        } else {
            vec![c.low, c.high]
        };
        for v in marks {
            let px = x(v);
            painter.line_segment(
                [Pos2::new(px, rect.top()), Pos2::new(px, rect.bottom())],
                egui::Stroke::new(2.0_f32, ui.visuals().text_color()),
            );
        }
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recentering_moves_the_center_band_only() {
        let cal = Calibration {
            center_low: -100,
            center_high: 100,
            low: -30000,
            ..Default::default()
        };
        let new = recentered(cal, 940, 960).unwrap();
        assert_eq!((new.center_low, new.center_high), (850, 1050));
        assert_eq!((new.low, new.high), (cal.low, cal.high));
        assert_eq!(new.apply(950), 0.0);
        // Without a band, the noise at rest is what the center covers.
        let new = recentered(Calibration::default(), 940, 960).unwrap();
        assert_eq!((new.apply(940), new.apply(960)), (0.0, 0.0));
    }

    #[test]
    fn levers_away_from_the_center_are_left_alone() {
        assert_eq!(recentered(Calibration::default(), 20000, 20000), None);
        let lever = Calibration {
            with_center: false,
            ..Default::default()
        };
        assert_eq!(recentered(lever, 10, 10), None);
    }

    /// The page with one stick resting off center: recentering changes nothing until accepted.
    #[test]
    fn recentering_asks_before_it_saves() {
        use egui_kittest::kittest::Queryable;
        let i18n = I18n::new(crate::LANGUAGES, None);
        let [start, apply, warn] = [
            i18n.tr("calibration-recenter"),
            i18n.tr("calibration-recenter-text"),
            i18n.trf("calibration-phantoms", &[("count", 7.into())]),
        ];
        let mut device = DeviceState::new(gob_input::DeviceInfo {
            guid: "stick".into(),
            name: "Stick".into(),
            axes: vec![1, 3],
            ..Default::default()
        });
        device.phantom_presses = 7;
        // Axis 3 is a lever left near its end.
        (device.raw[0], device.raw[2]) = (900, 30000);
        let saved = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let (sink, mut view) = (saved.clone(), CalibrationView::default());
        let mut h = egui_kittest::Harness::builder()
            .with_size(Vec2::new(1000.0, 700.0))
            // The value fields of the axes have no names.
            .with_accessibility_check(false)
            .with_context_setup(|ctx| style::install_fonts(ctx, false))
            .build_ui(move |ui| {
                let out = view.show(
                    ui,
                    &i18n,
                    std::slice::from_ref(&device),
                    &Calibrations::new(),
                    &Settings::default(),
                    false,
                );
                sink.borrow_mut().extend(out.save);
            });
        h.step();
        assert!(h.query_by_label(&warn).is_some());
        h.get_by_label(&start).click();
        h.run_steps(3);
        std::thread::sleep(REST_TIME);
        h.run_steps(3);
        assert!(h.query_by_label(&apply).is_some(), "asks first");
        assert!(saved.borrow().is_empty());
        // The start button and the answer say the same: the answer comes last.
        h.get_all_by_label(&start).last().unwrap().click();
        h.run_steps(3);
        let saved = saved.borrow();
        assert_eq!(saved.len(), 1, "the lever stays as it was");
        assert_eq!((saved[0].1, saved[0].2.apply(900)), (1, 0.0));
    }
}
