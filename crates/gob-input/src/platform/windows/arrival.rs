//! Device arrival and removal from Windows (`CM_Register_Notification` on the HID interface
//! class), so the scanner looks for controllers when one comes or goes instead of enumerating
//! DirectInput every couple of seconds (tens of milliseconds of CPU each time).

use std::ffi::c_void;
use std::time::Duration;

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_DevNode_PropertyW,
    CM_Get_Device_Interface_List_SizeW, CM_Get_Device_Interface_ListW,
    CM_Get_Device_Interface_PropertyW, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW,
    CM_NOTIFY_ACTION, CM_NOTIFY_EVENT_DATA, CM_NOTIFY_FILTER, CM_NOTIFY_FILTER_0,
    CM_NOTIFY_FILTER_0_0, CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE, CM_Register_Notification,
    CM_Unregister_Notification, CR_SUCCESS, HCMNOTIFICATION,
};
use windows::Win32::Devices::HumanInterfaceDevice::HidD_GetHidGuid;
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_HardwareIds, DEVPKEY_Device_InstanceId, DEVPROPTYPE,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
use windows::core::{HSTRING, PCWSTR};

/// The HID devices present now that may be game controllers (paths), from what Windows itself
/// keeps: no device is opened or asked anything. Empty when it cannot be read.
pub(super) fn controllers() -> Vec<String> {
    let present = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
    let mut len = 0;
    // SAFETY: plain queries; the list is written to a buffer of the size given with it.
    let list = unsafe {
        let hid = HidD_GetHidGuid();
        if CM_Get_Device_Interface_List_SizeW(&mut len, &hid, PCWSTR::null(), present) != CR_SUCCESS
        {
            return Vec::new();
        }
        let mut list = vec![0; len as usize];
        if CM_Get_Device_Interface_ListW(&hid, PCWSTR::null(), &mut list, present) != CR_SUCCESS {
            return Vec::new();
        }
        list
    };
    list.split(|&c| c == 0)
        .filter(|path| !path.is_empty())
        .map(String::from_utf16_lossy)
        .filter(|path| hardware_ids(path).is_none_or(|ids| may_be_controller(&ids)))
        .collect()
}

/// Whether a HID device with these hardware ids may be a game controller: keyboards, mice, media
/// keys, lighting and makers' own interfaces are not; anything unknown may be.
fn may_be_controller(ids: &str) -> bool {
    let ids = ids.to_ascii_uppercase();
    let others = [
        "HID_DEVICE_SYSTEM_KEYBOARD",
        "HID_DEVICE_SYSTEM_MOUSE",
        "HID_DEVICE_SYSTEM_CONSUMER",
        "HID_DEVICE_UP:0059",
        "HID_DEVICE_UP:FF",
    ];
    !others.iter().any(|o| ids.contains(o))
}

/// The hardware ids of the device behind an interface path, one after the other.
fn hardware_ids(path: &str) -> Option<String> {
    let mut id = [0u16; 512];
    let mut ids = [0u16; 2048];
    let mut kind = DEVPROPTYPE::default();
    let mut node = 0;
    // SAFETY: plain queries into locals; each size is given in bytes, and the strings Windows
    // writes end with a zero.
    unsafe {
        let mut size = size_of_val(&id) as u32;
        let result = CM_Get_Device_Interface_PropertyW(
            &HSTRING::from(path),
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            Some(id.as_mut_ptr().cast()),
            &mut size,
            0,
        );
        if result != CR_SUCCESS
            || CM_Locate_DevNodeW(&mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL)
                != CR_SUCCESS
        {
            return None;
        }
        let mut size = size_of_val(&ids) as u32;
        let result = CM_Get_DevNode_PropertyW(
            node,
            &DEVPKEY_Device_HardwareIds,
            &mut kind,
            Some(ids.as_mut_ptr().cast()),
            &mut size,
            0,
        );
        (result == CR_SUCCESS).then(|| String::from_utf16_lossy(&ids[..size as usize / 2]))
    }
}

/// An auto-reset event Windows sets whenever a HID device interface arrives or goes.
pub(super) struct Arrivals {
    event: HANDLE,
    notify: HCMNOTIFICATION,
}

/// Called by Windows on one of its threads; `context` is the event handle.
unsafe extern "system" fn arrived(
    _notify: HCMNOTIFICATION,
    context: *const c_void,
    _action: CM_NOTIFY_ACTION,
    _data: *const CM_NOTIFY_EVENT_DATA,
    _size: u32,
) -> u32 {
    // SAFETY: `context` is the event handle registered with this callback; it stays open until
    // the registration is undone (Drop unregisters first, which waits for running callbacks).
    let _ = unsafe { SetEvent(HANDLE(context as *mut c_void)) };
    0
}

impl Arrivals {
    /// `None` when Windows does not give notifications (the scanner then polls).
    pub(super) fn new() -> Option<Self> {
        // SAFETY: an unnamed auto-reset event, not signaled; closed in Drop.
        let event = unsafe { CreateEventW(None, false, false, None) }.ok()?;
        // SAFETY: plain query of a constant GUID.
        let hid = unsafe { HidD_GetHidGuid() };
        let filter = CM_NOTIFY_FILTER {
            cbSize: size_of::<CM_NOTIFY_FILTER>() as u32,
            FilterType: CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE,
            u: CM_NOTIFY_FILTER_0 {
                DeviceInterface: CM_NOTIFY_FILTER_0_0 { ClassGuid: hid },
            },
            ..Default::default()
        };
        let mut notify = HCMNOTIFICATION::default();
        // SAFETY: `filter` and `notify` outlive the call; the callback gets the event handle,
        // which lives as long as the registration (see Drop).
        let result = unsafe {
            CM_Register_Notification(
                &filter,
                Some(event.0 as *const c_void),
                Some(arrived),
                &mut notify,
            )
        };
        if result != CR_SUCCESS {
            log::debug!("device notifications unavailable ({result:?}): scanning periodically");
            // SAFETY: the event was created above and is not used elsewhere.
            let _ = unsafe { CloseHandle(event) };
            return None;
        }
        Some(Self { event, notify })
    }

    /// Waits until a device came or went, `at_most` long; true when one did.
    pub(super) fn wait(&self, at_most: Duration) -> bool {
        let ms = u32::try_from(at_most.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: the event is open for the life of `self`.
        unsafe { WaitForSingleObject(self.event, ms) == WAIT_OBJECT_0 }
    }
}

impl Drop for Arrivals {
    fn drop(&mut self) {
        // SAFETY: unregistering waits for callbacks in progress, so the event is closed only
        // after the last one used it.
        unsafe {
            let _ = CM_Unregister_Notification(self.notify);
            let _ = CloseHandle(self.event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_may_be_a_controller_counts() {
        assert!(may_be_controller(
            "HID_DEVICE_SYSTEM_GAME HID_DEVICE_UP:0001_U:0004"
        ));
        assert!(may_be_controller("HID_DEVICE_UP:0002_U:0001"), "simulation");
        assert!(!may_be_controller("HID_DEVICE_UP:0059_U:0001"), "lighting");
        assert!(!may_be_controller(
            "HID_DEVICE_SYSTEM_MOUSE HID_DEVICE_UP:0001_U:0002"
        ));
        assert!(!may_be_controller("HID_DEVICE_UP:FF43_U:0202"));
    }

    #[test]
    #[ignore = "lists this PC's devices"]
    fn list_controllers() {
        for path in controllers() {
            println!("{path} {:?}", hardware_ids(&path));
        }
    }
}
