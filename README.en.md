<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/hero-en-dark.png">
    <img src="docs/hero-en-light.png" alt="Volti: the battery of everything wireless, next to the clock. The window lists a keyboard, a mouse, a controller, earbuds and a headset with the level of each one." width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/TutsGita/Volti/releases/latest"><img src="docs/download-en.png" alt="Download for Windows" width="214"></a>
</p>

<p align="center">
  <a href="https://github.com/TutsGita/Volti/releases/latest"><img alt="Version" src="https://img.shields.io/github/v/release/TutsGita/Volti?label=version&color=8A5CF5"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-3d6fb6">
  <a href="LICENSE"><img alt="AGPL-3.0 license" src="https://img.shields.io/badge/license-AGPL--3.0-5b6470"></a>
</p>

<p align="center">
  <a href="#download">Download</a> · <a href="#devices">Devices</a> · <a href="#how-to-use">How to use</a> · <a href="README.md">Português</a>
</p>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/notice-en-dark.png">
  <img src="docs/notice-en-light.png" alt="Volti warning: Quantum 650 at 5%. Charge it now." width="332" align="left" hspace="12">
</picture>

### Warns you before it runs out

You choose the limit for each device. At 5%, the warning shows even over a game, without stealing the click.

<br clear="left">

Volti also learns your pace and tells how long each battery will last: "until Thursday", "about 2 weeks".

## Devices

| Device | How Volti reads it | Status |
| --- | --- | --- |
| DELUX M800 Mini | USB receiver | **Checked on a real device** |
| JBL Quantum 650 | USB receiver | **Checked on a real device** |
| Bluetooth earbuds, speakers, keyboards and mice | The level the device reports to Windows | Waiting for confirmation |
| Logitech | Unifying, Bolt, Lightspeed, cable and Bluetooth | Waiting for confirmation |
| PlayStation: DualShock 4 and DualSense | Cable or Bluetooth | Waiting for confirmation |
| Xbox and other XInput controllers | Approximate level: empty, low, medium or full | Waiting for confirmation |
| Razer | Through Synapse 3 or 4, while it is open | Waiting for confirmation |
| HyperX Cloud Stinger 2, Stinger Core and Pulsefire Haste 2 | USB receiver | Waiting for confirmation |
| JBL Quantum 910 | USB receiver | Waiting for confirmation |
| Attack Shark R1, X6, X11 and X11 SE, DELUX M600 Pro, Rapoo MT760 Mini | USB receiver | Waiting for confirmation |

"Waiting for confirmation" means that the reader passes its tests with recorded data, but nobody has checked it with the device in hand yet. The original HyperX Cloud Stinger for PS4 shows in the list without a battery level.

Do you have one of these? [Tell us if it worked](https://github.com/TutsGita/Volti/issues/new/choose). Yours does not show up? [Use the same form](https://github.com/TutsGita/Volti/issues/new/choose).

## How to use

1. Download the **Setup** and install it. It does not ask for an administrator.
2. Turn on your devices. They show up next to the clock by themselves.
3. Click the icon to open the list. Click a device to choose when to be warned, rename it or hide its icon.

**Settings** has start with Windows, warnings, the kind of icon, eight themes and the language: Portuguese, English or Chinese. The whole window works with the keyboard and with a screen reader.

If you do not see the icon, look behind the little arrow next to the clock and drag it out.

## Download

| File | For whom |
| --- | --- |
| [`Volti-x.y.z-Setup.exe`](https://github.com/TutsGita/Volti/releases/latest) | Installs for your user and updates when you ask |
| [`Volti-x.y.z-portable.zip`](https://github.com/TutsGita/Volti/releases/latest) | Nothing to install: unpack the folder and open `Volti.exe` |

It needs 64-bit Windows 10 (version 1607 or later) or 11.

The program has no paid signature, so Windows may say "unknown publisher" the first time. To check the file, compare its SHA-256 with `SHA256SUMS.txt` on the same page.

**Already using Volti 1?** Update from the program itself. Names, limits and start with Windows are kept. The three layouts, the 24-hour chart and some of the themes are gone.

## Light

| Memory | Volti 1.1.2 | Volti 2.0 |
| --- | --- | --- |
| Only next to the clock | 9.1 MB | **1.3 MB** |
| With the window open | 22 MB | **4 to 5 MB** |

Measured in January 2027 on Windows 11, twice for each version, with one mouse and one headset.

## Privacy

There is no account, no ads and no telemetry. The levels stay on your computer. The only thing Volti looks for on the internet is a newer version here on GitHub, at most once a day and only when you open the window. It never installs anything without your click.

Settings are in `HKEY_CURRENT_USER\Software\Volti` and the history in `%LOCALAPPDATA%\Volti`. The uninstaller leaves both in case you come back. Delete them if you like. The history includes the identifier of each device, so do not post those files.

## Build

You need [Rust](https://rustup.rs) for Windows. The only library is `windows-sys`.

```powershell
cargo test
cargo build --release
cargo run --features demo -- --devices 5   # sample devices
.\scripts\package.ps1                      # installer and ZIPs (with Inno Setup 6)
```

The look and the rules of the interface are in [DESIGN.md](DESIGN.md), in Portuguese.

## License and credits

Volti is free software under the [GNU AGPL 3.0](LICENSE) (`AGPL-3.0-only`). Whoever redistributes it has to offer the matching source code.

The protocols and references from Joule, OpenMouse, Halo Battery, HyperBatteryMonitor, Solaar, Linux `hid-playstation`, Razer Battery Widget and others are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The changes of each version are in [CHANGELOG.md](CHANGELOG.md).

<sub>The pictures are drawn by Volti itself, with sample devices. The brands belong to their owners, and Volti has no connection with them.</sub>
