// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace Volti {
  enum DeviceStatus { Ok, Low, Critical, Charging, Learning, Offline }

  // The three ways the Overview can show devices. The user picks one on first run and can change it in Appearance.
  static class Layouts {
    internal const string Mixer = "mixer", Tiles = "tiles", Board = "board";
    internal static readonly string[] All = { Mixer, Tiles, Board };

    internal static string Title(string layout) {
      switch (layout) {
        case Mixer: return L.T("Mixing desk");
        case Board: return L.T("Departure board");
        default: return L.T("Game tiles");
      }
    }

    internal static string Description(string layout) {
      switch (layout) {
        case Mixer: return L.T("Each device is a channel with an LED meter. The lowest one lights its peak.");
        case Board: return L.T("A table sorted by when each battery runs out, with the status as a label.");
        default: return L.T("Large tiles with a big number and a battery bar. A critical device turns red.");
      }
    }
  }

  // Painters for the three layouts. Shared so the tray preview can match the panel.
  static class DeviceLook {
    internal static readonly Font BigFont = UiFont.Semibold(20f);
    internal static readonly Font WordFont = UiFont.Semibold(13f);
    internal static readonly Font NumberFont = UiFont.Semibold(11f);
    internal static readonly Font NameFont = UiFont.Semibold(9.5f);
    internal static readonly Font SmallFont = new Font("Segoe UI", 8.5f);
    internal static readonly Font ChipFont = UiFont.Semibold(8.25f);
    internal static readonly Font HeaderFont = UiFont.Semibold(8.5f);

    const TextFormatFlags Left = TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis |
                                 TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | TextFormatFlags.NoPadding;
    const TextFormatFlags Bottom = (Left & ~TextFormatFlags.VerticalCenter) | TextFormatFlags.Bottom;
    const TextFormatFlags Right = Left | TextFormatFlags.Right;
    const TextFormatFlags Center = TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis |
                                   TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | TextFormatFlags.NoPadding;

    internal static Color Muted(ThemeInfo p) { return Theme.Mix(p.Card, p.Ink, 0.66f); }
    // The level colour as text on a tinted row: darker on light themes, where the bare colour is too pale.
    static Color TextTint(Color tint, ThemeInfo p) { return p.IsLight ? Theme.Mix(tint, p.Ink, 0.35f) : tint; }
    static Color Track(ThemeInfo p) { return Theme.Mix(p.Card, p.Ink, p.IsLight ? 0.10f : 0.09f); }

    // The level colour, or a neutral when there is nothing to measure.
    internal static Color Tint(FrameModel m, ThemeInfo p) {
      return m.Fill >= 0 && !m.Stale ? p.Battery(m.Fill) : Muted(p);
    }

    static Glyph Mark(FrameModel m) {
      return m.Charging ? Glyph.Bolt : m.Critical ? Glyph.Alert : Glyph.None;
    }

    // Outline shared by strips and tiles: focus, then critical pulse, then lowest, then selection.
    static void Outline(Graphics g, Rectangle bounds, float radius, FrameModel m, ThemeInfo p, Color accent, FrameLook look) {
      Color color = Theme.Mix(p.Card, p.Ink, 0.10f);
      float width = 1f;
      DashStyle dash = DashStyle.Solid;
      Color tint = Tint(m, p);
      if (look.Focus) { color = accent; width = Dpi.S(2f); }
      else if (m.Critical) { color = Color.FromArgb((int)(110 + 145 * look.Pulse), tint); width = Dpi.S(1.5f); }
      else if (look.Selected) { color = Theme.Mix(p.Card, p.Ink, 0.45f); width = Dpi.S(1.5f); }
      else if (m.Lowest && m.Fill >= 0) { color = tint; width = Dpi.S(1.5f); }
      else if (m.Stale) { color = Theme.Mix(p.Card, p.Ink, 0.30f); dash = DashStyle.Dash; }
      else if (look.Hover) color = Theme.Mix(p.Card, p.Ink, 0.22f);
      float inset = width / 2f;
      var r = new RectangleF(bounds.X + inset, bounds.Y + inset, bounds.Width - width, bounds.Height - width);
      using (var path = GraphicsExtensions.RoundedPath(r, radius, true, true))
      using (var pen = new Pen(color, width) { DashStyle = dash }) g.DrawPath(pen, path);
    }

    static Color CardColor(FrameModel m, ThemeInfo p, FrameLook look) {
      Color card = p.Card;
      if (m.Critical) card = Theme.Mix(p.Card, p.Low, p.IsLight ? 0.12f : 0.20f);
      if (look.Hover || look.Selected) card = Theme.Mix(card, p.Ink, 0.04f);
      return card;
    }

    // ---- A: mixing desk. A vertical channel with a 20-segment LED meter, peak light on top, name at the foot.

    internal const int Segments = 20;

    internal static void PaintStrip(Graphics g, Rectangle b, FrameModel m, ThemeInfo p, Color accent, FrameLook look) {
      g.SmoothingMode = SmoothingMode.AntiAlias;
      float radius = Dpi.S(7f);
      Color card = CardColor(m, p, look);
      Color tint = Tint(m, p), muted = Muted(p);
      using (var shape = GraphicsExtensions.RoundedPath(b, radius, true, true))
      using (var brush = new SolidBrush(card)) g.FillPath(brush, shape);

      int pad = Dpi.S(10);
      // Peak light: lit for the lowest device, like the clip LED on a channel strip.
      int dot = Dpi.S(7);
      var peak = new Rectangle(b.X + (b.Width - dot) / 2, b.Y + Dpi.S(9), dot, dot);
      using (var brush = new SolidBrush(m.Lowest && m.Fill >= 0 ? tint : Track(p))) g.FillEllipse(brush, peak);

      // Number, with the bolt or alert glyph beside it.
      var numberBox = new Rectangle(b.X + Dpi.S(2), peak.Bottom + Dpi.S(5), b.Width - Dpi.S(4), Dpi.S(22));
      string number = m.Stale ? Battery.NoValue : m.Steps > 0 ? "≈" : m.Fill >= 0 ? m.Fill.ToString() : Battery.NoValue;
      Glyph mark = Mark(m);
      Color numberInk = m.Stale ? muted : m.Low ? tint : p.Ink;
      if (mark == Glyph.None) TextRenderer.DrawText(g, number, NumberFont, numberBox, numberInk, Center);
      else {
        var size = TextRenderer.MeasureText(g, number, NumberFont, Size.Empty, TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix);
        int glyph = Dpi.S(12), gap = Dpi.S(2);
        int x = numberBox.X + (numberBox.Width - size.Width - gap - glyph) / 2;
        TextRenderer.DrawText(g, number, NumberFont, new Rectangle(x, numberBox.Y, size.Width, numberBox.Height), numberInk, Left);
        Glyphs.Draw(g, mark, new Rectangle(x + size.Width + gap, numberBox.Y + (numberBox.Height - glyph) / 2, glyph, glyph), tint);
      }

      // Foot: icon and short name, on up to two lines.
      int icon = Dpi.S(20);
      int line = Dpi.S(15);
      var nameBox = new Rectangle(b.X + Dpi.S(1), b.Bottom - Dpi.S(8) - line * 2, b.Width - Dpi.S(2), line * 2);
      var iconBox = new Rectangle(b.X + (b.Width - icon) / 2, nameBox.Y - Dpi.S(4) - icon, icon, icon);
      DeviceArt.Draw(g, m.Kind, m.Stale ? muted : tint, iconBox);
      var lines = SplitName(m.ShortName, s => TextRenderer.MeasureText(g, s, SmallFont, Size.Empty, TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix).Width, nameBox.Width - Dpi.S(6));
      for (int i = 0; i < lines.Length; i++)
        TextRenderer.DrawText(g, lines[i], SmallFont, new Rectangle(nameBox.X, nameBox.Y + i * line, nameBox.Width, line), look.Selected || look.Focus ? p.Ink : muted, Center);

      // The meter between them.
      var meter = new Rectangle(b.X + pad + Dpi.S(4), numberBox.Bottom + Dpi.S(8), b.Width - (pad + Dpi.S(4)) * 2, iconBox.Y - Dpi.S(12) - numberBox.Bottom - Dpi.S(8));
      PaintMeter(g, meter, m, p, look, true);
      Outline(g, b, radius, m, p, accent, look);
    }

    // The LED column (vertical) or row (horizontal). Lit segments take the colour of the level they stand for,
    // so a full meter runs red to green like an audio meter, and a nearly empty one is only red.
    internal static void PaintMeter(Graphics g, Rectangle r, FrameModel m, ThemeInfo p, FrameLook look, bool vertical) {
      if (r.Width <= 0 || r.Height <= 0) return;
      float gap = Dpi.S(2f);
      float length = vertical ? r.Height : r.Width;
      float seg = (length - gap * (Segments - 1)) / Segments;
      if (seg < 1) return;
      int lit = m.Stale || m.Fill < 0 ? 0 : (int)Math.Ceiling(Math.Min(100, m.Fill) / (100.0 / Segments));
      if (m.Fill > 0 && lit == 0) lit = 1;
      // Charging: a brighter segment climbs the lit part.
      int glint = m.Charging && look.Glint >= 0 && lit > 0 ? (int)Math.Min(lit - 1, Math.Floor(look.Glint * lit)) : -1;
      Color off = Track(p);
      for (int i = 0; i < Segments; i++) {
        float pos = i * (seg + gap);
        RectangleF cell = vertical ? new RectangleF(r.X, r.Bottom - pos - seg, r.Width, seg) : new RectangleF(r.X + pos, r.Y, seg, r.Height);
        Color color = off;
        if (i < lit) {
          color = p.Battery((i + 1) * 100 / Segments);
          if (i == glint) color = Theme.Mix(color, p.IsLight ? Color.White : p.Ink, 0.45f);
        }
        using (var brush = new SolidBrush(color)) g.FillRectangle(brush, cell);
      }
      // Approximate levels: tick marks at the four steps, outside the cells.
      if (m.Steps > 0)
        using (var pen = new Pen(Theme.Mix(p.Card, p.Ink, 0.45f), Dpi.S(1f)))
          for (int i = 1; i < m.Steps; i++) {
            float at = length * i / m.Steps;
            if (vertical) g.DrawLine(pen, r.X - Dpi.S(4), r.Bottom - at, r.X - Dpi.S(1), r.Bottom - at);
            else g.DrawLine(pen, r.X + at, r.Bottom + Dpi.S(1), r.X + at, r.Bottom + Dpi.S(4));
          }
    }

    // Up to two lines for a channel's name, broken between words.
    internal static string[] SplitName(string name, Func<string, int> measure, int width) {
      if (measure(name) <= width) return new[] { name };
      var words = name.Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries);
      if (words.Length < 2) return new[] { name };
      string first = words[0];
      int next = 1;
      while (next < words.Length - 1 && measure(first + " " + words[next]) <= width) first += " " + words[next++];
      return new[] { first, string.Join(" ", words, next, words.Length - next) };
    }

    // ---- B: game tiles. Icon, big number, name, one line of status and a bar along the foot.

    // The number leads on the left; the device art sits in the top right corner, with the bolt or alert beside it.
    internal const int TileHeight = 104;
    internal static Rectangle TileIcon(Rectangle b) { return new Rectangle(b.Right - Dpi.S(34), b.Y + Dpi.S(14), Dpi.S(20), Dpi.S(20)); }
    // The big font, or a smaller one for words such as "Medium" that would be cut in a narrow window.
    internal static Font TileFont(string level, int width) {
      return TextRenderer.MeasureText(level, BigFont, Size.Empty, TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix).Width <= width ? BigFont : WordFont;
    }
    internal static Rectangle TileNumber(Rectangle b) { return new Rectangle(b.X + Dpi.S(14), b.Bottom - Dpi.S(87), b.Width - Dpi.S(78), Dpi.S(34)); }

    internal static void PaintTile(Graphics g, Rectangle b, FrameModel m, ThemeInfo p, Color accent, FrameLook look) {
      g.SmoothingMode = SmoothingMode.AntiAlias;
      float radius = Dpi.S(8f);
      Color tint = Tint(m, p), muted = Muted(p);
      if (m.Stale) { PaintOfflineTile(g, b, m, p, accent, look, radius); return; }
      Color card = CardColor(m, p, look);
      using (var shape = GraphicsExtensions.RoundedPath(b, radius, true, true))
      using (var brush = new SolidBrush(card)) g.FillPath(brush, shape);
      int pad = Dpi.S(14);
      Rectangle art = TileIcon(b);
      DeviceArt.Draw(g, m.Kind, tint, art);
      Glyph mark = Mark(m);
      if (mark != Glyph.None) Glyphs.Draw(g, mark, new Rectangle(art.X - Dpi.S(20), art.Y + Dpi.S(3), Dpi.S(14), Dpi.S(14)), tint);

      int x = b.X + pad, width = b.Width - pad * 2;
      int barY = b.Bottom - Dpi.S(10);
      var sub = new Rectangle(x, barY - Dpi.S(8) - Dpi.S(16), width, Dpi.S(16));
      var name = new Rectangle(x, sub.Y - Dpi.S(19), width, Dpi.S(19));
      string level = m.Steps > 0 || m.Fill < 0 ? m.Level : m.Fill + "%";
      var number = TileNumber(b);
      TextRenderer.DrawText(g, level, TileFont(level, number.Width), number, m.Low ? tint : p.Ink, Bottom);
      TextRenderer.DrawText(g, m.Name, NameFont, name, p.Ink, Left);
      TextRenderer.DrawText(g, m.Sub, SmallFont, sub, muted, Left);

      // Bar: a 4 px track along the foot, filled to the level.
      var bar = new Rectangle(x, barY, width, Dpi.S(4));
      g.FillRoundedRectangle(Track(p), bar, Dpi.S(2));
      if (m.Fill > 0) {
        int w = Math.Max(Dpi.S(4), bar.Width * Math.Min(100, m.Fill) / 100);
        g.FillRoundedRectangle(tint, new Rectangle(bar.X, bar.Y, w, bar.Height), Dpi.S(2));
        if (m.Charging && look.Glint >= 0) {
          int band = Math.Min(w, Dpi.S(28));
          int gx = bar.X + (int)((w - band) * look.Glint);
          g.FillRoundedRectangle(Theme.Mix(tint, p.IsLight ? Color.White : p.Ink, 0.55f), new Rectangle(gx, bar.Y, band, bar.Height), Dpi.S(2));
        }
      }
      if (m.Steps > 0)
        using (var pen = new Pen(card, Dpi.S(2f)))
          for (int i = 1; i < m.Steps; i++) { float at = bar.X + bar.Width * i / (float)m.Steps; g.DrawLine(pen, at, bar.Y, at, bar.Bottom); }
      Outline(g, b, radius, m, p, accent, look);
    }

    // No reading: an outlined, empty tile, so it reads as absent rather than empty.
    static void PaintOfflineTile(Graphics g, Rectangle b, FrameModel m, ThemeInfo p, Color accent, FrameLook look, float radius) {
      Color muted = Muted(p);
      if (look.Hover || look.Selected)
        using (var shape = GraphicsExtensions.RoundedPath(b, radius, true, true))
        using (var brush = new SolidBrush(Theme.Mix(p.Surface, p.Card, 0.5f))) g.FillPath(brush, shape);
      int pad = Dpi.S(16), icon = Dpi.S(20);
      DeviceArt.Draw(g, m.Kind, muted, new Rectangle(b.X + pad, b.Y + (b.Height - icon) / 2, icon, icon));
      int x = b.X + pad + icon + Dpi.S(12);
      int mid = b.Y + b.Height / 2;
      TextRenderer.DrawText(g, m.Name, NameFont, new Rectangle(x, mid - Dpi.S(19), b.Right - pad - x, Dpi.S(19)), p.Ink, Left);
      TextRenderer.DrawText(g, m.Sub, SmallFont, new Rectangle(x, mid, b.Right - pad - x, Dpi.S(17)), muted, Left);
      var outline = new FrameLook { Focus = look.Focus, Selected = look.Selected };
      Outline(g, b, radius, m, p, accent, outline);
    }

    // ---- D: departure board. Columns: runs out at, device, level, status.

    internal struct BoardColumns {
      internal Rectangle Ends, Device, Level, Status;
    }

    internal static BoardColumns Columns(Rectangle b) {
      int pad = Dpi.S(14);
      int ends = Dpi.S(68), level = Dpi.S(50), status = Dpi.S(88);
      var c = new BoardColumns();
      c.Ends = new Rectangle(b.X + pad, b.Y, ends, b.Height);
      c.Status = new Rectangle(b.Right - pad - status, b.Y, status, b.Height);
      c.Level = new Rectangle(c.Status.X - level, b.Y, level, b.Height);
      c.Device = new Rectangle(c.Ends.Right + Dpi.S(6), b.Y, Math.Max(Dpi.S(60), c.Level.X - c.Ends.Right - Dpi.S(12)), b.Height);
      return c;
    }

    internal static void PaintBoardHeader(Graphics g, Rectangle b, ThemeInfo p) {
      var c = Columns(b);
      Color muted = Muted(p);
      TextRenderer.DrawText(g, L.T("Runs out"), HeaderFont, c.Ends, muted, Left);
      TextRenderer.DrawText(g, L.T("Device"), HeaderFont, new Rectangle(c.Device.X + Dpi.S(30), b.Y, c.Device.Width - Dpi.S(30), b.Height), muted, Left);
      TextRenderer.DrawText(g, L.T("Level"), HeaderFont, c.Level, muted, Left);
      TextRenderer.DrawText(g, L.T("Status"), HeaderFont, c.Status, muted, Right);
    }

    // One row. The caller paints the card behind it; a row that needs attention gets a tint and a bar on the left.
    internal static void PaintBoardRow(Graphics g, Rectangle b, FrameModel m, ThemeInfo p, Color accent, FrameLook look) {
      g.SmoothingMode = SmoothingMode.AntiAlias;
      Color tint = Tint(m, p), muted = Muted(p);
      bool alert = m.Critical || m.Low;
      if (alert) using (var brush = new SolidBrush(Theme.Mix(p.Card, tint, p.IsLight ? 0.10f : m.Critical ? 0.20f : 0.12f))) g.FillRectangle(brush, b);
      if (look.Hover || look.Selected) using (var brush = new SolidBrush(Color.FromArgb(look.Selected ? 22 : 12, p.Ink))) g.FillRectangle(brush, b);
      if (alert) using (var brush = new SolidBrush(m.Critical ? Color.FromArgb((int)(140 + 115 * look.Pulse), tint) : tint)) g.FillRectangle(brush, b.X, b.Y, Dpi.S(3), b.Height);
      else if (look.Selected) using (var brush = new SolidBrush(Theme.Mix(p.Card, p.Ink, 0.45f))) g.FillRectangle(brush, b.X, b.Y, Dpi.S(3), b.Height);

      var c = Columns(b);
      int mid = b.Y + b.Height / 2;
      if (m.Ends.Length > 0) {
        TextRenderer.DrawText(g, m.Ends, NumberFont, new Rectangle(c.Ends.X, mid - Dpi.S(20), c.Ends.Width, Dpi.S(20)), p.Ink, Left);
        TextRenderer.DrawText(g, m.EndsIn, SmallFont, new Rectangle(c.Ends.X, mid + Dpi.S(1), c.Ends.Width, Dpi.S(16)), muted, Left);
      } else {
        TextRenderer.DrawText(g, Battery.NoValue, NumberFont, new Rectangle(c.Ends.X, mid - Dpi.S(20), c.Ends.Width, Dpi.S(20)), muted, Left);
        TextRenderer.DrawText(g, m.EndsIn, SmallFont, new Rectangle(c.Ends.X, mid + Dpi.S(1), c.Ends.Width, Dpi.S(16)), muted, Left);
      }
      int icon = Dpi.S(18);
      DeviceArt.Draw(g, m.Kind, m.Stale ? muted : tint, new Rectangle(c.Device.X, mid - icon / 2, icon, icon));
      int tx = c.Device.X + Dpi.S(30), tw = c.Device.Right - tx;
      TextRenderer.DrawText(g, m.Name, NameFont, new Rectangle(tx, mid - Dpi.S(19), tw, Dpi.S(19)), m.Stale ? muted : p.Ink, Left);
      TextRenderer.DrawText(g, m.Transport, SmallFont, new Rectangle(tx, mid + Dpi.S(1), tw, Dpi.S(16)), muted, Left);
      TextRenderer.DrawText(g, m.Level, NumberFont, c.Level, m.Stale ? muted : alert ? TextTint(tint, p) : p.Ink, Left);
      PaintChip(g, c.Status, m, p, true);
      if (look.Focus)
        using (var pen = new Pen(accent, Dpi.S(2f))) g.DrawRectangle(pen, b.X + Dpi.S(1), b.Y + Dpi.S(1), b.Width - Dpi.S(3), b.Height - Dpi.S(3));
    }

    internal static string StatusText(DeviceStatus status) {
      switch (status) {
        case DeviceStatus.Critical: return L.T("Critical");
        case DeviceStatus.Low: return L.T("Low");
        case DeviceStatus.Charging: return L.T("Charging");
        case DeviceStatus.Learning: return L.T("Learning");
        case DeviceStatus.Offline: return L.T("Offline");
        default: return L.T("OK");
      }
    }

    // A status label. Critical is solid; the others are soft; offline is only outlined.
    internal static void PaintChip(Graphics g, Rectangle column, FrameModel m, ThemeInfo p, bool alignRight) {
      string text = StatusText(m.Status);
      Glyph glyph = m.Status == DeviceStatus.Charging ? Glyph.Bolt : Glyph.None;
      var size = TextRenderer.MeasureText(g, text, ChipFont, Size.Empty, TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix);
      int padX = Dpi.S(8), height = Dpi.S(20), glyphSize = glyph == Glyph.None ? 0 : Dpi.S(11) + Dpi.S(3);
      int width = size.Width + padX * 2 + glyphSize;
      var chip = new Rectangle(alignRight ? column.Right - width : column.X, column.Y + (column.Height - height) / 2, width, height);
      Color tint = Tint(m, p), fill, ink;
      switch (m.Status) {
        case DeviceStatus.Critical: fill = tint; ink = p.IsLight ? Color.White : p.Surface; break;
        case DeviceStatus.Offline: fill = Color.Empty; ink = Muted(p); break;
        case DeviceStatus.Learning: fill = Theme.Mix(p.Card, p.Ink, 0.10f); ink = Muted(p); break;
        default: fill = Theme.Mix(p.Card, tint, p.IsLight ? 0.14f : 0.18f); ink = tint; break;
      }
      if (fill.IsEmpty) g.DrawRoundedRectangle(Theme.Mix(p.Card, p.Ink, 0.30f), chip, Dpi.S(4));
      else g.FillRoundedRectangle(fill, chip, Dpi.S(4));
      int x = chip.X + padX;
      if (glyph != Glyph.None) {
        Glyphs.Draw(g, glyph, new Rectangle(x, chip.Y + (height - Dpi.S(11)) / 2, Dpi.S(11), Dpi.S(11)), ink);
        x += glyphSize;
      }
      TextRenderer.DrawText(g, text, ChipFont, new Rectangle(x, chip.Y, size.Width + Dpi.S(1), height), ink, Left);
    }

    // ---- Tray preview: one device, in the style of the chosen layout.

    internal static Size PreviewSize(string layout) {
      switch (layout) {
        case Layouts.Mixer: return new Size(Dpi.S(320), Dpi.S(72));
        case Layouts.Board: return new Size(Dpi.S(420), Dpi.S(60));
        default: return new Size(Dpi.S(240), Dpi.S(TileHeight));
      }
    }

    internal static void PaintPreview(Graphics g, Rectangle b, string layout, FrameModel m, ThemeInfo p, Color accent) {
      var look = new FrameLook { Pulse = 1f, Glint = -1f };
      switch (layout) {
        case Layouts.Mixer: PaintMeterLine(g, b, m, p, accent, look); break;
        case Layouts.Board:
          using (var shape = GraphicsExtensions.RoundedPath(b, Dpi.S(7f), true, true)) {
            using (var brush = new SolidBrush(p.Card)) g.FillPath(brush, shape);
            var state = g.Save();
            g.SetClip(shape, CombineMode.Intersect);
            PaintBoardRow(g, b, m, p, accent, look);
            g.Restore(state);
          }
          Outline(g, b, Dpi.S(7f), m, p, accent, new FrameLook());
          break;
        default: PaintTile(g, b, m, p, accent, look); break;
      }
    }

    // A channel laid on its side for the tray: icon, name and number on top, the LED row underneath.
    internal static void PaintMeterLine(Graphics g, Rectangle b, FrameModel m, ThemeInfo p, Color accent, FrameLook look) {
      g.SmoothingMode = SmoothingMode.AntiAlias;
      float radius = Dpi.S(7f);
      Color card = CardColor(m, p, look), tint = Tint(m, p), muted = Muted(p);
      using (var shape = GraphicsExtensions.RoundedPath(b, radius, true, true))
      using (var brush = new SolidBrush(card)) g.FillPath(brush, shape);
      int pad = Dpi.S(14), icon = Dpi.S(20);
      DeviceArt.Draw(g, m.Kind, m.Stale ? muted : tint, new Rectangle(b.X + pad, b.Y + Dpi.S(12), icon, icon));
      string number = m.Steps > 0 || m.Fill < 0 ? m.Level : m.Fill + "%";
      var size = TextRenderer.MeasureText(g, number, NumberFont, Size.Empty, TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix);
      var numberBox = new Rectangle(b.Right - pad - size.Width, b.Y + Dpi.S(12), size.Width, Dpi.S(20));
      TextRenderer.DrawText(g, number, NumberFont, numberBox, m.Low ? tint : p.Ink, Left);
      int right = numberBox.X - Dpi.S(6);
      Glyph mark = Mark(m);
      if (mark != Glyph.None) {
        Glyphs.Draw(g, mark, new Rectangle(right - Dpi.S(14), numberBox.Y + Dpi.S(3), Dpi.S(14), Dpi.S(14)), tint);
        right -= Dpi.S(20);
      }
      int x = b.X + pad + icon + Dpi.S(10);
      string label = m.Sub.Length > 0 ? m.Name + "  ·  " + m.Sub : m.Name;
      TextRenderer.DrawText(g, label, NameFont, new Rectangle(x, numberBox.Y, right - x, Dpi.S(20)), p.Ink, Left);
      var meter = new Rectangle(b.X + pad, b.Bottom - Dpi.S(12) - Dpi.S(14), b.Width - pad * 2, Dpi.S(14));
      PaintMeter(g, meter, m, p, look, false);
      Outline(g, b, radius, m, p, accent, look);
    }

    // ---- Small schematic of each layout for the chooser, in the given palette. Fixed sample levels, no text.

    static readonly int[] Sample = { 64, 18, 82, 41, 6 };

    internal static void PaintThumbnail(Graphics g, Rectangle b, string layout, ThemeInfo p) {
      g.SmoothingMode = SmoothingMode.AntiAlias;
      g.FillRoundedRectangle(p.Surface, b, Dpi.S(6));
      var inner = Rectangle.Inflate(b, -Dpi.S(10), -Dpi.S(10));
      Color track = Track(p);
      switch (layout) {
        case Layouts.Mixer: {
          int n = Sample.Length, gap = Dpi.S(5);
          int w = (inner.Width - gap * (n - 1)) / n;
          for (int i = 0; i < n; i++) {
            var strip = new Rectangle(inner.X + i * (w + gap), inner.Y, w, inner.Height);
            g.FillRoundedRectangle(p.Card, strip, Dpi.S(3));
            var meter = Rectangle.Inflate(strip, -Dpi.S(5), -Dpi.S(8));
            int cells = 10;
            float cell = (meter.Height - (cells - 1) * Dpi.S(1.5f)) / cells;
            int lit = (int)Math.Ceiling(Sample[i] / 10.0);
            for (int k = 0; k < cells; k++) {
              var r = new RectangleF(meter.X, meter.Bottom - (k + 1) * cell - k * Dpi.S(1.5f), meter.Width, cell);
              using (var brush = new SolidBrush(k < lit ? p.Battery((k + 1) * 10) : track)) g.FillRectangle(brush, r);
            }
            if (i == n - 1) g.DrawRoundedRectangle(p.Battery(Sample[i]), strip, Dpi.S(3), Dpi.S(1.5f));
          }
          break;
        }
        case Layouts.Board: {
          g.FillRoundedRectangle(p.Card, inner, Dpi.S(4));
          int rows = 5, h = inner.Height / rows;
          int[] order = { 4, 1, 3, 0, 2 };
          for (int i = 0; i < rows; i++) {
            int level = Sample[order[i]];
            var row = new Rectangle(inner.X, inner.Y + i * h, inner.Width, h);
            Color tint = p.Battery(level);
            if (i == 0) {
              using (var brush = new SolidBrush(Theme.Mix(p.Card, tint, 0.22f))) g.FillRectangle(brush, row);
              using (var brush = new SolidBrush(tint)) g.FillRectangle(brush, row.X, row.Y, Dpi.S(2), row.Height);
            }
            int bar = Dpi.S(4), cy = row.Y + (row.Height - bar) / 2;
            using (var brush = new SolidBrush(Theme.Mix(p.Card, p.Ink, 0.55f))) g.FillRectangle(brush, row.X + Dpi.S(7), cy, row.Width / 6, bar);
            using (var brush = new SolidBrush(Theme.Mix(p.Card, p.Ink, 0.35f))) g.FillRectangle(brush, row.X + row.Width / 4, cy, row.Width / 3, bar);
            g.FillRoundedRectangle(Theme.Mix(p.Card, tint, i == 0 ? 1f : 0.3f), new Rectangle(row.Right - Dpi.S(7) - row.Width / 6, cy - Dpi.S(2), row.Width / 6, bar + Dpi.S(4)), Dpi.S(2));
            if (i > 0) using (var pen = new Pen(Theme.Mix(p.Card, p.Ink, 0.12f))) g.DrawLine(pen, row.X, row.Y, row.Right, row.Y);
          }
          break;
        }
        default: {
          int gap = Dpi.S(6);
          int w = (inner.Width - gap) / 2, h = (inner.Height - gap) / 2;
          int[] picks = { 0, 1, 4, 3 };
          for (int i = 0; i < 4; i++) {
            int level = Sample[picks[i]];
            Color tint = p.Battery(level);
            var tile = new Rectangle(inner.X + (i % 2) * (w + gap), inner.Y + (i / 2) * (h + gap), w, h);
            g.FillRoundedRectangle(level < 10 ? Theme.Mix(p.Card, p.Low, 0.22f) : p.Card, tile, Dpi.S(4));
            using (var brush = new SolidBrush(Theme.Mix(p.Card, p.Ink, 0.75f)))
              g.FillRectangle(brush, tile.X + Dpi.S(7), tile.Y + tile.Height / 2 - Dpi.S(6), tile.Width / 3, Dpi.S(8));
            var bar = new Rectangle(tile.X + Dpi.S(7), tile.Bottom - Dpi.S(8), tile.Width - Dpi.S(14), Dpi.S(3));
            using (var brush = new SolidBrush(track)) g.FillRectangle(brush, bar);
            using (var brush = new SolidBrush(tint)) g.FillRectangle(brush, bar.X, bar.Y, bar.Width * level / 100, bar.Height);
            if (level < 10) g.DrawRoundedRectangle(tint, tile, Dpi.S(4), Dpi.S(1.5f));
          }
          break;
        }
      }
    }
  }
}
