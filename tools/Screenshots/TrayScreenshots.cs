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
        // The preview follows the panel's layout; the demo choice stays in memory.
        foreach (var layout in Layouts.All) {
          Settings.SessionLayout = layout;
          foreach (var device in mouse)
            using (var preview = new TrayPreview(new Point(800, 800), device))
              Save(preview, Path.Combine(folder, "preview-" + layout + "-" + slug + "-" + device.Percent + ".png"));
        }
        Settings.SessionLayout = null;
        SaveIcons(Path.Combine(folder, "tray-icons-" + slug + ".png"), mouse);
        using (var notice = new BatteryNotice(Screen.PrimaryScreen, "4" + L.T("% remaining"), "Logitech G915 TKL\n" + L.T("Connect the charger"), Theme.Current.Low, 4))
          Save(notice, Path.Combine(folder, "notice-" + slug + ".png"));
      }
    }

    // Every icon style at 32 px and at the 16 px Windows shows at 100 % scale, on a dark and a light taskbar.
    static void SaveIcons(string path, List<DeviceView> devices) {
      string[] styles = { "ring", "number", "battery" };
      int cell = 44, rows = styles.Length;
      using (var sheet = new Bitmap(cell * devices.Count * 2 * 2 + 8, cell * rows + 8))
      using (var g = Graphics.FromImage(sheet)) {
        g.Clear(Color.FromArgb(32, 32, 32));
        using (var light = new SolidBrush(Color.FromArgb(238, 238, 238))) g.FillRectangle(light, sheet.Width / 2, 0, sheet.Width / 2, sheet.Height);
        for (int r = 0; r < rows; r++)
          for (int half = 0; half < 2; half++)
            for (int i = 0; i < devices.Count; i++) {
              var d = devices[i];
              using (var icon = styles[r] == "number" ? TrayIcons.DrawLevel(d.Percent, d.Charging, half == 1) : TrayIcons.DrawStyled(styles[r], d.Percent, i == 0, d.Kind, half == 1)) {
                int x = 4 + half * sheet.Width / 2 + i * cell * 2;
                g.DrawImage(icon, x, 4 + r * cell, 32, 32);
                g.DrawImage(icon, x + cell, 4 + r * cell + 8, 16, 16);
              }
            }
        sheet.Save(path, ImageFormat.Png);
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
