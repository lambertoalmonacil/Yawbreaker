//! The X-56 throttle read from its raw HID node (`/dev/hidrawN`), repaired (`crate::x56`): evdev
//! does not show the bytes the repair needs. Until the first report evdev gives the state, as the
//! throttle reports only changes.

use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, RawFd};
use std::path::Path;
use std::time::Instant;

use crate::DeviceInfo;
use crate::x56::{self, Repair, Report, SIZE};

/// Which report byte each axis from `ABS_Z` on is: Z, Rx, Ry, Rz, slider (`ABS_THROTTLE`) and
/// dial (`ABS_RUDDER`), the codes the kernel gives their HID usages.
const AXIS_BYTES: [usize; 6] = [7, 8, 10, 9, 11, 12];

/// The slot of an axis that [`super::axis_slots`] puts in `slot`: DirectInput gives this throttle's
/// two wheels (RTY3 and RTY4) the other way round, and pictures and profiles go by its slots.
pub fn slot(vendor_id: u16, product_id: u16, slot: usize) -> usize {
    match slot {
        6 | 7 if (vendor_id, product_id) == (x56::VENDOR, x56::PRODUCT) => 13 - slot,
        _ => slot,
    }
}

/// A throttle the repair knows.
pub fn is_throttle(info: &DeviceInfo) -> bool {
    (info.vendor_id, info.product_id) == (x56::VENDOR, x56::PRODUCT)
        && info.buttons == x56::BUTTON_COUNT
        && info.axes.len() == 2 + AXIS_BYTES.len()
}

/// A report's axes as evdev counts them, by event code.
pub fn axes(r: &Report) -> [i32; 2 + AXIS_BYTES.len()] {
    let mut values = [x56::left(r), x56::right(r), 0, 0, 0, 0, 0, 0];
    for (value, byte) in values[2..].iter_mut().zip(AXIS_BYTES) {
        *value = r[byte].into();
    }
    values
}

pub struct Throttle {
    file: File,
    repair: Option<Repair>,
}

impl Throttle {
    pub fn open(hidraw: &Path) -> io::Result<Self> {
        super::open_node(hidraw).map(Self::new)
    }

    /// `file`: open for non-blocking reads.
    pub fn new(file: File) -> Self {
        Self { file, repair: None }
    }

    pub fn fd(&self) -> RawFd {
        self.file.as_raw_fd()
    }

    /// A report came: its values hold, not evdev's.
    pub fn started(&self) -> bool {
        self.repair.is_some()
    }

    /// When it has to be read again even without a report.
    pub fn due(&self) -> Option<Instant> {
        self.repair.as_ref()?.due()
    }

    /// Calls `each` with every new report, repaired. `InvalidData`: not the reports the repair
    /// knows; other errors: the device is gone.
    pub fn read(&mut self, now: Instant, each: &mut dyn FnMut(&Report)) -> io::Result<()> {
        // One byte more than a report, to notice longer ones.
        let mut buf = [0u8; SIZE + 1];
        loop {
            // SAFETY: `buf` is valid for `buf.len()` bytes.
            let n = unsafe { libc::read(self.fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n < 0 {
                let err = io::Error::last_os_error();
                match err.kind() {
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted => break,
                    _ => return Err(err),
                }
            }
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            let report: Report = buf[..n as usize]
                .try_into()
                .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
            let repair = match &mut self.repair {
                Some(repair) => {
                    repair.report(report, now);
                    repair
                }
                None => self.repair.insert(Repair::new(report, now)),
            };
            each(repair.good());
        }
        if let Some(repair) = &mut self.repair
            && repair.confirm(now)
        {
            each(repair.good());
        }
        Ok(())
    }
}
