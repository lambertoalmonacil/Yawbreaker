//! The X-56 throttle read from its raw HID reports, repaired (`crate::x56`): DirectInput does not
//! show the bytes the repair needs. Values come out as DirectInput gives them, so calibrations
//! stay right. Windows gives every program that opens the device its own copy of the reports.

use std::time::Instant;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, GENERIC_READ, HANDLE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::CreateEventW;
use windows::core::HSTRING;

use crate::x56::{self, Repair, Report, SIZE};
use crate::{AXIS_SLOTS, DeviceInfo};

/// Windows puts the report's number (0: the device has only one report) before it.
const READ: usize = SIZE + 1;
/// Which report byte each axis slot from 3 on is.
const AXIS_BYTES: [usize; 6] = [7, 8, 10, 9, 12, 11];

/// An axis as the device counts, from DirectInput: lowest, center, highest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Scale {
    pub min: i32,
    pub center: i32,
    pub max: i32,
}

impl Scale {
    /// `v` in -32768..=32767 the way DirectInput does it: each side of the center on its own.
    fn apply(self, v: i32) -> i32 {
        let v = v.clamp(self.min, self.max);
        if v <= self.center {
            -32768 + (v - self.min) * 32768 / (self.center - self.min).max(1)
        } else {
            1 + (v - self.center - 1) * 32766 / (self.max - self.center - 1).max(1)
        }
    }
}

/// The throttle's device handle, its overlapped read and the repair.
pub(super) struct Throttle {
    file: HANDLE,
    event: HANDLE,
    /// Windows writes to both while a read is under way: their addresses must not change.
    overlapped: Box<OVERLAPPED>,
    buffer: Box<[u8; READ]>,
    reading: bool,
    repair: Option<Repair>,
    scales: [Scale; AXIS_SLOTS],
}

impl Throttle {
    /// `None` for any other controller, or when the throttle cannot be read this way.
    pub fn open(info: &DeviceInfo, scales: [Option<Scale>; AXIS_SLOTS]) -> Option<Self> {
        if (info.vendor_id, info.product_id) != (x56::VENDOR, x56::PRODUCT) {
            return None;
        }
        let mut known = [Scale {
            min: 0,
            center: 0,
            max: 0,
        }; AXIS_SLOTS];
        for (known, scale) in known.iter_mut().zip(scales) {
            *known = scale?;
        }
        // SAFETY: the path outlives the call; both handles are closed in Drop or right here.
        let opened = unsafe {
            CreateFileW(
                &HSTRING::from(info.hid_path.as_str()),
                GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            )
            .and_then(|file| match CreateEventW(None, true, false, None) {
                Ok(event) => Ok((file, event)),
                Err(e) => {
                    let _ = CloseHandle(file);
                    Err(e)
                }
            })
        };
        let (file, event) = opened
            .inspect_err(|e| log::warn!("{}: not repaired, no raw reports: {e}", info.name))
            .ok()?;
        let mut throttle = Self {
            file,
            event,
            overlapped: Box::default(),
            buffer: Box::new([0; READ]),
            reading: false,
            repair: None,
            scales: known,
        };
        throttle.start().then_some(throttle)
    }

    /// Signaled when a report is there.
    pub fn event(&self) -> HANDLE {
        self.event
    }

    pub fn due(&self) -> Option<Instant> {
        self.repair.as_ref()?.due()
    }

    /// Asks for the next report; false when the device is gone.
    fn start(&mut self) -> bool {
        *self.overlapped = OVERLAPPED {
            hEvent: self.event,
            ..Default::default()
        };
        // SAFETY: no read is under way; buffer and OVERLAPPED are boxed and live until the read
        // ended (Drop waits for it).
        let started = unsafe {
            ReadFile(
                self.file,
                Some(&mut self.buffer[..]),
                None,
                Some(&mut *self.overlapped),
            )
        };
        self.reading = started.is_ok() || started == Err(ERROR_IO_PENDING.into());
        self.reading
    }

    /// Calls `each` with every new report, repaired. False when the device cannot be read.
    pub fn read(&mut self, now: Instant, each: &mut dyn FnMut(&Report)) -> bool {
        loop {
            if !self.reading {
                return false;
            }
            let mut count = 0;
            // SAFETY: the read under way uses this OVERLAPPED; the call does not wait.
            let done =
                unsafe { GetOverlappedResult(self.file, &*self.overlapped, &mut count, false) };
            match done {
                Err(e) if e.code() == ERROR_IO_INCOMPLETE.to_hresult() => break,
                Err(_) => {
                    self.reading = false;
                    return false;
                }
                Ok(()) => self.reading = false,
            }
            let report: Option<Report> = match &self.buffer[..] {
                [0, report @ ..] if count as usize == READ => report.try_into().ok(),
                _ => None,
            };
            let Some(report) = report else {
                log::warn!("X-56 throttle: unknown report, read through DirectInput");
                return false;
            };
            match &mut self.repair {
                Some(repair) => repair.report(report, now),
                None => self.repair = Some(Repair::new(report, now)),
            }
            if let Some(repair) = &self.repair {
                each(repair.good());
            }
            if !self.start() {
                return false;
            }
        }
        if let Some(repair) = &mut self.repair
            && repair.confirm(now)
        {
            each(repair.good());
        }
        true
    }

    /// The last report's axes by slot, as DirectInput gives them; `None` before the first.
    pub fn axes(&self) -> Option<[i32; AXIS_SLOTS]> {
        let r = self.repair.as_ref()?.good();
        let mut values = [x56::left(r), x56::right(r), 0, 0, 0, 0, 0, 0];
        for (value, byte) in values[2..].iter_mut().zip(AXIS_BYTES) {
            *value = r[byte].into();
        }
        for (value, scale) in values.iter_mut().zip(self.scales) {
            *value = scale.apply(*value);
        }
        Some(values)
    }
}

impl Drop for Throttle {
    fn drop(&mut self) {
        // SAFETY: the read under way is canceled and waited for before its memory and the handles
        // go; each handle is closed once.
        unsafe {
            if self.reading {
                let _ = CancelIoEx(self.file, Some(&*self.overlapped));
                let mut count = 0;
                let _ = GetOverlappedResult(self.file, &*self.overlapped, &mut count, true);
            }
            let _ = CloseHandle(self.file);
            let _ = CloseHandle(self.event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values DirectInput gave for these bytes of a real throttle.
    #[test]
    fn axes_come_out_as_directinput_gives_them() {
        let lever = Scale {
            min: 0,
            center: 512,
            max: 1023,
        };
        let wheel = Scale {
            min: 0,
            center: 128,
            max: 255,
        };
        assert_eq!(lever.apply(467), -2880);
        for (v, expected) in [
            (0, -32768),
            (127, -256),
            (128, 0),
            (130, 261),
            (172, 11183),
            (255, 32767),
        ] {
            assert_eq!(wheel.apply(v), expected);
        }
        assert_eq!((lever.apply(0), lever.apply(1023)), (-32768, 32767));
    }
}
