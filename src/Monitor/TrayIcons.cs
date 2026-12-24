// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Windows.Forms;

namespace Volti {
  // One tray icon per device with a reading, plus a Volti icon whenever no device icon is visible.
  sealed class TrayIcons : IDisposable {
    sealed class Entry {
      internal NotifyIcon Icon;
      internal Icon Image;
      internal string State;
      internal DeviceView Device;
    }

    // The Windows 11 taskbar in dark and light mode.
    internal static readonly Color DarkTaskbar = Color.FromArgb(32, 32, 32), LightTaskbar = Color.FromArgb(238, 238, 238);

    static Color LevelColor(int percent, bool lightTaskbar) { return Theme.Legible(Theme.Battery(percent), lightTaskbar ? LightTaskbar : DarkTaskbar); }

    readonly Icon appIcon;
    readonly Action openPanel;
    readonly ContextMenuStrip menu;
    readonly ToolStripMenuItem openItem, taskbarItem, exitItem;
    readonly ToolStripSeparator deviceSeparator = new ToolStripSeparator();
    readonly List<ToolStripMenuItem> deviceItems = new List<ToolStripMenuItem>();
    readonly Dictionary<string, Entry> entries = new Dictionary<string, Entry>(StringComparer.Ordinal);
    readonly NotifyIcon applicationIcon;
    Icon lowestImage;
    string lowestState;
    bool lightTaskbar;
    DeviceView lowest;
    readonly bool customPreview = !AppInfo.HasSwitch("--no-tray-preview");
    DateTime lastOpen;

    NotifyIcon hovered;
    Timer hoverTimer;
    TrayPreview preview;
    Point hoverAnchor;
    DateTime hoverSince;

    internal TrayIcons(Icon appIcon, Action openPanel, Action exit) {
      this.appIcon = appIcon;
      this.openPanel = openPanel;
      menu = new ContextMenuStrip { Renderer = new MenuRenderer(), ShowImageMargin = false, ShowCheckMargin = false };
      openItem = new ToolStripMenuItem();
      openItem.Click += (s, e) => openPanel();
      taskbarItem = new ToolStripMenuItem();
      taskbarItem.Click += (s, e) => OpenTaskbarSettings();
      exitItem = new ToolStripMenuItem();
      exitItem.Click += (s, e) => exit();
      menu.Items.AddRange(new ToolStripItem[] { deviceSeparator, openItem, taskbarItem, exitItem });
      applicationIcon = new NotifyIcon { Icon = appIcon, Text = AppInfo.Name, ContextMenuStrip = menu };
      Wire(applicationIcon, () => lowest);
      ApplyLanguage();
      ApplyTheme();
    }

    static void OpenTaskbarSettings() {
      try { using (Process.Start(new ProcessStartInfo("ms-settings:taskbar") { UseShellExecute = true })) {} }
      catch (System.ComponentModel.Win32Exception) { MessageBox.Show(L.T("Could not open Windows taskbar settings."), AppInfo.Name); }
    }

    internal void ApplyLanguage() {
      openItem.Text = L.T("Open Volti");
      taskbarItem.Text = L.T("Windows taskbar settings");
      exitItem.Text = L.T("Exit");
    }

    internal void ApplyTheme() {
      ClearPreview();
      menu.BackColor = Theme.Surface;
      menu.ForeColor = Theme.Ink;
      foreach (var entry in entries.Values) entry.State = null; // Recolour on the next update.
      lowestState = null;
    }

    static bool ShowsInTray(DeviceView device) { return device.Slot >= 0 ? device.HasPercent : !device.Unavailable; }

    internal void Update(IList<DeviceView> devices) {
      var present = new HashSet<string>();
      bool anyVisible = false;
      bool lowestOnly = Settings.TrayLowestOnly;
      lightTaskbar = Settings.TaskbarLight;
      foreach (var device in devices) {
        if (!ShowsInTray(device)) continue;
        present.Add(device.Id);
        Entry entry;
        if (!entries.TryGetValue(device.Id, out entry)) {
          entry = new Entry { Icon = new NotifyIcon { Icon = appIcon, ContextMenuStrip = menu } };
          string id = device.Id;
          Wire(entry.Icon, () => { Entry current; return entries.TryGetValue(id, out current) ? current.Device : null; });
          entries.Add(device.Id, entry);
        }
        entry.Device = device;
        string label = device.DisplayName + ": " + device.DisplayLevel;
        entry.Icon.Text = customPreview ? "" : (label.Length > 63 ? label.Substring(0, 63) : label);
        string state = device.Kind + "|" + device.Percent + "|" + device.Charging + "|" + Theme.Current.Name + "|" + Settings.TrayIconStyle + "|" + lightTaskbar;
        if (entry.State != state) {
          var next = CreateIcon(device, lightTaskbar);
          entry.Icon.Icon = next;
          if (entry.Image != null) entry.Image.Dispose();
          entry.Image = next;
          entry.State = state;
        }
        entry.Icon.Visible = !lowestOnly && Settings.IsTrayVisible(device.Id);
        anyVisible |= entry.Icon.Visible;
      }
      foreach (string id in new List<string>(entries.Keys)) {
        if (present.Contains(id)) continue;
        var entry = entries[id];
        if (hovered == entry.Icon) ClearPreview();
        entry.Icon.Dispose();
        if (entry.Image != null) entry.Image.Dispose();
        entries.Remove(id);
      }
      UpdateLowest(lowestOnly ? Lowest(devices) : null, devices);
      applicationIcon.Visible = !anyVisible;
      UpdateMenu(devices);
    }

    // The device with the lowest percentage among those allowed in the tray.
    internal static DeviceView Lowest(IList<DeviceView> devices) {
      DeviceView result = null;
      foreach (var device in devices)
        if (device.HasPercent && Settings.IsTrayVisible(device.Id) && (result == null || device.Percent < result.Percent)) result = device;
      return result;
    }

    // In single-icon mode the Volti icon becomes the lowest level, drawn as a number.
    void UpdateLowest(DeviceView device, IList<DeviceView> devices) {
      if (hovered == applicationIcon && (device == null) != (lowest == null)) ClearPreview();
      lowest = device;
      string state = device == null ? null : device.Percent + "|" + device.Charging + "|" + Theme.Current.Name + "|" + Settings.TrayIconStyle + "|" + lightTaskbar;
      if (state != lowestState) {
        Icon next = device == null ? null : CreateLevelIcon(device.Percent, device.Charging, lightTaskbar);
        applicationIcon.Icon = next ?? appIcon;
        if (lowestImage != null) lowestImage.Dispose();
        lowestImage = next;
        lowestState = state;
      }
      if (device == null) { applicationIcon.Text = AppInfo.Name; return; }
      if (customPreview) { applicationIcon.Text = ""; return; }
      var parts = new List<string>();
      foreach (var item in devices) if (item.HasPercent) parts.Add(item.DisplayName + " " + item.Percent + "%");
      string text = string.Join(" · ", parts);
      applicationIcon.Text = text.Length > 63 ? text.Substring(0, 62) + "…" : text;
    }

    static Icon CreateLevelIcon(int percent, bool charging, bool lightTaskbar) {
      string style = Settings.TrayIconStyle;
      using (var bitmap = style == "number" ? DrawLevel(percent, charging, lightTaskbar) : DrawStyled(style, percent, charging, null, lightTaskbar)) {
        IntPtr handle = bitmap.GetHicon();
        try { using (var source = Icon.FromHandle(handle)) return (Icon)source.Clone(); }
        finally { Win32.DestroyIcon(handle); }
      }
    }

    // The single tray icon: the lowest percentage as a number over a level bar.
    internal static Bitmap DrawLevel(int percent, bool charging, bool lightTaskbar = false) {
      Color color = LevelColor(percent, lightTaskbar);
      var bitmap = new Bitmap(32, 32, PixelFormat.Format32bppArgb);
      {
        using (var g = Graphics.FromImage(bitmap)) {
          g.Clear(Color.Transparent);
          g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
          g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
          string text = percent.ToString(System.Globalization.CultureInfo.InvariantCulture);
          float size = text.Length >= 3 ? 13f : 19f;
          using (var font = new Font("Segoe UI", size, FontStyle.Bold, GraphicsUnit.Pixel))
          using (var brush = new SolidBrush(color))
          using (var format = new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Center }) {
            g.DrawString(text, font, brush, new RectangleF(-2, -1, 36, 27), format);
          }
          // Level bar along the bottom edge; a bolt-coloured outline while charging.
          using (var track = new SolidBrush(Color.FromArgb(90, color))) g.FillRectangle(track, 3, 26, 26, 4);
          using (var fill = new SolidBrush(color)) g.FillRectangle(fill, 3, 26, Math.Max(1, 26 * percent / 100), 4);
          if (charging) using (var pen = new Pen(color, 1.5f)) g.DrawRectangle(pen, 1, 24, 29, 7);
        }
      }
      return bitmap;
    }

    // Ring: an arc filled to the level around the device art (or the number, for the single icon).
    // Battery: a cell that fills up, with a bolt while charging.
    internal static Bitmap DrawStyled(string style, int percent, bool charging, DeviceKind? kind, bool lightTaskbar = false) {
      Color color = LevelColor(percent, lightTaskbar);
      var bitmap = new Bitmap(32, 32, PixelFormat.Format32bppArgb);
      using (var g = Graphics.FromImage(bitmap)) {
        g.Clear(Color.Transparent);
        g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
        g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
        if (style == "battery") {
          var body = new RectangleF(1.5f, 7.5f, 26f, 17f);
          using (var pen = new Pen(color, 2.5f)) g.DrawRoundedRectangle(pen, body.X, body.Y, body.Width, body.Height, 4f);
          using (var nub = new SolidBrush(color)) g.FillRectangle(nub, 28.5f, 12.5f, 3f, 7f);
          float inner = body.Width - 6f;
          using (var fill = new SolidBrush(color)) g.FillRectangle(fill, body.X + 3f, body.Y + 3f, Math.Max(2f, inner * Math.Min(100, percent) / 100f), body.Height - 6f);
          if (charging) {
            using (var halo = new Pen(Color.FromArgb(200, 20, 20, 24), 3f) { LineJoin = System.Drawing.Drawing2D.LineJoin.Round })
            using (var bolt = new System.Drawing.Drawing2D.GraphicsPath()) {
              bolt.AddPolygon(new[] { new PointF(16.5f, 8f), new PointF(9.5f, 17f), new PointF(14.5f, 17f), new PointF(12.5f, 24.5f), new PointF(20f, 14.5f), new PointF(15f, 14.5f) });
              g.DrawPath(halo, bolt);
              using (var white = new SolidBrush(Color.White)) g.FillPath(white, bolt);
            }
          }
          return bitmap;
        }
        // Ring.
        var ring = new RectangleF(2.5f, 2.5f, 27f, 27f);
        using (var track = new Pen(Color.FromArgb(80, color), 3.5f)) g.DrawEllipse(track, ring);
        using (var arc = new Pen(color, 3.5f) { StartCap = System.Drawing.Drawing2D.LineCap.Round, EndCap = System.Drawing.Drawing2D.LineCap.Round })
          g.DrawArc(arc, ring, -90f, Math.Max(8f, 360f * Math.Min(100, percent) / 100f));
        if (kind.HasValue) DeviceArt.Draw(g, kind.Value, color, new Rectangle(8, 8, 16, 16));
        else {
          string text = percent.ToString(System.Globalization.CultureInfo.InvariantCulture);
          using (var font = new Font("Segoe UI", text.Length >= 3 ? 9f : 12f, FontStyle.Bold, GraphicsUnit.Pixel))
          using (var brush = new SolidBrush(color))
          using (var format = new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Center })
            g.DrawString(text, font, brush, new RectangleF(0, 0.5f, 32, 32), format);
        }
        if (charging) using (var dot = new SolidBrush(color)) g.FillEllipse(dot, 24f, 0f, 8f, 8f);
      }
      return bitmap;
    }

    void UpdateMenu(IList<DeviceView> devices) {
      foreach (var item in deviceItems) { menu.Items.Remove(item); item.Dispose(); }
      deviceItems.Clear();
      int index = 0;
      foreach (var device in devices) {
        if (!ShowsInTray(device)) continue;
        var item = new ToolStripMenuItem(device.DisplayName + ": " + device.DisplayLevel + (device.Charging ? "  " + Battery.Charging : "")) { Enabled = false };
        menu.Items.Insert(index++, item);
        deviceItems.Add(item);
      }
      deviceSeparator.Visible = index > 0;
    }

    // The icon that should carry a balloon or anchor a notice.
    internal NotifyIcon Visible() {
      foreach (var entry in entries.Values) if (entry.Icon.Visible) return entry.Icon;
      return applicationIcon;
    }

    // A device's own icon, in the chosen style. Without a percentage only the device art can show.
    static Icon CreateIcon(DeviceView device, bool lightTaskbar) {
      string style = Settings.TrayIconStyle;
      Bitmap image;
      if (!device.HasPercent) {
        image = new Bitmap(32, 32, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(image)) {
          g.Clear(Color.Transparent);
          DeviceArt.Draw(g, device.Kind, Color.FromArgb(130, 132, 143), new Rectangle(0, 0, 32, 32));
        }
      } else if (style == "number") image = DrawLevel(device.Percent, device.Charging, lightTaskbar);
      else image = DrawStyled(style, device.Percent, device.Charging, device.Kind, lightTaskbar);
      using (var bitmap = image) {
        IntPtr handle = bitmap.GetHicon();
        try { using (var source = Icon.FromHandle(handle)) return (Icon)source.Clone(); }
        finally { Win32.DestroyIcon(handle); }
      }
    }

    void Wire(NotifyIcon icon, Func<DeviceView> device) {
      icon.MouseClick += (s, e) => {
        if (e.Button != MouseButtons.Left) return;
        ClearPreview();
        // A double click arrives as two clicks; open the panel once.
        DateTime now = DateTime.UtcNow;
        if (now - lastOpen < TimeSpan.FromMilliseconds(SystemInformation.DoubleClickTime)) return;
        lastOpen = now;
        openPanel();
      };
      if (device == null || !customPreview) return;
      icon.MouseMove += (s, e) => {
        Point position = Cursor.Position;
        if (hovered == icon && (preview != null || (Math.Abs(position.X - hoverAnchor.X) <= 3 && Math.Abs(position.Y - hoverAnchor.Y) <= 3))) return;
        ClearPreview();
        hovered = icon;
        hoverAnchor = position;
        hoverSince = DateTime.UtcNow;
        hoverTimer = new Timer { Interval = 125 };
        hoverTimer.Tick += (s2, e2) => {
          Point now = Cursor.Position;
          if (!icon.Visible || Math.Abs(now.X - hoverAnchor.X) > 9 || Math.Abs(now.Y - hoverAnchor.Y) > 9) { ClearPreview(); return; }
          if (preview != null || DateTime.UtcNow - hoverSince < TimeSpan.FromMilliseconds(375)) return;
          var current = device();
          if (current == null) { ClearPreview(); return; }
          preview = new TrayPreview(hoverAnchor, current);
          preview.Show();
        };
        hoverTimer.Start();
      };
    }

    internal void ClearPreview() {
      if (hoverTimer != null) { hoverTimer.Dispose(); hoverTimer = null; }
      if (preview != null) { preview.Dispose(); preview = null; }
      hovered = null;
    }

    public void Dispose() {
      ClearPreview();
      foreach (var entry in entries.Values) { entry.Icon.Dispose(); if (entry.Image != null) entry.Image.Dispose(); }
      entries.Clear();
      applicationIcon.Dispose();
      if (lowestImage != null) lowestImage.Dispose();
      menu.Dispose();
    }
  }
}
