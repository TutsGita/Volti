// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Drawing;
using System.Windows.Forms;

namespace Volti {
  // The card shown while the pointer rests on a device's tray icon.
  sealed class TrayPreview : Form {
    readonly FrameModel model;

    protected override bool ShowWithoutActivation { get { return true; } }
    protected override CreateParams CreateParams {
      get { var p = base.CreateParams; p.ExStyle |= 0x08000020; return p; } // WS_EX_NOACTIVATE | WS_EX_TRANSPARENT
    }

    internal TrayPreview(Point anchor, DeviceView device) {
      model = FrameModel.From(device, Detail(device), false);
      Text = device.DisplayName;
      DoubleBuffered = true;
      ShowInTaskbar = false;
      FormBorderStyle = FormBorderStyle.None;
      StartPosition = FormStartPosition.Manual;
      TopMost = true;
      BackColor = Theme.Surface;
      ClientSize = Dpi.S(320, 64);
      Rectangle area = Screen.FromPoint(anchor).WorkingArea;
      int x = Math.Max(area.Left, Math.Min(area.Right - Width, anchor.X - Width / 2));
      int y = anchor.Y < area.Top ? area.Top + 8 : Math.Max(area.Top, Math.Min(area.Bottom - Height - 8, anchor.Y - Height - 14));
      Location = new Point(x, y);
      using (var path = GraphicsExtensions.RoundedPath(new RectangleF(0, 0, Width, Height), RaidFrame.Radius + 1, true, true)) Region = new Region(path);
    }

    // Connection and what the estimate says: "Bluetooth · 5 h 12 min remaining".
    static string Detail(DeviceView device) {
      string text = device.TransportLabel;
      if (device.Unavailable) return text;
      if (device.Charging) return text + "  ·  " + L.T("Charging");
      if (device.RemainingMinutes >= 0) return text + "  ·  " + Battery.Remaining(device.RemainingMinutes);
      return text;
    }

    protected override void OnPaint(PaintEventArgs e) {
      base.OnPaint(e);
      var bounds = new Rectangle(0, 0, ClientSize.Width, ClientSize.Height);
      var look = new FrameLook { Glint = -1f, Pulse = 1f };
      RaidFrame.PaintBody(e.Graphics, bounds, model, Theme.Current, Theme.Accent, look);
      RaidFrame.PaintOutline(e.Graphics, bounds, model, Theme.Current, Theme.Accent, look);
    }
  }
}
