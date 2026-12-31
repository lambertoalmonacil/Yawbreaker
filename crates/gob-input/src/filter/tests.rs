use super::*;
use crate::{Calibration, DeviceInfo};

fn device() -> DeviceState {
    DeviceState::new(DeviceInfo {
        guid: "dev".into(),
        axes: vec![1],
        buttons: 1,
        hats: 1,
        ..Default::default()
    })
}

fn filtered(jitter: u16, debounce: u16) -> Filtered {
    let mut f = Filtered::new(&device());
    let mut cal = Calibrations::new();
    let c = Calibration {
        jitter,
        ..Default::default()
    };
    cal.insert(("dev".into(), 1), c);
    let times = ButtonTimes {
        debounce,
        min_press: 0,
    };
    f.configure(&cal, times);
    f
}

fn axis(f: &mut Filtered, v: f32, at: Instant) -> Vec<InputEvent> {
    let mut s = device();
    s.axes[0] = v;
    let mut sent = Vec::new();
    f.update(&s, at, &mut |e| sent.push(e));
    sent
}

#[test]
fn a_new_layout_brings_its_buttons_through() {
    let mut f = filtered(0, 0);
    let mut s = device();
    assert!(!f.follow_layout(&s));
    s.info.buttons = 3;
    s.buttons = vec![false, false, true];
    assert!(f.follow_layout(&s));
    assert_eq!(f.out.info.buttons, 3);
    let mut sent = Vec::new();
    assert!(f.update(&s, Instant::now(), &mut |e| sent.push(e)));
    assert_eq!(f.out.buttons, vec![false, false, true]);
    assert!(matches!(
        sent.as_slice(),
        [InputEvent::Button {
            id: 3,
            pressed: true,
            ..
        }]
    ));
}

#[test]
fn jitter_below_the_threshold_is_ignored() {
    // 1 % of the travel = 0.02.
    let mut f = filtered(10, 0);
    let t = Instant::now();
    assert_eq!(axis(&mut f, 0.5, t).len(), 1);
    for v in [0.51, 0.49, 0.515, 0.5] {
        assert!(axis(&mut f, v, t).is_empty(), "{v} is jitter");
    }
    assert_eq!(axis(&mut f, 0.53, t).len(), 1, "a real move passes");
    assert_eq!(f.out.axes[0], 0.53);
    // The ends and the center are reached even from closer than the threshold.
    axis(&mut f, 0.99, t);
    assert_eq!(axis(&mut f, 1.0, t).len(), 1);
    axis(&mut f, 0.01, t);
    assert_eq!(axis(&mut f, 0.0, t).len(), 1);
}

#[test]
fn no_threshold_passes_every_change() {
    let mut f = filtered(0, 0);
    let t = Instant::now();
    assert_eq!(axis(&mut f, 0.001, t).len(), 1);
    assert!(axis(&mut f, 0.0012, t).is_empty(), "below the noise");
}

#[test]
fn debounce_keeps_the_first_change_and_sends_the_final_state() {
    let mut f = filtered(0, 20);
    let t = Instant::now();
    let press = |pressed| Buffered::Button { id: 1, pressed };
    // A bouncing press: the first edge passes at once, the bounces do not.
    assert!(f.event(press(true), t).is_some());
    assert!(
        f.event(press(false), t + Duration::from_millis(2))
            .is_none()
    );
    assert!(f.event(press(true), t + Duration::from_millis(4)).is_none());
    assert_eq!(f.next_deadline(), Some(t + Duration::from_millis(20)));

    // Let go during the hold: the release follows once it ends.
    let mut s = device();
    let mut sent = Vec::new();
    f.update(&s, t + Duration::from_millis(10), &mut |e| sent.push(e));
    assert!(sent.is_empty());
    f.update(&s, t + Duration::from_millis(20), &mut |e| sent.push(e));
    let release = InputEvent::Button {
        device: "dev".into(),
        id: 1,
        pressed: false,
    };
    assert_eq!(sent, vec![release]);

    // Without debounce every edge passes.
    let mut f = filtered(0, 0);
    s.buttons[0] = true;
    assert!(f.event(press(true), t).is_some());
    assert!(f.event(press(false), t).is_some());
    assert_eq!(f.next_deadline(), None);
}

fn with_min_press(debounce: u16, min_press: u16) -> Filtered {
    let mut f = Filtered::new(&device());
    let times = ButtonTimes {
        debounce,
        min_press,
    };
    f.configure(&Calibrations::new(), times);
    f
}

/// The presses and releases sent for one read of the button.
fn button(f: &mut Filtered, pressed: bool, at: Instant) -> Vec<bool> {
    let mut s = device();
    s.buttons[0] = pressed;
    let mut sent = Vec::new();
    f.update(&s, at, &mut |e| {
        if let InputEvent::Button { pressed, .. } = e {
            sent.push(pressed);
        }
    });
    sent
}

#[test]
fn a_press_shorter_than_the_shortest_never_passes() {
    let ms = Duration::from_millis;
    let mut f = with_min_press(0, 25);
    let t = Instant::now();
    // Polled: down for 10 ms.
    assert!(button(&mut f, true, t).is_empty());
    assert_eq!(f.next_deadline(), Some(t + ms(25)));
    assert!(button(&mut f, false, t + ms(10)).is_empty());
    assert_eq!(f.next_deadline(), None);
    assert_eq!(f.out.phantom_presses, 1);
    // Buffered: down and up between two reads.
    let edge = |pressed| Buffered::Button { id: 1, pressed };
    assert!(f.event(edge(true), t + ms(50)).is_none());
    assert!(f.event(edge(false), t + ms(50)).is_none());
    assert!(button(&mut f, false, t + ms(50)).is_empty());
    assert_eq!(f.out.phantom_presses, 2);
    // Two short ones in a row do not add up to a long one.
    button(&mut f, true, t + ms(100));
    button(&mut f, false, t + ms(115));
    button(&mut f, true, t + ms(117));
    assert!(button(&mut f, true, t + ms(130)).is_empty());
}

#[test]
fn a_real_press_passes_once_and_releases_at_once() {
    let ms = Duration::from_millis;
    let t = Instant::now();
    for debounce in [0, 20] {
        let mut f = with_min_press(debounce, 25);
        assert!(button(&mut f, true, t).is_empty());
        assert!(button(&mut f, true, t + ms(24)).is_empty());
        assert_eq!(button(&mut f, true, t + ms(25)), [true]);
        assert!(button(&mut f, true, t + ms(50)).is_empty());
        let release = Buffered::Button {
            id: 1,
            pressed: false,
        };
        assert!(f.event(release, t + ms(60)).is_some());
        assert!(button(&mut f, false, t + ms(60)).is_empty(), "sent once");
        assert_eq!(f.out.phantom_presses, 0);
    }
}

#[test]
fn phantom_presses_are_counted_with_the_filter_off() {
    let mut f = with_min_press(0, 0);
    let t = Instant::now();
    assert_eq!(button(&mut f, true, t), [true], "still passes");
    button(&mut f, false, t + Duration::from_millis(10));
    assert_eq!(f.out.phantom_presses, 1);
    button(&mut f, true, t + Duration::from_millis(100));
    button(&mut f, false, t + Duration::from_millis(160));
    assert_eq!(f.out.phantom_presses, 1, "a real press");
}

#[test]
fn an_ended_hold_leaves_no_deadline() {
    let mut f = filtered(0, 20);
    let t = Instant::now();
    button(&mut f, true, t);
    assert!(f.next_deadline().is_some());
    button(&mut f, true, t + Duration::from_millis(20));
    assert_eq!(f.next_deadline(), None);
}

#[test]
fn a_trembling_axis_is_not_worth_a_redraw_until_it_adds_up() {
    let (mut f, now) = (filtered(0, 0), Instant::now());
    assert_eq!(axis(&mut f, 0.001, now).len(), 1, "still sent");
    assert!(!f.visibly_moved());
    axis(&mut f, 0.011, now);
    assert!(f.visibly_moved(), "slow moves add up");
    assert!(!f.visibly_moved());
    axis(&mut f, 0.0, now);
    assert!(f.visibly_moved(), "back at the center");
}

#[test]
fn a_jump_that_comes_right_back_is_never_sent() {
    let mut f = filtered(0, 0);
    let mut cal = Calibrations::new();
    let c = Calibration {
        jump_ms: 20,
        ..Default::default()
    };
    cal.insert(("dev".into(), 1), c);
    f.configure(&cal, ButtonTimes::default());
    let t = Instant::now();
    let ms = |n| t + Duration::from_millis(n);
    assert!(
        axis(&mut f, -1.0, t).is_empty(),
        "a false jump, even to the end"
    );
    assert_eq!(f.next_deadline(), Some(ms(20)));
    assert!(
        axis(&mut f, 0.0, ms(8)).is_empty(),
        "back: nothing was sent"
    );
    assert_eq!(f.next_deadline(), None);
    assert_eq!(
        axis(&mut f, 0.1, ms(10)).len(),
        1,
        "small moves pass at once"
    );
    // A real one: late once, then followed without delay.
    assert!(axis(&mut f, 0.6, ms(30)).is_empty());
    assert_eq!(axis(&mut f, 0.7, ms(50)).len(), 1);
    assert_eq!(axis(&mut f, 1.0, ms(60)).len(), 1);
    assert_eq!(axis(&mut f, 0.0, ms(70)).len(), 1);
}
