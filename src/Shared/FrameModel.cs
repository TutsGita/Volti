// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Globalization;
using System.Drawing;

namespace Volti {
  // What one device shows in any layout. Built from a reading, or by hand for previews.
  sealed class FrameModel {
    internal string Name = "", Level = "", Detail = "";
    internal DeviceKind Kind = DeviceKind.Battery;
    internal Glyph DetailGlyph = Glyph.None;
    internal int Fill = -1;   // Drawn level 0-100, or -1 when there is nothing to fill.
    internal int Steps;       // Above zero when the level is approximate (XInput reports four steps).
    internal bool Charging, Stale, Low, Critical, Lowest;
    // Extra text for the layouts: a short name for narrow channels, the connection, a one-line status,
    // and when the battery is expected to run out ("21:00", "in 38 min").
    internal string ShortName = "", Transport = "", Sub = "", Ends = "", EndsIn = "";
    internal DateTime EndsAt = DateTime.MaxValue;
    internal DeviceStatus Status = DeviceStatus.Ok;

    internal static FrameModel From(DeviceView device, string detail, bool lowest) {
      var model = new FrameModel {
        Name = device.DisplayName, Level = device.DisplayLevel, Detail = detail, Kind = device.Kind,
        Charging = device.Charging, Stale = device.Unavailable, Lowest = lowest,
        DetailGlyph = device.Learning && !device.Charging ? Glyph.Learning : Glyphs.For(device.Transport)
      };
      if (device.HasPercent) {
        model.Fill = device.Percent;
        if (device.HasAlerts) {
          int low, critical;
          Settings.LoadLimits(device.Id, out low, out critical);
          model.Critical = !device.Charging && device.Percent <= critical;
          model.Low = !device.Charging && device.Percent <= low;
        }
      } else {
        model.Fill = ApproximateLevel(device.Level);
        if (model.Fill >= 0) model.Steps = 4;
      }
      model.ShortName = Shorten(model.Name);
      model.Transport = device.Unavailable ? L.T("No reading") : device.TransportLabel;
      if (device.Unavailable) model.Status = DeviceStatus.Offline;
      else if (device.Charging) model.Status = DeviceStatus.Charging;
      else if (model.Critical) model.Status = DeviceStatus.Critical;
      else if (model.Low) model.Status = DeviceStatus.Low;
      else if (device.Learning) model.Status = DeviceStatus.Learning;
      int minutes = device.RemainingMinutes;
      if (device.Unavailable) model.Sub = L.T("No reading");
      else if (device.Charging) model.Sub = L.T("Charging");
      else if (device.Learning) model.Sub = L.T("Learning");
      else if (minutes >= 0) model.Sub = Battery.Left(minutes);
      else model.Sub = device.TransportLabel;
      DateTime observed;
      string stamp = (device.Observed ?? "").Split('|')[0];
      if (!device.Charging && !device.Unavailable && minutes >= 0 &&
          DateTime.TryParseExact(stamp, "yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture, DateTimeStyles.None, out observed)) {
        model.EndsAt = observed.AddMinutes(minutes);
        model.Ends = model.EndsAt.ToString("HH:mm", CultureInfo.InvariantCulture);
        model.EndsIn = Battery.Until(model.EndsAt, DateTime.Now);
      } else if (device.Charging) model.EndsIn = L.T("charging");
      else if (device.Learning) model.EndsIn = L.T("learning");
      else if (model.Steps > 0) model.EndsIn = L.T("approximate");
      return model;
    }

    // "Razer Basilisk V3 Pro" fits a narrow channel as "Basilisk V3": the brand goes, then words while they fit.
    internal static string Shorten(string name) {
      const int max = 13;
      if (name.Length <= max) return name;
      var words = name.Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries);
      // "Controller 1" keeps its first word; the strip shortens it with an ellipsis instead.
      if (words.Length < 2 || words[1].Length < 3 || !char.IsLetterOrDigit(words[1][0])) return name;
      int start = 1;
      string text = words[start];
      for (int i = start + 1; i < words.Length && text.Length + 1 + words[i].Length <= max; i++) text += " " + words[i];
      return text;
    }

    // XInput only reports empty, low, medium or full.
    static int ApproximateLevel(string level) {
      switch (level) {
        case "Empty": return 4;
        case "Low": return 25;
        case "Medium": return 55;
        case "Full": return 100;
        default: return -1;
      }
    }
  }

  // Paint-time state that is not part of the reading.
#pragma warning disable 0649
  struct FrameLook {
    internal bool Hover, Focus, Selected;
    internal float Pulse;  // 0-1, how strongly a critical frame's outline shows.
    internal float Glint;  // 0-1 position of the charging sweep, or below 0 for none.
  }
#pragma warning restore 0649

  // Segoe UI Semibold where it exists (Windows 7 and later), bold Segoe UI otherwise.
  static class UiFont {
    internal static Font Semibold(float size) {
      var font = new Font("Segoe UI Semibold", size);
      if (font.Name == "Segoe UI Semibold") return font;
      font.Dispose();
      return new Font("Segoe UI", size, FontStyle.Bold);
    }
  }
}
