//! The reports of a Saitek/Logitech X-56 throttle (0738:A221), repaired.
//!
//! Now and then one byte of a report holds a copy of the left lever's low 8 bits, read slightly
//! later than byte 0: buttons nobody pressed, several at once, held buttons let go, axes jumping.
//! The device reports only changes, so a wrong button stays until something else changes.
//! A byte that changes and looks like the left lever is held back until the next reports confirm
//! it: one for an axis, two for a button, or 25 ms without a report for a single button.
//!
//! Ported from `src/x56_repair.h` of <https://github.com/Lofwyr-ch/x56-throttle-ghosting-fix>,
//! by Lofwyr, GPL-2.0-or-later; used here under the GPL-3.0-or-later.

use std::time::{Duration, Instant};

pub const VENDOR: u16 = 0x0738;
pub const PRODUCT: u16 = 0xA221;
/// Byte 0 and byte 1 bits 0-1: left lever; byte 1 bits 2-7 and byte 2 bits 0-3: right lever;
/// byte 2 bits 4-7: buttons 1-4; bytes 3-6: buttons 5-36; bytes 7-12: 8-bit axes.
pub const SIZE: usize = 13;
/// Buttons of a report.
pub const BUTTON_COUNT: usize = 36;
pub type Report = [u8; SIZE];

/// The buttons' bytes in [`Repair::held`]: 2 to 6.
const BUTTONS: u16 = 0x7C;
/// This long without a report, the levers are at rest.
const PAUSE: Duration = Duration::from_millis(40);
/// Reports keep coming (one every 8 ms) while they are closer than this.
const FLOW: Duration = Duration::from_millis(12);
/// The longest wait for a doubtful press.
const WAIT: Duration = Duration::from_millis(25);
/// The same for several buttons let go at once, which a lever resting at 0 looks like.
const WAIT_RELEASE: Duration = Duration::from_millis(500);
/// An impossible move right after a pause.
const RESTART_MAX: i32 = 32;
/// The left lever slow or stopped, and a jump it does not make then.
const SLOW: i32 = 8;
const LONE_JUMP: i32 = 60;
/// How far the right lever may be from where its speed puts it.
const RIGHT_DEVIATION: i32 = 16;
/// Half a step of byte 2.
const HALF_STEP: i32 = 32;
/// The first step of a lever that starts to move.
const START_MARGIN: i32 = 12;
/// A single press this close to the left lever is doubtful.
const WAIT_MARGIN: i32 = 2;
/// Faster than this is no real speed.
const RIGHT_SPEED_MAX: i32 = 128;
const LEFT_SPEED_MAX: i32 = 160;

pub fn left(r: &Report) -> i32 {
    i32::from(r[0]) | i32::from(r[1] & 0x03) << 8
}

pub fn right(r: &Report) -> i32 {
    i32::from(r[1] >> 2) | i32::from(r[2] & 0x0F) << 6
}

/// Whether button `id` (1-based) is pressed.
pub fn button(r: &Report, id: usize) -> bool {
    let bit = id + 3;
    r[2 + bit / 8] >> (bit % 8) & 1 != 0
}

/// The way from byte `a` to byte `b`, the short way round.
fn step(a: u8, b: u8) -> i32 {
    i32::from(b.wrapping_sub(a) as i8)
}

/// Whether byte `v` can be the left lever near position `x`.
fn looks_like_left(v: u8, x: i32, tolerance: i32) -> bool {
    let d = step(x as u8, v);
    d.abs() <= tolerance && (0..=1023).contains(&(x + d))
}

/// A real press or release: a single button changes and nothing else does, while a copy nearly
/// always comes with another change. Returns the byte that changed.
fn lone_press(good: &Report, r: &Report, held: u16) -> Option<usize> {
    let mut found = None;
    for i in 0..SIZE {
        let bits = good[i] ^ r[i];
        // An axis held back last time is not a new change.
        if bits == 0 || (i > 6 && held & 1 << i != 0) {
            continue;
        }
        let button = (2..=6).contains(&i) && (i != 2 || bits & 0x0F == 0);
        if !button || found.is_some() || !bits.is_power_of_two() {
            return None;
        }
        found = Some(i);
    }
    found
}

/// Repairs one throttle's reports, each compared with those before.
pub struct Repair {
    at: Instant,
    good: Report,
    /// Bit i: byte i was held back last time, and the time before too.
    held: u16,
    held_twice: u16,
    /// The levers' last moves.
    speed: i32,
    right_speed: i32,
    /// The byte and value of a doubtful press no report has confirmed yet, and how long it waits.
    waiting: Option<(usize, u8, Duration)>,
    /// Wrong bytes so far.
    pub repaired: u32,
}

impl Repair {
    /// The first report is taken as it is: there is nothing to compare it with.
    pub fn new(first: Report, at: Instant) -> Self {
        Self {
            at,
            good: first,
            held: 0,
            held_twice: 0,
            speed: 0,
            right_speed: 0,
            waiting: None,
            repaired: 0,
        }
    }

    /// The last report, repaired.
    pub fn good(&self) -> &Report {
        &self.good
    }

    /// When [`Self::confirm`] has something to do.
    pub fn due(&self) -> Option<Instant> {
        self.waiting.map(|(_, _, wait)| self.at + wait)
    }

    /// Lets a doubtful press through once no report came after it: it is real. Returns whether
    /// [`Self::good`] changed.
    pub fn confirm(&mut self, now: Instant) -> bool {
        if self.due().is_none_or(|due| now < due) {
            return false;
        }
        let Some((i, value, _)) = self.waiting.take() else {
            return false;
        };
        self.good[i] = value;
        self.held &= !(1 << i);
        self.held_twice &= !(1 << i);
        true
    }

    /// Takes the next report; [`Self::good`] is the repaired one then.
    pub fn report(&mut self, raw: Report, now: Instant) {
        let good = self.good;
        let mut r = raw;
        let since = now.saturating_duration_since(self.at);
        let pause = since >= PAUSE;
        // Held back long enough: buttons twice, axes once.
        let sure = self.held & !BUTTONS | self.held_twice & BUTTONS;
        // A lever that starts to move: the copy already holds its next position, which this
        // report does not show yet. Only while reports keep coming: the next one is near then.
        let margin = if since < FLOW { START_MARGIN } else { 0 };
        let before = if pause { 0 } else { self.speed };
        let released = self.held & 1 != 0;
        let mut held = 0u16;
        let mut count = 0;
        self.waiting = None;

        // Another, very rare defect: the left lever, slow or stopped, jumps for one report.
        let mut jump = !released
            && before.abs() <= SLOW
            && step(good[0], r[0]).abs() > LONE_JUMP
            && r[1..7] == good[1..7];
        if jump {
            r[0] = good[0];
        }

        // The lever's move, from byte 0 alone as byte 1 may be wrong: of the values 256 apart,
        // the one closest to the move before.
        let mut moved = step(good[0], r[0]);
        if moved - before > 128 {
            moved -= 256;
        } else if before - moved > 128 {
            moved += 256;
        }
        let mut x = left(&good) + moved;
        // After byte 0 was held back the move spans two reports.
        if !(0..=1023).contains(&x) || (released && moved.abs() > RESTART_MAX) {
            x = left(&r);
            moved = x - left(&good);
        }

        // The tolerance grows with the lever's speed.
        let fastest = moved.abs().max(before.abs());
        let tight = if fastest == 0 { 0 } else { 2 + 2 * fastest };
        let tolerance = tight.max(margin);
        self.speed = match moved {
            m if m.abs() > LEFT_SPEED_MAX => 0,
            m if released => m >> 1,
            m => m,
        };
        self.at = now;

        // Bytes 1 and 2 share the levers' high bits: a doubtful one is rebuilt from the right
        // lever's motion, which has to go on.
        let was = right(&good);
        let right_speed = if pause { 0 } else { self.right_speed };
        let expected = (was + right_speed).clamp(0, 1023);
        // Turning round at full speed is off by twice the speed.
        let deviation = RIGHT_DEVIATION + 2 * right_speed.abs();
        let off = (right(&r) - expected).abs();
        // The closest position if only byte 1 can be trusted.
        let mut y = (i32::from(r[1] >> 2) - expected) & 63;
        if y > 31 {
            y -= 64;
        }
        y += expected;
        if y < 0 {
            y += 64;
        }
        if y > 1023 {
            y -= 64;
        }
        let high_wrong = left(&r) != x;

        let press = lone_press(&good, &r, self.held);
        // With the lever resting at 1, 2, 4 or 8 a copy can come alone and look like a press:
        // it is gone in the next report, a press is not.
        if let Some(i) = press
            && sure & 1 << i == 0
            && looks_like_left(r[i], x, if margin > 0 { margin } else { WAIT_MARGIN })
        {
            self.waiting = Some((i, r[i], WAIT));
            r[i] = good[i];
            held |= 1 << i;
            self.repaired += 1;
        }
        let buttons_changed = (r[2] ^ good[2]) & 0xF0 != 0;
        let byte_2_wrong = press.is_none()
            && r[2] != good[2]
            && if buttons_changed {
                sure & 4 == 0 && looks_like_left(r[2], x, tolerance)
            } else {
                // A rare case: a wider limit for the right lever.
                self.held & 4 == 0
                    && looks_like_left(r[2], x, tight)
                    && !high_wrong
                    && (y - expected).abs() <= deviation
                    && off > HALF_STEP + deviation
            };
        if byte_2_wrong {
            r[2] = good[2] & 0xF0 | (y >> 6 & 0x0F) as u8;
            held |= 4;
            count += 1;
        } else if self.held & 2 == 0
            && r[1] != good[1]
            && (high_wrong || off > deviation)
            && looks_like_left(r[1], x, tolerance)
        {
            // Only byte 2 can be trusted: the closest value within its range of 64.
            let low = i32::from(r[2] & 0x0F) << 6;
            let y = expected.clamp(low, low + 63);
            r[1] = ((y & 0x3F) << 2 | x >> 8 & 0x03) as u8;
            held |= 2;
            count += 1;
        }

        // Old byte 0 with new bits 8-9: the lever seems to jump by 256. One report at most.
        if (self.held | held) & 2 == 0 && left(&r) != x {
            r[1] = r[1] & 0xFC | (x >> 8 & 0x03) as u8;
            held |= 2;
        }

        for i in 3..SIZE {
            if press.is_some() || r[i] == good[i] || sure & 1 << i != 0 {
                continue;
            }
            // The left lever may flicker by one between two reports: fine for an axis, while
            // buttons of a quiet throttle allow nothing, so no short press is lost.
            let tolerance = if i > 6 && tolerance == 0 {
                2
            } else {
                tolerance
            };
            if looks_like_left(r[i], x, tolerance) {
                r[i] = good[i];
                held |= 1 << i;
                count += 1;
            }
        }

        // The defect nearly always hits one byte: when several look wrong after a pause, or the
        // lever jumped while at rest, what is remembered is old.
        if pause && (count > 1 || fastest > RESTART_MAX) {
            jump = false;
            r = raw;
            held = 0;
            self.speed = 0;
            self.right_speed = 0;
            self.waiting = None;
        } else {
            self.repaired += count;
        }
        if jump {
            held |= 1;
        }

        let moved = right(&r) - was;
        self.right_speed = if moved.abs() > RIGHT_SPEED_MAX {
            0
        } else {
            moved
        };
        self.good = r;
        self.held_twice = self.held & held;
        self.held = held;

        // A press may come with another change and be the last report before a silence. Not
        // several buttons at once: nobody does that, while letting them go together happens.
        // (The original leaves out buttons 1-4 here and waits for a report however long.)
        if self.waiting.is_none() {
            let value = |i: usize| match i {
                2 => raw[2] & 0xF0 | r[2] & 0x0F,
                i => raw[i],
            };
            let mut changed = (2..=6).filter(|&i| value(i) != r[i]);
            if let (Some(i), None) = (changed.next(), changed.next()) {
                let bits = value(i) ^ r[i];
                if bits.is_power_of_two() {
                    self.waiting = Some((i, value(i), WAIT));
                } else if bits & value(i) == 0 {
                    self.waiting = Some((i, value(i), WAIT_RELEASE));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
