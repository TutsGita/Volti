// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;

namespace Volti {
  // The board's column titles, on the top of the card the rows continue.
  sealed class BoardHeader : Control {
    internal BoardHeader() {
      SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
      Height = Dpi.S(32);
    }
    protected override void OnPaint(PaintEventArgs e) {
      var g = e.Graphics;
      g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
      g.Clear(Theme.Surface);
      using (var path = GraphicsExtensions.RoundedPath(new RectangleF(0, 0, Width - 1, Height), Dpi.S(8f), true, false)) {
        using (var b = new SolidBrush(Theme.Card)) g.FillPath(b, path);
        using (var pen = new Pen(Theme.Line)) g.DrawPath(pen, path);
      }
      DeviceLook.PaintBoardHeader(g, new Rectangle(0, 0, Width, Height), Theme.Current);
      using (var pen = new Pen(Theme.Line)) g.DrawLine(pen, 0, Height - 1, Width, Height - 1);
    }
  }

  // Overview: a summary header, the devices in the chosen layout, and the selected device's details.
  sealed class DevicesPage : Control {
    readonly MonitorConnection connection;
    readonly Label title = new Label { AutoSize = false, AutoEllipsis = true };
    readonly Label summary = new Label { AutoSize = false, AutoEllipsis = true };
    readonly FlatButton sort, detect;
    readonly ContextMenuStrip sortMenu = new ContextMenuStrip();
    readonly ToolTip tips = new ToolTip();
    readonly ScrollPanel list = new ScrollPanel();
    readonly Dictionary<string, DeviceItem> items = new Dictionary<string, DeviceItem>();
    readonly BoardHeader boardHeader = new BoardHeader();
    readonly Label emptyTitle = new Label { TextAlign = ContentAlignment.MiddleCenter };
    readonly Label emptyText = new Label { TextAlign = ContentAlignment.TopCenter };
    readonly FlatButton emptyAction;
    readonly Font titleFont = UiFont.Semibold(16f);
    readonly Font emptyFont = UiFont.Semibold(11.5f);
    readonly Timer spinner = new Timer { Interval = 40 };
    readonly Timer motion = new Timer { Interval = 33 };
    readonly DateTime motionStart = DateTime.UtcNow;
    List<DeviceView> devices = new List<DeviceView>();
    DeviceDetail detail;
    string selectedId, layout = Settings.LayoutOrDefault;
    bool online, choseLowest;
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
      tips.SetToolTip(sort, L.T("Sort devices"));
      detect = new FlatButton(L.T("Detect devices"), Glyph.Refresh, ButtonStyle.Primary);
      detect.Click += (s, e) => DetectOrStart();
      emptyTitle.Font = emptyFont;
      emptyAction = new FlatButton(L.T("Detect devices"), Glyph.Refresh, ButtonStyle.Secondary);
      emptyAction.Click += (s, e) => DetectOrStart();
      list.Content.Controls.AddRange(new Control[] { emptyTitle, emptyText, emptyAction, boardHeader });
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

    internal string View { get { return layout; } }

    internal string SelectedId { get { return selectedId; } }

    // After a rebuild (language change) the same device stays selected.
    internal void SelectById(string id) {
      if (id != null && items.ContainsKey(id)) { choseLowest = true; Select(id, false); }
    }

    internal void FocusFirst() {
      var first = Ordered().Select(d => items[d.Id]).FirstOrDefault();
      if (first != null) first.Focus(); else detect.Focus();
    }

    void SelectLowestForMixer() {
      if (choseLowest || layout != Layouts.Mixer || selectedId != null || devices.Count == 0) return;
      choseLowest = true;
      var lowest = devices.Where(d => d.HasPercent && !d.Unavailable).OrderBy(d => d.Percent).FirstOrDefault() ?? devices[0];
      Select(lowest.Id, false);
    }

    internal void SetLayout(string next) {
      if (next == layout) return;
      layout = next;
      foreach (var item in items.Values) { item.View = layout; item.Invalidate(); }
      SelectLowestForMixer();
      Arrange();
      UpdateSummary();
    }

    // Charging devices get a slow sweep, critical ones a pulse. Off when Windows animations are off.
    // Screenshots freeze them so every capture is the same.
    internal bool Frozen;

    internal void UpdateMotion() {
      bool wanted = !Frozen && Visible && Win32.AnimationsEnabled && items.Values.Any(r => r.Model.Charging || r.Model.Critical);
      var form = FindForm();
      if (form != null && form.WindowState == FormWindowState.Minimized) wanted = false;
      if (wanted == motion.Enabled) return;
      motion.Enabled = wanted;
      if (!wanted) foreach (var item in items.Values) { item.Pulse = 1f; item.Glint = -1f; item.Invalidate(); }
    }

    void Animate() {
      var form = FindForm();
      if (form != null && form.WindowState == FormWindowState.Minimized) { UpdateMotion(); return; }
      double t = (DateTime.UtcNow - motionStart).TotalSeconds;
      float pulse = (float)(0.5 + 0.5 * Math.Cos(t * 2 * Math.PI / 1.6));
      double cycle = t % 2.8, sweep = 1.2;
      float glint = cycle < sweep ? (float)(1 - Math.Pow(1 - cycle / sweep, 3)) : -1f;
      foreach (var item in items.Values) {
        var m = item.Model;
        if (m.Critical) { item.Pulse = pulse; item.Invalidate(); }
        if (m.Charging && (glint >= 0 || item.Glint >= 0)) { item.Glint = glint; item.Invalidate(); }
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

    // Screenshots: select the lowest device that has alert options.
    internal void SelectFirst() {
      var first = Ordered().Where(d => d.HasAlerts).OrderBy(d => d.HasPercent ? d.Percent : 101).FirstOrDefault();
      if (first != null) Select(first.Id, false);
    }

    internal bool Scanning { get { return spinner.Enabled; } }

    internal void SetDevices(List<DeviceView> next, bool monitorOnline) {
      devices = next;
      online = monitorOnline;
      detect.Text = L.T(online ? "Detect devices" : "Start monitor");
      detect.AccessibleName = detect.Text;
      emptyAction.Text = detect.Text;
      // Devices are found on their own, so detecting stays quiet until there is something to fix.
      detect.Style = online ? ButtonStyle.Secondary : ButtonStyle.Primary;
      emptyAction.Style = online ? ButtonStyle.Primary : ButtonStyle.Secondary;
      var seen = new HashSet<string>();
      foreach (var device in devices) {
        seen.Add(device.Id);
        DeviceItem item;
        if (!items.TryGetValue(device.Id, out item)) {
          item = new DeviceItem(device, tips) { View = layout };
          item.Activated += (s, e) => { var i = (DeviceItem)s; Select(i.Device.Id, true); };
          item.Navigate += (s, e) => MoveFocus((DeviceItem)s, e);
          item.GotFocus += (s, e) => list.Reveal((Control)s);
          items.Add(device.Id, item);
          list.Content.Controls.Add(item);
        } else item.SetDevice(device);
      }
      foreach (string id in items.Keys.Where(id => !seen.Contains(id)).ToList()) {
        items[id].Dispose();
        items.Remove(id);
      }
      if (selectedId != null && !items.ContainsKey(selectedId)) Select(null, false);
      MarkLowest();
      // The mixer opens on its quietest channel, so its detail panel is never empty on first look.
      SelectLowestForMixer();
      if (detail != null) {
        var device = devices.First(d => d.Id == selectedId);
        if (detail.HasAlertControls != device.HasAlerts) { string id = selectedId; Select(null, false); Select(id, false); }
        else detail.SetDevice(device);
      }
      UpdateSummary();
      Arrange();
      UpdateMotion();
    }

    // Selecting shows the device's details under the layout. Selecting it again hides them.
    void Select(string id, bool toggle) {
      if (toggle && id == selectedId) id = null;
      if (detail != null && (id == null || detail.Device.Id != id)) {
        list.Content.Controls.Remove(detail);
        detail.Dispose();
        detail = null;
      }
      selectedId = id;
      foreach (var pair in items) if (pair.Value.Selected != (pair.Key == id)) { pair.Value.Selected = pair.Key == id; pair.Value.Invalidate(); }
      if (id != null && detail == null) {
        var device = devices.First(d => d.Id == id);
        detail = new DeviceDetail(device);
        detail.LayoutChanged += (s, e) => Arrange();
        detail.PreferencesChanged += (s, e) => {
          foreach (var item in items.Values) item.Reload();
          if (PreferencesChanged != null) PreferencesChanged(this, EventArgs.Empty);
        };
        list.Content.Controls.Add(detail);
        detail.ApplyTheme();
      }
      Arrange();
      UpdateMotion();
      if (detail != null && toggle) list.Reveal(detail);
    }

    // Arrow keys move between devices in display order; Home and End jump to the ends.
    void MoveFocus(DeviceItem from, KeyEventArgs e) {
      var order = Ordered().Select(d => items[d.Id]).ToList();
      int i = order.IndexOf(from), next = i;
      switch (e.KeyCode) {
        case Keys.Left: next = i - 1; break;
        case Keys.Right: next = i + 1; break;
        case Keys.Up: case Keys.Down: next = order.IndexOf(Vertical(order, from, e.KeyCode == Keys.Up)); break;
        case Keys.Home: next = 0; break;
        case Keys.End: next = order.Count - 1; break;
        default: return;
      }
      e.Handled = true;
      if (next >= 0 && next < order.Count) order[next].Focus();
    }

    // The nearest item in the row above or below, by position, so full-width tiles and wrapped channels work.
    static DeviceItem Vertical(List<DeviceItem> order, DeviceItem from, bool up) {
      int cx = from.Left + from.Width / 2;
      return order.Where(c => c != from && (up ? c.Bottom <= from.Top : c.Top >= from.Bottom))
        .OrderBy(c => up ? from.Top - c.Bottom : c.Top - from.Bottom)
        .ThenBy(c => Math.Abs(c.Left + c.Width / 2 - cx)).FirstOrDefault();
    }

    // The lowest device leads: its peak light, outline or row shows it.
    void MarkLowest() {
      var measured = devices.Where(d => d.HasPercent && !d.Unavailable).ToList();
      string lowest = measured.Count < 2 ? null : measured.OrderBy(d => d.Percent).First().Id;
      foreach (var pair in items) {
        pair.Value.Lowest = pair.Key == lowest;
        pair.Value.Reload();
      }
    }

    void UpdateSummary() {
      if (!online) { summary.Text = L.T("Monitor offline"); return; }
      string count = devices.Count == 1 ? L.T("1 device") : L.F("{0} devices", devices.Count);
      if (layout == Layouts.Board) { summary.Text = devices.Count < 2 ? count : count + "  ·  " + L.T("sorted by when each battery runs out"); return; }
      var lowest = devices.Where(d => d.HasPercent && !d.Unavailable).OrderBy(d => d.Percent).FirstOrDefault();
      summary.Text = lowest == null || devices.Count < 2 ? count : count + "  ·  " + L.F("{0} is lowest at {1}%", lowest.DisplayName, lowest.Percent);
    }

    IEnumerable<DeviceView> Ordered() {
      // The board is a timetable: whatever runs out first is on top, then the devices without an estimate.
      if (layout == Layouts.Board)
        return devices.Select(d => new { d, m = items.ContainsKey(d.Id) ? items[d.Id].Model : FrameModel.From(d, "", false) })
          .OrderBy(x => x.m.Ends.Length > 0 ? 0 : x.m.Charging ? 1 : x.m.Status == DeviceStatus.Learning ? 2 : x.m.Stale ? 4 : 3)
          .ThenBy(x => x.m.EndsAt).ThenBy(x => x.d.HasPercent ? x.d.Percent : 101).Select(x => x.d).ToList();
      switch (Settings.DeviceSort) {
        case "level": return devices.OrderBy(d => d.HasPercent ? d.Percent : 101).ThenBy(d => d.DisplayName, StringComparer.CurrentCultureIgnoreCase);
        case "name": return devices.OrderBy(d => d.DisplayName, StringComparer.CurrentCultureIgnoreCase);
        default: return devices;
      }
    }

    protected override void OnResize(EventArgs e) { base.OnResize(e); Arrange(); }

    int RowWidth { get { return Math.Max(Dpi.S(200), ClientSize.Width - Dpi.S(40)); } }

    static int TileColumns(int width) { return width >= Dpi.S(600) ? 3 : 2; }

    void Arrange() {
      if (detect == null) return;
      int pad = Dpi.S(20);
      int width = ClientSize.Width;
      bool sortable = items.Count > 1 && layout != Layouts.Board;
      sort.Visible = sortable;
      detect.Width = detect.PreferredWidth;
      detect.Location = new Point(width - pad - detect.Width, Dpi.S(12));
      sort.SetBounds(detect.Left - Dpi.S(42), Dpi.S(12), Dpi.S(34), Dpi.S(34));
      title.SetBounds(pad, Dpi.S(12), Math.Max(Dpi.S(60), (sortable ? sort.Left : detect.Left) - pad - Dpi.S(8)), Dpi.S(34));
      summary.SetBounds(pad + 1, Dpi.S(48), Math.Max(Dpi.S(60), width - pad * 2), Dpi.S(20));
      list.SetBounds(Dpi.S(14), Dpi.S(76), width - Dpi.S(14), Math.Max(0, ClientSize.Height - Dpi.S(76)));

      int x0 = Dpi.S(6), y = Dpi.S(2), rowWidth = RowWidth;
      bool empty = items.Count == 0;
      emptyTitle.Visible = emptyText.Visible = emptyAction.Visible = empty;
      if (empty) {
        emptyTitle.Text = L.T(online ? "No battery readings yet" : "Monitor offline");
        emptyText.Text = L.T(online
          ? "Connect a supported receiver or Bluetooth device, then select Detect devices."
          : "The monitor is not running, so readings are paused.");
        emptyTitle.SetBounds(x0, Dpi.S(60), rowWidth, Dpi.S(28));
        emptyText.SetBounds(Dpi.S(26), Dpi.S(92), rowWidth - Dpi.S(40), Dpi.S(44));
        emptyAction.Width = emptyAction.PreferredWidth;
        emptyAction.Location = new Point(x0 + (rowWidth - emptyAction.Width) / 2, Dpi.S(144));
        y = emptyAction.Bottom + Dpi.S(12);
      }
      var ordered = Ordered().Select(d => items[d.Id]).ToList();
      boardHeader.Visible = layout == Layouts.Board && !empty;
      if (layout == Layouts.Mixer) y = ArrangeMixer(ordered, x0, y, rowWidth);
      else if (layout == Layouts.Board) y = ArrangeBoard(ordered, x0, y, rowWidth);
      else y = ArrangeTiles(ordered, x0, y, rowWidth);
      // Tab order follows the visual order, then the details.
      for (int i = 0; i < ordered.Count; i++) ordered[i].TabIndex = i;
      if (detail != null) {
        detail.TabIndex = ordered.Count;
        if (!empty) y += Dpi.S(6);
        detail.SetBounds(x0, y, rowWidth, detail.Height);
        y = detail.Bottom + Dpi.S(8);
      }
      list.ContentHeight = y;
    }

    // Channels side by side, wrapping onto a new row when they do not fit.
    int ArrangeMixer(List<DeviceItem> ordered, int x0, int y, int width) {
      if (ordered.Count == 0) return y;
      int gap = Dpi.S(4), min = Dpi.S(50), max = Dpi.S(76), height = Dpi.S(224);
      int perRow = Math.Max(1, Math.Min(ordered.Count, (width + gap) / (min + gap)));
      int strip = Math.Min(max, (width - gap * (perRow - 1)) / perRow);
      for (int i = 0; i < ordered.Count; i++) {
        int column = i % perRow, row = i / perRow;
        ordered[i].SetBounds(x0 + column * (strip + gap), y + row * (height + gap), strip, height);
      }
      int rows = (ordered.Count + perRow - 1) / perRow;
      return y + rows * (height + gap);
    }

    // Two (or three) columns of tiles. A device without a reading gets a short full-width tile at the end.
    int ArrangeTiles(List<DeviceItem> ordered, int x0, int y, int width) {
      int gap = Dpi.S(8), height = Dpi.S(DeviceLook.TileHeight), columns = TileColumns(width);
      int tile = (width - gap * (columns - 1)) / columns;
      int column = 0;
      foreach (var item in ordered) {
        if (item.Model.Stale) {
          if (column > 0) { y += height + gap; column = 0; }
          item.SetBounds(x0, y, width, Dpi.S(64));
          y += Dpi.S(64) + gap;
          continue;
        }
        item.SetBounds(x0 + column * (tile + gap), y, tile, height);
        if (++column == columns) { column = 0; y += height + gap; }
      }
      if (column > 0) y += height + gap;
      return y;
    }

    int ArrangeBoard(List<DeviceItem> ordered, int x0, int y, int width) {
      if (ordered.Count == 0) return y;
      // The header and the rows each paint their slice of one card.
      int row = Dpi.S(54);
      boardHeader.SetBounds(x0, y, width, Dpi.S(32));
      y = boardHeader.Bottom;
      for (int i = 0; i < ordered.Count; i++) {
        var item = ordered[i];
        item.First = i == 0;
        item.Last = i == ordered.Count - 1;
        item.SetBounds(x0, y, width, item.Last ? row + Dpi.S(2) : row);
        y = item.Bottom;
      }
      return y + Dpi.S(8);
    }

    internal void ApplyTheme() {
      BackColor = list.BackColor = list.Content.BackColor = Theme.Surface;
      boardHeader.Invalidate();
      foreach (Control c in new Control[] { title, emptyTitle }) { c.BackColor = Theme.Surface; c.ForeColor = Theme.Ink; }
      foreach (Control c in new Control[] { summary, emptyText }) { c.BackColor = Theme.Surface; c.ForeColor = Theme.Muted; }
      foreach (var item in items.Values) item.Reload();
      if (detail != null) detail.ApplyTheme();
      Invalidate(true);
    }

    protected override void Dispose(bool disposing) {
      if (disposing) { spinner.Dispose(); motion.Dispose(); sortMenu.Dispose(); tips.Dispose(); titleFont.Dispose(); emptyFont.Dispose(); }
      base.Dispose(disposing);
    }
  }
}
