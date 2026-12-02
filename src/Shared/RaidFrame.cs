// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace Volti {
  // What one frame shows. Built from a reading, or by hand for previews.
  sealed class FrameModel {
    internal string Name = "", Level = "", Detail = "";
    internal DeviceKind Kind = DeviceKind.Battery;
    internal Glyph DetailGlyph = Glyph.None;
    internal int Fill = -1;   // Drawn level 0-100, or -1 when there is nothing to fill.
    internal int Steps;       // Above zero when the level is approximate (XInput reports four steps).
    internal bool Charging, Stale, Low, Critical, Lowest;

    internal static FrameModel From(DeviceView device, string detail, bool lowest) {
      var model = new FrameModel {
        Name = device.DisplayName, Level = device.DisplayLevel, Detail = detail, Kind = device.Kind,
        Charging = device.Charging, Stale = device.Unavailable, Lowest = lowest,
        DetailGlyph = device.Learning && !device.Charging ? Glyph.Learning : Glyphs.For(device.Transport)
      };
      if (device.HasPercent) {
        model.Fill = device.Percent;
        if (device.HasAlerts) {
          int low, critical;
          Settings.LoadLimits(device.Id, out low, out critical);
          model.Critical = !device.Charging && device.Percent <= critical;
          model.Low = !device.Charging && device.Percent <= low;
        }
      } else {
        model.Fill = ApproximateLevel(device.Level);
        if (model.Fill >= 0) model.Steps = 4;
      }
      return model;
    }

    // XInput only reports empty, low, medium or full.
    static int ApproximateLevel(string level) {
      switch (level) {
        case "Empty": return 4;
        case "Low": return 25;
        case "Medium": return 55;
        case "Full": return 100;
        default: return -1;
      }
    }
  }

  // Paint-time state that is not part of the reading. The monitor only uses some of it.
#pragma warning disable 0649
  struct FrameLook {
    internal bool Hover, Focus, Chevron, Expanded;
    internal float Pulse;  // 0-1, how strongly a critical frame's outline shows.
    internal float Glint;  // 0-1 position of the charging sweep, or below 0 for none.
  }
#pragma warning restore 0649

  // A raid frame: the whole row is the battery. The fill runs across the frame up to the level,
  // ends in a bright edge, and the name, details and number sit on top of it.
  static class RaidFrame {
    internal static readonly Font NameFont = UiFont.Semibold(10.5f);
    internal static readonly Font LevelFont = UiFont.Semibold(17f);
    internal static readonly Font StatusFont = UiFont.Semibold(10.5f);
    internal static readonly Font DetailFont = new Font("Segoe UI", 8.75f);
    internal static float Radius { get { return Dpi.S(7f); } }

    internal static Color Tint(FrameModel model, ThemeInfo palette, Color accent) {
      return model.Fill >= 0 && !model.Stale ? palette.Battery(model.Fill) : accent;
    }

    // Fill strength over the card: light palettes need less to read as coloured.
    static float FillStrength(ThemeInfo palette) { return palette.IsLight ? 0.22f : 0.27f; }

    internal static Color Outline(ThemeInfo palette) { return Theme.Mix(palette.Card, palette.Ink, 0.12f); }

    // Where each part of a frame goes. Measured once per paint so the fill edge can step around the text.
    sealed class Layout {
      internal Rectangle Icon, Chevron, Level, Mark, Name, Detail, DetailGlyph;
      internal Glyph MarkGlyph = Glyph.None;
      internal Font LevelFont;
      internal bool TwoLines;
    }

    const TextFormatFlags Line = TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis |
                                 TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine;

    static Layout Measure(Graphics g, Rectangle bounds, FrameModel model, FrameLook look) {
      var l = new Layout();
      int pad = Dpi.S(14);
      int icon = Dpi.S(bounds.Height < Dpi.S(52) ? 20 : 24);
      l.Icon = new Rectangle(bounds.X + pad, bounds.Y + (bounds.Height - icon) / 2, icon, icon);
      int right = bounds.Right - pad;
      if (look.Chevron) {
        l.Chevron = new Rectangle(right - Dpi.S(16), bounds.Y + (bounds.Height - Dpi.S(16)) / 2, Dpi.S(16), Dpi.S(16));
        right = l.Chevron.Left - Dpi.S(10);
      }
      bool numeric = model.Fill >= 0 && model.Steps == 0 || model.Stale;
      l.LevelFont = numeric ? LevelFont : StatusFont;
      var size = TextRenderer.MeasureText(g, model.Level, l.LevelFont, Size.Empty, TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix);
      l.Level = new Rectangle(right - size.Width, bounds.Y + (bounds.Height - size.Height) / 2, size.Width, size.Height);
      right = l.Level.Left - Dpi.S(8);
      if (model.Charging) l.MarkGlyph = Glyph.Bolt;
      else if (model.Critical) l.MarkGlyph = Glyph.Alert;
      if (l.MarkGlyph != Glyph.None) {
        int mark = Dpi.S(16);
        l.Mark = new Rectangle(right - mark, bounds.Y + (bounds.Height - mark) / 2, mark, mark);
        right = l.Mark.Left - Dpi.S(6);
      }
      int left = l.Icon.Right + Dpi.S(12);
      int width = Math.Max(Dpi.S(30), right - left);
      int nameWidth = Math.Min(width, TextRenderer.MeasureText(g, model.Name, NameFont, Size.Empty, TextFormatFlags.NoPrefix).Width);
      l.TwoLines = model.Detail.Length > 0;
      if (!l.TwoLines) { l.Name = new Rectangle(left, bounds.Y, nameWidth, bounds.Height); return l; }
      int nameHeight = Dpi.S(21), detailHeight = Dpi.S(18);
      int top = bounds.Y + (bounds.Height - nameHeight - detailHeight) / 2;
      l.Name = new Rectangle(left, top, nameWidth, nameHeight);
      int detailLeft = left;
      if (model.DetailGlyph != Glyph.None) {
        int glyph = Dpi.S(13);
        l.DetailGlyph = new Rectangle(left, top + nameHeight + (detailHeight - glyph) / 2, glyph, glyph);
        detailLeft += glyph + Dpi.S(5);
      }
      int detailMax = Math.Max(0, left + width - detailLeft);
      int detailWidth = Math.Min(detailMax, TextRenderer.MeasureText(g, model.Detail, DetailFont, Size.Empty, TextFormatFlags.NoPrefix).Width);
      l.Detail = new Rectangle(detailLeft, top + nameHeight, detailWidth, detailHeight);
      return l;
    }

    // Paints the frame body (background, fill, edge and contents) inside bounds. The caller owns the outline.
    internal static void PaintBody(Graphics g, Rectangle bounds, FrameModel model, ThemeInfo palette, Color accent, FrameLook look,
                                   bool roundBottom = true) {
      g.SmoothingMode = SmoothingMode.AntiAlias;
      Color card = look.Hover ? Theme.Mix(palette.Card, palette.Ink, 0.04f) : palette.Card;
      Color tint = Tint(model, palette, accent);
      var layout = Measure(g, bounds, model, look);
      using (var shape = GraphicsExtensions.RoundedPath(bounds, Radius, true, roundBottom)) {
        using (var b = new SolidBrush(card)) g.FillPath(b, shape);
        var state = g.Save();
        g.SetClip(shape, CombineMode.Intersect);
        if (model.Steps > 0) PaintSteps(g, bounds, model.Steps, palette, card, layout);
        if (model.Fill > 0 && !model.Stale) PaintFill(g, bounds, model, palette, card, tint, look, layout);
        g.Restore(state);
      }
      PaintContents(g, model, palette, tint, look, layout);
    }

    // Text boxes the edge and step marks pass behind.
    static void ExcludeText(Graphics g, Layout layout) {
      int gap = Dpi.S(4);
      foreach (var r in new[] { layout.Name, layout.Detail, layout.Level, layout.Mark, layout.DetailGlyph })
        if (!r.IsEmpty) g.ExcludeClip(Rectangle.Inflate(r, gap, 1));
    }

    static void PaintFill(Graphics g, Rectangle bounds, FrameModel model, ThemeInfo palette, Color card, Color tint, FrameLook look, Layout layout) {
      int width = (int)Math.Round(bounds.Width * Math.Min(100, model.Fill) / 100.0);
      var fill = new Rectangle(bounds.X, bounds.Y, width, bounds.Height);
      using (var b = new SolidBrush(Theme.Mix(card, tint, FillStrength(palette)))) g.FillRectangle(b, fill);
      if (model.Charging && look.Glint >= 0 && fill.Width > Dpi.S(8)) {
        int band = Dpi.S(56);
        int x = fill.X - band + (int)((fill.Width + band) * look.Glint);
        var glint = new Rectangle(x, fill.Y, band, fill.Height);
        var state = g.Save();
        g.SetClip(fill, CombineMode.Intersect);
        using (var brush = new LinearGradientBrush(glint, Color.Transparent, Color.Transparent, 0f)) {
          Color light = Color.FromArgb(palette.IsLight ? 90 : 46, palette.IsLight ? Color.White : palette.Ink);
          brush.InterpolationColors = new ColorBlend {
            Colors = new[] { Color.FromArgb(0, light), light, Color.FromArgb(0, light) },
            Positions = new[] { 0f, 0.5f, 1f }
          };
          g.FillRectangle(brush, glint);
        }
        g.Restore(state);
      }
      // The edge marks the exact level, like the end of a health bar. It steps around any text it meets.
      if (model.Fill < 100) {
        ExcludeText(g, layout);
        using (var b = new SolidBrush(tint)) g.FillRectangle(b, fill.Right - Dpi.S(2), fill.Y, Dpi.S(2), fill.Height);
      }
    }

    static void PaintSteps(Graphics g, Rectangle bounds, int steps, ThemeInfo palette, Color card, Layout layout) {
      var state = g.Save();
      ExcludeText(g, layout);
      using (var pen = new Pen(Theme.Mix(card, palette.Ink, 0.22f), Dpi.S(1f)) { DashStyle = DashStyle.Dot })
        for (int i = 1; i < steps; i++) {
          float x = bounds.X + bounds.Width * i / (float)steps;
          g.DrawLine(pen, x, bounds.Y + Dpi.S(6), x, bounds.Bottom - Dpi.S(6));
        }
      g.Restore(state);
    }

    static void PaintContents(Graphics g, FrameModel model, ThemeInfo palette, Color tint, FrameLook look, Layout l) {
      Color muted = Theme.Mix(palette.Card, palette.Ink, 0.72f);
      DeviceArt.Draw(g, model.Kind, model.Stale ? muted : tint, l.Icon);
      if (!l.Chevron.IsEmpty) Glyphs.Draw(g, Glyph.Chevron, l.Chevron, muted, look.Expanded ? 180 : 0);
      Color levelInk = model.Stale ? muted : model.Low ? tint : palette.Ink;
      TextRenderer.DrawText(g, model.Level, l.LevelFont, l.Level, levelInk,
        TextFormatFlags.Right | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | TextFormatFlags.NoPadding);
      if (l.MarkGlyph != Glyph.None) Glyphs.Draw(g, l.MarkGlyph, l.Mark, tint);
      TextRenderer.DrawText(g, model.Name, NameFont, l.Name, palette.Ink, Line);
      if (!l.TwoLines) return;
      if (!l.DetailGlyph.IsEmpty) Glyphs.Draw(g, model.DetailGlyph, l.DetailGlyph, muted);
      TextRenderer.DrawText(g, model.Detail, DetailFont, l.Detail, muted, Line);
    }

    // The frame's outline: the lowest device is outlined in its level colour, a critical one pulses,
    // an unavailable one is dashed, and keyboard focus wins over everything.
    internal static void PaintOutline(Graphics g, Rectangle bounds, FrameModel model, ThemeInfo palette, Color accent, FrameLook look) {
      g.SmoothingMode = SmoothingMode.AntiAlias;
      Color tint = Tint(model, palette, accent);
      Color color = Outline(palette);
      float width = 1f;
      DashStyle dash = DashStyle.Solid;
      if (look.Focus) { color = accent; width = Dpi.S(2f); }
      else if (model.Critical) { color = Color.FromArgb((int)(110 + 145 * look.Pulse), tint); width = Dpi.S(2f); }
      else if (model.Lowest && model.Fill >= 0) { color = tint; width = Dpi.S(1.5f); }
      else if (model.Stale) { color = Theme.Mix(palette.Card, palette.Ink, 0.30f); dash = DashStyle.Dash; }
      else if (look.Hover) color = Theme.Mix(palette.Card, palette.Ink, 0.22f);
      float inset = width / 2f;
      var r = new RectangleF(bounds.X + inset, bounds.Y + inset, bounds.Width - width - 1 + 1, bounds.Height - width - 1 + 1);
      using (var path = GraphicsExtensions.RoundedPath(r, Radius, true, true))
      using (var pen = new Pen(color, width) { DashStyle = dash }) g.DrawPath(pen, path);
    }

    // A tiny frame with no text, for theme previews.
    internal static void PaintMini(Graphics g, Rectangle bounds, int percent, ThemeInfo palette) {
      g.SmoothingMode = SmoothingMode.AntiAlias;
      float radius = Math.Min(Dpi.S(4f), bounds.Height / 2f);
      Color tint = palette.Battery(percent);
      using (var shape = GraphicsExtensions.RoundedPath(bounds, radius, true, true)) {
        using (var b = new SolidBrush(palette.Card)) g.FillPath(b, shape);
        var state = g.Save();
        g.SetClip(shape, CombineMode.Intersect);
        int width = bounds.Width * percent / 100;
        using (var b = new SolidBrush(Theme.Mix(palette.Card, tint, FillStrength(palette) + 0.1f))) g.FillRectangle(b, bounds.X, bounds.Y, width, bounds.Height);
        using (var b = new SolidBrush(tint)) g.FillRectangle(b, bounds.X + width - Dpi.S(2), bounds.Y, Dpi.S(2), bounds.Height);
        g.Restore(state);
      }
    }
  }

  // Segoe UI Semibold where it exists (Windows 7 and later), bold Segoe UI otherwise.
  static class UiFont {
    internal static Font Semibold(float size) {
      var font = new Font("Segoe UI Semibold", size);
      if (font.Name == "Segoe UI Semibold") return font;
      font.Dispose();
      return new Font("Segoe UI", size, FontStyle.Bold);
    }
  }
}
