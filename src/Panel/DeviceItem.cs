// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Drawing;
using System.Windows.Forms;

namespace Volti {
  // One device in the Overview, drawn as a mixer channel, a tile or a board row. Clicking it selects it,
  // and the page shows its details underneath.
  sealed class DeviceItem : Control {
    internal DeviceView Device { get; private set; }
    internal string View = Layouts.Tiles;
    internal bool Lowest, Selected, First, Last;
    internal float Pulse = 1f, Glint = -1f;
    internal event EventHandler Activated;
    internal event EventHandler<KeyEventArgs> Navigate;
    bool hover;
    FrameModel model;

    readonly ToolTip tips;

    internal DeviceItem(DeviceView device, ToolTip tips) {
      this.tips = tips;
      SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer |
               ControlStyles.ResizeRedraw | ControlStyles.Selectable, true);
      TabStop = true;
      Cursor = Cursors.Hand;
      AccessibleRole = AccessibleRole.ListItem;
      SetDevice(device);
    }

    internal void SetDevice(DeviceView device) {
      Device = device;
      Reload();
    }

    internal FrameModel Model {
      get { return model ?? (model = FrameModel.From(Device, Detail(Device), Lowest)); }
    }

    internal void Reload() {
      model = null;
      var m = Model;
      AccessibleName = m.Name + ", " + Device.DisplayLevel;
      AccessibleDescription = DeviceLook.StatusText(m.Status) + ". " + m.Detail;
      // Names are cut to fit a channel or a row: the full name and status are one hover away.
      tips.SetToolTip(this, m.Name + "  ·  " + m.Level + (m.Detail.Length > 0 ? Environment.NewLine + m.Detail : ""));
      Invalidate();
    }

    internal static string Detail(DeviceView device) {
      if (device.Unavailable) return L.T("Battery reading unavailable");
      string text = device.TransportLabel;
      if (device.ObservedTime.Length > 0) text += "  ·  " + device.ObservedTime;
      if (device.Charging) text += "  ·  " + L.T("Charging");
      else if (device.Learning) text += "  ·  " + L.T("Learning battery life");
      else if (device.RemainingMinutes >= 0) text += "  ·  " + Battery.Remaining(device.RemainingMinutes);
      return text;
    }

    protected override void OnPaint(PaintEventArgs e) {
      var g = e.Graphics;
      var p = Theme.Current;
      var look = new FrameLook { Hover = hover, Focus = Focused && ShowFocusCues, Selected = Selected, Pulse = Pulse, Glint = Glint };
      var bounds = new Rectangle(0, 0, Width, Height);
      if (View == Layouts.Board) {
        // Rows continue the header's card: each paints its slice, and the last one rounds the bottom.
        g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
        g.Clear(Theme.Surface);
        using (var path = GraphicsExtensions.RoundedPath(new RectangleF(0, 0, Width - 1, Height - (Last ? 1 : 0)), Dpi.S(8f), false, Last)) {
          using (var b = new SolidBrush(p.Card)) g.FillPath(b, path);
          var state = g.Save();
          g.SetClip(path, System.Drawing.Drawing2D.CombineMode.Intersect);
          DeviceLook.PaintBoardRow(g, bounds, Model, p, Theme.Accent, look);
          g.Restore(state);
          state = g.Save();
          g.ExcludeClip(new Rectangle(0, 0, Width, 1));
          using (var pen = new Pen(Theme.Line)) g.DrawPath(pen, path);
          g.Restore(state);
        }
        if (!Last) using (var pen = new Pen(Theme.Line)) g.DrawLine(pen, Dpi.S(14), Height - 1, Width - Dpi.S(14), Height - 1);
        return;
      }
      g.Clear(Parent == null ? Theme.Surface : Parent.BackColor);
      if (View == Layouts.Mixer) DeviceLook.PaintStrip(g, new Rectangle(0, 0, Width - 1, Height - 1), Model, p, Theme.Accent, look);
      else DeviceLook.PaintTile(g, new Rectangle(0, 0, Width - 1, Height - 1), Model, p, Theme.Accent, look);
    }

    protected override void OnMouseEnter(EventArgs e) { base.OnMouseEnter(e); hover = true; Invalidate(); }
    protected override void OnMouseLeave(EventArgs e) { base.OnMouseLeave(e); hover = false; Invalidate(); }
    protected override void OnMouseClick(MouseEventArgs e) {
      base.OnMouseClick(e);
      Focus();
      if (e.Button == MouseButtons.Left) Raise();
    }
    protected override void OnGotFocus(EventArgs e) { base.OnGotFocus(e); Invalidate(); }
    protected override void OnLostFocus(EventArgs e) { base.OnLostFocus(e); Invalidate(); }
    protected override bool IsInputKey(Keys keyData) {
      switch (keyData) {
        case Keys.Space: case Keys.Enter: case Keys.Left: case Keys.Right: case Keys.Up: case Keys.Down: case Keys.Home: case Keys.End: return true;
        default: return base.IsInputKey(keyData);
      }
    }
    protected override void OnKeyDown(KeyEventArgs e) {
      base.OnKeyDown(e);
      if (e.KeyCode == Keys.Enter || e.KeyCode == Keys.Space) { Raise(); e.Handled = true; }
      else if (Navigate != null) Navigate(this, e);
    }

    void Raise() { if (Activated != null) Activated(this, EventArgs.Empty); }
  }
}
