// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace Volti {
  // The selected device: name, details and level, then its 24 h chart, tray toggle, alert limits and rename.
  // The same panel sits under the mixer, the tiles and the board.
  sealed class DeviceDetail : Control {
    internal static readonly int HeaderHeight = Dpi.S(64);
    internal DeviceView Device { get; private set; }
    // The chart and limits exist only for devices that can raise alerts; the page rebuilds the panel when that changes.
    internal bool HasAlertControls { get { return chart != null; } }
    internal event EventHandler LayoutChanged;
    internal event EventHandler PreferencesChanged;

    readonly Panel options = new Panel();
    readonly Toggle trayToggle;
    readonly Label trayLabel;
    readonly FlatButton rename, restore;
    readonly TextBox nameEditor = new TextBox { MaxLength = 64, Visible = false, BorderStyle = BorderStyle.FixedSingle };
    readonly Font nameFont = UiFont.Semibold(11f);
    readonly Font detailFont = new Font("Segoe UI", 8.75f);
    readonly Font levelFont = UiFont.Semibold(18f);
    Label lowLabel, criticalLabel;
    HistoryChart chart;
    Stepper low, critical;
    string displayName = "";
    bool hover, pencilHover;
    Rectangle pencilBounds;

    internal DeviceDetail(DeviceView device) {
      SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
      AccessibleRole = AccessibleRole.Grouping;

      trayLabel = new Label { Text = L.T("Show in tray"), AutoEllipsis = true, TextAlign = ContentAlignment.MiddleLeft };
      trayToggle = new Toggle(L.T("Show in tray"));
      trayToggle.Set(Settings.IsTrayVisible(device.Id));
      trayToggle.CheckedChanged += (s, e) => { Settings.SetTrayVisible(Device.Id, trayToggle.Checked); Changed(); };
      rename = new FlatButton(L.T("Rename"), Glyph.Pencil, ButtonStyle.Secondary);
      rename.Click += (s, e) => BeginRename();
      restore = new FlatButton(L.T("Restore device name"), Glyph.Refresh, ButtonStyle.Subtle);
      restore.Click += (s, e) => { Settings.SetAlias(Device.Id, ""); SetDevice(Device); Changed(); };
      options.Controls.AddRange(new Control[] { trayLabel, trayToggle, rename, restore });
      if (device.HasAlerts) {
        chart = new HistoryChart();
        options.Controls.Add(chart);
        AddAlerts(device.Id);
      }
      Controls.Add(options);

      nameEditor.KeyDown += (s, e) => {
        if (e.KeyCode == Keys.Enter) { EndRename(true); e.SuppressKeyPress = true; }
        else if (e.KeyCode == Keys.Escape) { EndRename(false); e.SuppressKeyPress = true; }
      };
      nameEditor.Leave += (s, e) => EndRename(true);
      Controls.Add(nameEditor);
      SetDevice(device);
    }

    void AddAlerts(string id) {
      lowLabel = new Label { Text = L.T("Low battery"), AutoEllipsis = true };
      criticalLabel = new Label { Text = L.T("Critical battery"), AutoEllipsis = true };
      low = new Stepper(L.T("Low battery"));
      critical = new Stepper(L.T("Critical battery"));
      Action refresh = () => {
        int lowLimit, criticalLimit;
        Settings.LoadLimits(id, out lowLimit, out criticalLimit);
        low.SetRange(criticalLimit + 1, 100, lowLimit);
        critical.SetRange(1, lowLimit - 1, criticalLimit);
      };
      refresh();
      low.Committed += value => { Settings.SaveLimit(id, "Low", value); refresh(); Changed(); };
      critical.Committed += value => { Settings.SaveLimit(id, "Critical", value); refresh(); Changed(); };
      options.Controls.AddRange(new Control[] { lowLabel, criticalLabel, low, critical });
    }

    void Changed() { if (PreferencesChanged != null) PreferencesChanged(this, EventArgs.Empty); }

    internal void SetDevice(DeviceView device) {
      Device = device;
      displayName = device.DisplayName;
      // A tray icon only exists once the device reports a level.
      bool trayCapable = device.Slot >= 0 || !device.Unavailable;
      trayLabel.Visible = trayToggle.Visible = trayCapable;
      restore.Visible = Settings.Alias(device.Id).Length > 0;
      AccessibleName = displayName + ", " + device.DisplayLevel;
      AccessibleDescription = DeviceItem.Detail(device);
      if (chart != null) chart.Display(device);
      ArrangeOptions();
      Invalidate();
    }

    void ArrangeOptions() {
      int pad = Dpi.S(16), y = Dpi.S(12), width = Math.Max(Dpi.S(200), Width - pad * 2);
      if (chart != null) {
        chart.SetBounds(0, y + Dpi.S(4), width, HistoryChart.ChartHeight);
        y += HistoryChart.ChartHeight + Dpi.S(14);
      }
      if (trayToggle.Visible) {
        trayToggle.Location = new Point(width - trayToggle.Width, y + Dpi.S(4));
        trayLabel.SetBounds(0, y, width - trayToggle.Width - Dpi.S(8), Dpi.S(34));
        y += Dpi.S(40);
      }
      if (low != null) {
        int column = (width - Dpi.S(12)) / 2;
        lowLabel.SetBounds(0, y, column, Dpi.S(22));
        criticalLabel.SetBounds(column + Dpi.S(12), y, column, Dpi.S(22));
        low.Location = new Point(0, y + Dpi.S(24));
        critical.Location = new Point(column + Dpi.S(12), y + Dpi.S(24));
        y += Dpi.S(66);
      }
      rename.SetBounds(0, y, rename.PreferredWidth, Dpi.S(32));
      restore.SetBounds(rename.Right + Dpi.S(8), y, restore.PreferredWidth, Dpi.S(32));
      y += Dpi.S(44);
      options.SetBounds(pad, HeaderHeight, width, y);
      int height = HeaderHeight + y;
      if (Height != height) {
        Height = height;
        if (LayoutChanged != null) LayoutChanged(this, EventArgs.Empty);
      }
    }

    protected override void OnResize(EventArgs e) { base.OnResize(e); if (trayToggle != null) ArrangeOptions(); }

    internal void BeginRename() {
      nameEditor.Font = nameFont;
      nameEditor.BackColor = Theme.Raised;
      nameEditor.ForeColor = Theme.Ink;
      nameEditor.Text = displayName;
      nameEditor.SetBounds(Dpi.S(54), Dpi.S(9), Math.Max(Dpi.S(120), Width - Dpi.S(54) - Dpi.S(130)), Dpi.S(26));
      nameEditor.Visible = true;
      nameEditor.Focus();
      nameEditor.SelectAll();
    }

    void EndRename(bool save) {
      if (!nameEditor.Visible) return;
      nameEditor.Visible = false;
      if (save && nameEditor.Text.Trim() != displayName) {
        // Saving the original name, or an empty one, removes the alias.
        string text = nameEditor.Text.Trim();
        Settings.SetAlias(Device.Id, text == Device.Name ? "" : text);
        SetDevice(Device);
        Changed();
      }
    }

    internal void ApplyTheme() {
      BackColor = Theme.Card;
      ForeColor = Theme.Ink;
      options.BackColor = Theme.Card;
      foreach (Control child in options.Controls) {
        child.ForeColor = Theme.Ink;
        child.BackColor = Theme.Card;
        var stepper = child as Stepper;
        if (stepper != null) stepper.ApplyTheme();
      }
      Invalidate(true);
    }

    protected override void OnMouseEnter(EventArgs e) { base.OnMouseEnter(e); hover = true; Invalidate(); }
    protected override void OnMouseLeave(EventArgs e) { base.OnMouseLeave(e); hover = pencilHover = false; Invalidate(); }
    protected override void OnMouseMove(MouseEventArgs e) {
      base.OnMouseMove(e);
      bool over = pencilBounds.Contains(e.Location);
      if (over != pencilHover) { pencilHover = over; Cursor = over ? Cursors.Hand : Cursors.Default; Invalidate(); }
    }
    protected override void OnMouseClick(MouseEventArgs e) {
      base.OnMouseClick(e);
      if (e.Button == MouseButtons.Left && pencilBounds.Contains(e.Location)) BeginRename();
    }

    protected override void OnPaint(PaintEventArgs e) {
      var g = e.Graphics;
      g.SmoothingMode = SmoothingMode.AntiAlias;
      g.Clear(Parent == null ? Theme.Surface : Parent.BackColor);
      var p = Theme.Current;
      var m = FrameModel.From(Device, DeviceItem.Detail(Device), false);
      Color tint = DeviceLook.Tint(m, p), muted = DeviceLook.Muted(p);
      var card = new RectangleF(0, 0, Width - 1, Height - 1);
      using (var shape = GraphicsExtensions.RoundedPath(card, Dpi.S(8f), true, true)) {
        using (var b = new SolidBrush(p.Card)) g.FillPath(b, shape);
        using (var pen = new Pen(Theme.Line)) g.DrawPath(pen, shape);
      }
      int pad = Dpi.S(16), icon = Dpi.S(24);
      DeviceArt.Draw(g, m.Kind, m.Stale ? muted : tint, new Rectangle(pad, (HeaderHeight - icon) / 2, icon, icon));
      string level = Device.DisplayLevel;
      var levelSize = TextRenderer.MeasureText(g, level, levelFont, Size.Empty, TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix);
      var levelBox = new Rectangle(Width - pad - levelSize.Width, (HeaderHeight - levelSize.Height) / 2, levelSize.Width, levelSize.Height);
      TextRenderer.DrawText(g, level, levelFont, levelBox, m.Stale ? muted : m.Low ? tint : p.Ink,
        TextFormatFlags.Right | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | TextFormatFlags.NoPadding);
      int x = pad + icon + Dpi.S(14), right = levelBox.X - Dpi.S(12);
      const TextFormatFlags line = TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine;
      int nameWidth = Math.Min(right - x - Dpi.S(28), TextRenderer.MeasureText(g, displayName, nameFont, Size.Empty, TextFormatFlags.NoPrefix).Width);
      if (!nameEditor.Visible) TextRenderer.DrawText(g, displayName, nameFont, new Rectangle(x, Dpi.S(11), nameWidth, Dpi.S(24)), p.Ink, line);
      TextRenderer.DrawText(g, m.Detail, detailFont, new Rectangle(x, Dpi.S(35), right - x, Dpi.S(18)), muted, line);
      using (var pen = new Pen(Theme.Line)) g.DrawLine(pen, 0, HeaderHeight, Width, HeaderHeight);

      // The pencil beside the name renames the device.
      pencilBounds = Rectangle.Empty;
      if (!nameEditor.Visible) {
        pencilBounds = new Rectangle(x + nameWidth + Dpi.S(4), Dpi.S(12), Dpi.S(22), Dpi.S(22));
        if (pencilHover) g.FillRoundedRectangle(Theme.Mix(p.Card, p.Ink, 0.14f), pencilBounds, Dpi.S(5));
        Glyphs.Draw(g, Glyph.Pencil, Rectangle.Inflate(pencilBounds, -Dpi.S(5), -Dpi.S(5)), pencilHover ? p.Ink : hover ? muted : Theme.Mix(p.Card, p.Ink, 0.35f));
      }
    }

    protected override void Dispose(bool disposing) {
      if (disposing) { nameFont.Dispose(); detailFont.Dispose(); levelFont.Dispose(); }
      base.Dispose(disposing);
    }
  }
}
