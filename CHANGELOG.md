# Changelog

The code of the versions before 2.0 is not in this repository.

## 2.0.0

- New program, written in Rust. Next to the clock it used 1.3 MB of memory, against 9.1 MB of 1.1.2 on the same PC.
- One window instead of a panel: a list that opens next to the clock, grows with the devices and scrolls when there are many. The top line says what to do: "Charge the G915 TKL today".
- Each device shows until when its battery lasts at your pace.
- Warnings at the limit of each device and once more at 5%, even over a full-screen game.
- Level in steps (empty, low, medium, full) for XInput controllers, shown as such and never as a made-up number.
- Drawings for mouse, headset, keyboard, controller, speaker, earbuds and watch, in the window and next to the clock.
- Eight themes. Obsidian, the default, and Copper are new; Dracula, Gruvbox, Tokyo Night, SynthWave 84, Blackout and White stay.
- The whole window works with the keyboard and with a screen reader.
- Updates: looks for a new version at most once a day, when the window opens, and installs it only when asked, after checking the SHA-256.
- Installer in Portuguese and English. Needs 64-bit Windows.
- Names, limits, icon choices, language, theme and start with Windows come from 1.x. A theme that left becomes Obsidian or White.
- Gone: the three layouts, the 24-hour chart, the separate critical limit and 19 themes.

## 1.1.2

- Tray icons keep a contrast of at least 3:1 with the taskbar, light or dark, in every theme, and redraw when Windows switches mode.
- Game tiles: the number leads and the device art moved to the top right corner, so they no longer overlap.
- Mixing desk: names take up to two lines instead of being cut, and the default window is 24 px taller so the whole 24 h chart shows.
- The line under the tabs is continuous, and Detect devices is a quiet button unless the monitor is stopped.
- The panel keeps only a title-bar-sized logo in memory instead of the full 1254 px image.

## 1.1.1

- The Mixing desk channels are shorter (224 px), so the selected device's 24 h chart shows in the default window without scrolling.
- Hovering a device shows its full name, level and status; the sort button has a tooltip.
- Board: larger status labels (8.25 pt), sub lines and column titles (8.5 pt), a darker level colour on critical rows in light themes, and column widths rebalanced.
- Removed the unused legacy MingCute icon files, old design mock-ups and release notes of 0.3.3 and 0.6.0.

## 1.1.0

- Three Overview layouts, chosen on first run and changed in Appearance: Mixing desk (vertical 20-segment LED channels, peak light on the lowest), Game tiles (big number, status line and bar; critical tiles turn red) and Departure board (a table sorted by when each battery runs out, with status labels).
- The selected device's details (24 h chart, tray toggle, alert limits, rename) sit under any layout. Arrow keys, Home and End move between devices.
- Appearance replaces Themes: layout cards on top, themes filtered into dark and light, each tile drawn in the chosen layout.
- Automatic theme: one dark and one light theme that follow Windows app mode, in the panel and the tray.
- 13 new themes (25 in all): One Dark, Monokai, Solarized Dark and Light, GitHub Dark and Light, Everforest, Kanagawa, Ayu Mirage, Rosé Pine Dawn, Cyberpunk, Terminal Green and Outrun.
- Tray icon style: ring (device art inside a level ring, the default), number or battery.
- Quiet during games: low notices wait while a full-screen game, video or presentation runs (`SHQueryUserNotificationState`); critical notices still show, held ones appear afterwards if still relevant.
- The tray preview is drawn in the chosen layout's style.
- Settings regrouped into General, Alerts, Tray and About; the language is a menu.
- `scripts/screenshots.ps1` captures the first-run chooser, every layout in four themes, the previews in each layout and a sheet of the tray icon styles.

## 1.0.0

- New look built around raid frames: every device row fills up to its battery level in the theme's level colour and ends in a bright edge that steps around the text. Name, details and level sit on top.
- The lowest device is outlined in its level colour and named in the page summary.
- State no longer depends on colour alone: charging frames show a bolt and a slow sweep, critical frames an alert icon and a pulsing outline, unavailable readings a dashed outline, and XInput levels their four steps.
- Animations stop when Windows "Animation effects" is off, when the panel is minimised or hidden, and when nothing is charging or critical.
- The tray preview and the low battery notice use the same frame.
- Settings rows are grouped like Windows 11 Settings, and descriptions wrap instead of being cut off.
- Theme tiles preview three frames in their own palette. Tray menu items get a rounded highlight. Semibold Segoe UI for headings and levels.
- `scripts/screenshots.ps1` saves the panel (`--demo --capture <folder>`), tray preview and notice as PNG files.

## 0.6.0

- Battery alerts and low/critical limits now work for every device with a percentage, not only the two receivers. Alerts rearm while charging.
- Optional single tray icon that shows the lowest battery level as a number.
- Device cards show a 24-hour battery chart with a projection of when the battery runs out. Readings are kept for 7 days in `%LOCALAPPDATA%\Volti\battery-log.json`.
- Experimental readers for Logitech HID++ 2.0 devices (Unifying, Bolt, Lightspeed, cable and Bluetooth) and Sony DualShock 4 / DualSense controllers.
- GitHub Actions builds the Windows executables, runs the checks and publishes the portable ZIP as an artifact.
- Rebuilt the panel: resizable window that remembers its position, fixed tabs, a summary of devices and the lowest level, sorting, and one card style for every device with options shown inline.
- Device cards show the connection, last reading, remaining time or charging state, and support inline renaming with F2.
- Settings are grouped into General, Language, Devices and About, with switches, a language picker, a manual update check and a shortcut to the Windows taskbar settings.
- Theme tiles preview each palette and its battery colours. Added keyboard shortcuts and focus outlines.
- The tray menu lists every device reading. The tray preview shows remaining time.
- Split the source into `src/Shared`, `src/Monitor` and `src/Panel`. Each executable now contains only its own code. Translations moved to `assets/lang/*.json`.
- Added parser and state checks (`scripts/test.ps1`, `scripts/check.sh`) and a `--demo` panel mode.
- The updater also accepts the release list format returned on Mono, requests TLS 1.2 and reports errors from a manual check. The installer restarts the monitor after an in-app update and skips the uninstaller for portable updates.

## 0.5.0

- Uses solid theme backgrounds, eases navigation transitions, and caps each batched history write at 64 KiB.

- Added tray hover previews, device aliases, Rosé Pine and Catppuccin Macchiato themes, outline device icons and an option to turn off alerts.

- Compact device panel with scalable mouse and headset icons.
- Added themed battery alerts, compact controls for battery thresholds and a Blackout theme.
- Remaining battery time learned from local percentage readings.
- Optional updates from stable GitHub releases, with release highlights and SHA-256 verification.

## 0.4.2

- The panel clears readings when the monitor stops and can restart it. Device cards show the time of the last battery observation to the minute.
- USB discovery runs after hardware changes and retries every minute. Shared mouse collections are matched by Windows container, and HyperX receivers are queried independently with cancellable feature requests.
- Synapse skips expired or malformed timestamps, honors explicit disconnect snapshots and caches bounded log tails.
- Packaging checks both executable versions against the application manifest. The installer, source and portable ZIPs are grouped by version.

## 0.4.1

- Updated the device panel with top navigation and Dracula as the default theme.
- Fixed button rendering and aligned the Options control on device cards.
- Improved the Windows taskbar icon.

## 0.3.3

- Rebuilt the panel around the GymOrganizer palette, header card and bottom navigation. Existing theme preferences carry over and newly created profiles use the GymOrganizer theme.
- Added local Razer Synapse 3 and 4 log readers, including charging and per-device tray indicators.
- Added experimental HyperX Pulsefire Haste 2 Wireless battery reading and a diagnostic card for the original PS4 Stinger.
- Kept discovered readings and Bluetooth cards synchronized between the tray monitor and panel. Added level icons for discovered devices.
- Recorded NGENUITY inspection results and protocol sources in the third-party notices and source package.
- Fixed Bluetooth card sizing, startup localization and empty Synapse snapshots in the rebuilt panel.

## 0.3.2

- Rounded and aligned the window, cards, navigation and theme tiles. Added Dracula.
- Detects the original HyperX Cloud Stinger Wireless PS4 receiver (0951:16DA). Battery reading is pending protocol verification.

- Compact device overview and tray icons driven by valid readings. Manual detection also discovers reconnected USB receivers.

## 0.3.1

- Added battery queries for Cloud Stinger 2 Wireless and three Cloud Stinger Core Wireless receivers. Physical validation in Volti is pending.
- Added a tray shortcut to Windows taskbar settings.

## 0.3.0

- Matched the device panel scrollbar to the active theme and added a Frutiger Aero palette.
- Added passive receiver readers for Attack Shark R1, X6, X11 and X11 SE, DELUX M600 Pro, Rapoo MT760 Mini and JBL Quantum 910 Wireless.
- Show receiver cards and tray entries after a valid battery percentage. The new readers send no HID requests and use no external runtime dependencies.
- Credited protocol sources in THIRD_PARTY_NOTICES.md. Physical validation of the new readers in Volti is pending.

## 0.2.0 · November 20, 2026

### ⚡ Lighter in the background

- Split Volti into a persistent tray monitor and a separate interface process.
- Open the panel directly from the tray. Closing it releases the interface process while battery monitoring and notifications continue.
- Approximately **60% lower private RAM use in tray-only mode** in a local measurement, dropping from 61.6 MiB with both processes open to 23.9 MiB after closing the panel. This compares open-panel and idle modes in 0.2.0. Actual savings vary by system.

### 🔵 Bluetooth and tray controls

- Added Bluetooth battery discovery for devices that expose their battery percentage through Windows device properties.
- Added a **Detect devices** button and automatic Bluetooth refresh every minute.
- Added a saved **Show in tray** checkbox beside each device.
- Keep a Volti tray icon available when all device icons are hidden.

### 🌐 Simplified Chinese

- Added **简体中文** alongside English and Brazilian Portuguese.
- Translate panel labels, device status messages, settings and notifications.

### ✨ Interface improvements

- Fixed the off-center settings gear with a larger, centered graphic.
- Improved rounded card borders and strengthened the frosted appearance.
- Replaced percentage spinners with themed, rounded selectors offering 10% steps and typed values.
- Improved theme interaction colors and status text sizing.
- Added a small, clickable **tutsgita** GitHub link.
- Preserve current readings when reopening the panel and bring the existing panel forward on repeated tray clicks.

### Compatibility notes

- Bluetooth availability depends on the device and the battery property exposed by Windows. Physical Bluetooth battery validation remains pending.
- Custom low and critical alerts currently apply to the DELUX and JBL USB receiver readers.
- Windows executables are unsigned.

## 0.1.0-preview.1

- Initial public preview with DELUX M800 Mini and JBL Quantum 650 receiver readers.
- Added per-device battery alerts, four themes, English and Portuguese, a Windows installer and a portable package.
