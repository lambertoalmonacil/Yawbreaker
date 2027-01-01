//! Windows: controllers through DirectInput 8 (ids = DirectInput instance GUIDs, like Gremlin),
//! Xbox controllers through XInput under the same ids (`xinput.rs`), keyboard keys through a
//! low-level hook, controller numbers through WinMM. An X-56 throttle's values come from its raw
//! reports (`throttle.rs`).

mod arrival;
mod dinput;
pub(crate) mod keyboard;
mod throttle;
mod xinput;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Win32::Devices::HumanInterfaceDevice::DIDEVICEINSTANCEW;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, SetWaitableTimer,
    TIMER_ALL_ACCESS, WaitForMultipleObjects,
};
use windows::core::PCWSTR;

use super::Buffered;
use super::{format_guid, normalize_axis};
use crate::{Calibrations, DeviceState};

/// Event mode: devices are also read this often without a change signal, as a fallback.
const EVENT_TIMEOUT: Duration = Duration::from_millis(20);
/// WaitForMultipleObjects takes at most this many handles.
const MAX_WAIT: usize = 64;
/// With device notifications the scanner still looks this often, in case one was missed.
const SCAN_FALLBACK: Duration = Duration::from_secs(30);
/// After a notification: DirectInput lists a new device a moment after its interface arrives,
/// so the scanner keeps looking at its usual pace this long.
const ARRIVAL_WINDOW: Duration = Duration::from_secs(10);

pub(crate) struct Platform {
    di: dinput::DirectInput,
    /// `None` without xinput1_4.dll: Xbox controllers are read through DirectInput then.
    xinput: Option<Arc<xinput::XInput>>,
    /// XInput slots read by open controllers.
    slots: Arc<Mutex<HashSet<u32>>>,
    /// Serial number keys (`crate::identity`) of the attached controllers by system id: asked
    /// once, when a controller appears.
    serials: RefCell<HashMap<String, Option<String>>>,
    /// Reused by `wait`, so waiting does not allocate.
    handles: RefCell<Vec<HANDLE>>,
    /// High resolution timer that paces the polled devices while waiting for the others'
    /// change signals; `None` before Windows 10 1803.
    timer: Option<HANDLE>,
    /// Device arrival and removal notifications, made by the first [`Backend::wait_for_attach`]
    /// (only the scanner's backend waits for them).
    arrivals: std::cell::OnceCell<Option<arrival::Arrivals>>,
    /// The last device notification, see [`ARRIVAL_WINDOW`].
    arrived: std::cell::Cell<Option<std::time::Instant>>,
    /// When [`arrival::controllers`] last told something else.
    changed: std::cell::Cell<Option<std::time::Instant>>,
    /// What it told at the last enumeration, and what that found.
    last: RefCell<(Vec<String>, Vec<Attached>)>,
}

/// A controller's id and how to open it.
type Attached = (String, (String, DIDEVICEINSTANCEW));

impl Drop for Platform {
    fn drop(&mut self) {
        if let Some(timer) = self.timer {
            // SAFETY: created in `new` and only closed here.
            let _ = unsafe { CloseHandle(timer) };
        }
    }
}

impl super::Backend for Platform {
    /// The id to know the controller by, and its DirectInput instance.
    type Found = (String, DIDEVICEINSTANCEW);
    type Device = Controller;
    const SCAN_ON_THREAD: bool = true;

    fn new() -> Option<Self> {
        let di = dinput::DirectInput::new().ok()?;
        // SAFETY: an unnamed timer without security attributes, closed in Drop.
        let timer = unsafe {
            CreateWaitableTimerExW(
                None,
                PCWSTR::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
        }
        .ok();
        Some(Self {
            di,
            xinput: xinput::XInput::load().map(Arc::new),
            slots: Arc::default(),
            serials: RefCell::default(),
            handles: RefCell::default(),
            timer,
            arrivals: std::cell::OnceCell::new(),
            arrived: std::cell::Cell::new(None),
            changed: std::cell::Cell::new(None),
            last: RefCell::default(),
        })
    }

    fn wait_for_attach(&self, rescan: Duration) {
        let recent = self
            .arrived
            .get()
            .is_some_and(|t| t.elapsed() < ARRIVAL_WINDOW);
        match self.arrivals.get_or_init(arrival::Arrivals::new) {
            Some(arrivals) if !recent => {
                if arrivals.wait(SCAN_FALLBACK) {
                    self.arrived.set(Some(std::time::Instant::now()));
                    std::thread::sleep(rescan.min(Duration::from_millis(500)));
                }
            }
            _ => std::thread::sleep(rescan),
        }
    }

    fn attached(&self) -> Vec<(String, Self::Found)> {
        // Enumerating asks every controller something, and an X-56 answers with one false
        // reading of an axis: it is left in peace unless a controller came or went lately
        // (mouse lighting and the like come and go all the time).
        // shortcut: a controller HidHide stops hiding while another one is read is found when
        // any controller comes or goes; watch HidHide's state if that is missed.
        let present = arrival::controllers();
        let same = self.last.borrow().0 == present;
        if !same {
            self.changed.set(Some(std::time::Instant::now()));
        }
        let lately = |t: std::time::Instant| t.elapsed() < ARRIVAL_WINDOW;
        if same && !present.is_empty() && !self.changed.get().is_some_and(lately) {
            let last = self.last.borrow();
            let real = |(_, (_, inst)): &Attached| inst.guidProduct.data1 & 0xFFFF != 0x1234;
            if last.1.iter().any(real) {
                return last.1.clone();
            }
        }
        let mut serials = self.serials.borrow_mut();
        let found: Vec<_> = self
            .di
            .enumerate()
            .into_iter()
            .map(|inst| {
                let g = inst.guidInstance;
                (format_guid(g.data1, g.data2, g.data3, g.data4), inst)
            })
            .collect();
        serials.retain(|system, _| found.iter().any(|(id, _)| id == system));
        let keyed: Vec<_> = found
            .iter()
            .map(|(system, inst)| {
                let ask = || {
                    let (vendor_id, product_id, serial) = self.di.serial(inst)?;
                    // vJoy's devices keep the system's ids: games are given those.
                    (vendor_id != 0x1234)
                        .then(|| crate::identity::key(vendor_id, product_id, &serial))?
                };
                let key = serials.entry(system.clone()).or_insert_with(ask);
                (system.clone(), key.clone())
            })
            .collect();
        let attached: Vec<Attached> = crate::identity::resolve(&keyed)
            .into_iter()
            .zip(found)
            .map(|(id, (_, inst))| (id.clone(), (id, inst)))
            .collect();
        *self.last.borrow_mut() = (present, attached.clone());
        attached
    }

    fn open(
        &self,
        (id, inst): &Self::Found,
        events: bool,
        _: &[crate::HidRule],
    ) -> Option<Controller> {
        let mut di = self.di.open(id, inst, events).ok()?;
        // Our own virtual gamepad has a real one's ids.
        let own = gob_vigem::own_serial(&di.state.info.hid_path);
        di.state.info.own = own.is_some();
        let pad = self
            .xinput
            .as_ref()
            .filter(|_| xinput::is_xinput_path(&di.state.info.hid_path))
            .map(|x| xinput::Pad::new(x.clone() as _, self.slots.clone(), &di.state.info, own));
        Some(Controller { di, pad })
    }

    fn wait(&self, devices: &[Controller], events: bool, poll: Duration, wake: Option<Duration>) {
        // A doubtful press of a throttle that nothing confirmed yet.
        let now = std::time::Instant::now();
        let due = devices.iter().filter_map(|d| d.di.due());
        let due = due.map(|at| at.saturating_duration_since(now)).min();
        let wake = match (wake, due) {
            (Some(w), Some(d)) => Some(w.min(d)),
            (w, d) => w.or(d),
        };
        let at_most = |d: Duration| wake.map_or(d, |w| w.min(d));
        if !events {
            std::thread::sleep(at_most(poll));
            return;
        }
        if devices.is_empty() {
            std::thread::sleep(at_most(EVENT_TIMEOUT));
            return;
        }
        let mut handles = self.handles.borrow_mut();
        handles.clear();
        handles.extend(
            devices
                .iter()
                .filter(|d| super::Device::signals(*d))
                .filter_map(|d| d.di.event())
                .take(MAX_WAIT - 1),
        );
        if handles.is_empty() {
            std::thread::sleep(at_most(poll));
            return;
        }
        let mut timeout = EVENT_TIMEOUT.as_millis() as u32;
        // Some devices refused a change signal: wake for the signals and, every `poll`, for
        // those devices; and when a debounced input is due. The timer is precise; a wait
        // timeout is not (~15 ms steps).
        let paced = (handles.len() < devices.len()).then_some(poll);
        let due = match (paced, wake) {
            (Some(p), Some(w)) => Some(p.min(w)),
            (p, w) => p.or(w),
        };
        if let Some(due) = due {
            let due_100ns = -((due.as_nanos() / 100).max(1) as i64);
            // SAFETY: our own timer, relative due time in 100 ns units, no completion routine.
            let armed = self.timer.filter(|&t| {
                unsafe { SetWaitableTimer(t, &due_100ns, 0, None, None, false) }.is_ok()
            });
            match armed {
                Some(timer) => handles.push(timer),
                None => timeout = (due.as_millis() as u32).max(1),
            }
        }
        // SAFETY: the handles belong to `devices` (open during the wait) and to `self`.
        unsafe {
            WaitForMultipleObjects(&handles, false, timeout);
        }
    }
}

/// A controller: its DirectInput device, and for an Xbox controller its XInput side, which
/// then gives the state.
pub(crate) struct Controller {
    di: dinput::Device,
    pad: Option<xinput::Pad>,
}

impl super::Device for Controller {
    fn state(&self) -> &DeviceState {
        self.pad.as_ref().map_or(&self.di.state, |p| &p.state)
    }

    fn previous(&self) -> &DeviceState {
        self.pad.as_ref().map_or(&self.di.previous, |p| &p.previous)
    }

    fn set_calibrations(&mut self, calibrations: &Calibrations) {
        self.di.use_calibrations(calibrations);
        if let Some(pad) = &mut self.pad {
            pad.set_calibrations(calibrations);
        }
    }

    /// An Xbox controller read through XInput is polled.
    fn signals(&self) -> bool {
        self.di.event().is_some() && self.pad.as_ref().is_none_or(|p| p.slot().is_none())
    }

    fn read(&mut self, emit: &mut dyn FnMut(Buffered)) -> bool {
        let di = &mut self.di;
        match &mut self.pad {
            // DirectInput's state only while the XInput slot is not found yet.
            Some(pad) => pad.read(|| di.poll().then(|| di.state.clone())),
            None if di.event().is_some() || di.repaired() => di.read_buffered(emit),
            None => di.poll(),
        }
    }
}

/// Windows game controller numbers (WinMM ids, as joy.cpl and many games use them) of the
/// connected controllers with this vendor and product id.
pub(crate) fn joystick_ids(vendor_id: u16, product_id: u16) -> Vec<u32> {
    use windows::Win32::Media::Multimedia::{
        JOY_RETURNBUTTONS, JOYCAPSW, JOYINFOEX, joyGetDevCapsW, joyGetNumDevs, joyGetPosEx,
    };
    let mut ids = Vec::new();
    // SAFETY: plain WinMM queries into locally owned structs of the right size.
    unsafe {
        for id in 0..joyGetNumDevs() {
            let mut caps = JOYCAPSW::default();
            if joyGetDevCapsW(
                id as usize,
                &mut caps,
                std::mem::size_of::<JOYCAPSW>() as u32,
            ) != 0
            {
                continue;
            }
            let mut info = JOYINFOEX {
                dwSize: std::mem::size_of::<JOYINFOEX>() as u32,
                dwFlags: JOY_RETURNBUTTONS as u32,
                ..Default::default()
            };
            let connected = joyGetPosEx(id, &mut info) == 0;
            if connected && caps.wMid == vendor_id && caps.wPid == product_id {
                ids.push(id);
            }
        }
    }
    ids
}

/// DirectInput POV value -> direction; centered is reported as 0xFFFF in the low word.
fn pov_direction(raw: u32) -> Option<u16> {
    (raw & 0xFFFF != 0xFFFF).then_some((raw % 36000) as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pov_conversion() {
        assert_eq!(pov_direction(0xFFFF_FFFF), None);
        assert_eq!(pov_direction(9000), Some(9000));
    }
}
