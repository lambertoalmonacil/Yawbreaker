//! Controllers told by their USB serial number: Windows may give a stick a new DirectInput
//! instance GUID when it moves to another USB port, and profiles and calibrations are kept by that
//! id. A controller with a serial number therefore keeps the id it was first seen with.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Mutex;

/// Device id by [`key`].
static KNOWN: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// The ids kept from earlier runs; call it before the input service starts.
pub fn set_known(ids: BTreeMap<String, String>) {
    *KNOWN.lock().unwrap_or_else(|e| e.into_inner()) = ids;
}

/// Every controller with a serial number seen so far, to keep for the next run.
pub fn known() -> BTreeMap<String, String> {
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// What a controller is known by; `None` when its serial number tells nothing.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn key(vendor_id: u16, product_id: u16, serial: &str) -> Option<String> {
    let serial = serial.trim();
    let tells = serial.chars().any(|c| c.is_alphanumeric() && c != '0');
    tells.then(|| format!("{vendor_id:04x}:{product_id:04x}:{serial}"))
}

/// The ids to use for the attached controllers, given as (system id, key), in the same order.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn resolve(attached: &[(String, Option<String>)]) -> Vec<String> {
    resolve_in(
        &mut KNOWN.lock().unwrap_or_else(|e| e.into_inner()),
        attached,
    )
}

fn resolve_in(
    known: &mut BTreeMap<String, String>,
    attached: &[(String, Option<String>)],
) -> Vec<String> {
    attached
        .iter()
        .map(|(system, serial_key)| {
            // Some makers give every unit the same number: two such controllers at once can only
            // be told by the system's ids.
            let alone = attached.iter().filter(|(_, k)| k == serial_key).count() == 1;
            let key = serial_key.as_ref().filter(|_| alone);
            if let Some(id) = key.and_then(|k| known.get(k)) {
                return id.clone();
            }
            // The system may give a controller an id that another one is known by.
            let taken = known
                .iter()
                .any(|(k, id)| id == system && Some(k) != serial_key.as_ref());
            let id = if taken {
                derived(system, serial_key)
            } else {
                system.clone()
            };
            if let Some(key) = key {
                known.insert(key.clone(), id.clone());
            }
            id
        })
        .collect()
}

/// An id of its own in the GUID format, for a controller whose system id is taken.
fn derived(system: &str, key: &Option<String>) -> String {
    let mut hasher = DefaultHasher::new();
    (system, key).hash(&mut hasher);
    let h = hasher.finish().to_be_bytes();
    crate::platform::format_guid(0x5941_5742, 0x5245, 0x414B, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stick(system: &str, serial: &str) -> (String, Option<String>) {
        (system.into(), key(0x0738, 0x2221, serial))
    }

    #[test]
    fn a_moved_stick_keeps_its_id() {
        let mut known = BTreeMap::new();
        assert_eq!(resolve_in(&mut known, &[stick("g1", "S1")]), ["g1"]);
        assert_eq!(resolve_in(&mut known, &[stick("g2", "S1")]), ["g1"]);
        // Its old system id goes to another stick: the ids stay apart.
        let ids = resolve_in(&mut known, &[stick("g2", "S1"), stick("g1", "S2")]);
        assert_eq!(ids[0], "g1");
        assert_ne!(ids[1], "g1");
        assert_eq!(ids[1].len(), 36);
        assert_eq!(
            resolve_in(&mut known, &[stick("g9", "S2")]),
            [ids[1].clone()]
        );
    }

    #[test]
    fn sticks_with_the_same_number_use_the_system_ids() {
        let mut known = BTreeMap::new();
        resolve_in(&mut known, &[stick("g1", "S1")]);
        let both = [stick("g2", "S1"), stick("g1", "S1")];
        assert_eq!(resolve_in(&mut known, &both), ["g2", "g1"]);
        let none = [stick("g5", ""), stick("g6", "0000")];
        assert_eq!(resolve_in(&mut known, &none), ["g5", "g6"]);
        assert_eq!(known.len(), 1);
    }
}
