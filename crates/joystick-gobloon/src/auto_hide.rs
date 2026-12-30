//! Hides the running profile's controllers from other programs, and shows them again when it
//! stops (Settings > General). What it hid is kept in `auto-hidden.gob`, so controllers left
//! hidden by a crash are shown at the next start.

use std::path::{Path, PathBuf};

use gob_core::Profile;
use gob_hide::{Backend, Device, Error};
use gob_input::DeviceInfo;

/// The line that says hiding as a whole was off before.
const WAS_OFF: &str = "was-off";

/// The connected controllers `profile` reads, never virtual ones.
pub fn used(
    profile: &Profile,
    aliases: &std::collections::HashMap<String, String>,
    devices: &[gob_input::DeviceState],
) -> Vec<DeviceInfo> {
    let reads = |guid: &str| {
        profile.inputs.iter().any(|b| {
            let id = &b.device_id;
            let id = aliases.get(&id.to_ascii_lowercase()).unwrap_or(id);
            id.eq_ignore_ascii_case(guid)
        })
    };
    devices
        .iter()
        .map(|d| &d.info)
        .filter(|i| !i.is_own() && reads(&i.guid))
        .cloned()
        .collect()
}

/// Where the list of hidden devices is kept.
pub fn file() -> Option<PathBuf> {
    crate::settings::data_dir().map(|dir| dir.join("auto-hidden.gob"))
}

/// Hides `wanted` too (a profile runs): ones hidden before stay so, also while unplugged for a
/// moment. `None` (it stopped): shows all that was hidden here.
pub fn apply(hh: &dyn Backend, file: &Path, wanted: Option<&[DeviceInfo]>) -> Result<(), String> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    if wanted.map_or(text.is_empty(), <[_]>::is_empty) {
        return Ok(());
    }
    let mut noted: Vec<&str> = text.lines().collect();
    let error = |e: Error| e.to_string();
    let devices = hh.devices(false).map_err(error)?;
    let Some(wanted) = wanted else {
        for d in &devices {
            if d.key.iter().any(|k| noted.contains(&k.as_str())) {
                hh.set_hidden(d, false).map_err(error)?;
            }
        }
        if noted.contains(&WAS_OFF) {
            hh.set_enabled(false).map_err(error)?;
        }
        return std::fs::remove_file(file).map_err(|e| format!("{}: {e}", file.display()));
    };
    let hide: Vec<&Device> = wanted
        .iter()
        .filter_map(|i| {
            gob_hide::find_device(&devices, (i.vendor_id, i.product_id), &i.name)
                .map(|n| &devices[n])
        })
        .collect();
    // This program first: it must go on reading them.
    see_hidden(hh).map_err(error)?;
    let on = hh.enabled().map_err(error)?;
    // Noted before hiding, so a crash in between leaves nothing hidden for good.
    let new = hide.iter().flat_map(|d| d.key.iter().map(String::as_str));
    for line in new.chain((!on).then_some(WAS_OFF)) {
        if !noted.contains(&line) {
            noted.push(line);
        }
    }
    gob_core::file::write_whole(file, noted.join("\n").as_bytes())
        .map_err(|e| format!("{}: {e}", file.display()))?;
    for d in hide.iter().filter(|d| !d.hidden) {
        hh.set_hidden(d, true).map_err(error)?;
    }
    if !on {
        hh.set_enabled(true).map_err(error)?;
    }
    Ok(())
}

/// Puts this program among those that see hidden devices, where there is such a list.
pub fn see_hidden(hh: &dyn Backend) -> Result<(), Error> {
    if !hh.capabilities().app_list {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| Error::Failed(e.to_string()))?;
    if hh.apps_inverted()? {
        // Inverted, the list names the programs that do not see them.
        return hh.set_app(&exe, false);
    }
    hh.ensure_app(&exe).map(drop)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// Hiding kept in memory: never the user's real one.
    struct Fake {
        on: Mutex<bool>,
        hidden: Mutex<Vec<String>>,
        apps: Mutex<Vec<PathBuf>>,
    }

    impl Backend for Fake {
        fn capabilities(&self) -> gob_hide::Capabilities {
            gob_hide::Capabilities {
                name: "",
                app_list: true,
                hides_everywhere: true,
            }
        }
        fn version(&self) -> String {
            String::new()
        }
        fn enabled(&self) -> Result<bool, Error> {
            Ok(*self.on.lock().unwrap())
        }
        fn set_enabled(&self, on: bool) -> Result<(), Error> {
            *self.on.lock().unwrap() = on;
            Ok(())
        }
        fn devices(&self, _: bool) -> Result<Vec<Device>, Error> {
            let hidden = self.hidden.lock().unwrap();
            Ok([("stick", 1), ("throttle", 2), ("pad", 3)]
                .map(|(name, product)| Device {
                    name: name.into(),
                    present: true,
                    hidden: hidden.iter().any(|h| h == name),
                    exposed: false,
                    parts: vec![gob_hide::Part {
                        present: true,
                        vid_pid: Some((7, product)),
                        product: name.into(),
                    }],
                    detail: String::new(),
                    key: vec![name.into()],
                })
                .into())
        }
        fn set_hidden(&self, d: &Device, hide: bool) -> Result<(), Error> {
            let mut hidden = self.hidden.lock().unwrap();
            hidden.retain(|h| *h != d.name);
            if hide {
                hidden.push(d.name.clone());
            }
            Ok(())
        }
        fn apps(&self) -> Result<Vec<PathBuf>, Error> {
            Ok(self.apps.lock().unwrap().clone())
        }
        fn set_app(&self, exe: &Path, _: bool) -> Result<(), Error> {
            self.apps.lock().unwrap().push(exe.into());
            Ok(())
        }
        fn apps_inverted(&self) -> Result<bool, Error> {
            Ok(false)
        }
        fn set_apps_inverted(&self, _: bool) -> Result<(), Error> {
            Ok(())
        }
    }

    fn info(product_id: u16) -> DeviceInfo {
        DeviceInfo {
            guid: format!("guid-{product_id}"),
            vendor_id: 7,
            product_id,
            ..Default::default()
        }
    }

    #[test]
    fn hides_while_running_and_puts_everything_back() {
        let file = std::env::temp_dir().join(format!("auto-hidden-{}.gob", std::process::id()));
        let _ = std::fs::remove_file(&file);
        // The pad was hidden by the user, with hiding as a whole off.
        let hh = Fake {
            on: Mutex::new(false),
            hidden: Mutex::new(vec!["pad".into()]),
            apps: Mutex::default(),
        };
        let hidden = || hh.hidden.lock().unwrap().clone();
        apply(&hh, &file, None).unwrap();
        assert!(!file.exists() && hh.apps.lock().unwrap().is_empty());

        apply(&hh, &file, Some(&[info(1), info(2)])).unwrap();
        assert_eq!(hidden(), ["pad", "stick", "throttle"]);
        assert!(*hh.on.lock().unwrap());
        assert_eq!(hh.apps.lock().unwrap().len(), 1, "it sees them itself");

        // Gone for a moment, or another profile without the throttle: nothing shows in a game.
        apply(&hh, &file, Some(&[])).unwrap();
        apply(&hh, &file, Some(&[info(1)])).unwrap();
        assert_eq!(hidden(), ["pad", "stick", "throttle"]);
        // A stop, or the next start after a crash.
        apply(&hh, &file, None).unwrap();
        assert_eq!(hidden(), ["pad"], "the user's own stays hidden");
        assert!(!*hh.on.lock().unwrap(), "off again, as before");
        assert!(!file.exists());
    }

    #[test]
    fn only_physical_controllers_the_profile_reads() {
        let mut p = Profile::default();
        p.bind("OLD-GUID", "button", "1", "Default");
        p.bind("vjoy", "button", "1", "Default");
        let mut vjoy = info(9);
        vjoy.guid = "vjoy".into();
        vjoy.own = true;
        let devices = [info(1), info(2), vjoy].map(gob_input::DeviceState::new);
        let aliases = [("old-guid".to_string(), "guid-1".to_string())].into();
        let guids: Vec<String> = used(&p, &aliases, &devices)
            .into_iter()
            .map(|i| i.guid)
            .collect();
        assert_eq!(guids, ["guid-1"]);
    }
}
