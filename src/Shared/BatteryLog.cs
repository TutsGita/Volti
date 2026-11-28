// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Web.Script.Serialization;

namespace Volti {
  // A battery reading at a given minute, for the history chart.
  struct LogPoint {
    internal readonly DateTime Utc;
    internal readonly int Percent;
    internal readonly bool Charging;
    internal LogPoint(DateTime utc, int percent, bool charging) { Utc = utc; Percent = percent; Charging = charging; }
  }

  // Recent battery levels per device, written by the monitor and read by the panel.
  // Stored as %LOCALAPPDATA%\Volti\battery-log.json: { "device id": "minute:percent[c];..." }.
  sealed class BatteryLog {
    internal static readonly TimeSpan Keep = TimeSpan.FromDays(7);
    internal const int MaxPoints = 720, MaxDevices = 64;
    const long Epoch = 621355968000000000L; // 1970-01-01 in ticks.

    internal static string DefaultPath {
      get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Volti", "battery-log.json"); }
    }

    readonly string path;
    readonly Dictionary<string, List<LogPoint>> devices = new Dictionary<string, List<LogPoint>>(StringComparer.Ordinal);
    readonly Stopwatch sinceSave = new Stopwatch();
    bool dirty;

    internal BatteryLog(string path) {
      this.path = path;
      try {
        if (File.Exists(path)) Parse(File.ReadAllText(path));
      } catch (IOException) {} catch (UnauthorizedAccessException) {} catch (ArgumentException) {} catch (InvalidOperationException) {}
    }

    void Parse(string json) {
      var raw = new JavaScriptSerializer().Deserialize<Dictionary<string, string>>(json);
      if (raw == null) return;
      foreach (var pair in raw) {
        var list = new List<LogPoint>();
        foreach (string item in (pair.Value ?? "").Split(';')) {
          int colon = item.IndexOf(':');
          long minute;
          int percent;
          if (colon <= 0) continue;
          bool charging = item.EndsWith("c", StringComparison.Ordinal);
          string level = item.Substring(colon + 1, item.Length - colon - 1 - (charging ? 1 : 0));
          if (!long.TryParse(item.Substring(0, colon), NumberStyles.Integer, CultureInfo.InvariantCulture, out minute) ||
              !int.TryParse(level, NumberStyles.Integer, CultureInfo.InvariantCulture, out percent) || percent < 0 || percent > 100 ||
              minute <= 0 || minute > 100000000L) continue;
          list.Add(new LogPoint(new DateTime(Epoch + minute * TimeSpan.TicksPerMinute, DateTimeKind.Utc), percent, charging));
        }
        if (list.Count > 0) devices[pair.Key] = list.OrderBy(p => p.Utc).ToList();
      }
    }

    internal IList<LogPoint> Points(string id) {
      List<LogPoint> list;
      return devices.TryGetValue(id, out list) ? (IList<LogPoint>)list.AsReadOnly() : new LogPoint[0];
    }

    // Adds a reading when the level or charging state changed, or every 15 minutes to mark flat periods.
    internal void Record(string id, int percent, bool charging, DateTime utc) {
      if (percent < 0 || percent > 100) return;
      utc = new DateTime(utc.Ticks - utc.Ticks % TimeSpan.TicksPerMinute, DateTimeKind.Utc);
      List<LogPoint> list;
      if (!devices.TryGetValue(id, out list)) { list = new List<LogPoint>(); devices[id] = list; }
      if (list.Count > 0) {
        var last = list[list.Count - 1];
        if (utc < last.Utc) return;
        if (last.Percent == percent && last.Charging == charging && utc - last.Utc < TimeSpan.FromMinutes(15)) return;
        if (utc == last.Utc) list.RemoveAt(list.Count - 1);
      }
      list.Add(new LogPoint(utc, percent, charging));
      DateTime cutoff = utc - Keep;
      int old = 0;
      while (old < list.Count && list[old].Utc < cutoff) old++;
      if (list.Count - old > MaxPoints) old = list.Count - MaxPoints;
      if (old > 0) list.RemoveRange(0, old);
      dirty = true;
    }

    internal string Encode() {
      var recent = devices.Where(pair => pair.Value.Count > 0)
        .OrderByDescending(pair => pair.Value[pair.Value.Count - 1].Utc).Take(MaxDevices);
      var output = new Dictionary<string, string>(StringComparer.Ordinal);
      foreach (var pair in recent) {
        var text = new StringBuilder();
        foreach (var point in pair.Value) {
          if (text.Length > 0) text.Append(';');
          text.Append(((point.Utc.Ticks - Epoch) / TimeSpan.TicksPerMinute).ToString(CultureInfo.InvariantCulture))
              .Append(':').Append(point.Percent.ToString(CultureInfo.InvariantCulture));
          if (point.Charging) text.Append('c');
        }
        output[pair.Key] = text.ToString();
      }
      return new JavaScriptSerializer().Serialize(output);
    }

    // Writes at most once a minute unless forced, so that the panel sees recent points.
    internal void Save(bool force) {
      if (!dirty || (!force && sinceSave.IsRunning && sinceSave.Elapsed < TimeSpan.FromMinutes(1))) return;
      sinceSave.Restart();
      try {
        Directory.CreateDirectory(Path.GetDirectoryName(path));
        string temp = path + ".tmp";
        File.WriteAllText(temp, Encode(), new UTF8Encoding(false));
        if (File.Exists(path)) File.Replace(temp, path, null); else File.Move(temp, path);
        dirty = false;
      } catch (IOException) {} catch (UnauthorizedAccessException) {}
    }

    // Sample discharge curve for the panel's demo mode.
    internal static IList<LogPoint> Demo(string id, int percent, bool charging) {
      var list = new List<LogPoint>();
      DateTime now = DateTime.UtcNow;
      now = new DateTime(now.Ticks - now.Ticks % TimeSpan.TicksPerMinute, DateTimeKind.Utc);
      int seed = 0;
      foreach (char c in id) seed = seed * 31 + c;
      var random = new Random(seed);
      double level = percent;
      for (int minutes = 0; minutes <= 22 * 60; minutes += 20) {
        list.Add(new LogPoint(now.AddMinutes(-minutes), (int)Math.Round(Math.Max(0, Math.Min(100, level))), charging && minutes < 60));
        level += charging && minutes < 60 ? -8 : 1.2 + random.NextDouble() * 1.6;
        if (level > 100) level = 30 + random.Next(20);
      }
      list.Reverse();
      return list;
    }
  }
}
