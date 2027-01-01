# Code signing policy

Yawbreaker's releases are **not signed** yet, so Windows SmartScreen may warn on the first start
(*More info > Run anyway*).

The files on the [Releases page](https://github.com/lambertoalmonacil/Yawbreaker/releases) are built from the source
code in this repository by GitHub Actions ([release.yml](../.github/workflows/release.yml)); nothing is built on a
personal computer. The SignPath steps in that workflow come from Joystick Gobloon and do not run without its key.

The installer also carries the HidHide and vJoy driver installers. They are third-party open source
projects (MIT), downloaded from their official releases with a pinned SHA-256 and signed by their own
authors; this project does not sign them.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically
requested by the user or the person installing or operating it.

Yawbreaker works on the local computer: it reads game controllers, talks to the locally installed
HidHide and vJoy drivers and stores its settings and log in `%APPDATA%\Yawbreaker`. Links in the
*About* page open in the web browser only when you click them.

Network access happens only in these cases:

- **Update check**: on startup (unless *Check for a new version on every start and tell me* is switched off in Settings) and when you press *Check for updates* in *About*, it asks `api.github.com` for the latest release
  of this project and, when there is a newer one, asks before downloading it from GitHub and installing it.
- **Controller pictures**: when a connected controller has no picture, the Input viewer reads the list of
  pictures from this repository on `raw.githubusercontent.com`; a picture itself is downloaded only when you
  press *Download picture*.
- **Downloads you start**: speech recognition models from the tinyasr repository, voices and the voice
  library from the sherpa-onnx releases (Settings → Voice), all on GitHub.
- **OSC** (Settings → Panels), only when you turn it on: it listens on the UDP port you choose (this PC only,
  or the local network if you pick that) and sends OSC messages only to the hosts your profile names.

No personal data, telemetry or usage statistics are sent; the servers above see an ordinary request with the
app version as user agent.
