use super::*;

const REST: Report = [
    0, 0xFD, 0x0F, 0, 0, 0, 0x20, 0x88, 0x80, 0x82, 0x80, 0x21, 0,
];

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The throttle's reports with the left lever at `x`, changed by `edit`.
fn at(x: i32, edit: impl FnOnce(&mut Report)) -> Report {
    let mut r = REST;
    r[0] = x as u8;
    r[1] = r[1] & 0xFC | (x >> 8) as u8;
    edit(&mut r);
    r
}

fn pressed(r: &Report) -> Vec<usize> {
    (1..=36).filter(|&id| button(r, id)).collect()
}

#[test]
fn layout() {
    let r = at(0x2A5, |r| {
        r[2] |= 0x10;
        r[3] = 1;
        r[6] |= 0x80;
    });
    assert_eq!(left(&r), 0x2A5);
    assert_eq!(right(&r), 1023);
    assert_eq!(pressed(&r), [1, 5, 34, 36]);
}

#[test]
fn a_copy_of_the_lever_presses_nothing_even_when_it_is_the_last_report() {
    let t = Instant::now();
    let mut x56 = Repair::new(at(0x1F0, |_| ()), t);
    x56.report(at(0x1E8, |_| ()), t + ms(8));
    // Five buttons at once, then silence.
    x56.report(at(0x1E0, |r| r[5] = 0xDA), t + ms(16));
    assert_eq!(pressed(x56.good()), [34]);
    assert!(!x56.confirm(t + ms(400)));
    assert_eq!(pressed(x56.good()), [34]);
    assert_eq!(left(x56.good()), 0x1E0);
    // The mode wheel's button, held, is not let go either.
    x56.report(at(0x1D8, |r| r[6] = 0xD4), t + ms(408));
    x56.report(at(0x1D0, |_| ()), t + ms(416));
    assert_eq!(pressed(x56.good()), [34]);
    assert_eq!(x56.repaired, 2);
}

#[test]
fn a_press_passes_at_once_and_one_that_looks_like_the_lever_after_a_wait() {
    let t = Instant::now();
    let mut x56 = Repair::new(at(0x1F0, |_| ()), t);
    x56.report(at(0x1F0, |r| r[4] = 2), t + ms(100));
    assert_eq!(pressed(x56.good()), [14, 34]);
    assert_eq!(x56.due(), None);
    x56.report(at(0x1F0, |_| ()), t + ms(200));
    assert_eq!(pressed(x56.good()), [34]);

    let mut x56 = Repair::new(at(0x102, |_| ()), t);
    x56.report(at(0x102, |r| r[4] = 2), t + ms(100));
    assert_eq!(pressed(x56.good()), [34]);
    let due = x56.due().expect("waits");
    assert_eq!(due, t + ms(125));
    assert!(!x56.confirm(t + ms(110)));
    assert!(x56.confirm(due));
    assert_eq!(pressed(x56.good()), [14, 34]);
}

/// The lever rests at 0, which is also the value of a byte whose buttons are all let go.
#[test]
fn buttons_let_go_with_the_lever_at_rest_do_not_stay_pressed() {
    let t = Instant::now();
    let mut x56 = Repair::new(at(0, |r| r[2] = 0x10), t);
    // Button 1 and a flickering axis at once, then silence.
    x56.report(
        at(0, |r| {
            r[2] = 0;
            r[8] = 0x7F;
        }),
        t + ms(8),
    );
    assert_eq!(x56.due(), Some(t + ms(33)));
    assert!(x56.confirm(t + ms(33)));
    assert_eq!(pressed(x56.good()), [34]);

    let mut x56 = Repair::new(at(0, |r| r[4] = 0x30), t);
    x56.report(at(0, |_| ()), t + ms(100));
    assert!(x56.confirm(t + ms(600)));
    assert_eq!(pressed(x56.good()), [34]);
}

#[test]
fn an_axis_does_not_jump_but_follows_a_real_move() {
    let t = Instant::now();
    let mut x56 = Repair::new(at(0x1F0, |_| ()), t);
    x56.report(at(0x1E8, |r| r[9] = 0xE4), t + ms(8));
    assert_eq!(x56.good()[9], 0x82);
    // Still there in the next report: real.
    x56.report(at(0x1E0, |r| r[9] = 0xE2), t + ms(16));
    assert_eq!(x56.good()[9], 0xE2);
}

/// From a recording on Linux: a pause right after the copy leaves it standing for 88 ms.
#[test]
fn a_copy_that_lasts_as_long_as_a_real_press_is_left_out() {
    let t = Instant::now();
    let mut x56 = Repair::new(at(0x0D, |_| ()), t);
    x56.report(at(0x0C, |_| ()), t + ms(8));
    x56.report(at(0x0A, |r| r[4] = 0x09), t + ms(16));
    assert!(!x56.confirm(t + ms(100)));
    assert_eq!(pressed(x56.good()), [34]);
    x56.report(at(0x0A, |_| ()), t + ms(104));
    assert_eq!(pressed(x56.good()), [34]);
}

/// Replays recordings (`phase;seconds;hex` lines) from the folder in `X56_CAPTURES`: what is
/// left afterwards of bytes that equal the left lever for one or two reports.
#[test]
#[ignore = "needs recordings of a throttle"]
fn recordings() {
    let folder = std::env::var("X56_CAPTURES").expect("X56_CAPTURES");
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .expect("folder")
        .filter_map(|f| Some(f.ok()?.path()))
        .filter(|f| f.extension().is_some_and(|e| e == "csv"))
        .collect();
    files.sort();
    let start = Instant::now();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("reads");
        let reports: Vec<(Instant, Report)> = text
            .lines()
            .filter_map(|line| {
                let mut parts = line.split(';').skip(1);
                let at = start + Duration::from_secs_f64(parts.next()?.parse().ok()?);
                let hex = parts.next()?;
                let mut r = [0; SIZE];
                for (i, b) in r.iter_mut().enumerate() {
                    *b = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
                }
                Some((at, r))
            })
            .collect();
        let mut x56 = Repair::new(reports[0].1, reports[0].0);
        // What came out and when, the waits that ended between two reports included.
        let mut out = vec![reports[0]];
        for &(at, r) in &reports[1..] {
            if let Some(due) = x56.due().filter(|&due| due < at)
                && x56.confirm(due)
            {
                out.push((due, *x56.good()));
            }
            x56.report(r, at);
            out.push((at, *x56.good()));
        }
        println!(
            "{}: {} reports, {} bytes repaired, wrong bytes {} -> {}",
            file.file_name().unwrap_or_default().to_string_lossy(),
            reports.len(),
            x56.repaired,
            wrong(&reports),
            wrong(&out),
        );
        // How late each button change came out.
        let changes = |reports: &[(Instant, Report)]| {
            let mut found = Vec::new();
            for w in reports.windows(2) {
                for id in (1..=36).filter(|&id| button(&w[0].1, id) != button(&w[1].1, id)) {
                    found.push((w[1].0, id, button(&w[1].1, id)));
                }
            }
            found
        };
        let (raw, sent) = (changes(&reports), changes(&out));
        // In a recording without real presses nothing may come out.
        for (what, changes) in [("raw", &raw), ("sent", &sent)] {
            let presses = changes.iter().filter(|c| c.2).count();
            let longest = (changes.iter().enumerate())
                .filter(|(_, c)| c.2)
                .filter_map(|(i, c)| {
                    let up = changes[i..].iter().find(|u| u.1 == c.1 && !u.2)?;
                    Some(up.0.duration_since(c.0))
                })
                .max();
            println!("  {what}: {presses} presses, longest {longest:?}");
        }
        if raw.len() == sent.len() {
            let late = raw.iter().zip(&sent).map(|(r, s)| s.0.duration_since(r.0));
            println!("  {} button changes, latest {:?}", raw.len(), late.max());
        }
    }
}

/// Bytes 3 and up, and buttons 1-4, that leave their value for the left lever's and are back within two reports.
fn wrong(reports: &[(Instant, Report)]) -> usize {
    let mut found = 0;
    for w in reports.windows(4) {
        for i in 2..SIZE {
            let mask = if i == 2 { 0xF0 } else { 0xFF };
            let (old, v) = (w[0].1[i], w[1].1[i]);
            let big = if i < 7 {
                (v ^ old) & mask != 0
            } else {
                step(old, v).abs() > 12
            };
            let back = [w[2], w[3]].iter().any(|w| (w.1[i] ^ old) & mask == 0);
            let (a, b) = (w[1].1[0], w[2].1[0]);
            let (way, d) = (step(a, b), step(a, v));
            let near = (way.min(0) - 3..=way.max(0) + 3).contains(&d);
            found += usize::from(big && back && near);
        }
    }
    found
}
