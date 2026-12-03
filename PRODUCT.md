# Product

<!-- impeccable:product-schema 1 -->

## Platform

windows

Native Windows 10/11 desktop app (WinForms on .NET Framework 4.8, every control owner-drawn with GDI+). Not web, not a wrapper.

## Users

People with several wireless peripherals (mouse, headset, earbuds, game controllers) on one Windows PC, mostly gamers and heavy desk users. They glance at battery levels from the tray in a few seconds, and only open the panel to check a trend, rename a device, tune alerts or switch theme. The job: never be surprised by a dead mouse or headset mid-session.

## Product Purpose

Volti shows the battery of every wireless device next to the Windows clock, from many vendor protocols (Bluetooth GATT, Logitech HID++, Razer Synapse logs, HyperX, JBL, 2.4 GHz receivers, PlayStation/Xbox controllers) in one place, without the vendors' heavy apps. Success: the right number is visible at a glance and a warning arrives before the device dies.

## Positioning

One small, local, telemetry-free tray app that reads many vendor protocols directly, instead of one bloated companion app per brand.

## Operating Context

- Two processes: `Volti.exe` (tray monitor, always running, starts with Windows) and `Volti.UI.exe` (the panel, opened on demand).
- Tray: one icon per device or a single icon with the lowest level; hover preview; right-click menu listing every reading.
- Battery alerts as themed toast-like notices with per-device low/critical limits; low notices wait during full-screen games and presentations.
- Panel pages: Overview (devices in one of three layouts: mixer, tiles or board, plus the selected device's 24 h chart, projection and options), Settings, Appearance (layout and themes). First run asks for a layout. `--demo` mode renders synthetic devices.
- Languages: Portuguese (Brazil), English, Simplified Chinese (`assets/lang/*.json`).

## Capabilities and Constraints

- .NET Framework 4.8 and `csc.exe` only; no NuGet, no WPF/WinUI. Build: `scripts/build.ps1`; checks: `scripts/test.ps1`; release: tag `vX.Y.Z` triggers `.github/workflows/release.yml` (needs `docs/release-X.Y.Z.md` and matching `AppInfo.cs`).
- Fonts limited to what ships with Windows (Segoe UI family, Segoe UI Variable on Windows 11).
- DPI-aware through `Dpi.S`.
- Settings stored in the registry/`%LOCALAPPDATA%\Volti`.

## Brand Commitments

- Name "Volti" and its existing icon (`assets/Volti.ico`, `assets/volti-icon.png`).
- All 12 original themes stay available (Dracula default, Black, White, Gruvbox, Nord, Frutiger Aero, Blackout, Rosé Pine, Catppuccin Macchiato, Catppuccin Latte, SynthWave 84, Tokyo Night), plus the 1.1 packs: code editors, nature and neon (25 in all). Confirmed by the user on 2026-12-02.
- Release notes and README in Portuguese (Brazil).

## Evidence on Hand

- `docs/preview-panel.png` (1.1 layouts; regenerate with `scripts/screenshots.ps1`), `docs/banner.png` (logo).
- No testimonials, download counts or benchmarks: do not invent them.

## Product Principles

1. Glance first: the number and its urgency must read in under a second, in the tray and in the panel.
2. Quiet until it matters: no motion or colour without a job; alerts are the loud moment.
3. Local and honest: show reading age and confidence (approximate levels, learning estimates) instead of fake precision.
4. Native citizen: behave like a Windows 11 utility (Mica-like calm, keyboard, DPI, focus outlines).

## Accessibility & Inclusion

Keyboard navigation and visible focus on every control; accessible names on owner-drawn controls; battery state never conveyed by colour alone (number + icon).
