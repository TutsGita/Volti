// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace Volti {
  // Low battery notice in the corner of the working area, drawn as a raid frame: the fill shows the level
  // that triggered it. Closes itself after 6.5 s, or on a click.
  sealed class BatteryNotice : Form {
    readonly Timer timer = new Timer { Interval = 6500 };
    readonly Color tint;
    readonly int percent;
    readonly Font titleFont = UiFont.Semibold(11f);
    readonly Font bodyFont = new Font("Segoe UI", 9f);
    readonly string title, message;
    Rectangle closeBounds;
    bool closeHover;

    protected override bool ShowWithoutActivation { get { return true; } }

    internal BatteryNotice(Screen screen, string title, string message, Color tint, int percent) {
      this.title = title;
      this.message = message;
      this.tint = tint;
      this.percent = Math.Max(0, Math.Min(100, percent));
      Text = AppInfo.Name;
      ShowInTaskbar = false;
      FormBorderStyle = FormBorderStyle.None;
      TopMost = true;
      DoubleBuffered = true;
      StartPosition = FormStartPosition.Manual;
      BackColor = Theme.Surface;
      ForeColor = Theme.Ink;
      ClientSize = Dpi.S(368, 88);
      using (var path = GraphicsExtensions.RoundedPath(new RectangleF(0, 0, Width, Height), Dpi.S(9f), true, true)) Region = new Region(path);
      Rectangle area = screen.WorkingArea;
      Location = new Point(area.Right - Width - Dpi.S(16), area.Bottom - Height - Dpi.S(16));
      closeBounds = new Rectangle(Width - Dpi.S(38), Dpi.S(10), Dpi.S(28), Dpi.S(28));
      AccessibleName = title;
      AccessibleDescription = message;
      timer.Tick += (s, e) => Close();
      timer.Start();
    }

    protected override void OnMouseMove(MouseEventArgs e) {
      base.OnMouseMove(e);
      bool hover = closeBounds.Contains(e.Location);
      if (hover != closeHover) { closeHover = hover; Cursor = hover ? Cursors.Hand : Cursors.Default; Invalidate(closeBounds); }
    }
    protected override void OnMouseLeave(EventArgs e) { base.OnMouseLeave(e); closeHover = false; Invalidate(closeBounds); }
    protected override void OnMouseClick(MouseEventArgs e) { base.OnMouseClick(e); Close(); }

    protected override void OnPaint(PaintEventArgs e) {
      base.OnPaint(e);
      var g = e.Graphics;
      g.SmoothingMode = SmoothingMode.AntiAlias;
      var bounds = new RectangleF(0, 0, Width, Height);
      Color card = Theme.Card;
      using (var shape = GraphicsExtensions.RoundedPath(bounds, Dpi.S(9f), true, true)) {
        using (var b = new SolidBrush(card)) g.FillPath(b, shape);
        // Level fill with its bright edge, as in the panel.
        int fill = Width * percent / 100;
        if (fill > 0) {
          var state = g.Save();
          g.SetClip(shape, CombineMode.Intersect);
          using (var b = new SolidBrush(Theme.Mix(card, tint, Theme.Current.IsLight ? 0.22f : 0.27f))) g.FillRectangle(b, 0, 0, fill, Height);
          using (var b = new SolidBrush(tint)) g.FillRectangle(b, fill - Dpi.S(2), 0, Dpi.S(2), Height);
          g.Restore(state);
        }
        using (var ring = GraphicsExtensions.RoundedPath(new RectangleF(1, 1, Width - 2, Height - 2), Dpi.S(8f), true, true))
        using (var pen = new Pen(tint, Dpi.S(2f))) g.DrawPath(pen, ring);
      }
      var icon = new Rectangle(Dpi.S(18), (Height - Dpi.S(24)) / 2, Dpi.S(24), Dpi.S(24));
      Glyphs.Draw(g, Glyph.Alert, icon, tint, 0, 2f);
      int left = icon.Right + Dpi.S(14), width = closeBounds.Left - left - Dpi.S(8);
      const TextFormatFlags flags = TextFormatFlags.Left | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix;
      TextRenderer.DrawText(g, title, titleFont, new Rectangle(left, Dpi.S(14), width, Dpi.S(24)), ForeColor, flags | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
      TextRenderer.DrawText(g, message, bodyFont, new Rectangle(left, Dpi.S(40), Width - left - Dpi.S(16), Dpi.S(38)), Theme.Mix(card, ForeColor, 0.78f), flags | TextFormatFlags.WordBreak);
      if (closeHover) g.FillRoundedRectangle(Theme.Mix(card, ForeColor, 0.14f), closeBounds, Dpi.S(6));
      Glyphs.Draw(g, Glyph.Close, Rectangle.Inflate(closeBounds, -Dpi.S(6), -Dpi.S(6)), ForeColor);
    }

    protected override void Dispose(bool disposing) {
      if (disposing) { timer.Dispose(); titleFont.Dispose(); bodyFont.Dispose(); }
      base.Dispose(disposing);
    }
  }
}
