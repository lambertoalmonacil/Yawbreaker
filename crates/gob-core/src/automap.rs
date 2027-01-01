//! Automapping (the new profile wizard): every input of a physical device gets a Map to vJoy
//! onto one virtual joystick; controllers sharing one fill it one after another. Or its main
//! inputs go onto a virtual gamepad ([`Profile::automap_gamepad`]), for games that take no joystick.

use crate::action::{Action, InputType};
use crate::edit::NewAction;
use crate::modifier::Layer;
use crate::profile::{AxisDirection, Device, Profile, VirtualButton};

/// The inputs of a device: axis slots (1 = X ... 8 = Slider 1), button and hat counts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layout {
    pub axes: Vec<u8>,
    pub buttons: u32,
    pub hats: u32,
}

impl Layout {
    /// What of `self` does not fit into `to`: missing axes, buttons and hats.
    pub fn missing_in(&self, to: &Layout) -> Layout {
        Layout {
            axes: self.axes.iter().skip(to.axes.len()).copied().collect(),
            buttons: self.buttons.saturating_sub(to.buttons),
            hats: self.hats.saturating_sub(to.hats),
        }
    }

    /// What of `self` is left after `used` (what earlier controllers took): the axes not in
    /// `used`, the buttons and hats past its counts.
    pub fn without(&self, used: &Layout) -> Layout {
        Layout {
            axes: self
                .axes
                .iter()
                .copied()
                .filter(|a| !used.axes.contains(a))
                .collect(),
            buttons: self.buttons.saturating_sub(used.buttons),
            hats: self.hats.saturating_sub(used.hats),
        }
    }

    /// Takes room for `self` on `to` past `used` (what earlier controllers took), as
    /// [`Profile::automap`] does: adds what it takes to `used` and returns what does not fit.
    pub fn take(&self, to: &Layout, used: &mut Layout) -> Layout {
        let free = to.without(used);
        used.axes.extend(
            axis_targets(&self.axes, &free.axes)
                .into_iter()
                .filter_map(|(_, t)| t),
        );
        used.buttons += self.buttons.min(free.buttons);
        used.hats += self.hats.min(free.hats);
        self.missing_in(&free)
    }

    pub fn is_empty(&self) -> bool {
        self.axes.is_empty() && self.buttons == 0 && self.hats == 0
    }
}

/// Which virtual axis each physical axis goes to: the same slot where the virtual joystick has
/// it, the others to its remaining axes in order; `None` when it has no axis left.
pub fn axis_targets(from: &[u8], to: &[u8]) -> Vec<(u8, Option<u8>)> {
    let mut free: Vec<u8> = to.iter().copied().filter(|a| !from.contains(a)).collect();
    from.iter()
        .map(|&a| {
            let target = if to.contains(&a) {
                Some(a)
            } else if free.is_empty() {
                None
            } else {
                Some(free.remove(0))
            };
            (a, target)
        })
        .collect()
}

impl Profile {
    /// Binds every input of physical device `device` (`from`) in `mode` to a Map to vJoy onto
    /// vJoy device `vjoy` (`to`) past what `used` says earlier controllers took on it: axes as
    /// [`axis_targets`] says over the free ones, buttons and hats numbered on from the last used
    /// one. Inputs left without room stay unbound and are returned; what this device takes is
    /// added to `used` ([`Layout::take`]). The device joins the profile's device list.
    #[allow(clippy::too_many_arguments)]
    pub fn automap(
        &mut self,
        device: &str,
        name: &str,
        from: &Layout,
        vjoy: u32,
        to: &Layout,
        used: &mut Layout,
        mode: &str,
    ) -> Layout {
        self.add_device(device, name);
        let map = |p: &mut Profile, input_type: InputType, input: u32, output: u32| {
            let root = p.bind(device, kind_name(input_type), &input.to_string(), mode);
            let action = Action::new(&NewAction::MapToVjoy {
                input_type,
                device: vjoy,
                input_id: output,
            });
            p.add_child(&root, "actions", action);
        };
        let free = to.without(used);
        let (first_button, first_hat) = (used.buttons, used.hats);
        let missing = from.take(to, used);
        for (axis, target) in axis_targets(&from.axes, &free.axes) {
            if let Some(target) = target {
                map(self, InputType::Axis, axis.into(), target.into());
            }
        }
        for n in 1..=from.buttons - missing.buttons {
            map(self, InputType::Button, n, first_button + n);
        }
        for n in 1..=from.hats - missing.hats {
            map(self, InputType::Hat, n, first_hat + n);
        }
        missing
    }
}

/// What a controller does on a gamepad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PadRole {
    /// Flies: the left stick, twist as LB and RB, a second stick as the right one, hat and the
    /// first buttons; its slider is the throttle when no other controller is.
    Stick,
    /// Its lever is the triggers.
    Throttle,
}

/// Where the throttle neither speeds up nor brakes, from its center: most of the travel is gas.
const NEUTRAL: f64 = 0.24;
/// How far the stick is twisted until LB or RB is down.
const TWIST: f32 = 0.5;

/// Buttons of a stick in the order of most of them: trigger, thumb, then the rest.
const PAD_BUTTONS: [(u32, &str); 8] = [
    (1, "a"),
    (2, "b"),
    (3, "y"),
    (4, "x"),
    (5, "rs"),
    (6, "ls"),
    (7, "start"),
    (8, "back"),
];
/// An X-56 stick, as played with: 4 is its second stick's press, 11 and 13 are hat H2 up and down.
const X56_BUTTONS: [(u32, &str); 8] = [
    (1, "a"),
    (2, "b"),
    (3, "y"),
    (5, "x"),
    (4, "rs"),
    (6, "ls"),
    (11, "start"),
    (13, "back"),
];
const X56_STICK: (u16, u16) = (0x0738, 0x2221);
/// X52 and X52 Pro: their Rx and Ry are knobs, no second stick.
const X52: [(u16, u16); 3] = [(0x06A3, 0x075C), (0x06A3, 0x0255), (0x06A3, 0x0762)];
const X56_THROTTLE: (u16, u16) = (0x0738, 0xA221);

/// A controller for [`Profile::automap_gamepad`]. `usb`: its vendor and product id.
#[derive(Debug, Clone, Copy)]
pub struct PadSource<'a> {
    pub device: &'a str,
    pub name: &'a str,
    pub usb: (u16, u16),
    pub from: &'a Layout,
    pub role: PadRole,
}

impl PadSource<'_> {
    /// Its throttle axis: Z, else a slider. Levers on X and Y are an X-56's.
    fn lever(&self) -> Option<u8> {
        let has = |a: &u8| self.from.axes.contains(a);
        match self.role {
            PadRole::Stick => [3, 7].into_iter().find(has),
            PadRole::Throttle if self.usb == X56_THROTTLE => Some(1),
            PadRole::Throttle => [3, 7, 1].into_iter().find(has),
        }
    }

    /// The axes of its second stick.
    fn camera(&self) -> Option<[u8; 2]> {
        let camera = match self.role {
            PadRole::Stick if X52.contains(&self.usb) => return None,
            PadRole::Stick => [4, 5],
            PadRole::Throttle if self.lever() == Some(1) => return None,
            PadRole::Throttle => [1, 2],
        };
        (camera.iter().all(|a| self.from.axes.contains(a))).then_some(camera)
    }
}

impl Profile {
    /// Binds the main inputs of `sources` in `mode` to virtual gamepad `gamepad`, each control
    /// once: what an earlier controller took is left out. Pushing the throttle forward is the gas
    /// (RT), below its neutral point it brakes (LT); `reverse` turns that round.
    pub fn automap_gamepad(
        &mut self,
        sources: &[PadSource],
        gamepad: u32,
        reverse: bool,
        mode: &str,
    ) {
        let mut taken: Vec<&str> = Vec::new();
        let mut free = |controls: &[&'static str]| {
            let free = !controls.iter().any(|c| taken.contains(c));
            if free {
                taken.extend(controls);
            }
            free
        };
        // A throttle's lever goes before a stick's slider.
        let mut by_role: Vec<&PadSource> = sources.iter().collect();
        by_role.sort_by_key(|s| std::cmp::Reverse(s.role));
        for s in by_role {
            self.add_device(s.device, s.name);
            let pad = |input_type, control: &str| {
                Action::new(&NewAction::MapToGamepad {
                    input_type,
                    gamepad,
                    control: control.into(),
                })
            };
            let map = |p: &mut Profile, input_type: InputType, id: u32, control: &str| {
                let root = p.bind(s.device, kind_name(input_type), &id.to_string(), mode);
                p.add_child(&root, "actions", pad(input_type, control));
            };
            if let Some(lever) = s.lever()
                && free(&["lt", "rt"])
            {
                let root = self.bind(s.device, "axis", &lever.to_string(), mode);
                let mut split = Action::new(&NewAction::SplitAxis);
                // Forward is the low end of most throttles.
                let gas_low = (s.usb != X56_THROTTLE) != reverse;
                let at = if gas_low { NEUTRAL } else { -NEUTRAL };
                split.set("split-value", "float", at.to_string());
                let (lower, upper) = if gas_low { ("rt", "lt") } else { ("lt", "rt") };
                if let Some(split) = self.add_child(&root, "actions", split) {
                    self.add_child(&split, "lower-actions", pad(InputType::Axis, lower));
                    self.add_child(&split, "upper-actions", pad(InputType::Axis, upper));
                }
            }
            if let Some([x, y]) = s.camera()
                && free(&["right-x", "right-y"])
            {
                map(self, InputType::Axis, x.into(), "right-x");
                map(self, InputType::Axis, y.into(), "right-y");
            }
            if s.role == PadRole::Throttle {
                continue;
            }
            for (axis, control) in [(1, "left-x"), (2, "left-y")] {
                if s.from.axes.contains(&axis) && free(&[control]) {
                    map(self, InputType::Axis, axis.into(), control);
                }
            }
            if s.from.axes.contains(&6) && free(&["lb", "rb"]) {
                let side = |lower, upper| VirtualButton::Axis {
                    lower,
                    upper,
                    direction: AxisDirection::Anywhere,
                };
                let left = self.bind(s.device, "axis", "6", mode);
                self.set_virtual_button(&left, "axis", Some(&side(-1.0, -TWIST)));
                self.add_child(&left, "actions", pad(InputType::Button, "lb"));
                let right = Some(side(TWIST, 1.0));
                let base = Layer::base();
                if let Some(right) =
                    self.add_sequence(s.device, "axis", "6", mode, &base, right.as_ref())
                {
                    self.add_child(&right, "actions", pad(InputType::Button, "rb"));
                }
            }
            let buttons = if s.usb == X56_STICK {
                X56_BUTTONS
            } else {
                PAD_BUTTONS
            };
            for (id, control) in buttons {
                if id <= s.from.buttons && free(&[control]) {
                    map(self, InputType::Button, id, control);
                }
            }
            if s.from.hats > 0 && free(&["dpad"]) {
                map(self, InputType::Hat, 1, "dpad");
            }
        }
    }

    fn add_device(&mut self, id: &str, name: &str) {
        if !self.devices.iter().any(|d| d.id.eq_ignore_ascii_case(id)) {
            self.devices.push(Device {
                id: id.to_string(),
                name: name.to_string(),
            });
        }
    }
}

fn kind_name(input_type: InputType) -> &'static str {
    match input_type {
        InputType::Axis => "axis",
        InputType::Hat => "hat",
        _ => "button",
    }
}

#[cfg(test)]
mod tests;
