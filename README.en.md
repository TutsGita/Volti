<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/hero-en-dark.webp"><img src="docs/hero-en-light.webp" alt="Volti. Go wireless. Stay charged. The Volti window next to the Windows clock lists a keyboard, a mouse, a controller, earbuds and a headset, with the level of each one." width="816"></picture>
</p>

<p align="center">
  Volti shows the battery of everything wireless next to the Windows clock<br>and tells you what to charge first.
</p>

<p align="center">
  <a href="https://github.com/TutsGita/Volti/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/download-en-dark.webp"><img src="docs/download-en-light.webp" alt="Download for Windows" width="248"></picture></a>
</p>

<p align="center">
  Free and open source, for Windows 10 and 11<br>
  <a href="#devices">Devices</a> · <a href="#how-to-use">How to use</a> · <a href="#privacy">Privacy</a> · <a href="README.md">Português</a>
</p>

<br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/lasts-en-dark.webp"><img src="docs/lasts-en-light.webp" alt="Tells you how long it lasts. Volti learns your pace and shows which day each battery will make it to: Galaxy Buds2 until Saturday, Quantum 650 until Thursday." width="816"></picture>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/game-en-dark.webp"><img src="docs/game-en-light.webp" alt="Warns you even mid-game. At 5%, the card shows over the game and never steals a click." width="406"></picture>
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/device-en-dark.webp"><img src="docs/device-en-light.webp" alt="Every device, your way. Pick when to be warned, its name and whether it sits by the clock." width="406"></picture>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/themes-en-dark.webp"><img src="docs/themes-en-light.webp" alt="Eight themes. Or match your Windows, light or dark." width="816"></picture>
</p>

## Devices

| Device | How Volti reads it | Checked |
| --- | --- | --- |
| **DELUX M800 Mini** | USB receiver | **Yes** |
| **JBL Quantum 650** | USB receiver | **Yes** |
| Bluetooth earbuds, speakers, keyboards and mice | Battery reported to Windows | Not yet |
| Logitech | Receiver, cable or Bluetooth | Not yet |
| PlayStation: DualShock 4 and DualSense | Cable or Bluetooth | Not yet |
| Xbox and other XInput controllers | Approximate level | Not yet |
| Razer | With Synapse 3 or 4 open | Not yet |
| HyperX Cloud Stinger 2, Stinger Core and Pulsefire Haste 2 | USB receiver | Not yet |
| JBL Quantum 910 | USB receiver | Not yet |
| Attack Shark R1, X6, X11 and X11 SE | USB receiver | Not yet |
| DELUX M600 Pro and Rapoo MT760 Mini | USB receiver | Not yet |

"Yes" is a reading checked with the device in hand. "Not yet" is one that passes the tests with recorded data and waits for somebody who owns the device. The original HyperX Cloud Stinger, for PS4, shows up in the list without its level.

**Do you own one of these, or is yours missing?** [Tell us](https://github.com/TutsGita/Volti/issues/new/choose).

## How to use

1. [Download the Setup](https://github.com/TutsGita/Volti/releases/latest) and install it. It does not ask for an administrator.
2. Turn your devices on. They show up by themselves near the clock.
3. Click the icon to open the list, and a device to change its options.

No icon? Look behind the small arrow next to the clock and drag it out. The whole window works with the keyboard and with a screen reader, in English, Portuguese and Chinese.

## Privacy

No account, no ads and no telemetry. The levels of your devices stay on your computer. Volti only goes online to look for a new version here on GitHub, at most once a day, when you open the window. It never installs anything without your click.

## More details

<details>
<summary><b>Windows said "unknown publisher"</b></summary>
<br>

The program has no paid signature, so Windows may show this the first time. To check the file, compare its SHA-256 with `SHA256SUMS.txt` on the [release page](https://github.com/TutsGita/Volti/releases/latest).

</details>

<details>
<summary><b>Use it without installing</b></summary>
<br>

Download `portable.zip` from the [release page](https://github.com/TutsGita/Volti/releases/latest), unpack the folder and open `Volti.exe`. It needs 64-bit Windows 10 (version 1607 or newer) or 11.

</details>

<details>
<summary><b>I already use Volti 1</b></summary>
<br>

Update from the program itself or install over it. Names, limits and start with Windows are kept. The three layouts, the 24-hour chart and some of the themes are gone.

</details>

<details>
<summary><b>How heavy it is</b></summary>
<br>

| Memory | Volti 1.1.2 | Volti 2.0 |
| --- | --- | --- |
| Only next to the clock | 9 MB | **1.3 MB** |
| With the window open | 22 MB | **4 MB** |

Measured in January 2027 on Windows 11, twice for each version, with a mouse and a headset.

</details>

<details>
<summary><b>Where settings and history are kept</b></summary>
<br>

Settings are in `HKEY_CURRENT_USER\Software\Volti` and the history is in `%LOCALAPPDATA%\Volti`. The uninstaller leaves both, in case you come back. Delete them if you like. The history includes the identifier of each device, so do not post those files.

</details>

<details>
<summary><b>Build it</b></summary>
<br>

It needs [Rust](https://rustup.rs) for Windows. No library other than `windows-sys`.

```powershell
cargo test
cargo build --release
cargo run --features demo -- --devices 5   # sample devices
.\scripts\package.ps1                      # installer and zips (with Inno Setup 6)
```

The look and the rules of the interface are in [DESIGN.md](DESIGN.md) (in Portuguese).

</details>

## License

Free software under the [GNU AGPL 3.0](LICENSE) (`AGPL-3.0-only`): whoever redistributes it has to offer the corresponding source. The protocols and references of Joule, OpenMouse, Halo Battery, HyperBatteryMonitor, Solaar, Linux `hid-playstation`, Razer Battery Widget and others are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). What changed in each version is in [CHANGELOG.md](CHANGELOG.md).

<sub>The windows in the pictures are drawn by Volti itself, with sample devices. The brands mentioned belong to their owners, and Volti is not connected to them.</sub>
