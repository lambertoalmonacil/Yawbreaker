//! Ace Combat 8 keeps its controls in FlightStick.ini, a section per controller. One without a
//! throttle has a `None` entry there, which players report holds everybody's throttle at 50 %; an
//! empty list does not, and the game leaves it alone. Only those lines change.

use std::path::{Path, PathBuf};

const FILE: &str = "BANDAI NAMCO Entertainment/ACE COMBAT 8/Saved/Config/Windows/FlightStick.ini";
const GAME: &str = "AceCombat8";
const KEY: &str = "DeviceInputItemMap_Throttle=";
const EMPTY: &str = r#"DeviceInputItemMap_Throttle="{\"inputSettings\":[]}""#;

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub enum State {
    /// Nothing to do, or not this game.
    #[default]
    Fine,
    /// Names of the controllers whose entry may hold the throttle.
    Stuck(Vec<String>),
    /// Their entries were emptied here; the copy has the old ones.
    Repaired(Vec<String>),
}

pub fn file() -> Option<PathBuf> {
    Some(crate::platform::local_app_data_dir()?.join(FILE))
}

pub fn is_game(exe: &Path) -> bool {
    (exe.file_stem()).is_some_and(|n| n.to_string_lossy().starts_with(GAME))
}

/// The game reads the file at its start, and may write it.
pub fn game_runs() -> bool {
    (crate::platform::running_programs().iter()).any(|p| is_game(&p.path))
}

fn copy_of(file: &Path) -> PathBuf {
    file.with_file_name("FlightStick.ini.yawbreaker.bak")
}

// shortcut: text in UTF-16 (the game's, once a controller's name needs it) is an error; decode it
// when somebody meets one.
pub fn read(file: &Path) -> std::io::Result<State> {
    if !file.exists() {
        return Ok(State::Fine);
    }
    let text = std::fs::read_to_string(file)?;
    let (_, stuck) = emptied(&text);
    if !stuck.is_empty() {
        return Ok(State::Stuck(stuck));
    }
    let Ok(copy) = std::fs::read_to_string(copy_of(file)) else {
        return Ok(State::Fine);
    };
    let (_, back) = restored(&text, &copy);
    Ok(if back.is_empty() {
        State::Fine
    } else {
        State::Repaired(back)
    })
}

/// Empties the entries, the file as it was kept beside it.
pub fn repair(file: &Path) -> std::io::Result<()> {
    let text = std::fs::read_to_string(file)?;
    let (new, stuck) = emptied(&text);
    if stuck.is_empty() {
        return Ok(());
    }
    gob_core::file::write_whole(&copy_of(file), text.as_bytes())?;
    gob_core::file::write_whole(file, new.as_bytes())
}

/// Puts the emptied entries back; what else changed since stays.
pub fn undo(file: &Path) -> std::io::Result<()> {
    let text = std::fs::read_to_string(file)?;
    let copy = std::fs::read_to_string(copy_of(file))?;
    gob_core::file::write_whole(file, restored(&text, &copy).0.as_bytes())
}

/// The throttle lines with the section each stands in.
fn throttles(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut section = "";
    text.lines().filter_map(move |line| {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
        }
        line.starts_with(KEY).then_some((section, line))
    })
}

/// Only `None` in it: no axis and no button.
fn holds(line: &str) -> bool {
    let mut kinds = line.split(r#"\"inputType\":\""#).skip(1).peekable();
    kinds.peek().is_some() && kinds.all(|k| k.starts_with("None\\"))
}

/// `text` with the throttle line of each section that `change` gives one for, and those sections.
fn changed(text: &str, change: impl Fn(&str, &str) -> Option<String>) -> (String, Vec<String>) {
    let (mut out, mut names, mut section) = (String::new(), Vec::new(), "");
    for whole in text.split_inclusive('\n') {
        let line = whole.trim_end_matches(['\r', '\n']);
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
        }
        match line
            .starts_with(KEY)
            .then(|| change(section, line))
            .flatten()
        {
            Some(new) => {
                names.push(section.to_string());
                out.push_str(&new);
                out.push_str(&whole[line.len()..]);
            }
            None => out.push_str(whole),
        }
    }
    (out, names)
}

fn emptied(text: &str) -> (String, Vec<String>) {
    // Without a throttle on any controller there is none to hold.
    let used = throttles(text).any(|(_, l)| l != EMPTY && !holds(l));
    changed(text, |_, line| (used && holds(line)).then(|| EMPTY.into()))
}

fn restored(text: &str, copy: &str) -> (String, Vec<String>) {
    changed(text, |section, line| {
        let old = throttles(copy).find(|(s, l)| *s == section && holds(l));
        old.filter(|_| line == EMPTY).map(|(_, l)| l.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: &str) -> String {
        format!(
            r#"{KEY}"{{\"inputSettings\":[{{\"inputType\":\"{kind}\",\"buttonIndex\":0,\"axisInputOption\":\"Standard\"}}]}}""#
        )
    }

    fn ini(stick: &str, throttle: &str, gun: u8) -> String {
        format!(
            "[vJoy Device]\r\nDeviceID=0xbead1234\r\n{stick}\r\n\r\n[Throttle]\r\nDeviceInputItemMap_Gun={gun}\r\n{throttle}\r\n"
        )
    }

    #[test]
    fn empties_only_what_holds_the_throttle_and_puts_it_back() {
        let dir = std::env::temp_dir().join(format!("gob-throttle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("FlightStick.ini");
        let write = |text: &str| std::fs::write(&file, text).unwrap();
        let text = || std::fs::read_to_string(&file).unwrap();
        let (none, axis) = (entry("None"), entry("X"));
        let names = || vec!["vJoy Device".to_string()];

        assert_eq!(read(&file).unwrap(), State::Fine, "no file");
        // No throttle anywhere: not this fault.
        write(&ini(&none, &none, 1));
        assert_eq!(read(&file).unwrap(), State::Fine);

        write(&ini(&none, &axis, 1));
        assert_eq!(read(&file).unwrap(), State::Stuck(names()));
        repair(&file).unwrap();
        assert_eq!(text(), ini(EMPTY, &axis, 1));
        assert_eq!(read(&file).unwrap(), State::Repaired(names()));

        // The game's own changes since stay.
        write(&ini(EMPTY, &axis, 2));
        undo(&file).unwrap();
        assert_eq!(text(), ini(&none, &axis, 2));

        // Given a throttle in the game since: nothing to put back.
        repair(&file).unwrap();
        write(&ini(&axis, &axis, 2));
        assert_eq!(read(&file).unwrap(), State::Fine);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
