// SPDX-License-Identifier: AGPL-3.0-only
// Renders the tray preview and the battery notice to PNG files, in a few themes, without a tray or devices.
// Built and run by scripts/screenshots.ps1.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Windows.Forms;

namespace Volti {
  static class TrayScreenshots {
    [STAThread]
    static void Main(string[] args) {
      string folder = args.Length > 0 ? args[0] : "screenshots";
      Directory.CreateDirectory(folder);
      Application.EnableVisualStyles();
      Application.SetCompatibleTextRenderingDefault(false);
      L.Load();
      if (args.Length > 1) L.Language = args[1];
      string stamp = Battery.MinuteStamp(DateTime.UtcNow);
      var mouse = DeviceCatalog.From(new PanelSnapshot {
        Status = "Ready", Mouse = "", Headset = "", MouseTime = "", HeadsetTime = "",
        Devices = string.Join("\n", new[] {
          new DeviceReading("synapse4:DEMO", "Razer Basilisk V3 Pro", "41", stamp + "|1260").Encode(),
          new DeviceReading("logitech:DEMO#hidpp20-keyboard", "Logitech G915 TKL", "4", stamp + "|38").Encode()
        })
      });
      mouse = mouse.FindAll(d => d.Slot < 0 && d.HasPercent);
      foreach (var theme in new[] { "Dracula", "White", "Nord" }) {
        Theme.Apply(theme);
        string slug = theme.ToLowerInvariant();
        foreach (var device in mouse) {
          using (var preview = new TrayPreview(new Point(800, 800), device))
            Save(preview, Path.Combine(folder, "preview-" + slug + "-" + device.Percent + ".png"));
        }
        using (var notice = new BatteryNotice(Screen.PrimaryScreen, "4" + L.T("% remaining"), "Logitech G915 TKL\n" + L.T("Connect the charger"), Theme.Current.Low, 4))
          Save(notice, Path.Combine(folder, "notice-" + slug + ".png"));
      }
    }

    static void Save(Form form, string path) {
      form.Opacity = 0;
      form.Show();
      Application.DoEvents();
      using (var bitmap = new Bitmap(form.Width, form.Height)) {
        form.DrawToBitmap(bitmap, new Rectangle(0, 0, form.Width, form.Height));
        bitmap.Save(path, ImageFormat.Png);
      }
      form.Close();
    }
  }
}
