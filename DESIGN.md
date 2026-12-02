# Design

Volti 1.0 "raid frames". A Windows 11 tray utility in Operate mode: precise and quiet, with one signature move.

## Thesis

The device list is a party roster. Each device is a full-width health frame whose fill **is** the battery level, so the whole list reads at a glance, like party frames in a game. It replaces the generic rounded card with a thin progress bar under the text.

## Palette

The palette is the user's theme (`src/Shared/Theme.cs`, 12 themes, Dracula default). Each theme gives seven colours; everything else is derived with `Theme.Mix`:

| Role | Source |
| --- | --- |
| Window ground | `Surface` |
| Frame, setting group, menu item hover | `Card` (hover: `Mix(Card, Ink, 0.04)`) |
| Text | `Ink`; secondary text `Mix(Card, Ink, 0.72)` on frames, `Theme.Muted` on the ground |
| Hairlines | `Theme.Line` = `Mix(Card, Ink, 0.14)`; frame outline `Mix(Card, Ink, 0.12)` |
| Level colour | `ThemeInfo.Battery(p)`: `Low` → `Medium` → `High` across 0-50-100 % |
| Frame fill | `Mix(Card, level, 0.27)` dark themes, `0.22` light themes |
| Accent | Selection, keyboard focus, primary button, toggles, tabs. Never a battery state. Black and White themes use the Windows accent. |

## Type

Segoe UI family only (ships with Windows). `UiFont.Semibold` uses Segoe UI Semibold, falling back to bold Segoe UI.

| Use | Face | Size (pt) |
| --- | --- | --- |
| Page title | Semibold | 16 |
| Frame level number | Semibold | 17 |
| Frame name, approximate level ("Médio") | Semibold | 10.5 |
| Setting title, section label | Semibold | 10 |
| Tabs | Semibold | 9.75 |
| Body, buttons | Regular | 9.5 |
| Frame details | Regular | 8.75 |

Section labels are sentence case, never upper case with tracking.

## The raid frame (`src/Shared/RaidFrame.cs`)

- 60 px tall in the panel (64 in the tray preview), 7 px radius, 6 px gap between frames.
- Columns shared by every frame: icon (24 px, in the level colour) at 14 px, name and details at 50 px, level number right-aligned before the chevron.
- Fill from the left edge to the level, ending in a 2 px edge in the level colour. The edge steps around every text box it meets (`ExcludeText`), so it never crosses a letter.
- States, each carried by shape as well as colour:
  - **Lowest** (2+ devices with a percentage): 1.5 px outline in its level colour; named in the page summary.
  - **Low** (≤ the device's low limit): level number in the level colour.
  - **Critical** (≤ critical limit, not charging): alert glyph before the number, 2 px outline pulsing on a 1.6 s cosine.
  - **Charging**: bolt glyph before the number, a light band sweeping across the fill (1.2 s ease-out every 2.8 s).
  - **Unavailable**: no fill, muted icon and dash, dashed outline.
  - **Approximate** (XInput): four dotted step marks; level shown as a word.
  - **Keyboard focus**: 2 px accent outline, wins over every other outline.
- Expanded frames keep the same card and hang their options (24 h chart, tray toggle, alert steppers, rename) under a hairline.
- `PaintMini` draws a 12 px text-less frame for theme previews.

## Motion

One authored moment: the charging sweep and the critical pulse. Nothing else animates except the detect spinner. Motion runs only while the panel is visible and not minimised, something is charging or critical, and Windows "Animation effects" is on (`Win32.AnimationsEnabled`, `SPI_GETCLIENTAREAANIMATION`).

## Components

- **Buttons** (`FlatButton`): 34 px, 6 px radius. Primary = accent fill; Secondary = `Mix(Card, Ink, 0.06)`; Subtle = transparent until hover or selected.
- **Toggle**: 46 × 26 pill, accent when on.
- **Stepper**: minus and plus glyph buttons around a typed value, 5-point steps.
- **Setting groups**: consecutive rows of one section join into one card; only the first and last rows are rounded; 1 px separators inset 16 px. Descriptions wrap.
- **Tabs**: text and glyph, 3 px accent underline on the selected tab.
- **Tray menu**: themed, selected item gets an inset 5 px rounded highlight.
- **Battery notice**: 368 × 88 frame with the level fill, 2 px outline in the alert colour, alert glyph, closes after 6.5 s or on click.

## Verifying

`./scripts/screenshots.ps1 -OutputPath build/screenshots` saves the panel in five themes, an expanded frame, Settings, Themes, the tray preview and the notice. Check them before a release; regenerate `docs/preview-panel.png` from `overview-dracula`, `overview-expanded`, `settings` and `themes`.
