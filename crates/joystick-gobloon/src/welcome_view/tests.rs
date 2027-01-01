use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gob_virtual::Status;

use super::*;

fn device(guid: &str, name: &str, product: u16, axes: &[u8]) -> DeviceState {
    DeviceState::new(gob_input::DeviceInfo {
        guid: guid.into(),
        name: name.into(),
        vendor_id: 0x0738,
        product_id: product,
        axes: axes.to_vec(),
        buttons: 17,
        hats: 1,
        ..Default::default()
    })
}

fn joystick(id: u32, buttons: u32, status: Status) -> DeviceInfo {
    DeviceInfo {
        id,
        status,
        axes: vec![1, 2, 3],
        buttons,
        cont_hats: 0,
        disc_hats: 0,
        name: None,
    }
}

const CAPS: Capabilities = Capabilities {
    max_devices: 16,
    max_buttons: 128,
    max_hats: 4,
    max_gamepads: 4,
    ..gob_virtual::NO_CAPABILITIES
};

fn names(xbox: bool, used: &[&DeviceState], vjoy: &[DeviceInfo]) -> (Plan, Vec<Change>) {
    let plan = basic("Test".into(), used, xbox, vjoy, 16);
    let wanted = crate::virtual_setup::wanted(&plan.profile());
    let changes = crate::virtual_setup::changes(&wanted, vjoy, &[], &[], &CAPS);
    (plan, changes)
}

/// The names of `key` in the lines of `section` of the installer's script, with the line.
fn script(section: &str) -> Vec<(String, String)> {
    let text = include_str!("../../../../installer/Yawbreaker.iss");
    let start = format!("[{section}]");
    text.lines()
        .map(str::trim)
        .skip_while(|l| *l != start)
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .filter_map(|l| {
            let name = l.strip_prefix("Name: \"")?.split('"').next()?;
            Some((name.to_string(), l.to_string()))
        })
        .collect()
}

#[test]
fn the_installer_takes_only_the_drivers_an_answer_needs() {
    let components = script("Components");
    let drivers = |answer: &str| -> Vec<&str> {
        let listed = |line: &str| {
            let types = line.split("Types: ").nth(1).expect("types");
            (types.split(';').next().unwrap().split(' ')).any(|t| t == answer)
        };
        (components.iter())
            .filter(|(_, line)| listed(line))
            .map(|(name, _)| name.as_str())
            .collect()
    };
    let answers: Vec<String> = script("Types").into_iter().map(|(n, _)| n).collect();
    // The first one is the default.
    assert_eq!(answers, ["joystick", "xbox", "both", "view", "custom"]);
    assert_eq!(drivers("joystick"), ["vjoy", "hidhide"]);
    assert_eq!(drivers("xbox"), ["vigem", "hidhide"]);
    assert_eq!(drivers("both"), ["vjoy", "vigem", "hidhide"]);
    assert!(drivers("view").is_empty());
    // Each only when it is missing, which during an update none is.
    for (name, line) in &components {
        assert!(line.contains("Check: Need"), "{name}");
    }
    let text = include_str!("../../../../installer/Yawbreaker.iss");
    assert_eq!(text.matches("Result := not IsUpdate() and not ").count(), 3);
}

#[test]
fn it_opens_by_itself_only_for_somebody_new() {
    assert!(at_first_start(false, false));
    assert!(!at_first_start(true, false));
    assert!(!at_first_start(false, true));
}

#[test]
fn a_basic_profile_gives_each_controller_a_joystick_with_room() {
    let (stick, throttle) = (
        device("s", "Stick", 1, &[1, 2, 6]),
        device("t", "Throttle", 2, &[1, 2, 3]),
    );
    let used = [&stick, &throttle];
    // Nothing there: two new ones.
    let (plan, changes) = names(false, &used, &[]);
    assert_eq!(plan.maps.iter().map(|m| m.vjoy).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(changes.len(), 2);
    // One held by another program stays alone, a small one grows, and it says so.
    let vjoy = [joystick(1, 128, Status::Busy), joystick(2, 8, Status::Free)];
    let (plan, changes) = names(false, &used, &vjoy);
    assert_eq!(plan.maps.iter().map(|m| m.vjoy).collect::<Vec<_>>(), [2, 3]);
    let i18n = I18n::new(crate::LANGUAGES, None);
    let grows: Vec<bool> = (changes.iter())
        .map(|c| describe(&i18n, c, &vjoy).1)
        .collect();
    assert_eq!(grows, [true, false]);
    // Nothing of it is out of sight in the simple mode.
    let own: Vec<DeviceState> = used.into_iter().cloned().collect();
    let mut made: Vec<Profile> = PROFILES.iter().map(|p| p.profile(&own)).collect();
    made.extend([plan.profile(), names(true, &used, &[]).0.profile()]);
    for profile in &made {
        assert!(crate::simple::in_use(profile, &i18n).is_empty());
    }
}

#[test]
fn a_basic_xbox_controller_has_one_stick_and_one_throttle() {
    let (throttle, pedals, stick) = (
        device("t", "X Throttle", 2, &[1, 2, 3]),
        device("p", "Pedals", 3, &[6]),
        device("s", "X Stick", 1, &[1, 2, 6]),
    );
    let roles = roles(&[&throttle, &pedals, &stick]);
    assert_eq!(roles, [Some(PadRole::Throttle), None, Some(PadRole::Stick)]);
    let (plan, changes) = names(true, &[&throttle, &pedals, &stick], &[]);
    assert!(plan.maps.is_empty() && plan.pads.len() == 2);
    // No virtual joystick: the Xbox controller needs no vJoy.
    assert_eq!(changes, [Change::AddGamepad(1)]);
}

#[test]
fn whatever_fails_or_is_cancelled_is_taken_back() {
    let at = |step: Step| {
        let mut w = Welcome::new(true, false);
        w.step = step;
        w
    };
    let creating = || Step::Creating(Instant::now());
    // The way through.
    let mut w = at(Step::Prepare);
    assert_eq!(w.prepare(), Do::Prepare);
    assert_eq!(w.event(Event::Made(Ok(()))), Some(Do::Start));
    assert_eq!(w.event(Event::Started(Ok(()))), None);
    assert_eq!(w.step, Step::Test);
    // Each way out of it.
    for (step, event) in [
        (creating(), Event::Made(Err("no".into()))),
        (Step::Starting, Event::Started(Err("no".into()))),
        (Step::Test, Event::Stopped("no".into())),
        (Step::Mode(false), Event::Stopped("no".into())),
    ] {
        let mut w = at(step);
        assert_eq!(w.event(event), Some(Do::Undo));
        assert_eq!(w.step, Step::Failed("no".into()));
    }
    for step in [creating(), Step::Starting, Step::Test] {
        let mut w = at(step);
        assert_eq!(w.cancel(), Some(Do::Undo));
        // What was still on its way changes nothing any more.
        assert_eq!(w.event(Event::Made(Ok(()))), None);
        assert_eq!(w.event(Event::Started(Ok(()))), None);
        assert_eq!(w.step, Step::Prepare);
    }
}

struct Shown {
    welcome: Welcome,
    devices: Vec<DeviceState>,
    changes: Vec<Change>,
    done: Vec<Do>,
}

fn harness<'a>(devices: Vec<DeviceState>, caps: Option<Capabilities>) -> Harness<'a, Shown> {
    let i18n = I18n::new(crate::LANGUAGES, None);
    Harness::builder()
        .with_size(egui::vec2(960.0, 760.0))
        .with_accessibility_check(false)
        .with_context_setup(|ctx| crate::style::install_fonts(ctx, false))
        .build_ui_state(
            move |ui, s: &mut Shown| {
                let seen = Seen {
                    devices: &s.devices,
                    vjoy: &[],
                    configs: &[],
                    caps,
                    missing: Some("vjoy-missing"),
                    enabled: true,
                    busy: false,
                    hiding: true,
                    may_be_hidden: true,
                    changes: &s.changes,
                    running: None,
                    active: false,
                };
                let wanted = s.welcome.show(ui.ctx(), &i18n, &seen);
                s.done.extend(wanted);
            },
            Shown {
                welcome: Welcome::new(true, false),
                devices,
                changes: vec![Change::Set(DeviceConfig::new(1, &CAPS))],
                done: Vec::new(),
            },
        )
}

fn click(h: &mut Harness<Shown>, label: &str) {
    h.get_by_label_contains(label).click_accesskit();
    h.run_steps(3);
}

#[test]
fn from_the_controller_to_one_button() {
    let mut h = harness(vec![device("s", "Stick", 1, &[1, 2])], Some(CAPS));
    h.run_steps(3);
    assert!(h.query_by_label_contains("It works").is_none());
    h.state_mut().devices[0].axes[0] = 0.8;
    h.run_steps(3);
    h.get_by_label_contains("It works");
    click(&mut h, "Next");
    click(&mut h, "A simulator");
    // It says what will change before anything does.
    h.get_by_label_contains("virtual joystick 1");
    assert!(h.state().done.is_empty());
    click(&mut h, "Set everything up");
    assert_eq!(h.state().done, [Do::Prepare]);
}

#[test]
fn the_last_question_is_simple_or_advanced() {
    for (step, done) in [(Step::Test, Do::Finish), (Step::Game, Do::Look)] {
        let mut h = harness(vec![device("s", "Stick", 1, &[1, 2])], Some(CAPS));
        h.state_mut().welcome.step = step.clone();
        h.run_steps(3);
        let next = if step == Step::Test {
            "Next"
        } else {
            "I only want"
        };
        click(&mut h, next);
        assert!(h.state().done.is_empty() && !h.state().welcome.advanced);
        click(&mut h, "Advanced");
        assert!(h.state().welcome.advanced);
        click(&mut h, if step == Step::Test { "Save" } else { "Finish" });
        assert_eq!(h.state().done, [done]);
    }
}

#[test]
fn without_a_controller_or_a_driver_it_says_so() {
    let mut h = harness(Vec::new(), None);
    h.run_steps(3);
    h.get_by_label_contains("No controller");
    click(&mut h, "Next");
    assert_eq!(h.state().welcome.step, Step::Controller);
    h.state_mut().devices = vec![device("s", "Stick", 1, &[1, 2])];
    h.run_steps(3);
    click(&mut h, "Next");
    click(&mut h, "A simulator");
    h.get_by_label_contains("vJoy");
    click(&mut h, "Set everything up");
    click(&mut h, "Not now");
    assert_eq!(h.state().done, [Do::Close]);
}
