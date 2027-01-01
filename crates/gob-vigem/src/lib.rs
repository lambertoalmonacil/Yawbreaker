//! Virtual Xbox 360 controllers through the ViGEmBus driver (Windows only). A [`Pad`] is plugged
//! in until it is dropped. gob-virtual makes them; gob-input asks [`own_serial`] and [`slots`]
//! which of the controllers it finds are these, because their ids are a real controller's.
#![cfg(windows)]

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use vigem_client::{Client, TargetId, Xbox360Wired};
pub use vigem_client::{Error, XButtons, XGamepad};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_IDW, CM_Get_Parent, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS,
};
use windows::core::PCWSTR;

/// How often and how many times a new pad is asked for its XInput slot.
const SLOT_RETRY: Duration = Duration::from_millis(50);
const SLOT_TRIES: u32 = 40;
/// The same for taking its first report.
const FIRST_RETRY: Duration = Duration::from_millis(10);
const FIRST_TRIES: u32 = 500;

/// A plugged in pad of this process.
struct Own {
    /// The driver's number for it.
    serial: u32,
    /// Its XInput slot: `None` while not known yet, `Some(None)` when Windows tells none.
    slot: Option<Option<u32>>,
}

static OWN: Mutex<Vec<Own>> = Mutex::new(Vec::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the driver is there and answers.
pub fn installed() -> bool {
    Client::connect().is_ok()
}

/// The driver's controller: unplugged and off the list when dropped.
struct Plugged {
    target: Xbox360Wired<Client>,
    serial: u32,
}

impl Drop for Plugged {
    fn drop(&mut self) {
        let _ = self.target.unplug();
        lock(&OWN).retain(|o| o.serial != self.serial);
    }
}

#[derive(Default)]
struct Inner {
    /// `None` until Windows has the controller ready for reports.
    plugged: Option<Plugged>,
    state: XGamepad,
    closed: bool,
}

/// A virtual Xbox 360 controller, at rest when made.
pub struct Pad(Arc<Mutex<Inner>>);

impl Pad {
    /// Plugs a controller in. Windows takes a moment to set it up: what is set meanwhile is sent
    /// once it is ready, so this never waits.
    pub fn plug_in() -> Result<Self, Error> {
        let mut target = Xbox360Wired::new(Client::connect()?, TargetId::XBOX360_WIRED);
        target.plugin()?;
        let serial = serial_of(&target);
        lock(&OWN).push(Own { serial, slot: None });
        let plugged = Plugged { target, serial };
        let inner = Arc::new(Mutex::new(Inner::default()));
        let shared = inner.clone();
        std::thread::Builder::new()
            .name("gob-vigem".into())
            .spawn(move || get_ready(plugged, &shared))
            .map_err(|e| Error::WinError(e.raw_os_error().unwrap_or_default() as u32))?;
        Ok(Self(inner))
    }

    /// Changes the state and sends it as one report; false when the driver refuses it.
    pub fn update(&self, change: impl FnOnce(&mut XGamepad)) -> bool {
        let mut inner = lock(&self.0);
        change(&mut inner.state);
        let state = inner.state;
        match &mut inner.plugged {
            // The driver refuses a report while Windows is not asking for one: a release lost that
            // way would leave a button pressed.
            Some(p) => (0..3).any(|n| {
                if n > 0 {
                    std::thread::sleep(Duration::from_millis(1));
                }
                p.target.update(&state).is_ok()
            }),
            None => true,
        }
    }
}

impl Drop for Pad {
    fn drop(&mut self) {
        let mut inner = lock(&self.0);
        inner.closed = true;
        inner.plugged = None;
    }
}

/// Waits for Windows, sends the state set so far and finds the XInput slot.
fn get_ready(mut plugged: Plugged, shared: &Mutex<Inner>) {
    let serial = plugged.serial;
    if let Err(e) = plugged.target.wait_ready() {
        log::warn!("virtual gamepad: waiting for it failed: {e}");
    }
    let mut tries = 0;
    loop {
        let mut inner = lock(shared);
        if inner.closed {
            return;
        }
        let sent = send_first(&mut plugged.target, inner.state);
        if sent.is_ok() || tries == FIRST_TRIES {
            if let Err(e) = sent {
                log::warn!("virtual gamepad: the first report failed: {e}");
            }
            inner.plugged = Some(plugged);
            break;
        }
        drop(inner);
        tries += 1;
        std::thread::sleep(FIRST_RETRY);
    }
    let mut slot = None;
    for _ in 0..SLOT_TRIES {
        match &mut lock(shared).plugged {
            Some(p) => slot = p.target.get_user_index().ok(),
            None => return,
        }
        if slot.is_some() {
            break;
        }
        std::thread::sleep(SLOT_RETRY);
    }
    match slot {
        Some(slot) => log::info!("virtual gamepad ready, XInput slot {slot}"),
        None => log::warn!("virtual gamepad without an XInput slot: are four already connected?"),
    }
    if let Some(own) = lock(&OWN).iter_mut().find(|o| o.serial == serial) {
        own.slot = Some(slot);
    }
}

/// Sends `state` so that it arrives for sure. Windows starts with sticks slightly off center, and
/// the driver drops a report like the last one, at first all at rest: one that differs goes first.
/// It refuses reports until Windows asks for them.
fn send_first(target: &mut Xbox360Wired<Client>, state: XGamepad) -> Result<(), Error> {
    let nudged = XGamepad {
        thumb_lx: state.thumb_lx ^ 1,
        ..state
    };
    target.update(&nudged)?;
    target.update(&state)
}

/// The driver's number of a plugged in controller. vigem-client tells it only in its debug text
/// (a test watches that it still does); 0 is never given out.
fn serial_of(target: &Xbox360Wired<Client>) -> u32 {
    let text = format!("{target:?}");
    let digits = text.split("serial_no: ").nth(1).unwrap_or_default();
    let end = digits.find(|c: char| !c.is_ascii_digit());
    digits[..end.unwrap_or(digits.len())].parse().unwrap_or(0)
}

/// The XInput slots of this process's pads as (serial, slot); `None` while one is not known yet.
pub fn slots() -> Option<Vec<(u32, u32)>> {
    let own = lock(&OWN);
    let known = own.iter().map(|o| Some((o.serial, o.slot?)));
    let known: Option<Vec<_>> = known.collect();
    Some(
        known?
            .into_iter()
            .filter_map(|(serial, slot)| Some((serial, slot?)))
            .collect(),
    )
}

/// The serial of this process's pad behind a HID interface path; `None` for any other device,
/// also for pads other programs make with the same driver.
pub fn own_serial(hid_path: &str) -> Option<u32> {
    if lock(&OWN).is_empty() {
        return None;
    }
    let serial = bus_serial(&parents(&instance_id(hid_path)?))?;
    lock(&OWN)
        .iter()
        .any(|o| o.serial == serial)
        .then_some(serial)
}

/// `\\?\hid#vid_045e&pid_028e&ig_00#8&1&0&0000#{guid}` -> `hid\vid_045e&pid_028e&ig_00\8&1&0&0000`.
fn instance_id(hid_path: &str) -> Option<String> {
    let path = hid_path.strip_prefix(r"\\?\")?;
    let (id, _) = path.rsplit_once("#{")?;
    Some(id.replace('#', r"\"))
}

/// The device's instance id and those of the devices above it.
fn parents(id: &str) -> Vec<String> {
    let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
    let mut node = 0;
    let mut out = Vec::new();
    // SAFETY: `wide` is a null-terminated string and every out pointer a local.
    unsafe {
        let mut found =
            CM_Locate_DevNodeW(&mut node, PCWSTR(wide.as_ptr()), CM_LOCATE_DEVNODE_NORMAL);
        while found == CR_SUCCESS && out.len() < 8 {
            let mut text = [0u16; 201];
            if CM_Get_Device_IDW(node, &mut text, 0) != CR_SUCCESS {
                break;
            }
            let len = text.iter().position(|&c| c == 0).unwrap_or(text.len());
            out.push(String::from_utf16_lossy(&text[..len]));
            let child = node;
            found = CM_Get_Parent(&mut node, child, 0);
        }
    }
    out
}

/// The serial of a ViGEmBus controller from its chain of devices: the driver plugs it into a bus
/// of its own right under the root, a real one hangs from a USB hub. Windows may put an interface
/// (`..&IG_00\..`) between the controller and its HID device.
fn bus_serial(chain: &[String]) -> Option<u32> {
    let starts = |id: &str, with: &str| id.to_ascii_uppercase().starts_with(with);
    let pad = chain
        .windows(2)
        .find(|w| starts(&w[0], r"USB\VID_") && starts(&w[1], r"ROOT\"))?;
    pad[0].rsplit('\\').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn told_from_a_real_controller_by_its_bus() {
        let chain = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let hid = r"HID\VID_045E&PID_028E&IG_00\8&1&0&0000";
        let ours = chain(&[
            hid,
            r"USB\VID_045E&PID_028E&IG_00\2&1&0&00",
            r"USB\VID_045E&PID_028E\02",
            r"ROOT\SYSTEM\0001",
            r"HTREE\ROOT\0",
        ]);
        assert_eq!(bus_serial(&ours), Some(2));
        let real = chain(&[hid, r"USB\VID_045E&PID_028E\02", r"USB\ROOT_HUB30\4&1&0&0"]);
        assert_eq!(bus_serial(&real), None);
        assert_eq!(
            bus_serial(&chain(&[r"ROOT\HIDCLASS\0000", r"HTREE\ROOT\0"])),
            None
        );
    }

    #[test]
    fn instance_ids_from_paths() {
        assert_eq!(
            instance_id(r"\\?\hid#vid_045e&pid_028e&ig_00#8&1&0&0000#{4d1e55b2}").as_deref(),
            Some(r"hid\vid_045e&pid_028e&ig_00\8&1&0&0000")
        );
        assert_eq!(instance_id(""), None);
    }

    #[test]
    fn the_debug_text_still_tells_the_serial() {
        use std::os::windows::io::FromRawHandle;
        // SAFETY: a null handle; nothing but `Debug` uses it, and closing it does nothing.
        let client = unsafe { Client::from_raw_handle(std::ptr::null_mut()) };
        let target = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
        let text = format!("{target:?}");
        assert!(text.contains("serial_no: 0"), "{text}");
        assert_eq!(serial_of(&target), 0);
    }
}
