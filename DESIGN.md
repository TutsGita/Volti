# Design

Volti 1.1 "three layouts". A Windows 11 tray utility in Operate mode: precise and quiet, with one signature move per layout.

## Thesis

The user picks how their devices read at a glance. The first time the panel opens, a chooser covers the pages and offers three layouts; Appearance changes it later. Each layout puts urgency first in its own way:

- **Mixing desk** (`mixer`): every device is a channel strip with a vertical LED meter. The lowest one lights its peak LED.
- **Game tiles** (`tiles`): a grid of tiles with a big number, like a console quick panel. A critical tile turns red.
- **Departure board** (`board`): a timetable sorted by when each battery runs out, with the status as a label.

The selected device's detail (header, 24 h chart, tray toggle, alert limits, rename) sits under every layout, so the options are the same whatever the look.

## Colors

The palette is the user's theme (`src/Shared/Theme.cs`, 25 themes, Dracula default). Each theme gives seven colours; everything else is derived with `Theme.Mix`:

| Role | Source |
| --- | --- |
| Window ground | `Surface` |
| Channel, tile, board card, setting group, menu hover | `Card` (hover/selected: `Mix(Card, Ink, 0.04)`) |
| Text | `Ink`; secondary text `DeviceLook.Muted` = `Mix(Card, Ink, 0.66)` on cards, `Theme.Muted` on the ground |
| Hairlines | `Theme.Line` = `Mix(Card, Ink, 0.14)`; card outline `Mix(Card, Ink, 0.10)` |
| Level colour | `ThemeInfo.Battery(p)`: `Low` → `Medium` → `High` across 0-50-100 % |
| Unlit LED, empty bar | `Mix(Card, Ink, 0.09)` (0.10 on light themes) |
| Critical tile and board row | `Mix(Card, Low, 0.20)` dark themes, `0.12` light |
| Accent | Selection in choosers, keyboard focus, primary button, toggles, tabs, segmented control. Never a battery state. Black and White themes use the Windows accent. |

The automatic theme keeps a dark and a light theme (`ThemeDark`, `ThemeLight`) and follows `AppsUseLightTheme`; `Theme.SavedName` resolves which one is active.

## Typography

Segoe UI family only (ships with Windows). `UiFont.Semibold` uses Segoe UI Semibold, falling back to bold Segoe UI.

| Use | Face | Size (pt) |
| --- | --- | --- |
| Page title | Semibold | 16 |
| Tile number | Semibold | 20 |
| Tile level word that does not fit at 20 | Semibold | 13 |
| Detail level | Semibold | 18 |
| Channel number, board time and level | Semibold | 11 |
| Detail name | Semibold | 11 |
| Setting title, section label, layout card title | Semibold | 10 |
| Tabs | Semibold | 9.75 |
| Tile and board device name | Semibold | 9.5 |
| Body, buttons | Regular | 9.5 |
| Sub lines, channel names | Regular | 8.5 |
| Board column titles | Semibold | 8.5 |
| Status labels | Semibold | 8.25 |

Labels and section titles are sentence case, never upper case with tracking.

## Painters (`src/Shared/DeviceLook.cs`)

Shared by the panel and the tray so the preview matches the panel. `FrameModel` (`src/Shared/FrameModel.cs`) carries what any layout shows: name, short name, level, connection, one-line status (`Sub`), when it runs out (`Ends`, `EndsIn`, `EndsAt`), `DeviceStatus` and the alert flags.

- **Channel strip** (`PaintStrip`): 50-76 px wide, 224 px tall, 7 px radius. Peak LED (7 px) on top, number with bolt or alert glyph, a 20-segment meter whose lit cells take the colour of the level they stand for (red at the foot, green at the top), then the device art and the short name on up to two lines. Approximate levels get four tick marks. Charging: one brighter cell climbs the lit part.
- **Tile** (`PaintTile`): 104 px tall in two columns (three from 600 px), 8 px radius. Number at 20 pt top left, device art top right with the bolt or alert beside it, name, status line, and a 4 px bar along the foot. No reading: a 64 px full-width outlined tile.
- **Board row** (`PaintBoardRow`): 54 px rows under a 32 px column header on one card; columns are runs-out time (68 px), device, level (50 px) and status label (88 px). Rows that need attention get a tint and a 3 px bar on the left. Sorted by run-out time, then charging, learning, approximate and no reading. Header and rows each paint their slice of the card, like setting groups.
- **Status label** (`PaintChip`): 20 px, 4 px radius. Critical is solid in the level colour; OK, Low and Charging are soft (`Mix(Card, level, 0.18)` with level-colour text); Learning is neutral; Offline is outlined only.
- **Outlines**, by priority: keyboard focus (2 px accent), critical (pulsing level colour), selected (`Mix(Card, Ink, 0.45)`), lowest device (level colour), no reading (dashed), hover.
- **Tray preview** (`PaintPreview`): mixer → a channel on its side (320 × 72) with a horizontal LED row; tiles → one tile (240 × 104); board → one row on a card (420 × 60).
- **Thumbnails** (`PaintThumbnail`): text-less schematics of each layout with fixed sample levels, for the chooser, the Appearance cards and the theme tiles.

## Tray icons

`Settings.TrayIconStyle`: **ring** (default; device art inside a 3.5 px arc filled to the level, a dot while charging; the single icon shows the number), **number** (the number over a level bar) or **battery** (a cell that fills up, white bolt while charging). Devices without a percentage always show their art in grey. The level colour is shaded by `Theme.Legible` until it reaches 3:1 on the Windows taskbar, which is light or dark on its own (`SystemUsesLightTheme`).

## Motion

Two moments: the charging sweep (one bright LED climbing the meter, or a band along the tile bar; 1.2 s ease-out every 2.8 s) and the critical pulse (1.6 s cosine on the outline or the board's left bar). Nothing else animates except the detect spinner. Motion runs only while the panel is visible and not minimised, something is charging or critical, and Windows "Animation effects" is on (`Win32.AnimationsEnabled`).

## Components

- **Buttons** (`FlatButton`): 34 px, 6 px radius. Primary = accent fill, at most one per page (Detect devices is Secondary while the monitor runs); Secondary = `Mix(Card, Ink, 0.06)`, with a hairline when it sits straight on the ground; Subtle = transparent until hover or selected.
- **Toggle**: 46 × 26 pill, accent when on.
- **Segmented** (icon style, dark/light filter): 32 px track `Mix(ground, Ink, 0.07)`, selected option filled with the accent; arrow keys move the choice.
- **Layout card**: full (chooser: thumbnail, title, description, 108 px) or compact (Appearance: thumbnail and title); accent outline and check badge when selected.
- **Stepper**: minus and plus glyph buttons around a typed value, 5-point steps.
- **Setting groups**: consecutive rows of one section join into one card; only the first and last rows are rounded; 1 px separators inset 16 px. Descriptions wrap. Sections: General, Alerts, Tray, About.
- **Tabs**: Overview, Settings, Appearance; text and glyph, 3 px accent underline on the selected tab.
- **Tray menu**: themed, selected item gets an inset 5 px rounded highlight.
- **Battery notice**: 368 × 88 card with the level fill, 2 px outline in the alert colour, alert glyph, closes after 6.5 s or on click. Low notices wait while `SHQueryUserNotificationState` reports a full-screen game, busy app or presentation.

## Verifying

`./scripts/screenshots.ps1 -OutputPath build/screenshots` saves the chooser, every layout in four themes plus one with the detail open, Settings, Appearance, the tray preview in each layout, the notice, and a sheet of the tray icon styles on dark and light taskbars. Check them before a release; regenerate `docs/preview-panel.png` from `overview-mixer-detail`, `overview-tiles-dracula`, `overview-board-dracula` and `appearance`.
