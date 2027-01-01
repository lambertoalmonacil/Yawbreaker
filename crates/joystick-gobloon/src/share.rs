//! Sharing a profile as a code to paste, or a file with the same code when it is long.
//!
//! The code is [`PREFIX`] and the base64 of the zlib-packed profile (its name on the first line,
//! then its XML). [`encode`] takes out what is the sender's own: controller ids, the home folder,
//! the game's folder. A code received is not trusted: [`decode`] limits its size and refuses what
//! would hang the program, and [`review`] lists what the profile can do for the user to read
//! before it opens. It opens as a new profile, not running (`share_view`).

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gob_core::{Action, ActionKind, MacroStep, Profile, ScriptLanguage, ScriptSource};
use gob_i18n::I18n;

const PREFIX: &str = "YAWBREAKER1:";
/// A longer code goes as a file: chats and forums cut long messages.
pub const CODE_MAX: usize = 16_000;
/// The largest code or file read, and the largest profile in one.
pub const TEXT_MAX: usize = 4 << 20;
const XML_MAX: u64 = 16 << 20;
/// Actions inside actions: how deep, and how many in one input when written out.
const DEPTH_MAX: usize = 32;
const TREE_MAX: usize = 20_000;
const NAME_MAX: usize = 60;

/// Why a code or a profile was refused: an i18n key and what it is about.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused(pub &'static str, pub String);

fn refused(key: &'static str) -> Refused {
    Refused(key, String::new())
}

/// `profile`, called `name`, as a code. `folder`: where its script files are relative to.
pub fn encode(profile: &Profile, name: &str, folder: Option<&Path>) -> Result<String, Refused> {
    let mut profile = profile.clone();
    if let Some((script, _)) = profile.read_script_files(folder).into_iter().next() {
        return Err(Refused("share-error-script", script));
    }
    for game in &mut profile.game_bindings {
        // A folder, and ids of the sender's devices: the receiver's game has its own.
        game.target.clear();
        game.devices.retain(|d| guids(&d.game_device).is_empty());
    }
    let mut xml = gob_gremlin::to_string(&profile);
    if let Some(home) = std::env::home_dir() {
        xml = without_home(&xml, &home.to_string_lossy());
    }
    let text = format!("{}\n{}", file_name(name), without_ids(&xml));
    let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    let packed = zlib.write_all(text.as_bytes()).and_then(|()| zlib.finish());
    let packed = packed.map_err(|e| Refused("share-error-code", e.to_string()))?;
    Ok(format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(packed)))
}

/// The profile of a code and its name.
pub fn decode(code: &str) -> Result<(Profile, String), Refused> {
    if code.len() > TEXT_MAX {
        return Err(refused("share-error-big"));
    }
    // Chats wrap long lines and people quote codes.
    let code: String = code
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '`' | '"' | '\u{feff}'))
        .collect();
    let bad = |e: String| Refused("share-error-code", e);
    let packed = code
        .strip_prefix(PREFIX)
        .ok_or_else(|| refused("share-error-none"))?;
    let packed = URL_SAFE_NO_PAD
        .decode(packed)
        .map_err(|e| bad(e.to_string()))?;
    let mut text = String::new();
    flate2::read::ZlibDecoder::new(packed.as_slice())
        .take(XML_MAX + 1)
        .read_to_string(&mut text)
        .map_err(|e| bad(e.to_string()))?;
    if text.len() as u64 > XML_MAX {
        return Err(refused("share-error-big"));
    }
    let (name, xml) = text.split_once('\n').ok_or_else(|| bad(String::new()))?;
    let profile = gob_gremlin::from_str(xml).map_err(|e| bad(e.to_string()))?;
    check(&profile)?;
    Ok((profile, file_name(name)))
}

/// Refuses what no honest profile has: actions or modes that lead back to themselves, or actions
/// that multiply when written out, would hang or crash the program; a script outside the profile
/// could not be shown before it opens.
fn check(profile: &Profile) -> Result<(), Refused> {
    /// How many actions `id` is when written out, and how many are inside each other.
    fn size<'a>(
        id: &'a str,
        index: &HashMap<&'a str, &'a Action>,
        known: &mut HashMap<&'a str, (usize, usize)>,
        depth: usize,
    ) -> Option<(usize, usize)> {
        if let Some(size) = known.get(id) {
            return Some(*size);
        }
        // An action inside itself ends here too.
        if depth > DEPTH_MAX {
            return None;
        }
        let Some(action) = index.get(id) else {
            return Some((0, 0));
        };
        let (mut total, mut height) = (1usize, 0);
        for child in action.child_ids().into_iter().chain(action.run_targets()) {
            let (size, inside) = size(child, index, known, depth + 1)?;
            total = total.saturating_add(size);
            height = height.max(inside);
        }
        let out = (total, height + 1);
        known.insert(id, out);
        (total <= TREE_MAX && height < DEPTH_MAX).then_some(out)
    }
    let index: HashMap<&str, &Action> =
        profile.library.iter().map(|a| (a.id.as_str(), a)).collect();
    let mut known = HashMap::new();
    let sound = index.len() == profile.library.len()
        && index
            .keys()
            .all(|id| size(id, &index, &mut known, 0).is_some())
        && profile.modes.iter().all(|m| {
            let mut seen = HashSet::new();
            let mut at = Some(m);
            while let Some(mode) = at {
                if !seen.insert(mode.name.as_str()) {
                    return false;
                }
                let parent = mode.parent.as_deref();
                at = parent.and_then(|p| profile.modes.iter().find(|m| m.name == p));
            }
            true
        });
    if !sound {
        return Err(refused("share-error-loop"));
    }
    for s in profile.script_instances() {
        if s.language == ScriptLanguage::Lua && matches!(s.source, ScriptSource::File(_)) {
            return Err(Refused("share-error-script", plain(&s.name)));
        }
    }
    Ok(())
}

/// What a profile does, for the user to read.
#[derive(Debug, Default)]
pub struct Review {
    /// Controllers and how many of their inputs do something.
    pub devices: Vec<(String, usize)>,
    pub modes: usize,
    /// What can reach further than a joystick: an i18n key and every case.
    pub risks: Vec<(&'static str, Vec<String>)>,
    /// Lua scripts: name and code.
    pub scripts: Vec<(String, String)>,
}

/// The kinds of risk, the worst first.
const RISKS: [&str; 9] = [
    "share-risk-programs",
    "share-risk-start",
    "share-risk-macros",
    "share-risk-keys",
    "share-risk-profiles",
    "share-risk-network",
    "share-risk-files",
    "share-risk-microphone",
    "share-risk-other",
];

pub fn review(profile: &Profile, i18n: &I18n) -> Review {
    let mut found: HashMap<&str, Vec<String>> = HashMap::new();
    let mut add = |risk: &'static str, line: String| {
        let lines = found.entry(risk).or_default();
        let line = match plain(&line) {
            line if line.is_empty() => "?".into(),
            line => line,
        };
        if !lines.contains(&line) {
            lines.push(line);
        }
    };
    let run = |program: &str, arguments: &str| format!("{program} {arguments}");
    for action in &profile.library {
        match action.kind() {
            ActionKind::RunCommand {
                executable,
                arguments,
            } => add("share-risk-programs", run(executable, arguments)),
            ActionKind::Macro { steps, .. } => {
                let mut line = Vec::new();
                for step in &steps {
                    line.push(match step {
                        MacroStep::Launch {
                            executable,
                            arguments,
                        } => {
                            add("share-risk-programs", run(executable, arguments));
                            run(executable, arguments)
                        }
                        MacroStep::Text(text) => format!("“{text}”"),
                        step => crate::macro_editor::chip_text(step, i18n),
                    });
                }
                let name = action.label().unwrap_or_default();
                add("share-risk-macros", format!("{name}: {}", line.join("  ")));
            }
            ActionKind::MapToKeyboard { keys } => {
                let keys: Vec<String> = keys
                    .into_iter()
                    .map(|k| crate::key_capture::name(k, i18n))
                    .collect();
                add("share-risk-keys", keys.join(" + "));
            }
            ActionKind::MapToMouse(_) => {
                add("share-risk-keys", i18n.tr("kind-map-to-mouse"));
            }
            ActionKind::LoadProfile { file } => add("share-risk-profiles", file.to_string()),
            ActionKind::SendOsc {
                host,
                port,
                address,
                ..
            } => add("share-risk-network", format!("{host}:{port} {address}")),
            ActionKind::PlaySound { file, .. } => add("share-risk-files", file.to_string()),
            ActionKind::VoiceInput { .. } => {
                add("share-risk-microphone", i18n.tr("kind-voice-input"));
            }
            ActionKind::Other => add("share-risk-other", action.kind.clone()),
            _ => {}
        }
    }
    let start = gob_core::ProfileEvent::Start.id().to_string();
    for b in &profile.inputs {
        if b.device_id.eq_ignore_ascii_case(gob_core::EVENTS_GUID) && b.input_id == start {
            add("share-risk-start", b.mode.clone());
        }
    }
    let mut scripts = Vec::new();
    for s in profile.script_instances() {
        match (s.language, s.source) {
            (ScriptLanguage::Lua, ScriptSource::Code(code)) => scripts.push((plain(&s.name), code)),
            // Python is kept but never run.
            _ => add("share-risk-other", s.name),
        }
    }
    let count = |id: &str| {
        let on = |b: &&gob_core::InputBinding| b.device_id.eq_ignore_ascii_case(id);
        profile.inputs.iter().filter(on).count()
    };
    Review {
        devices: profile
            .devices
            .iter()
            .map(|d| (plain(d.name.trim()), count(&d.id)))
            .collect(),
        modes: profile.modes.len(),
        risks: RISKS
            .into_iter()
            .filter_map(|r| Some((r, found.remove(r)?)))
            .collect(),
        scripts,
    }
}

/// `text` on one line without what changes how it reads: control characters and marks that
/// turn the direction of the text, which could hide a part of a command.
fn plain(text: &str) -> String {
    plain_code(text.trim())
}

/// The same for a line of code, with its indent.
pub fn plain_code(text: &str) -> String {
    text.replace('\t', "    ")
        .chars()
        .map(|c| match c {
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' => '�',
            '\u{feff}' | '\u{61c}' => '�',
            c if c.is_control() => '␤',
            c => c,
        })
        .collect()
}

/// `name` for a file: no folders, not too long.
fn file_name(name: &str) -> String {
    let name: String = plain(name)
        .chars()
        .map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c })
        .take(NAME_MAX)
        .collect();
    let name = name.trim_matches(['.', ' ']);
    if name.is_empty() { "Yawbreaker" } else { name }.to_string()
}

/// The sender's home folder, which has the user's name, as `%USERPROFILE%`.
fn without_home(xml: &str, home: &str) -> String {
    let home = home.trim_end_matches(['\\', '/']);
    if home.len() < 4 {
        return xml.to_string();
    }
    let same = |a: u8, b: u8| {
        let plain = |c: u8| {
            if c == b'\\' {
                b'/'
            } else {
                c.to_ascii_lowercase()
            }
        };
        plain(a) == plain(b)
    };
    let (bytes, home) = (xml.as_bytes(), home.as_bytes());
    let (mut out, mut from, mut at) = (String::with_capacity(xml.len()), 0, 0);
    while at + home.len() <= bytes.len() {
        let here = &bytes[at..at + home.len()];
        if here.iter().zip(home).all(|(a, b)| same(*a, *b)) {
            out.push_str(&xml[from..at]);
            out.push_str("%USERPROFILE%");
            at += home.len();
            from = at;
        } else {
            at += 1;
        }
    }
    out + &xml[from..]
}

/// Where ids like `6f1d2b61-d5a0-11cf-bfc7-444553540000` are in `text`.
fn guids(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let (mut out, mut at) = (Vec::new(), 0);
    while at + 36 <= bytes.len() {
        let is = bytes[at..at + 36].iter().enumerate().all(|(n, b)| match n {
            8 | 13 | 18 | 23 => *b == b'-',
            _ => b.is_ascii_hexdigit(),
        });
        if is {
            out.push(at);
            at += 36;
        } else {
            at += 1;
        }
    }
    out
}

/// Every id numbered anew, the same one the same way: the sender's controllers cannot be told
/// by them (the receiver's are found by name), and the code gets shorter.
fn without_ids(xml: &str) -> String {
    let mut ids: HashMap<String, usize> = HashMap::new();
    let (mut out, mut from) = (String::with_capacity(xml.len()), 0);
    for at in guids(xml) {
        let id = &xml[at..at + 36];
        if gob_core::is_builtin_device(id) {
            continue;
        }
        let next = ids.len() + 1;
        let n = *ids.entry(id.to_ascii_lowercase()).or_insert(next);
        out.push_str(&xml[from..at]);
        out.push_str(&format!("00000000-0000-4000-a000-{n:012x}"));
        from = at + 36;
    }
    out + &xml[from..]
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUID: &str = "00000000-0000-4000-8000-000000000002";

    fn profile(library: &str, rest: &str) -> String {
        format!(
            r#"<profile app="Gobloon" version="1"><inputs><input><device-id>{GUID}</device-id>
            <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>
            <action-configuration><root-action>{A}</root-action><behavior>button</behavior>
            </action-configuration></input></inputs><library>{library}</library>
            <modes><mode>Default</mode></modes><devices><device><device-id>{GUID}</device-id>
            <device-name>My Stick</device-name></device></devices>{rest}</profile>"#
        )
    }

    const A: &str = "11111111-1111-4111-8111-111111111111";
    const B: &str = "22222222-2222-4222-8222-222222222222";

    fn root(id: &str, children: &[&str]) -> String {
        let children: String = children
            .iter()
            .map(|c| format!("<action-id>{c}</action-id>"))
            .collect();
        format!(r#"<action id="{id}" type="root"><actions>{children}</actions></action>"#)
    }

    fn pack(text: &str) -> String {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        z.write_all(text.as_bytes()).expect("packs");
        format!(
            "{PREFIX}{}",
            URL_SAFE_NO_PAD.encode(z.finish().expect("packs"))
        )
    }

    fn command(program: &str) -> String {
        format!(
            r#"<action id="{B}" type="run-command"><property type="string"><name>executable</name>
            <value>{program}</value></property><property type="string"><name>arguments</name>
            <value>/c x</value></property></action>"#
        )
    }

    #[test]
    fn a_code_brings_the_profile_without_the_senders_data() {
        let home = std::env::home_dir().expect("home");
        let program = home.join("tool.exe").display().to_string().to_uppercase();
        let xml = profile(&(root(A, &[B]) + &command(&program)), "");
        let sent = gob_gremlin::from_str(&xml).expect("reads");
        let code = encode(&sent, "My: profile", None).expect("encodes");
        // Wrapped and quoted by a chat.
        let (got, name) = decode(&format!("`{}\n {}`", &code[..30], &code[30..])).expect("reads");
        assert_eq!(name, "My- profile");
        assert_eq!(got.inputs.len(), 1);
        assert_eq!(got.devices[0].name, "My Stick");
        assert_eq!(got.inputs[0].device_id, got.devices[0].id);
        let xml = gob_gremlin::to_string(&got);
        assert!(!xml.contains(GUID) && !xml.contains(A), "{xml}");
        assert!(xml.contains(r"%USERPROFILE%"), "{xml}");
        let home = home.to_string_lossy().to_lowercase();
        assert!(!xml.to_lowercase().contains(&home), "{xml}");
    }

    #[test]
    fn the_review_tells_programs_scripts_and_hidden_text() {
        let script = r#"<scripts><script id="s" language="lua"><property type="string">
            <name>name</name><value>Trim</value></property><code>keyboard.down(1)</code></script></scripts>"#;
        let xml = profile(&(root(A, &[B]) + &command("cmd.exe\u{202e}txt")), script);
        let (got, _) = decode(&pack(&format!("x\n{xml}"))).expect("reads");
        let review = review(&got, &I18n::new(crate::LANGUAGES, None));
        assert_eq!(
            review.risks,
            [("share-risk-programs", vec!["cmd.exe�txt /c x".to_string()])]
        );
        assert_eq!(review.devices, [("My Stick".to_string(), 1)]);
        assert_eq!(
            review.scripts,
            [("Trim".to_string(), "keyboard.down(1)".to_string())]
        );
    }

    #[test]
    fn bad_codes_are_refused() {
        let why = |text: &str| decode(text).map(|_| ()).expect_err("refused").0;
        assert_eq!(why("hello"), "share-error-none");
        assert_eq!(why("YAWBREAKER1:AAAA"), "share-error-code");
        assert_eq!(why(&"x".repeat(TEXT_MAX + 1)), "share-error-big");
        // Small packed, huge unpacked.
        let bomb = format!("x\n{}", " ".repeat(XML_MAX as usize + 1));
        assert_eq!(why(&pack(&bomb)), "share-error-big");
        // An action inside itself.
        let code = |library: &str, rest: &str| pack(&format!("x\n{}", profile(library, rest)));
        let round = root(A, &[B]) + &root(B, &[A]);
        assert_eq!(why(&code(&round, "")), "share-error-loop");
        // Each twice in the one before: millions when written out.
        let id = |n: usize| format!("33333333-3333-4333-8333-{n:012}");
        let twice: String = (0..25)
            .map(|n| root(&id(n), &[&id(n + 1), &id(n + 1)]))
            .collect();
        assert_eq!(why(&code(&twice, "")), "share-error-loop");
        // A long chain, whatever end it is read from.
        let chain: String = (0..200).map(|n| root(&id(n), &[&id(n + 1)])).collect();
        assert_eq!(why(&code(&chain, "")), "share-error-loop");
        // A script that is somewhere else.
        let script = r#"<scripts><script id="s" language="lua"><property type="path">
            <name>path</name><value>\\host\x.lua</value></property></script></scripts>"#;
        assert_eq!(why(&code(&root(A, &[]), script)), "share-error-script");
    }

    #[test]
    fn a_big_profile_still_fits_a_code() {
        let xml = include_str!("../../../tests/fixtures/sample_x56.xml");
        let sent = gob_gremlin::from_str(xml).expect("reads");
        let code = encode(&sent, "Star Citizen", None).expect("encodes");
        assert!(code.len() < CODE_MAX, "{}", code.len());
        let (got, _) = decode(&code).expect("reads");
        assert_eq!(got.inputs.len(), sent.inputs.len());
        assert_eq!(got.game_bindings[0].binds, sent.game_bindings[0].binds);
    }
}
