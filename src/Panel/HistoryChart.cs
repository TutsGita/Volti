// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.IO;
using System.Windows.Forms;

namespace Volti {
  // Battery level over the last 24 hours, with a dashed projection to empty when an estimate exists.
  sealed class HistoryChart : Control {
    internal static readonly int ChartHeight = Dpi.S(132);
    static readonly TimeSpan Window = TimeSpan.FromHours(24);

    // Where the points come from. The demo panel replaces it with sample curves.
    internal static Func<DeviceView, IList<LogPoint>> Source = ReadLog;
    static BatteryLog cached;
    static DateTime cachedWrite;

    static IList<LogPoint> ReadLog(DeviceView device) {
      try {
        string path = BatteryLog.DefaultPath;
        DateTime write = File.Exists(path) ? File.GetLastWriteTimeUtc(path) : DateTime.MinValue;
        if (cached == null || write != cachedWrite) { cached = new BatteryLog(path); cachedWrite = write; }
      } catch (IOException) { if (cached == null) return new LogPoint[0]; }
        catch (UnauthorizedAccessException) { if (cached == null) return new LogPoint[0]; }
      return cached.Points(device.Id);
    }

    readonly Font titleFont = new Font("Segoe UI", 9f, FontStyle.Bold);
    readonly Font smallFont = new Font("Segoe UI", 8f);
    IList<LogPoint> points = new LogPoint[0];
    DeviceView device;

    internal HistoryChart() {
      SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
      AccessibleRole = AccessibleRole.Chart;
      Height = ChartHeight;
    }

    internal void Display(DeviceView view) {
      device = view;
      points = Source(view) ?? new LogPoint[0];
      AccessibleName = L.T("Battery history");
      AccessibleDescription = Summary();
      Invalidate();
    }

    // "Runs out around 18:40", "Charging" or nothing.
    string Summary() {
      if (device == null) return "";
      if (device.Charging) return L.T("Charging");
      int minutes = device.RemainingMinutes;
      if (minutes < 0 || !device.HasPercent) return "";
      DateTime end = DateTime.Now.AddMinutes(minutes);
      string time = end.ToString("HH:mm", CultureInfo.InvariantCulture);
      string when = end.Date == DateTime.Today ? time
        : end.Date == DateTime.Today.AddDays(1) ? L.F("tomorrow at {0}", time)
        : end.ToString("d", CultureInfo.CurrentCulture) + " " + time;
      return L.F("Runs out around {0}", when);
    }

    protected override void OnPaint(PaintEventArgs e) {
      var g = e.Graphics;
      g.SmoothingMode = SmoothingMode.AntiAlias;
      g.Clear(BackColor);
      const TextFormatFlags left = TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.EndEllipsis | TextFormatFlags.SingleLine;
      const TextFormatFlags right = TextFormatFlags.Right | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine;
      TextRenderer.DrawText(g, L.T("Last 24 hours"), titleFont, new Rectangle(0, 0, Width / 2, Dpi.S(20)), Theme.Ink, left);
      Color tint = device != null && device.HasPercent ? Theme.Battery(device.Percent) : Theme.Accent;
      TextRenderer.DrawText(g, Summary(), smallFont, new Rectangle(Width / 2, 0, Width / 2, Dpi.S(20)), tint, right);

      var plot = new Rectangle(Dpi.S(40), Dpi.S(26), Width - Dpi.S(44), Height - Dpi.S(26) - Dpi.S(20));
      if (plot.Width < Dpi.S(40) || plot.Height < Dpi.S(30)) return;
      using (var grid = new Pen(Theme.Line) { DashStyle = DashStyle.Dot }) {
        foreach (int level in new[] { 0, 50, 100 }) {
          float y = plot.Bottom - plot.Height * level / 100f;
          g.DrawLine(grid, plot.Left, y, plot.Right, y);
          TextRenderer.DrawText(g, level + "%", smallFont, new Rectangle(0, (int)y - Dpi.S(8), plot.Left - Dpi.S(4), Dpi.S(16)), Theme.Muted, right);
        }
      }

      DateTime now = DateTime.UtcNow, start = now - Window;
      int minutes = device == null || device.Charging ? -1 : device.RemainingMinutes;
      // Leave room on the right for the projection, up to a quarter of the chart.
      TimeSpan ahead = minutes > 0 ? TimeSpan.FromMinutes(Math.Min(minutes, Window.TotalMinutes / 3)) : TimeSpan.Zero;
      double span = (Window + ahead).TotalMinutes;
      Func<DateTime, float> x = t => plot.Left + (float)((t - start).TotalMinutes / span) * plot.Width;
      Func<int, float> yOf = p => plot.Bottom - plot.Height * p / 100f;

      // Hour labels: start, middle and now.
      foreach (var mark in new[] { start, start.AddHours(12), now }) {
        string label = mark.ToLocalTime().ToString("HH:mm", CultureInfo.InvariantCulture);
        float px = x(mark);
        TextRenderer.DrawText(g, label, smallFont, new Rectangle((int)px - Dpi.S(30), plot.Bottom + Dpi.S(2), Dpi.S(60), Dpi.S(18)), Theme.Muted,
          TextFormatFlags.HorizontalCenter | TextFormatFlags.Top | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine);
      }

      var visible = new List<PointF>();
      var charging = new List<bool>();
      for (int i = 0; i < points.Count; i++) {
        var p = points[i];
        if (p.Utc < start) {
          // Keep the last point before the window so that the line starts at the left edge.
          if (i + 1 < points.Count && points[i + 1].Utc >= start) { visible.Add(new PointF(plot.Left, yOf(p.Percent))); charging.Add(p.Charging); }
          continue;
        }
        visible.Add(new PointF(x(p.Utc), yOf(p.Percent)));
        charging.Add(p.Charging);
      }
      // Extend the line to now with the current reading.
      if (device != null && device.HasPercent) {
        visible.Add(new PointF(x(now), yOf(device.Percent)));
        charging.Add(device.Charging);
      }
      if (visible.Count < 2) {
        TextRenderer.DrawText(g, L.T("Collecting history. The chart fills in as the battery changes."), smallFont, plot, Theme.Muted,
          TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.WordBreak | TextFormatFlags.NoPrefix);
        return;
      }

      // Area under the curve, then the line. Charging stretches use the accent colour.
      using (var area = new GraphicsPath()) {
        area.AddLine(visible[0].X, plot.Bottom, visible[0].X, visible[0].Y);
        for (int i = 1; i < visible.Count; i++) area.AddLine(visible[i - 1], visible[i]);
        area.AddLine(visible[visible.Count - 1].X, visible[visible.Count - 1].Y, visible[visible.Count - 1].X, plot.Bottom);
        area.CloseFigure();
        using (var fill = new LinearGradientBrush(plot, Color.FromArgb(90, tint), Color.FromArgb(8, tint), LinearGradientMode.Vertical))
          g.FillPath(fill, area);
      }
      using (var line = new Pen(tint, Dpi.S(2f)) { LineJoin = LineJoin.Round, StartCap = LineCap.Round, EndCap = LineCap.Round })
      using (var charge = new Pen(Theme.Accent, Dpi.S(2f)) { LineJoin = LineJoin.Round, StartCap = LineCap.Round, EndCap = LineCap.Round })
        for (int i = 1; i < visible.Count; i++) g.DrawLine(charging[i] ? charge : line, visible[i - 1], visible[i]);

      PointF last = visible[visible.Count - 1];
      if (minutes > 0) {
        var end = new PointF(x(now.AddMinutes(minutes)), plot.Bottom);
        if (end.X > plot.Right) end = new PointF(plot.Right, last.Y + (plot.Bottom - last.Y) * (plot.Right - last.X) / Math.Max(1f, end.X - last.X));
        using (var dash = new Pen(Color.FromArgb(170, tint), Dpi.S(1.5f)) { DashStyle = DashStyle.Dash }) g.DrawLine(dash, last, end);
      }
      using (var dot = new SolidBrush(tint)) g.FillEllipse(dot, last.X - Dpi.S(3.5f), last.Y - Dpi.S(3.5f), Dpi.S(7f), Dpi.S(7f));
    }

    protected override void Dispose(bool disposing) {
      if (disposing) { titleFont.Dispose(); smallFont.Dispose(); }
      base.Dispose(disposing);
    }
  }
}
