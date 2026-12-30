//! Recording a macro: every key and mouse button pressed and let go, with the time between
//! them, in a dialog over the window until its stop button is clicked.

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use gob_core::{MacroStep, MouseButton};
use gob_i18n::I18n;
use gob_input::{InputEvent, Timed};

use crate::style::{self, icon};

/// Steps one recording holds at most.
const MAX_STEPS: usize = 1000;

/// The window was not drawn for this long (minimized, in the tray): what came in meanwhile was
/// meant for other programs.
const AWAY: Duration = Duration::from_millis(500);

pub(crate) struct Recorder {
    /// The macro and where its new steps go.
    action: String,
    index: usize,
    events: Receiver<Timed>,
    steps: Vec<MacroStep>,
    /// Presses recorded and not let go yet.
    down: Vec<MacroStep>,
    last: Option<Instant>,
    drawn: Instant,
    /// The pointer is on the stop button: that click is not part of the macro.
    on_stop: bool,
}

fn recorder_id() -> egui::Id {
    egui::Id::unique("macro-recorder")
}

/// Starts recording steps for place `index` of macro `action`.
pub(crate) fn start(ctx: &egui::Context, events: Receiver<Timed>, action: &str, index: usize) {
    let recorder = Recorder {
        action: action.to_string(),
        index,
        events,
        steps: Vec::new(),
        down: Vec::new(),
        last: None,
        drawn: Instant::now(),
        on_stop: false,
    };
    ctx.data_mut(|d| d.insert_temp(recorder_id(), Arc::new(Mutex::new(recorder))));
}

/// The dialog, while macro `action` is recorded: where the steps go and the steps, once
/// recording stops.
pub(crate) fn show(
    ctx: &egui::Context,
    action: &str,
    i18n: &I18n,
) -> Option<(usize, Vec<MacroStep>)> {
    let shared: Arc<Mutex<Recorder>> = ctx.data(|d| d.get_temp(recorder_id()))?;
    let mut rec = shared.lock().unwrap_or_else(|e| e.into_inner());
    if rec.action != action {
        return None;
    }
    crate::key_capture::mark_recording(ctx);
    // Keys must not press a focused button or type into a field meanwhile.
    ctx.memory_mut(|m| {
        if let Some(f) = m.focused() {
            m.surrender_focus(f);
        }
    });
    let here = ctx.input(|i| i.focused) && rec.drawn.elapsed() < AWAY;
    rec.drawn = Instant::now();
    while let Ok(event) = rec.events.try_recv() {
        rec.feed(&event, here);
    }
    let mut stop = false;
    style::modal(ctx, "macro-recording").show(ctx, |ui| {
        ui.set_width(620.0_f32.min(ctx.content_rect().width() - 80.0));
        style::dialog_title(
            ui,
            Some((icon::RECORD, Some(style::RED))),
            &i18n.tr("macro-recording"),
        );
        egui::ScrollArea::vertical()
            // One height: the stop button stays under the pointer.
            .max_height(280.0)
            .auto_shrink(false)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if rec.steps.is_empty() {
                    ui.label(RichText::new(i18n.tr("macro-recording-hint")).weak());
                }
                ui.horizontal_wrapped(|ui| {
                    for step in &rec.steps {
                        crate::macro_editor::step_chip(ui, step, false, i18n);
                    }
                });
            });
        ui.add_space(style::SPACE_M);
        ui.vertical_centered(|ui| {
            let text = format!("{}  {}", icon::STOP, i18n.tr("macro-recording-stop"));
            let button = egui::Button::new(RichText::new(text).color(egui::Color32::WHITE))
                .fill(style::RED)
                .min_size(egui::vec2(200.0, 40.0));
            let r = ui.add(button);
            rec.on_stop = r.contains_pointer();
            stop = r.clicked();
        });
    });
    if !stop {
        ctx.request_repaint();
        return None;
    }
    ctx.data_mut(|d| d.remove::<Arc<Mutex<Recorder>>>(recorder_id()));
    Some((rec.index, rec.finish()))
}

impl Recorder {
    /// Records one event; presses count only with the window in front (`here`), releases only
    /// after their press.
    fn feed(&mut self, event: &Timed, here: bool) {
        let (step, pressed) = match event.event {
            InputEvent::Key {
                scan_code,
                extended,
                pressed,
            } => {
                let step = MacroStep::Key {
                    scan_code,
                    extended,
                    pressed: true,
                };
                (step, pressed)
            }
            InputEvent::Mouse { button, pressed } => {
                let Some(button) = MouseButton::from_input_id(u32::from(button)) else {
                    return;
                };
                let step = MacroStep::MouseButton {
                    button,
                    pressed: true,
                };
                (step, pressed)
            }
            _ => return,
        };
        let held = self.down.iter().position(|d| *d == step);
        let recorded = match (pressed, held) {
            (true, None) => {
                let left = MacroStep::MouseButton {
                    button: MouseButton::Left,
                    pressed: true,
                };
                if !here || (self.on_stop && step == left) || self.steps.len() >= MAX_STEPS {
                    return;
                }
                // A notch of the wheel is a step of its own, without a release.
                if crate::macro_editor::flipped(&step).is_some() {
                    self.down.push(step.clone());
                }
                step
            }
            (false, Some(n)) => {
                let down = self.down.remove(n);
                crate::macro_editor::flipped(&down).unwrap_or(down)
            }
            _ => return,
        };
        if let Some(last) = self.last {
            let ms = event.read.saturating_duration_since(last).as_millis();
            self.steps.push(MacroStep::Pause(ms as f64 / 1000.0));
        }
        self.last = Some(event.read);
        self.steps.push(recorded);
    }

    /// The recorded steps; what is still held is let go at the end, so no key stays down.
    fn finish(&mut self) -> Vec<MacroStep> {
        let mut steps = std::mem::take(&mut self.steps);
        steps.extend(
            self.down
                .drain(..)
                .rev()
                .filter_map(|d| crate::macro_editor::flipped(&d)),
        );
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_presses_with_their_times() {
        let (_tx, events) = std::sync::mpsc::channel();
        let start = Instant::now();
        let mut rec = Recorder {
            action: String::new(),
            index: 0,
            events,
            steps: Vec::new(),
            down: Vec::new(),
            last: None,
            drawn: start,
            on_stop: false,
        };
        let key = |scan_code, pressed| InputEvent::Key {
            scan_code,
            extended: false,
            pressed,
        };
        let mouse = |button, pressed| InputEvent::Mouse { button, pressed };
        let feed = |rec: &mut Recorder, ms, event, here| {
            let read = start + Duration::from_millis(ms);
            rec.feed(&Timed { event, read }, here);
        };
        // The click that started the recording ends: not its press, so not recorded.
        feed(&mut rec, 0, mouse(1, false), true);
        feed(&mut rec, 100, key(30, true), true);
        feed(&mut rec, 217, key(30, false), true);
        // Another program is in front.
        feed(&mut rec, 300, key(31, true), false);
        feed(&mut rec, 310, key(31, false), false);
        // The wheel: one step per notch.
        feed(&mut rec, 317, mouse(6, true), true);
        feed(&mut rec, 317, mouse(6, false), true);
        feed(&mut rec, 1517, key(42, true), true);
        // The click on the stop button.
        rec.on_stop = true;
        feed(&mut rec, 1600, mouse(1, true), true);
        feed(&mut rec, 1650, mouse(1, false), true);
        let key = |scan_code, pressed| MacroStep::Key {
            scan_code,
            extended: false,
            pressed,
        };
        assert_eq!(
            rec.finish(),
            [
                key(30, true),
                MacroStep::Pause(0.117),
                key(30, false),
                MacroStep::Pause(0.1),
                MacroStep::MouseButton {
                    button: MouseButton::WheelUp,
                    pressed: true
                },
                MacroStep::Pause(1.2),
                key(42, true),
                // Still held when recording stopped.
                key(42, false),
            ]
        );
    }
}
