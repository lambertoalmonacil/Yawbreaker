//! Gamepads on Windows: Xbox 360 controllers through the ViGEmBus driver (gob-vigem), plugged in
//! while acquired. Which ones are configured is kept in `virtual.gob` in the data folder, as on
//! Linux.

use std::path::PathBuf;
use std::sync::Mutex;

use gob_vigem::{Pad, XButtons, XGamepad};
use serde::{Deserialize, Serialize};

use crate::{
    Change, ControlKind, Error, GamepadControl, GamepadDriver, GamepadInfo, GamepadInputs,
    PadWrite, Status,
};

/// As many as XInput has.
pub const MAX: u32 = 4;
pub const DRIVER: GamepadDriver = GamepadDriver {
    name: "ViGEmBus",
    url: "https://github.com/nefarius/ViGEmBus/releases/tag/v1.22.0",
};
const CONFIG_FILE: &str = "virtual.gob";

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default, rename = "gamepad")]
    gamepads: Vec<StoredGamepad>,
}

#[derive(Serialize, Deserialize)]
struct StoredGamepad {
    id: u32,
}

/// The ids this process holds.
static HELD: Mutex<Vec<u32>> = Mutex::new(Vec::new());

fn held<T>(f: impl FnOnce(&mut Vec<u32>) -> T) -> T {
    f(&mut HELD.lock().unwrap_or_else(|e| e.into_inner()))
}

fn path() -> Option<PathBuf> {
    crate::data_dir().map(|d| d.join(CONFIG_FILE))
}

fn parse(text: &str) -> Result<Vec<u32>, String> {
    let stored: Stored = toml::from_str(text).map_err(|e| format!("{CONFIG_FILE}: {e}"))?;
    let ids = stored.gamepads.iter().map(|g| g.id);
    let mut ids: Vec<u32> = ids.filter(|id| (1..=MAX).contains(id)).collect();
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

fn configured() -> Result<Vec<u32>, String> {
    match path().map(std::fs::read_to_string) {
        Some(Ok(text)) => parse(&text),
        Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{CONFIG_FILE}: {e}"))
        }
        _ => Ok(Vec::new()),
    }
}

fn to_text(ids: &[u32]) -> Result<String, String> {
    let gamepads = ids.iter().map(|&id| StoredGamepad { id }).collect();
    toml::to_string_pretty(&Stored { gamepads }).map_err(|e| e.to_string())
}

/// Adds or deletes a gamepad; other changes are not for this.
pub fn apply(change: &Change) -> Result<(), String> {
    let mut ids = configured()?;
    match change {
        Change::AddGamepad(id) if !(1..=MAX).contains(id) => {
            return Err(format!("gamepad id {id} is out of range"));
        }
        Change::AddGamepad(id) => ids.push(*id),
        Change::DeleteGamepad(id) => ids.retain(|g| g != id),
        _ => return Err("not a gamepad change".into()),
    }
    ids.sort_unstable();
    ids.dedup();
    let path = path().ok_or("no data folder for the gamepads")?;
    gob_core::file::write_whole(&path, to_text(&ids)?.as_bytes()).map_err(|e| e.to_string())
}

pub fn list() -> Vec<GamepadInfo> {
    // Nothing configured: the driver is not asked.
    let ids = configured().unwrap_or_default();
    let installed = !ids.is_empty() && gob_vigem::installed();
    ids.into_iter()
        .map(|id| GamepadInfo {
            id,
            status: if held(|h| h.contains(&id)) {
                Status::Own
            } else if installed {
                Status::Free
            } else {
                Status::Missing
            },
        })
        .collect()
}

pub fn acquire(id: u32) -> Result<Box<dyn crate::Gamepad>, Error> {
    let unavailable = |status| Error::Unavailable { id, status };
    if !configured().map_err(Error::NoAccess)?.contains(&id) {
        return Err(unavailable(Status::Missing));
    }
    let free = held(|h| {
        let free = !h.contains(&id);
        if free {
            h.push(id);
        }
        free
    });
    if !free {
        return Err(unavailable(Status::Own));
    }
    // From here on dropping the slot gives the id back.
    let slot = Slot(id);
    match Pad::plug_in() {
        Ok(pad) => Ok(Box::new(Gamepad { pad, _slot: slot })),
        Err(gob_vigem::Error::BusNotFound) => Err(Error::NotInstalled(format!(
            "the {} driver is not installed",
            DRIVER.name
        ))),
        Err(e) => Err(Error::NotInstalled(format!("{}: {e}", DRIVER.name))),
    }
}

struct Slot(u32);

impl Drop for Slot {
    fn drop(&mut self) {
        held(|h| h.retain(|&id| id != self.0));
    }
}

/// Unplugged when dropped, so nothing stays pressed.
struct Gamepad {
    pad: Pad,
    _slot: Slot,
}

const DPAD: u16 = XButtons::UP | XButtons::DOWN | XButtons::LEFT | XButtons::RIGHT;

/// The button bit of a control; 0 for sticks, triggers and the whole d-pad.
fn bit(control: GamepadControl) -> u16 {
    use GamepadControl as C;
    match control {
        C::A => XButtons::A,
        C::B => XButtons::B,
        C::X => XButtons::X,
        C::Y => XButtons::Y,
        C::Lb => XButtons::LB,
        C::Rb => XButtons::RB,
        C::Back => XButtons::BACK,
        C::Start => XButtons::START,
        C::Guide => XButtons::GUIDE,
        C::LeftStick => XButtons::LTHUMB,
        C::RightStick => XButtons::RTHUMB,
        C::DpadUp => XButtons::UP,
        C::DpadDown => XButtons::DOWN,
        C::DpadLeft => XButtons::LEFT,
        C::DpadRight => XButtons::RIGHT,
        C::LeftX | C::LeftY | C::RightX | C::RightY | C::Lt | C::Rt | C::Dpad => 0,
    }
}

/// -1.0..=1.0 -> a stick's travel; the center is exactly 0.
fn stick(value: f32) -> i16 {
    (value.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}

/// D-pad bits of a direction in hundredths of a degree (0 = up, clockwise), in eight sectors.
fn dpad(direction: Option<u16>) -> u16 {
    const SECTORS: [u16; 8] = [
        XButtons::UP,
        XButtons::UP | XButtons::RIGHT,
        XButtons::RIGHT,
        XButtons::DOWN | XButtons::RIGHT,
        XButtons::DOWN,
        XButtons::DOWN | XButtons::LEFT,
        XButtons::LEFT,
        XButtons::UP | XButtons::LEFT,
    ];
    direction.map_or(0, |d| {
        SECTORS[((u32::from(d % 36000) + 2250) / 4500 % 8) as usize]
    })
}

/// Puts one change into the report; false when the control does not take it.
fn change(pad: &mut XGamepad, write: PadWrite) -> bool {
    use GamepadControl as C;
    match write {
        PadWrite::Button(control, pressed) => {
            let bit = bit(control);
            if pressed {
                pad.buttons.raw |= bit;
            } else {
                pad.buttons.raw &= !bit;
            }
            return bit != 0;
        }
        // XInput's Y points up, ours down.
        PadWrite::Axis(C::LeftX, v) => pad.thumb_lx = stick(v),
        PadWrite::Axis(C::LeftY, v) => pad.thumb_ly = stick(-v),
        PadWrite::Axis(C::RightX, v) => pad.thumb_rx = stick(v),
        PadWrite::Axis(C::RightY, v) => pad.thumb_ry = stick(-v),
        PadWrite::Axis(C::Lt, v) => pad.left_trigger = trigger(v),
        PadWrite::Axis(C::Rt, v) => pad.right_trigger = trigger(v),
        PadWrite::Axis(..) => return false,
        PadWrite::Dpad(d) => pad.buttons.raw = pad.buttons.raw & !DPAD | dpad(d),
    }
    true
}

fn trigger(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl crate::Gamepad for Gamepad {
    fn set_button(&self, control: GamepadControl, pressed: bool) -> bool {
        self.write(&[PadWrite::Button(control, pressed)])
    }

    fn set_axis(&self, control: GamepadControl, value: f32) -> bool {
        self.write(&[PadWrite::Axis(control, value)])
    }

    fn set_dpad(&self, direction: Option<u16>) -> bool {
        self.write(&[PadWrite::Dpad(direction)])
    }

    fn reset(&self) -> bool {
        self.pad.update(|pad| *pad = XGamepad::default())
    }

    fn write(&self, changes: &[PadWrite]) -> bool {
        let mut fits = true;
        let sent = self.pad.update(|pad| {
            for &c in changes {
                fits &= change(pad, c);
            }
        });
        sent && fits
    }
}

/// gob-input's layout of an Xbox controller (its xinput.rs), for one of our own.
pub fn inputs(hid_path: &str) -> Option<GamepadInputs> {
    gob_vigem::own_serial(hid_path)?;
    use GamepadControl as C;
    let axes = [C::LeftX, C::LeftY, C::Lt, C::RightX, C::RightY, C::Rt];
    let buttons = [
        C::A,
        C::B,
        C::X,
        C::Y,
        C::Lb,
        C::Rb,
        C::Back,
        C::Start,
        C::LeftStick,
        C::RightStick,
        C::Guide,
    ];
    debug_assert!(axes.iter().all(|c| c.kind() != ControlKind::Button));
    Some(GamepadInputs {
        axes: (1..).zip(axes).collect(),
        buttons: (1..).zip(buttons).collect(),
        dpad: Some(1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamepads_are_kept_as_on_linux() {
        assert_eq!(
            parse("[[gamepad]]\nid = 2\n\n[[gamepad]]\nid = 1\n\n[[gamepad]]\nid = 9\n"),
            Ok(vec![1, 2])
        );
        assert_eq!(parse(""), Ok(Vec::new()));
        assert_eq!(parse(&to_text(&[1, 4]).unwrap()), Ok(vec![1, 4]));
        assert!(parse("gamepad = 1").is_err());
    }

    #[test]
    fn reports() {
        use GamepadControl as C;
        let mut pad = XGamepad::default();
        let all = [
            PadWrite::Axis(C::LeftX, 0.0),
            PadWrite::Axis(C::LeftY, -1.0),
            PadWrite::Axis(C::RightX, -1.0),
            PadWrite::Axis(C::RightY, 1.0),
            PadWrite::Axis(C::Lt, 0.0),
            PadWrite::Axis(C::Rt, 1.0),
            PadWrite::Button(C::A, true),
            PadWrite::Dpad(Some(4500)),
        ];
        assert!(all.iter().all(|&w| change(&mut pad, w)));
        assert_eq!((pad.thumb_lx, pad.thumb_ly), (0, 32767), "up is positive");
        assert_eq!((pad.thumb_rx, pad.thumb_ry), (-32767, -32767));
        assert_eq!((pad.left_trigger, pad.right_trigger), (0, 255));
        assert_eq!(pad.buttons.raw, 0x1000 | 0x0001 | 0x0008);
        // The d-pad turns without touching the buttons.
        assert!(change(&mut pad, PadWrite::Dpad(Some(27000))));
        assert_eq!(pad.buttons.raw, 0x1000 | 0x0004);
        assert!(change(&mut pad, PadWrite::Dpad(None)));
        assert!(change(&mut pad, PadWrite::Button(C::A, false)));
        assert_eq!(pad.buttons.raw, 0);
        assert!(!change(&mut pad, PadWrite::Axis(C::A, 1.0)));
        assert!(!change(&mut pad, PadWrite::Button(C::Lt, true)));
    }

    #[test]
    fn every_button_has_its_own_bit() {
        let bits: Vec<u16> = GamepadControl::ALL
            .into_iter()
            .filter(|c| c.kind() == ControlKind::Button)
            .map(bit)
            .collect();
        assert!(bits.iter().all(|b| b.count_ones() == 1));
        let all = bits.iter().fold(0, |a, b| a | b);
        assert_eq!(all.count_ones() as usize, bits.len());
    }
}
