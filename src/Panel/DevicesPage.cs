// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;

namespace Volti {
  // Overview: a summary header and one card per device.
  sealed class DevicesPage : Control {
    readonly MonitorConnection connection;
    readonly Label title = new Label { AutoSize = false, AutoEllipsis = true };
    readonly Label summary = new Label { AutoSize = false, AutoEllipsis = true };
    readonly FlatButton sort, detect;
    readonly ContextMenuStrip sortMenu = new ContextMenuStrip();
    readonly ScrollPanel list = new ScrollPanel();
    readonly Dictionary<string, DeviceRow> rows = new Dictionary<string, DeviceRow>();
    readonly Label emptyTitle = new Label { TextAlign = ContentAlignment.MiddleCenter };
    readonly Label emptyText = new Label { TextAlign = ContentAlignment.TopCenter };
    readonly FlatButton emptyAction;
    readonly Font titleFont = UiFont.Semibold(16f);
    readonly Font emptyFont = UiFont.Semibold(11.5f);
    readonly Timer spinner = new Timer { Interval = 40 };
    readonly Timer motion = new Timer { Interval = 33 };
    readonly DateTime motionStart = DateTime.UtcNow;
    List<DeviceView> devices = new List<DeviceView>();
    bool online;
    DateTime scanDeadline;
    internal event EventHandler PreferencesChanged;

    internal DevicesPage(MonitorConnection connection) {
      this.connection = connection;
      SetStyle(ControlStyles.OptimizedDoubleBuffer | ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint, true);
      title.Text = L.T("Devices");
      title.Font = titleFont;
      summary.ForeColor = Theme.Muted;
      sort = new FlatButton("", Glyph.Sort, ButtonStyle.Subtle) { AccessibleName = L.T("Sort devices") };
      sort.Click += (s, e) => ShowSortMenu();
      detect = new FlatButton(L.T("Detect devices"), Glyph.Refresh, ButtonStyle.Primary);
      detect.Click += (s, e) => DetectOrStart();
      emptyTitle.Font = emptyFont;
      emptyAction = new FlatButton(L.T("Detect devices"), Glyph.Refresh, ButtonStyle.Secondary);
      emptyAction.Click += (s, e) => DetectOrStart();
      list.Content.Controls.AddRange(new Control[] { emptyTitle, emptyText, emptyAction });
      Controls.AddRange(new Control[] { title, summary, sort, detect, list });
      foreach (var option in new[] { new[] { "default", "Default order" }, new[] { "level", "Lowest battery first" }, new[] { "name", "Name" } }) {
        string key = option[0];
        var item = new ToolStripMenuItem(L.T(option[1])) { Tag = key };
        item.Click += (s, e) => { Settings.DeviceSort = key; Arrange(); };
        sortMenu.Items.Add(item);
      }
      spinner.Tick += (s, e) => Spin();
      motion.Tick += (s, e) => Animate();
    }

    // Charging frames get a slow sweep, critical ones a pulsing outline. Off when Windows animations are off.
    // Screenshots freeze the frames so every capture is the same.
    internal bool Frozen;

    internal void UpdateMotion() {
      bool wanted = !Frozen && Visible && Win32.AnimationsEnabled && rows.Values.Any(r => r.Model.Charging || r.Model.Critical);
      var form = FindForm();
      if (form != null && form.WindowState == FormWindowState.Minimized) wanted = false;
      if (wanted == motion.Enabled) return;
      motion.Enabled = wanted;
      if (!wanted) foreach (var row in rows.Values) { row.Pulse = 1f; row.Glint = -1f; row.Invalidate(); }
    }

    void Animate() {
      var form = FindForm();
      if (form != null && form.WindowState == FormWindowState.Minimized) { UpdateMotion(); return; }
      double t = (DateTime.UtcNow - motionStart).TotalSeconds;
      float pulse = (float)(0.5 + 0.5 * Math.Cos(t * 2 * Math.PI / 1.6));
      double cycle = t % 2.8, sweep = 1.2;
      float glint = cycle < sweep ? (float)(1 - Math.Pow(1 - cycle / sweep, 3)) : -1f;
      foreach (var row in rows.Values) {
        var m = row.Model;
        if (m.Critical) { row.Pulse = pulse; row.Invalidate(new Rectangle(0, 0, row.Width, row.Height)); }
        if (m.Charging && (glint >= 0 || row.Glint >= 0)) { row.Glint = glint; row.Invalidate(new Rectangle(0, 0, row.Width, DeviceRow.CollapsedHeight)); }
      }
    }

    protected override void OnVisibleChanged(EventArgs e) { base.OnVisibleChanged(e); UpdateMotion(); }

    void ShowSortMenu() {
      sortMenu.Renderer = new MenuRenderer();
      sortMenu.BackColor = Theme.Surface;
      string current = Settings.DeviceSort;
      foreach (ToolStripMenuItem item in sortMenu.Items) { item.Checked = Equals(item.Tag, current); item.ForeColor = Theme.Ink; }
      sortMenu.Show(sort, new Point(0, sort.Height));
    }

    internal void DetectOrStart() {
      if (!online) { connection.StartMonitor(); return; }
      connection.Detect();
      scanDeadline = DateTime.UtcNow.AddSeconds(15);
      spinner.Start();
    }

    void Spin() {
      if (connection.ScanFinished() || DateTime.UtcNow >= scanDeadline) {
        spinner.Stop();
        detect.GlyphAngle = emptyAction.GlyphAngle = 0;
      } else detect.GlyphAngle = emptyAction.GlyphAngle = (detect.GlyphAngle + 24) % 360;
      detect.Invalidate();
      emptyAction.Invalidate();
    }

    internal void ExpandFirst() {
      var first = Ordered().FirstOrDefault(d => rows[d.Id].Device.HasAlerts);
      if (first != null && !rows[first.Id].Expanded) rows[first.Id].ToggleOptions();
    }

    internal bool Scanning { get { return spinner.Enabled; } }

    internal void SetDevices(List<DeviceView> next, bool monitorOnline) {
      devices = next;
      online = monitorOnline;
      detect.Text = L.T(online ? "Detect devices" : "Start monitor");
      detect.AccessibleName = detect.Text;
      emptyAction.Text = detect.Text;
      var seen = new HashSet<string>();
      foreach (var device in devices) {
        seen.Add(device.Id);
        DeviceRow row;
        if (!rows.TryGetValue(device.Id, out row)) {
          row = new DeviceRow(device);
          row.LayoutChanged += (s, e) => { Arrange(); list.Reveal((Control)s); };
          row.PreferencesChanged += (s, e) => { if (PreferencesChanged != null) PreferencesChanged(this, EventArgs.Empty); };
          row.GotFocus += (s, e) => list.Reveal((Control)s);
          rows.Add(device.Id, row);
          list.Content.Controls.Add(row);
          row.ApplyTheme();
        } else row.SetDevice(device);
      }
      foreach (string id in rows.Keys.Where(id => !seen.Contains(id)).ToList()) {
        rows[id].Dispose();
        rows.Remove(id);
      }
      UpdateSummary();
      MarkLowest();
      Arrange();
      UpdateMotion();
    }

    // The lowest device leads the party: its frame is outlined in its level colour.
    void MarkLowest() {
      var measured = devices.Where(d => d.HasPercent && !d.Unavailable).ToList();
      string lowest = measured.Count < 2 ? null : measured.OrderBy(d => d.Percent).First().Id;
      foreach (var pair in rows) {
        bool value = pair.Key == lowest;
        if (pair.Value.Lowest != value) { pair.Value.Lowest = value; }
        pair.Value.Reload();
      }
    }

    void UpdateSummary() {
      if (!online) { summary.Text = L.T("Monitor offline"); return; }
      string count = devices.Count == 1 ? L.T("1 device") : L.F("{0} devices", devices.Count);
      var lowest = devices.Where(d => d.HasPercent && !d.Unavailable).OrderBy(d => d.Percent).FirstOrDefault();
      summary.Text = lowest == null || devices.Count < 2 ? count : count + "  ·  " + L.F("{0} is lowest at {1}%", lowest.DisplayName, lowest.Percent);
    }

    IEnumerable<DeviceView> Ordered() {
      switch (Settings.DeviceSort) {
        case "level": return devices.OrderBy(d => d.HasPercent ? d.Percent : 101).ThenBy(d => d.DisplayName, StringComparer.CurrentCultureIgnoreCase);
        case "name": return devices.OrderBy(d => d.DisplayName, StringComparer.CurrentCultureIgnoreCase);
        default: return devices;
      }
    }

    protected override void OnResize(EventArgs e) { base.OnResize(e); Arrange(); }

    void Arrange() {
      if (detect == null) return;
      int pad = Dpi.S(20);
      int width = ClientSize.Width;
      bool sortable = rows.Count > 1;
      sort.Visible = sortable;
      detect.Width = detect.PreferredWidth;
      detect.Location = new Point(width - pad - detect.Width, Dpi.S(12));
      sort.SetBounds(detect.Left - Dpi.S(42), Dpi.S(12), Dpi.S(34), Dpi.S(34));
      title.SetBounds(pad, Dpi.S(12), Math.Max(Dpi.S(60), (sortable ? sort.Left : detect.Left) - pad - Dpi.S(8)), Dpi.S(34));
      summary.SetBounds(pad + 1, Dpi.S(48), Math.Max(Dpi.S(60), width - pad * 2), Dpi.S(20));
      list.SetBounds(Dpi.S(14), Dpi.S(76), width - Dpi.S(14), Math.Max(0, ClientSize.Height - Dpi.S(76)));

      int y = Dpi.S(2), rowWidth = Math.Max(Dpi.S(200), width - pad * 2);
      bool empty = rows.Count == 0;
      emptyTitle.Visible = emptyText.Visible = emptyAction.Visible = empty;
      if (empty) {
        emptyTitle.Text = L.T(online ? "No battery readings yet" : "Monitor offline");
        emptyText.Text = L.T(online
          ? "Connect a supported receiver or Bluetooth device, then select Detect devices."
          : "The monitor is not running, so readings are paused.");
        emptyTitle.SetBounds(Dpi.S(6), Dpi.S(60), rowWidth, Dpi.S(28));
        emptyText.SetBounds(Dpi.S(26), Dpi.S(92), rowWidth - Dpi.S(40), Dpi.S(44));
        emptyAction.Width = emptyAction.PreferredWidth;
        emptyAction.Location = new Point(Dpi.S(6) + (rowWidth - emptyAction.Width) / 2, Dpi.S(144));
        y = emptyAction.Bottom + Dpi.S(12);
      }
      foreach (var device in Ordered()) {
        var row = rows[device.Id];
        row.SetBounds(Dpi.S(6), y, rowWidth, row.Height);
        y += row.Height + Dpi.S(6);
      }
      list.ContentHeight = y;
    }

    internal void ApplyTheme() {
      BackColor = list.BackColor = list.Content.BackColor = Theme.Surface;
      foreach (Control c in new Control[] { title, emptyTitle }) { c.BackColor = Theme.Surface; c.ForeColor = Theme.Ink; }
      foreach (Control c in new Control[] { summary, emptyText }) { c.BackColor = Theme.Surface; c.ForeColor = Theme.Muted; }
      foreach (var row in rows.Values) row.ApplyTheme();
      Invalidate(true);
    }

    protected override void Dispose(bool disposing) {
      if (disposing) { spinner.Dispose(); motion.Dispose(); sortMenu.Dispose(); titleFont.Dispose(); emptyFont.Dispose(); }
      base.Dispose(disposing);
    }
  }
}
