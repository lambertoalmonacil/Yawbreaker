//! Our own gamepads on the real ViGEmBus driver, read back through gob-input. Needs the driver:
//!   cargo test -p gob-virtual --test vigem -- --ignored
#![cfg(windows)]

use std::time::{Duration, Instant};

use gob_input::{DeviceState, InputService};
use gob_virtual::{Change, GamepadControl as C, PadWrite, Status};

/// Waits until `f` gives something.
fn until<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(t) = f() {
            return t;
        }
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
#[ignore = "needs the ViGEmBus driver"]
fn our_gamepad_reads_back_as_ours() {
    let dir = std::env::temp_dir().join(format!("gob-virtual-vigem-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    gob_virtual::set_data_dir(&dir);
    let backend = gob_virtual::load().unwrap();
    assert!(backend.acquire_gamepad(1).is_err(), "not configured yet");
    backend.apply(&Change::AddGamepad(1)).unwrap();
    assert_eq!(backend.gamepads()[0].status, Status::Free);

    let input = InputService::start(|| {});
    let pad = backend.acquire_gamepad(1).unwrap();
    assert!(backend.acquire_gamepad(1).is_err(), "already held");
    assert_eq!(backend.gamepads()[0].status, Status::Own);
    // Set at once, before Windows has the controller ready: it must still arrive.
    assert!(pad.write(&[
        PadWrite::Axis(C::Rt, 1.0),
        PadWrite::Axis(C::LeftY, -1.0),
        PadWrite::Button(C::B, true),
    ]));
    let ours = || -> Option<DeviceState> {
        input.devices().into_iter().find(|d| {
            d.info.own && gob_virtual::gamepad_inputs(&d.info.name, &d.info.hid_path).is_some()
        })
    };
    let state = until("our gamepad with what was set first", || {
        ours().filter(|d| d.buttons[1] && d.axes[5] > 0.99)
    });
    println!("{:?}", state.info);
    assert!(state.info.is_own());
    assert!(state.axes[1] < -0.99, "stick up");
    assert!(state.axes[2] < -0.99, "LT at rest");
    assert!(state.axes[0].abs() < 0.01 && state.axes[3].abs() < 0.01);

    assert!(pad.reset());
    until("everything at rest", || {
        ours().filter(|d| {
            !d.buttons.contains(&true)
                && d.axes[2] < -0.99
                && d.axes[5] < -0.99
                && d.axes[1].abs() < 0.01
        })
    });
    drop(pad);
    until("unplugged", || ours().is_none().then_some(()));

    // Nothing set at all: it still has to show the sticks exactly centered.
    let pad = backend.acquire_gamepad(1).unwrap();
    until("at rest from the start", || {
        let rest = [0.0, 0.0, -1.0, 0.0, 0.0, -1.0];
        ours().filter(|d| d.axes.iter().zip(rest).all(|(a, r)| (a - r).abs() < 0.001))
    });
    drop(pad);
    until("unplugged", || ours().is_none().then_some(()));
    assert_eq!(backend.gamepads()[0].status, Status::Free);
    drop(input);
    let _ = std::fs::remove_dir_all(&dir);
}
