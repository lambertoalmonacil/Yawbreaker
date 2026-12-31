//! Filters between what a device reads and what the rest of the program sees, for worn or noisy
//! hardware: a jitter threshold per axis, a debounce time per device for buttons and hats and
//! a shortest press per device for buttons.
//! Shared by every backend; raw values pass unchanged (the calibration page needs them).

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::platform::Buffered;
use crate::{AXIS_SLOTS, Calibrations, DeviceState, InputEvent};

/// Changes smaller than this are sensor noise and never sent.
const NOISE: f32 = 0.0005;

/// Presses shorter than this are counted as phantom ones while no shortest press is set: a finger
/// takes about 60 ms, the electrical noise of an X-56 throttle about 10 ms.
const PHANTOM: Duration = Duration::from_millis(crate::DEFAULT_MIN_PRESS_MS as u64);

/// The button settings of one device, in milliseconds (0 = off).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct ButtonTimes {
    pub debounce: u16,
    pub min_press: u16,
}

/// An axis change this small (in -1..1 units) cannot be seen on screen: under a pixel of any gauge.
const UNSEEN: f32 = 0.01;
/// How far an axis goes between two readings for it to be a jump (in -1..1 units).
const JUMP: f32 = 0.15;
/// After a jump that counted, the axis is being moved fast: the next ones pass at once.
const MOVING: Duration = Duration::from_millis(150);

/// One device's filtered view.
pub(crate) struct Filtered {
    /// What was sent last: changes are found against it, the snapshot shows it.
    pub out: DeviceState,
    /// The device id its events carry, made once.
    device: Arc<str>,
    /// Per axis slot, the smallest change that passes (in -1..1 units); 0 = off.
    jitter: [f32; AXIS_SLOTS],
    debounce: Duration,
    /// After a change, until when each button (hat) keeps it and ignores further ones.
    buttons_held: Vec<Option<Instant>>,
    hats_held: Vec<Option<Instant>>,
    /// A press is sent once the button has been down this long; shorter ones never are.
    min_press: Duration,
    /// Since when the device itself reports each button down.
    down_since: Vec<Option<Instant>>,
    /// `out.phantom_presses` as last reported by [`Self::update`].
    phantoms_told: u32,
    /// Per axis slot, how long a jump has to last; zero = every one counts.
    jump: [Duration; AXIS_SLOTS],
    /// Since when each axis has been away from what was sent, waiting to count.
    away_since: [Option<Instant>; AXIS_SLOTS],
    moving_until: [Option<Instant>; AXIS_SLOTS],
    /// The axes as they were when [`Self::visibly_moved`] last said so.
    seen: [f32; AXIS_SLOTS],
}

impl Filtered {
    pub fn new(state: &DeviceState) -> Self {
        Self {
            out: state.clone(),
            device: state.info.guid.as_str().into(),
            jitter: [0.0; AXIS_SLOTS],
            debounce: Duration::ZERO,
            buttons_held: vec![None; state.buttons.len()],
            hats_held: vec![None; state.hats.len()],
            min_press: Duration::ZERO,
            down_since: vec![None; state.buttons.len()],
            phantoms_told: 0,
            jump: [Duration::ZERO; AXIS_SLOTS],
            away_since: [None; AXIS_SLOTS],
            moving_until: [None; AXIS_SLOTS],
            seen: state.axes,
        }
    }

    /// Follows a device whose layout changed while connected (Linux: all buttons became
    /// readable); returns whether it did. New buttons and hats start released and centered.
    pub fn follow_layout(&mut self, state: &DeviceState) -> bool {
        if self.out.info == state.info {
            return false;
        }
        self.out.info.clone_from(&state.info);
        if *self.device != *state.info.guid {
            self.device = state.info.guid.as_str().into();
        }
        self.out.buttons.resize(state.buttons.len(), false);
        self.out.hats.resize(state.hats.len(), None);
        self.buttons_held.resize(state.buttons.len(), None);
        self.hats_held.resize(state.hats.len(), None);
        self.down_since.resize(state.buttons.len(), None);
        true
    }

    /// Takes this device's jitter thresholds from `calibrations` and its button times.
    pub fn configure(&mut self, calibrations: &Calibrations, times: ButtonTimes) {
        for i in 0..AXIS_SLOTS {
            let c = calibrations.get(&(self.out.info.guid.clone(), i as u8 + 1));
            self.jitter[i] = c.map_or(0.0, |c| c.jitter_step());
            let ms = c.map_or(0, |c| c.jump_ms.min(crate::MAX_JUMP_MS));
            self.jump[i] = Duration::from_millis(ms.into());
        }
        self.debounce = Duration::from_millis(times.debounce.into());
        self.min_press = Duration::from_millis(times.min_press.into());
    }

    /// Follows what the device itself reports for button `i` and counts phantom presses.
    fn track(&mut self, i: usize, pressed: bool, at: Instant) {
        let Some(since) = self.down_since.get_mut(i) else {
            return;
        };
        if pressed {
            since.get_or_insert(at);
        } else if let Some(since) = since.take() {
            let shortest = if self.min_press.is_zero() {
                PHANTOM
            } else {
                self.min_press
            };
            if at.duration_since(since) < shortest {
                self.out.phantom_presses = self.out.phantom_presses.saturating_add(1);
            }
        }
    }

    /// Whether axis `i` reading `v` is a jump that has not lasted long enough to count.
    fn false_jump(&mut self, i: usize, v: f32, at: Instant) -> bool {
        if self.jump[i].is_zero() || (v - self.out.axes[i]).abs() < JUMP {
            self.away_since[i] = None;
            return false;
        }
        if !held(&self.moving_until[i], at) {
            let since = *self.away_since[i].get_or_insert(at);
            if at.duration_since(since) < self.jump[i] {
                return true;
            }
        }
        self.away_since[i] = None;
        self.moving_until[i] = Some(at + MOVING);
        false
    }

    /// Whether button `i` has been down long enough for its press to be sent.
    fn long_enough(&self, i: usize, at: Instant) -> bool {
        self.min_press.is_zero()
            || self.down_since[i].is_some_and(|s| at.duration_since(s) >= self.min_press)
    }

    /// A button or hat change the device buffered: passes unless that input still holds an
    /// earlier change (its final state follows when the hold ends).
    pub fn event(&mut self, change: Buffered, at: Instant) -> Option<InputEvent> {
        let device = self.device.clone();
        Some(match change {
            Buffered::Button { id, pressed } => {
                let i = usize::from(id).checked_sub(1)?;
                self.track(i, pressed, at);
                if held(self.buttons_held.get(i)?, at) {
                    return None;
                }
                // With a shortest press, `update` sends the press when it is due, and a release
                // counts only after a press that was sent.
                if !self.min_press.is_zero() && (pressed || !*self.out.buttons.get(i)?) {
                    return None;
                }
                *self.out.buttons.get_mut(i)? = pressed;
                self.buttons_held[i] = self.hold_from(at);
                InputEvent::Button {
                    device,
                    id,
                    pressed,
                }
            }
            Buffered::Hat { id, direction } => {
                let i = usize::from(id).checked_sub(1)?;
                if held(self.hats_held.get(i)?, at) {
                    return None;
                }
                *self.out.hats.get_mut(i)? = direction;
                self.hats_held[i] = self.hold_from(at);
                InputEvent::Hat {
                    device,
                    id,
                    direction,
                }
            }
        })
    }

    /// Brings [`Self::out`] up to the device's `state`, calling `send` with every change;
    /// returns whether anything changed.
    pub fn update(
        &mut self,
        state: &DeviceState,
        at: Instant,
        send: &mut dyn FnMut(InputEvent),
    ) -> bool {
        let device = self.device.clone();
        let device = || device.clone();
        let mut changed = false;
        for &id in &state.info.axes {
            let i = usize::from(id) - 1;
            let (v, o) = (state.axes[i], self.out.axes[i]);
            if self.false_jump(i, v, at) {
                continue;
            }
            let step = self.jitter[i];
            // The ends and the center always pass, so the axis reaches them.
            let passes = step <= 0.0 || (v - o).abs() >= step || v == 0.0 || v.abs() >= 1.0;
            if passes && (v - o).abs() > NOISE {
                self.out.axes[i] = v;
                changed = true;
                send(InputEvent::Axis {
                    device: device(),
                    id,
                    value: v,
                });
            }
        }
        for i in 0..state.buttons.len().min(self.out.buttons.len()) {
            self.track(i, state.buttons[i], at);
            if state.buttons[i] != self.out.buttons[i]
                && !held(&self.buttons_held[i], at)
                && (!state.buttons[i] || self.long_enough(i, at))
            {
                self.out.buttons[i] = state.buttons[i];
                self.buttons_held[i] = self.hold_from(at);
                changed = true;
                send(InputEvent::Button {
                    device: device(),
                    id: i as u16 + 1,
                    pressed: state.buttons[i],
                });
            }
        }
        for i in 0..state.hats.len().min(self.out.hats.len()) {
            if state.hats[i] != self.out.hats[i] && !held(&self.hats_held[i], at) {
                self.out.hats[i] = state.hats[i];
                self.hats_held[i] = self.hold_from(at);
                changed = true;
                send(InputEvent::Hat {
                    device: device(),
                    id: i as u8 + 1,
                    direction: state.hats[i],
                });
            }
        }
        self.out.raw = state.raw;
        if self.phantoms_told != self.out.phantom_presses {
            self.phantoms_told = self.out.phantom_presses;
            changed = true;
        }
        // Holds that ended owe nothing any more: left in place, their past deadline would keep
        // the input thread from ever waiting.
        for hold in self.buttons_held.iter_mut().chain(&mut self.hats_held) {
            if !held(hold, at) {
                *hold = None;
            }
        }
        changed
    }

    /// Whether an axis moved far enough since the last time to be worth redrawing a window for:
    /// the noise of a resting stick would keep it busy all the time.
    pub fn visibly_moved(&mut self) -> bool {
        let moved = self.out.axes.iter().zip(&self.seen).any(|(v, seen)| {
            let end = *v == 0.0 || v.abs() >= 1.0;
            (v - seen).abs() >= UNSEEN || end && v != seen
        });
        if moved {
            self.seen = self.out.axes;
        }
        moved
    }

    /// When a held button or hat may change next, or a press or jump gets long enough; `None`
    /// when nothing is due.
    pub fn next_deadline(&self) -> Option<Instant> {
        let presses = self
            .down_since
            .iter()
            .zip(&self.out.buttons)
            .zip(&self.buttons_held)
            // After a hold the press follows with the hold's own deadline.
            .filter(|((_, sent), hold)| !self.min_press.is_zero() && !**sent && hold.is_none())
            .filter_map(|((since, _), _)| since.map(|s| s + self.min_press));
        let jumps = self.away_since.iter().zip(&self.jump);
        let jumps = jumps.filter_map(|(since, long)| since.map(|s| s + *long));
        self.buttons_held
            .iter()
            .chain(&self.hats_held)
            .flatten()
            .copied()
            .chain(presses)
            .chain(jumps)
            .min()
    }

    fn hold_from(&self, at: Instant) -> Option<Instant> {
        (!self.debounce.is_zero()).then(|| at + self.debounce)
    }
}

fn held(until: &Option<Instant>, at: Instant) -> bool {
    until.is_some_and(|u| at < u)
}

#[cfg(test)]
mod tests;
