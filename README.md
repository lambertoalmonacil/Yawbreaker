<p align="center">
  <img src="assets/icon/Yawbreaker.svg" width="120" alt="Yawbreaker logo">
</p>

<h1 align="center">Yawbreaker</h1>

<p align="center">
  <b>See every button of your HOTAS, map it, and hide the real stick from your games. One free app for Windows.</b>
</p>

<p align="center">
  <a href="https://github.com/lambertoalmonacil/Yawbreaker/releases/latest"><b>Download</b></a> ·
  <a href="#getting-started"><b>Getting started</b></a> ·
  <a href="https://github.com/lambertoalmonacil/Yawbreaker/issues/new?template=0-controller-request.yml"><b>Request a controller</b></a>
</p>

<p align="center">
  <a href="https://github.com/lambertoalmonacil/Yawbreaker/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/lambertoalmonacil/Yawbreaker?label=release"></a>
  <img alt="Windows 10 / 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4">
  <a href="LICENSE"><img alt="GPL-3.0 license" src="https://img.shields.io/badge/license-GPL--3.0-green"></a>
</p>

<p align="center">
  <img src="docs/images/2-x56-throttle.png" width="860" alt="The Controllers page with a Logitech X-56 throttle: every button, switch and axis labelled on its picture">
</p>

## Why

Flight stick setups often need three programs: one to hide the real stick, one to create a virtual one and one to map
between them. Yawbreaker puts all three in one window and shows you which button is which on a picture of your
controller.

## What it does

- **Shows your controller.** Pictures of about 80 sticks, throttles, pedals, panels and wheels with their controls marked.
- **Ignores phantom presses.** *Calibration* counts button presses too short for a finger and can filter them out.
- **Repairs the X-56 throttle.** Removes the false presses and axis jumps some of them send while the left lever moves.
- **Maps anything.** Response curves, modes, macros, short and long press, double tap, merged axes, keyboard and mouse.
- **Hides the real stick**, so the game sees only the virtual one and nothing is pressed twice.
- **Opens Joystick Gremlin profiles** (R14 and later), so you don't start from zero.
- **Writes bindings into the game** for Star Citizen, DCS World, Elite Dangerous, MSFS 2020 / 2024, IL-2 Great
  Battles, War Thunder and X4: Foundations, keeping a backup of the files it replaces.
- **Switches profile by itself** when a game comes to the front.
- **Recenters** a stick that no longer rests in the middle, and keeps your setup when you change USB port if the
  controller has a serial number.
- **Virtual Xbox controllers**, for games that do not accept joysticks. On Windows they need the free ViGEmBus
  driver, which the installer offers; its makers no longer update it.
- **Helps when a game does not see your controller**: checks the usual causes and offers fixes.
- **Shares a profile** as a code to paste, and **prints a button sheet** (PDF) with your controller's picture.

<p align="center">
  <img src="docs/images/3-controllers.png" width="49%" alt="The controller gallery">
  <img src="docs/images/4-profile.png" width="49%" alt="The profile editor with a response curve">
</p>

## Getting started

1. Download `Yawbreaker-<version>-setup.exe` from the
   [latest release](https://github.com/lambertoalmonacil/Yawbreaker/releases/latest). It installs the vJoy and HidHide
   drivers if they are missing. There is also a portable zip.
2. Open your Joystick Gremlin profile, or press **Wizard** to make a new one.
3. Hide your sticks with the eye button and press **Activate**.

The installer is **not signed**, so Windows SmartScreen may warn you: *More info → Run anyway*. Each file is built by
GitHub Actions from the code in this repository.

There is also a Linux AppImage. Nobody has confirmed yet that it works on a real PC, so reports are welcome.

## What has been tested

Only the **Logitech / Saitek X-56** has been tested on real hardware by the author. The other controllers were placed
from public sources, so a button may be in the wrong spot.
**If you own one, [tell me what is wrong](https://github.com/lambertoalmonacil/Yawbreaker/issues/new?template=1-bug.yml)**:
it is the most useful thing you can do for the project.

## Known issues

- **vJoy can crash Windows (blue screen) when a program opens every device on the PC.** The known case is searching the
  whole disk from Git Bash, MSYS2 or Cygwin, for example with `find /`. The bug is in the vJoy driver, and the newest
  signed version has it too, so Yawbreaker cannot avoid it. With vJoy installed, search inside a folder instead
  (`find /c/Users`) and stay out of `/proc`. Playing with Yawbreaker does not cause it.
- If you only use a virtual Xbox controller, you don't need vJoy: untick it in the installer.

## Built on Joystick Gobloon

Yawbreaker is a modified version of [Joystick Gobloon](https://github.com/h0useRus/JoystickGobloon) by Denis
Ibragimov, changed since December 2026. The mapping engine, the game bindings and much more are their work. Its
[documentation](https://h0userus.github.io/joystick-gobloon/learn.html) explains most of what you see here, and
both programs open each other's profiles. Please report Yawbreaker problems
[here](https://github.com/lambertoalmonacil/Yawbreaker/issues), not to Joystick Gobloon.

Yawbreaker adds the Controllers page, the phantom press filter, recentering, keystroke recording for macros, profiles
that survive a change of USB port and its own look.

## Building from source

```sh
cargo run -p joystick-gobloon        # debug build
cargo test --workspace
```

`cargo build --release` gives `target/release/Yawbreaker.exe`. Rust is pinned in
[`rust-toolchain.toml`](rust-toolchain.toml). See the [contribution guide](.github/CONTRIBUTING.md).

## Credits

[HidHide](https://github.com/nefarius/HidHide) and [ViGEmBus](https://github.com/nefarius/ViGEmBus) by Benjamin Höglinger-Stelzer (Nefarius),
[vJoy](https://github.com/shauleiz/vJoy) by Shaul Eizikovich (2.1.9.1 build by
[Justin Shafer](https://github.com/jshafer817/vJoy)), [Joystick Gremlin](https://github.com/WhiteMagic/JoystickGremlin)
by Lionel Ott, [x56-throttle-ghosting-fix](https://github.com/Lofwyr-ch/x56-throttle-ghosting-fix) by Lofwyr
and [tinyasr](https://github.com/dkaraush/tinyasr) by dkaraush. Product pictures belong to their
manufacturers. Yawbreaker is not affiliated with any of them.

## License

[GNU GPL 3.0](LICENSE) or later. Parts by others: [third-party notices](assets/THIRD-PARTY-NOTICES.txt).
