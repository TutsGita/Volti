// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace Volti {
  // One device card: icon, name, level, battery bar and details. Clicking it reveals its options.
  sealed class DeviceRow : Control {
    internal static readonly int CollapsedHeight = Dpi.S(60);
    internal DeviceView Device { get; private set; }
    internal bool Expanded { get; private set; }
    internal event EventHandler LayoutChanged;
    internal event EventHandler PreferencesChanged;

    readonly Panel options = new Panel { Visible = false };
    readonly Toggle trayToggle;
    readonly Label trayLabel;
    readonly FlatButton rename, restore;
    readonly TextBox nameEditor = new TextBox { MaxLength = 64, Visible = false, BorderStyle = BorderStyle.FixedSingle };
    Label lowLabel, criticalLabel;
    HistoryChart chart;
    Stepper low, critical;
    string displayName = "";
    bool hover, pencilHover;
    Rectangle pencilBounds;

    internal DeviceRow(DeviceView device) {
      SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer |
               ControlStyles.ResizeRedraw | ControlStyles.Selectable, true);
      TabStop = true;
      Cursor = Cursors.Hand;
      AccessibleRole = AccessibleRole.ListItem;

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
      Height = CollapsedHeight;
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
      low.Committed += value => { Settings.SaveLimit(id, "Low", value); refresh(); Reload(); Changed(); };
      critical.Committed += value => { Settings.SaveLimit(id, "Critical", value); refresh(); Reload(); Changed(); };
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
      AccessibleDescription = Detail();
      ArrangeOptions();
      if (Expanded && chart != null) chart.Display(device);
      Reload();
    }

    string Detail() {
      if (Device.Unavailable) return L.T("Battery reading unavailable");
      string text = Device.TransportLabel;
      if (Device.ObservedTime.Length > 0) text += "  ·  " + Device.ObservedTime;
      if (Device.Charging) text += "  ·  " + L.T("Charging");
      else if (Device.Learning) text += "  ·  " + L.T("Learning battery life");
      else if (Device.RemainingMinutes >= 0) text += "  ·  " + Battery.Remaining(Device.RemainingMinutes);
      return text;
    }

    internal void ToggleOptions() {
      Expanded = !Expanded;
      options.Visible = Expanded;
      if (Expanded && chart != null) chart.Display(Device);
      ArrangeOptions();
      if (LayoutChanged != null) LayoutChanged(this, EventArgs.Empty);
      Reload();
    }

    void ArrangeOptions() {
      int pad = Dpi.S(16), y = Dpi.S(10), width = Math.Max(Dpi.S(200), Width - pad * 2);
      if (chart != null) {
        chart.SetBounds(0, y + Dpi.S(6), width, HistoryChart.ChartHeight);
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
      options.SetBounds(pad, CollapsedHeight, width, y);
      Height = Expanded ? CollapsedHeight + y : CollapsedHeight;
    }

    protected override void OnResize(EventArgs e) { base.OnResize(e); if (trayToggle != null) ArrangeOptions(); }

    internal void BeginRename() {
      nameEditor.Font = RaidFrame.NameFont;
      nameEditor.BackColor = Theme.Raised;
      nameEditor.ForeColor = Theme.Ink;
      nameEditor.Text = displayName;
      nameEditor.SetBounds(Dpi.S(50), Dpi.S(8), Math.Max(Dpi.S(120), Width - Dpi.S(50) - Dpi.S(150)), Dpi.S(24));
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
      Focus();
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
      if (over != pencilHover) { pencilHover = over; Invalidate(); }
    }
    protected override void OnMouseClick(MouseEventArgs e) {
      base.OnMouseClick(e);
      Focus();
      if (e.Button != MouseButtons.Left || e.Y > CollapsedHeight) return;
      if (pencilBounds.Contains(e.Location)) BeginRename(); else ToggleOptions();
    }
    protected override void OnGotFocus(EventArgs e) { base.OnGotFocus(e); Invalidate(); }
    protected override void OnLostFocus(EventArgs e) { base.OnLostFocus(e); Invalidate(); }
    protected override bool IsInputKey(Keys keyData) { return keyData == Keys.Space || keyData == Keys.Enter || base.IsInputKey(keyData); }
    protected override void OnKeyDown(KeyEventArgs e) {
      base.OnKeyDown(e);
      if (e.KeyCode == Keys.Enter || e.KeyCode == Keys.Space) { ToggleOptions(); e.Handled = true; }
      else if (e.KeyCode == Keys.F2) { BeginRename(); e.Handled = true; }
    }

    // Set by the page: the lowest device, and the animation phases for charging and critical frames.
    internal bool Lowest;
    internal float Pulse = 1f, Glint = -1f;
    FrameModel model;

    internal FrameModel Model {
      get { return model ?? (model = FrameModel.From(Device, Detail(), Lowest)); }
    }
    internal void Reload() { model = null; Invalidate(); }

    protected override void OnPaint(PaintEventArgs e) {
      var g = e.Graphics;
      g.Clear(Parent == null ? Theme.Surface : Parent.BackColor);
      var m = Model;
      var look = new FrameLook { Hover = hover && !Expanded, Focus = Focused && ShowFocusCues, Chevron = true, Expanded = Expanded, Pulse = Pulse, Glint = Glint };
      var whole = new Rectangle(0, 0, Width, Height);
      if (Expanded) {
        // The options hang under the frame on the same card.
        using (var shape = GraphicsExtensions.RoundedPath(new RectangleF(0, 0, Width - 1, Height - 1), RaidFrame.Radius, true, true))
        using (var b = new SolidBrush(Theme.Card)) g.FillPath(b, shape);
      }
      RaidFrame.PaintBody(g, new Rectangle(0, 0, Width, CollapsedHeight), m, Theme.Current, Theme.Accent, look, !Expanded);
      if (Expanded)
        using (var pen = new Pen(Theme.Line)) g.DrawLine(pen, 0, CollapsedHeight, Width, CollapsedHeight);
      RaidFrame.PaintOutline(g, whole, m, Theme.Current, Theme.Accent, look);

      // The pencil appears beside the name on hover.
      pencilBounds = Rectangle.Empty;
      if ((hover || Focused) && !nameEditor.Visible) {
        int nameLeft = Dpi.S(14) + Dpi.S(24) + Dpi.S(12);
        int nameWidth = TextRenderer.MeasureText(g, m.Name, RaidFrame.NameFont).Width;
        int levelSpace = Dpi.S(150);
        int x = Math.Min(nameLeft + nameWidth, Width - levelSpace);
        pencilBounds = new Rectangle(x, Dpi.S(9), Dpi.S(22), Dpi.S(22));
        if (pencilHover) g.FillRoundedRectangle(Theme.Mix(Theme.Card, Theme.Ink, 0.14f), pencilBounds, Dpi.S(5));
        Glyphs.Draw(g, Glyph.Pencil, Rectangle.Inflate(pencilBounds, -Dpi.S(5), -Dpi.S(5)), pencilHover ? Theme.Ink : Theme.Muted);
      }
    }

    protected override void Dispose(bool disposing) {
      base.Dispose(disposing);
    }
  }
}
