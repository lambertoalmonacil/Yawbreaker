use super::*;

const BTN_TRIGGER: usize = 0x120;
const BTN_SOUTH: usize = 0x130;
const BTN_LEFT: usize = 0x110;
const ABS_X: usize = 0;
const ABS_Y: usize = 1;
const ABS_THROTTLE: usize = 0x06;
const ABS_RUDDER: usize = 0x07;
const ABS_WHEEL: usize = 0x08;

fn caps(keys: &[usize], abs: &[usize]) -> Caps {
    let mut events = vec![EV_SYN.into()];
    if !keys.is_empty() {
        events.push(EV_KEY.into());
    }
    if !abs.is_empty() {
        events.push(EV_ABS.into());
    }
    Caps {
        events: Bits::of(&events),
        keys: Bits::of(keys),
        abs: Bits::of(abs),
        rel: Bits::default(),
        props: Bits::default(),
    }
}

/// A device with relative axes `rel` (and buttons `keys`).
fn rel_caps(keys: &[usize], rel: &[usize]) -> Caps {
    let mut caps = caps(keys, &[]);
    caps.events = Bits::of(&[EV_SYN.into(), EV_KEY.into(), EV_REL.into()]);
    caps.rel = Bits::of(rel);
    caps
}

#[test]
fn joysticks_and_not() {
    assert!(is_joystick(&caps(&[BTN_TRIGGER], &[ABS_X, ABS_Y])), "stick");
    assert!(is_joystick(&caps(&[BTN_SOUTH], &[ABS_X, ABS_Y])), "gamepad");
    assert!(is_joystick(&caps(&[], &[ABS_X, ABS_Y, 0x05])), "pedals");
    assert!(
        is_joystick(&caps(&[BTN_TRIGGER_HAPPY + 3], &[])),
        "button box"
    );
    assert!(
        !is_joystick(&caps(&[BTN_LEFT], &[ABS_X, ABS_Y])),
        "absolute mouse"
    );
    assert!(
        !is_joystick(&caps(&[BTN_TOUCH], &[ABS_X, ABS_Y])),
        "touch screen"
    );
    assert!(!is_joystick(&caps(&[30, 31, 32], &[])), "keyboard");
    let mut motion = caps(&[], &[ABS_X, ABS_Y, 0x02]);
    motion.props = Bits::of(&[INPUT_PROP_ACCELEROMETER]);
    assert!(!is_joystick(&motion), "motion sensor");
    assert!(
        is_joystick(&rel_caps(&[BTN_MISC, BTN_MISC + 1], &[0, 1, 2, 3, 4, 5])),
        "3D mouse"
    );
    assert!(
        is_joystick(&rel_caps(
            &(BTN_MISC..BTN_MISC + 20).collect::<Vec<_>>(),
            &[0, 1, 2, 3, 4, 5]
        )),
        "3D mouse with 20 buttons (the 17th on is BTN_LEFT..)"
    );
    assert!(
        !is_joystick(&rel_caps(&[BTN_LEFT], &[0, 1, 2, 8])),
        "mouse with a tilt wheel"
    );
    assert!(!is_joystick(&rel_caps(&[], &[0, 1, 8])), "mouse");
}

#[test]
fn relative_axes_center() {
    let caps = rel_caps(&[BTN_MISC], &[0, 1, 2, 3, 4, 5]);
    let mut rel = Relative::new(&caps, &[5]);
    assert_eq!(rel.slots().collect::<Vec<_>>(), vec![0, 1, 2, 3, 4]);
    assert!(
        !rel.event(5, 10, Instant::now()),
        "slot taken by an absolute axis"
    );
    assert!(!rel.event(8, 1, Instant::now()), "not an axis");
    let t0 = Instant::now();
    // Pushed along X and Y, then Y alone: X came back to 0.
    assert!(rel.event(0, 200, t0) && rel.event(1, -50, t0));
    assert_eq!(rel.end_report(), 0);
    assert!(rel.event(1, -40, t0));
    assert_eq!(rel.end_report(), 0b1);
    // A turn report leaves the moves alone.
    assert!(rel.event(3, 30, t0));
    assert_eq!(rel.end_report(), 0);
    // Let go: no more events, both center once quiet.
    assert_eq!(rel.idle(t0 + REL_IDLE / 2), 0);
    assert_eq!(rel.idle(t0 + REL_IDLE), 0b1010);
    assert_eq!(rel.idle(t0 + REL_IDLE * 2), 0, "centered once");
}

#[test]
fn axes_take_directinput_slots() {
    let abs = Bits::of(&[
        ABS_X,
        ABS_Y,
        ABS_RZ,
        ABS_HAT0X,
        ABS_RUDDER,
        ABS_THROTTLE,
        ABS_WHEEL,
    ]);
    assert_eq!(
        axis_slots(&abs),
        vec![
            (ABS_X, 0),
            (ABS_Y, 1),
            (ABS_RZ, 5),
            (ABS_THROTTLE, 6),
            (ABS_RUDDER, 7)
        ]
    );
    assert_eq!(hat_count(&abs), 1);
    assert_eq!(hat_count(&Bits::of(&[ABS_HAT0X + 5])), 3);
}

#[test]
fn an_x56_throttles_wheels_take_directinput_slots() {
    let of = |slot| throttle::slot(crate::x56::VENDOR, crate::x56::PRODUCT, slot);
    assert_eq!([5, 6, 7].map(of), [5, 7, 6]);
    assert_eq!(throttle::slot(0x044F, 0x0404, 6), 6);
}

#[test]
fn buttons_in_sdl_order() {
    let keys = Bits::of(&[BTN_TRIGGER_HAPPY, BTN_MISC, BTN_TRIGGER + 1, BTN_TRIGGER]);
    assert_eq!(
        button_codes(&keys),
        vec![
            BTN_TRIGGER as u16,
            BTN_TRIGGER as u16 + 1,
            BTN_TRIGGER_HAPPY as u16,
            BTN_MISC as u16
        ]
    );
}

#[test]
fn hats_and_axis_scaling() {
    assert_eq!(hat_direction(0, 0), None);
    assert_eq!(hat_direction(0, -1), Some(0));
    assert_eq!(hat_direction(1, 1), Some(13500));
    assert_eq!(hat_direction(-1, -1), Some(31500));
    let hat = Hat {
        center2: [2, 2],
        value: [2, 0],
    };
    assert_eq!(hat.direction(), Some(4500), "0..2 range: 2 = right, 0 = up");
    assert_eq!(scale_axis(0, 0, 65535), -32768);
    assert_eq!(scale_axis(65535, 0, 65535), 32767);
    assert_eq!(scale_axis(-1, -1, 1), -32768);
    assert_eq!(scale_axis(1, -1, 1), 32767);
    assert_eq!(scale_axis(5, 3, 3), 0);
}

#[test]
fn ids_are_stable_and_distinct() {
    let a = device_guid(
        0x231d,
        0x0200,
        3,
        &identity("", "usb-0000:00:14.0-2/input0", "VKB"),
    );
    assert_eq!(
        a,
        device_guid(
            0x231d,
            0x0200,
            3,
            &identity("", "usb-0000:00:14.0-2/input0", "VKB")
        )
    );
    assert!(a.starts_with("0200231d-0003-0000-"), "{a}");
    assert_eq!(a.len(), 36);
    let b = device_guid(
        0x231d,
        0x0200,
        3,
        &identity("", "usb-0000:00:14.0-3/input0", "VKB"),
    );
    assert_ne!(a, b);
    let serial = identity("ABC123", "anywhere", "VKB");
    assert_eq!(serial, identity("ABC123", "elsewhere", "VKB"));
    assert_eq!(
        identity("", "joystick-gobloon/joystick-2", "JoyGob 2"),
        identity("", "joystick-gobloon/joystick-2", "Gobloon Throttle"),
        "our devices keep their id when renamed"
    );
}

/// A stick with 20 buttons evdev reads and a mode bit at the end of its 64-byte report 1.
fn mode_stick() -> hid::Layout {
    hid::Layout {
        has_ids: true,
        sizes: vec![(1, 63)],
        ..hid::Layout::default()
    }
}

fn mode_bit(button: u16) -> HidButton {
    HidButton {
        report: 1,
        byte: 63,
        mask: 0x02,
        value: None,
        button,
    }
}

#[test]
fn extra_buttons_read_beside_evdev() {
    let path = PathBuf::from("/dev/hidraw9");
    let plan = RawPlan::with(path.clone(), mode_stick(), 20, &[mode_bit(33)]).unwrap();
    assert!(!plan.all, "evdev keeps its buttons");
    assert_eq!(plan.count, 33);
    assert_eq!(plan.layout.reports, vec![(1, 63)]);
    assert!(
        RawPlan::with(path.clone(), mode_stick(), 20, &[]).is_none(),
        "nothing to read"
    );
    assert!(
        RawPlan::with(path, mode_stick(), 20, &[mode_bit(12)]).is_none(),
        "on one of its own buttons"
    );
}

/// Stands in for a throttle's raw HID node: what is written comes out of the other end whole.
fn raw_node() -> (std::fs::File, std::fs::File) {
    use std::os::fd::FromRawFd;
    let mut fds = [0; 2];
    // SAFETY: `fds` holds the two descriptors `pipe2` makes; each gets one owner. `O_DIRECT`
    // keeps every write apart, as hidraw keeps its reports.
    unsafe {
        let made = libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_DIRECT);
        assert_eq!(made, 0);
        (
            std::fs::File::from_raw_fd(fds[0]),
            std::fs::File::from_raw_fd(fds[1]),
        )
    }
}

/// The left lever at `left`, button 34 (mode M1) on, every other axis at its own value.
fn report(left: u8) -> crate::x56::Report {
    [left, 0, 0, 0, 0, 0, 0x20, 10, 20, 30, 40, 50, 60]
}

#[test]
fn a_throttles_raw_reports_come_out_repaired() {
    use std::io::Write;
    let (read, mut write) = raw_node();
    let mut throttle = Throttle::new(read);
    let now = Instant::now();
    let pressed = |t: &mut Throttle, at| {
        let mut all = Vec::new();
        let read = t.read(at, &mut |r| {
            all.extend((1..=36).filter(|&b| crate::x56::button(r, b)));
        });
        all.sort_unstable();
        all.dedup();
        read.map(|()| all)
    };
    assert_eq!(pressed(&mut throttle, now).unwrap(), Vec::<usize>::new());
    assert!(!throttle.started(), "evdev's values until a report comes");
    // The second report holds a copy of the lever in the byte of buttons 13-20.
    let mut ghost = report(0x54);
    ghost[4] = 0x55;
    for r in [report(0x50), ghost, report(0x58), report(0x5C)] {
        write.write_all(&r).unwrap();
    }
    assert_eq!(pressed(&mut throttle, now).unwrap(), [34]);
    assert!(throttle.started());
    // Longer than its reports: another device.
    write.write_all(&[0; 20]).unwrap();
    let kind = pressed(&mut throttle, now).unwrap_err().kind();
    assert_eq!(kind, io::ErrorKind::InvalidData);
    drop(write);
    let kind = pressed(&mut throttle, now).unwrap_err().kind();
    assert_eq!(kind, io::ErrorKind::UnexpectedEof);
}

/// evdev and the raw reports say the same, so calibrations stay right; from the first report on
/// only the repaired ones count, and evdev again when they are not what the repair knows.
#[test]
#[ignore = "needs /dev/uinput"]
fn a_throttle_follows_its_raw_reports() {
    use super::super::Device as _;
    use std::io::Write;
    let keys: Vec<u16> = (0x120..0x130).chain(0x2c0..0x2d4).collect();
    let axes: Vec<gob_uinput::Axis> = (0..8)
        .map(|code| gob_uinput::Axis {
            code,
            min: 0,
            max: if code < 2 { 1023 } else { 255 },
        })
        .collect();
    let made = gob_uinput::VirtualDevice::create(&gob_uinput::Spec {
        name: "Test X-56 throttle",
        bus: 3,
        vendor: crate::x56::VENDOR,
        product: crate::x56::PRODUCT,
        keys: &keys,
        axes: &axes,
        ..Default::default()
    })
    .expect("uinput");
    let end = Instant::now() + Duration::from_secs(5);
    let path = loop {
        match made.event_node() {
            Ok(path) if path.exists() => break path,
            node => assert!(Instant::now() < end, "{node:?}"),
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let guid = "throttle".into();
    let mut dev = Device::open(&Found { path, guid }, true, &[]).expect("opens");
    assert!(throttle::is_throttle(&dev.state.info));
    let mut sent = Vec::new();
    let mut read = |dev: &mut Device| {
        sent.clear();
        let ok = dev.read(&mut |e| {
            if let Buffered::Button { id, pressed } = e {
                sent.push((id, pressed));
            }
        });
        assert!(ok);
        sent.clone()
    };
    let first = report(0x50);
    let mut events: Vec<(u16, u16, i32)> = throttle::axes(&first)
        .into_iter()
        .enumerate()
        .map(|(code, v)| (EV_ABS, code as u16, v))
        .collect();
    // Button 34: the 18th past the 16 joystick codes.
    events.extend([(EV_KEY, 0x2d1, 1), (EV_SYN, SYN_REPORT, 0)]);
    made.emit(&events).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(read(&mut dev), [(34, true)]);
    let from_evdev = dev.state.raw;

    let (node, mut write) = raw_node();
    dev.throttle = Some(Throttle::new(node));
    write.write_all(&first).unwrap();
    assert_eq!(read(&mut dev), [], "the same state");
    assert_eq!(dev.state.raw, from_evdev);
    // A ghost evdev shows and the repair does not.
    made.emit(&[(EV_KEY, 0x120, 1), (EV_SYN, SYN_REPORT, 0)])
        .unwrap();
    let mut ghost = report(0x54);
    ghost[4] = 0x55;
    write.write_all(&ghost).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(read(&mut dev), []);
    // A real press.
    let mut press = report(0x58);
    press[3] = 0x01;
    write.write_all(&press).unwrap();
    assert_eq!(read(&mut dev), [(5, true)]);
    write.write_all(&[0; 20]).unwrap();
    read(&mut dev);
    assert!(dev.throttle.is_none() && dev.state.buttons[0] && !dev.state.buttons[4]);
}
