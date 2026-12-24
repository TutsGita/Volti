// SPDX-License-Identifier: AGPL-3.0-only
// Self-contained checks for parsers and state logic. Build with scripts/check.sh (Mono) or
// scripts/test.ps1 (Windows). Exit code 0 means every check passed.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;

namespace Volti.Tests {
  static class Runner {
    static int failures, passed;

    static void Check(bool condition, string name) {
      if (condition) { passed++; return; }
      failures++;
      Console.WriteLine("FAIL " + name);
    }

    static void Equal<T>(T expected, T actual, string name) {
      Check(EqualityComparer<T>.Default.Equals(expected, actual), name + " (expected " + expected + ", got " + actual + ")");
    }

    static int Main(string[] args) {
      string root = args.Length > 0 ? args[0] : Path.GetFullPath(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "..", ".."));
      L.CatalogFolder = Path.Combine(root, "assets", "lang");
      foreach (var test in new Action[] { Receivers, HyperX, Jbl, Synapse, Readings, History, Catalog, Alerts, Log, NewDevices, Updates, Themes, Looks, Legibility, Fit }) {
        try { test(); }
        catch (Exception ex) { failures++; Console.WriteLine("FAIL " + test.Method.Name + ": " + ex); }
      }
      Translations(root);
      Console.WriteLine(passed + " passed, " + failures + " failed");
      return failures == 0 ? 0 : 1;
    }

    static void Receivers() {
      string name; int percent;
      Check(ReceiverReports.TrySharedMouse(new byte[] { 0x03, 0x10, 0x40, 0x01, 0x07 }, 5, out name, out percent) && name == "Attack Shark R1" && percent == 70, "R1 reports tens");
      Check(ReceiverReports.TrySharedMouse(new byte[] { 0x03, 0x85, 0x40, 0x01, 0x05 }, 5, out name, out percent) && name == "Attack Shark X6" && percent == 50, "X6 reports tens");
      Check(ReceiverReports.TrySharedMouse(new byte[] { 0x03, 0x20, 0x40, 0x01, 0x42 }, 5, out name, out percent) && name == "DELUX M600 Pro" && percent == 66, "M600 Pro percent");
      Check(!ReceiverReports.TrySharedMouse(new byte[] { 0x03, 0x20, 0x40, 0x02, 0x42 }, 5, out name, out percent), "status byte must be 01");
      Check(!ReceiverReports.TrySharedMouse(new byte[] { 0x03, 0x99, 0x40, 0x01, 0x42 }, 5, out name, out percent), "unknown model byte");
      Check(!ReceiverReports.TrySharedMouse(new byte[] { 0x03, 0x55, 0x40, 0x01, 0x65 }, 5, out name, out percent), "percent above 100");
      Equal(80, ReceiverReports.Rapoo(new byte[] { 0xBB, 0xB0, 0x00, 0x40, 0, 0, 80 }, 7), "Rapoo");
      Equal(-1, ReceiverReports.Rapoo(new byte[] { 0xBB, 0xB0, 0x00, 0x41, 0, 0, 80 }, 7), "Rapoo header");
      Equal(35, ReceiverReports.Quantum910(new byte[] { 0x08, 35 }, 2), "Quantum 910");
      Equal(-1, ReceiverReports.Quantum910(new byte[] { 0x08, 135 }, 2), "Quantum 910 range");
    }

    static void HyperX() {
      Equal(77, HyperXBattery.Stinger2Percent(new byte[] { 0x06, 0xFF, 0xBB, 0x02, 0, 0, 0, 77 }, 8), "Stinger 2");
      Equal(-1, HyperXBattery.Stinger2Percent(new byte[] { 0x06, 0xFF, 0xBB, 0x02, 0, 0, 0, 77 }, 7), "Stinger 2 short");
      var core = new byte[20];
      core[0] = 0xFF; core[1] = 0x12; core[2] = 0x05; core[9] = 3;
      core[11] = 4120 & 0xFF; core[12] = 4120 >> 8;
      Equal(99, HyperXBattery.CorePercent(core, true), "Core near full discharge curve");
      core[9] = 6;
      Equal(100, HyperXBattery.CorePercent(core, true), "Core charged");
      core[9] = 3; core[11] = 3600 & 0xFF; core[12] = 3600 >> 8;
      Equal(6, HyperXBattery.CorePercent(core, true), "Core low voltage");
      core[1] = 0x11;
      Equal(-1, HyperXBattery.CorePercent(core, true), "Core strict header");
      Equal(6, HyperXBattery.CorePercent(core, false), "Core relaxed header");
      Equal("HyperX Pulsefire Haste 2 Wireless", HyperXBattery.DeviceName(@"\\?\HID#VID_03F0&PID_0D97&MI_02&COL01#x"), "Haste 2 name");
      Equal("HyperX Cloud Stinger 2 Wireless", HyperXBattery.DeviceName(@"\\?\HID#VID_03F0&PID_0D93&MI_03&COL03#x"), "Stinger 2 name");
      Check(HyperXBattery.IsOriginalStinger(@"\\?\HID#VID_0951&PID_16DA&MI_00#x"), "original Stinger");
    }

    static void Jbl() {
      var reply = new byte[64];
      byte[] header = { 0x86, 0x00, 0xDD, 0x01, 0x00, 0, 0, 0x07, 0x00, 0x00, 0x00, 0x0D, 0x00, 0x01, 0x00, 0x80 | 42 };
      Array.Copy(header, reply, header.Length);
      int percent; bool charging;
      Check(ReceiverReaders.TryJblBattery(reply, 64, out percent, out charging) && percent == 42 && charging, "JBL charging reply");
      reply[10] = 0x80;
      Check(!ReceiverReaders.TryJblBattery(reply, 64, out percent, out charging), "JBL error status");
      Check(!ReceiverReaders.TryJblBattery(reply, 9, out percent, out charging), "JBL short reply");
    }

    static void Synapse() {
      var now = DateTime.UtcNow;
      string stamp = now.ToLocalTime().ToString("yyyy-MM-dd HH:mm:ss", CultureInfo.InvariantCulture);
      string v4 = "[" + stamp + "] info: connectingDeviceData: [{\"name\":{\"en\":\"Razer Viper V2 Pro\"},\"serialNumber\":\"PM1\",\"powerStatus\":{\"level\":64,\"chargingStatus\":\"Charging\"}}," +
        "{\"name\":\"Old\",\"isConnected\":false,\"powerStatus\":{\"level\":10}}]\n";
      var rows = DeviceReading.Decode(SynapseBattery.ParseV4(v4, now)).ToList();
      Equal(1, rows.Count, "Synapse 4 skips disconnected devices");
      Check(rows.Count == 1 && rows[0].Id == "synapse4:PM1" && rows[0].Name == "Razer Viper V2 Pro" && rows[0].Level == "64  ⚡", "Synapse 4 row");
      string old = "[" + now.AddHours(-2).ToLocalTime().ToString("yyyy-MM-dd HH:mm:ss", CultureInfo.InvariantCulture) + "] info: connectingDeviceData: [{\"name\":\"X\",\"powerStatus\":{\"level\":5}}]\n";
      Check(SynapseBattery.ParseV4(old, now) == null, "Synapse 4 ignores expired lines");
      string v3 = stamp + " INFO 1 _OnBatteryLevelChanged Name: Razer Naga Pro Handle: 7 level 55 state 0\n" +
        stamp + " INFO 1 _OnBatteryLevelChanged Name: Razer Barracuda Handle: 9 level 30 state 1\n" +
        stamp + " INFO 1 _OnDeviceRemoved Handle: 9\n";
      rows = DeviceReading.Decode(SynapseBattery.ParseV3(v3, now)).ToList();
      Check(rows.Count == 1 && rows[0].Name == "Razer Naga Pro" && rows[0].Level == "55", "Synapse 3 level and removal");
    }

    static void Readings() {
      var row = new DeviceReading("BTH\\ID\twith tab", "Name\nwith newline", "50", "2026-01-01 10:00|30");
      var decoded = DeviceReading.Decode(row.Encode() + "\nbroken line\n").ToList();
      Check(decoded.Count == 1 && decoded[0].Id == row.Id && decoded[0].Name == row.Name && decoded[0].Observed == row.Observed, "reading round trip");
      int percent;
      Check(Battery.TryPercent("45%  ⚡", out percent) && percent == 45, "percent with charging");
      Check(!Battery.TryPercent("Disconnected", out percent), "status is not a percent");
      Equal("≈ 2 h 5 min remaining", Battery.Remaining(125), "remaining text");
      Equal("", Battery.Remaining(-1), "no estimate");
    }

    static void History() {
      string path = Path.Combine(Path.GetTempPath(), "volti-history-" + Guid.NewGuid().ToString("N") + ".json");
      try {
        var history = new BatteryHistory(path);
        var start = new DateTime(2026, 1, 1, 10, 0, 0, DateTimeKind.Local);
        string last = "";
        for (int i = 0; i <= 10; i++) {
          // One percentage point every six minutes.
          last = history.Observe("mouse", (90 - i) + "%", start.AddMinutes(i * 6).ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture));
          history.FinishObservation();
        }
        Check(last.EndsWith("|480"), "learned 80 % at 6 min per point (" + last + ")");
        Check(history.Observe("mouse", "79%  ⚡", start.AddMinutes(70).ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)).IndexOf('|') < 0, "no estimate while charging");
        history.Save(true);
        Check(File.Exists(path) && new FileInfo(path).Length <= BatteryHistory.MaxHistoryBytes, "history saved within cap");
      } finally { if (File.Exists(path)) File.Delete(path); }
    }

    static void Catalog() {
      var snapshot = new PanelSnapshot {
        Mouse = "Disconnected", Headset = "Waiting for reading", Status = "Ready", MouseTime = "", HeadsetTime = "",
        Devices = string.Join("\n", new[] {
          new DeviceReading("xinput:2", "Controller 2", "Low", "2026-01-01 10:00").Encode(),
          new DeviceReading("receiver:X", "HyperX", "-1", "").Encode(),
          new DeviceReading("BTHENUM\\1", "Galaxy Buds2", "70  ⚡", "2026-01-01 10:00|-1").Encode()
        })
      };
      var list = DeviceCatalog.From(snapshot);
      Equal(4, list.Count, "disconnected mouse slot is hidden");
      Check(list[0].Slot == 1 && !list[0].HasPercent, "headset waiting");
      Check(list[1].Transport == Transport.XInput && list[1].Kind == DeviceKind.Controller && list[1].Percent == -1, "controller status");
      Check(list[2].Unavailable && list[2].DisplayLevel == Battery.NoValue, "unavailable reading");
      Check(list[3].Percent == 70 && list[3].Charging && list[3].Learning && list[3].Kind == DeviceKind.Earbuds, "bluetooth earbuds");
      Equal("10:00", list[3].ObservedTime, "observed time");
      Equal(DeviceKind.Mouse, DeviceCatalog.Slot(0, "50%", "").Kind, "mouse slot kind");
      Equal("Wireless mouse receiver", DeviceCatalog.Slot(0, "No response", "").Name, "unknown mouse name");
    }

    static void Alerts() {
      var alerts = new AlertTracker(id => new[] { 20, 5 });
      Equal(AlertLevel.None, alerts.Check("mouse", "50%"), "above low");
      Equal(AlertLevel.Low, alerts.Check("mouse", "20%"), "enters low");
      Equal(AlertLevel.None, alerts.Check("mouse", "19%"), "low fires once");
      Equal(AlertLevel.Critical, alerts.Check("mouse", "5%"), "enters critical");
      Equal(AlertLevel.None, alerts.Check("mouse", "Disconnected"), "status keeps state");
      Equal(AlertLevel.None, alerts.Check("mouse", "4%"), "critical fires once");
      Equal(AlertLevel.None, alerts.Check("mouse", "30%"), "rearms when charged");
      Equal(AlertLevel.Low, alerts.Check("mouse", "15%"), "fires again after rearm");
      // Discovered devices have their own limits and state.
      alerts.SetLimits("BTHENUM\\BUDS", 40, 10);
      Equal(AlertLevel.Low, alerts.Check("BTHENUM\\BUDS", 35, false), "own low limit");
      Equal(AlertLevel.None, alerts.Check("BTHENUM\\BUDS", 8, true), "no alert while charging");
      Equal(AlertLevel.Critical, alerts.Check("BTHENUM\\BUDS", 8, false), "critical after unplugging");
      Equal(AlertLevel.None, alerts.Check("receiver:X", "-1"), "unavailable reading");
      Equal(AlertLevel.Low, alerts.Check("synapse4:A", "18  ⚡".Replace("  ⚡", "")), "discovered level without percent sign");
    }

    static void Log() {
      string path = Path.Combine(Path.GetTempPath(), "volti-log-" + Guid.NewGuid().ToString("N") + ".json");
      try {
        var log = new BatteryLog(path);
        var start = new DateTime(2026, 1, 1, 10, 0, 0, DateTimeKind.Utc);
        log.Record("mouse", 90, false, start);
        log.Record("mouse", 90, false, start.AddMinutes(5));
        Equal(1, log.Points("mouse").Count, "unchanged level within 15 min is skipped");
        log.Record("mouse", 89, false, start.AddMinutes(6));
        log.Record("mouse", 89, false, start.AddMinutes(30));
        log.Record("mouse", 89, true, start.AddMinutes(31));
        log.Record("mouse", 120, false, start.AddMinutes(32));
        log.Record("mouse", 50, false, start.AddMinutes(1));
        Equal(4, log.Points("mouse").Count, "changes, flat marker and charging recorded");
        log.Record("mouse", 70, false, start.AddDays(8));
        Equal(1, log.Points("mouse").Count, "points older than a week are dropped");
        log.Record("buds", 40, true, start.AddDays(8));
        log.Save(true);
        var loaded = new BatteryLog(path);
        Check(loaded.Points("mouse").Count == 1 && loaded.Points("mouse")[0].Percent == 70, "log round trip");
        Check(loaded.Points("buds").Count == 1 && loaded.Points("buds")[0].Charging, "charging flag round trip");
        Equal(0, loaded.Points("missing").Count, "unknown device");
        Check(BatteryLog.Demo("mouse", 60, false).Count > 10, "demo curve");
      } finally { if (File.Exists(path)) File.Delete(path); }
    }

    static void NewDevices() {
      var ds4 = new byte[64];
      ds4[0] = 0x01; ds4[30] = 0x07;
      Equal(75, ReceiverReports.DualShock4(ds4, 64), "DualShock 4 on battery");
      ds4[30] = 0x14;
      Equal(45 | ReceiverReports.ChargingFlag, ReceiverReports.DualShock4(ds4, 64), "DualShock 4 charging");
      ds4[30] = 0x1B;
      Equal(100, ReceiverReports.DualShock4(ds4, 64), "DualShock 4 full on cable");
      var ds4bt = new byte[78];
      ds4bt[0] = 0x11; ds4bt[32] = 0x03;
      Equal(35, ReceiverReports.DualShock4(ds4bt, 78), "DualShock 4 Bluetooth");
      Equal(-1, ReceiverReports.DualShock4(new byte[10] { 0x01, 0, 0, 0, 0, 0, 0, 0, 0, 0 }, 10), "DualShock 4 short report");
      var ds = new byte[64];
      ds[0] = 0x01; ds[53] = 0x08;
      Equal(85, ReceiverReports.DualSense(ds, 64), "DualSense on battery");
      ds[53] = 0x13;
      Equal(35 | ReceiverReports.ChargingFlag, ReceiverReports.DualSense(ds, 64), "DualSense charging");
      ds[53] = 0x2A;
      Equal(100, ReceiverReports.DualSense(ds, 64), "DualSense full");
      ds[53] = 0xF0;
      Equal(-1, ReceiverReports.DualSense(ds, 64), "DualSense error state");
      Equal("Sony DualSense Wireless Controller", ReceiverReports.SonyModel(@"\\?\HID#VID_054C&PID_0CE6&MI_03#x"), "DualSense USB path");
      Equal("Sony DualShock 4 Wireless Controller", ReceiverReports.SonyModel(@"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0002054c_PID&09cc#x"), "DualShock 4 Bluetooth path");
      Equal(null, ReceiverReports.SonyModel(@"\\?\HID#VID_046D&PID_C548#x"), "not a Sony path");

      Check(LogitechBattery.IsLogitech(@"\\?\HID#VID_046D&PID_C548&MI_02&COL02#x"), "Logitech USB path");
      Check(LogitechBattery.IsLogitech(@"\\?\HID#{00001812-0000-1000-8000-00805f9b34fb}_Dev_VID&02046d_PID&b034#x"), "Logitech Bluetooth path");
      // A simulated receiver with a mouse in slot 2: Unified Battery at index 8, Device Name at index 3.
      Func<byte[], byte[]> device = request => {
        if (request[1] != 2) return null;
        var reply = (byte[])request.Clone();
        int function = request[3] >> 4;
        if (request[2] == 0) {
          int feature = (request[4] << 8) | request[5];
          reply[4] = (byte)(feature == 0x1004 ? 8 : feature == 0x0005 ? 3 : 0);
        } else if (request[2] == 8 && function == 1) { reply[4] = 64; reply[5] = 4; reply[6] = 1; }
        else if (request[2] == 3 && function == 0) reply[4] = 12;
        else if (request[2] == 3 && function == 1) {
          byte[] name = System.Text.Encoding.ASCII.GetBytes("MX Master 3S");
          Array.Clear(reply, 4, 16);
          for (int i = request[4], j = 4; i < name.Length && j < 20; i++, j++) reply[j] = name[i];
        } else if (request[2] == 3 && function == 2) reply[4] = 3;
        return reply;
      };
      var readings = LogitechBattery.Query(device);
      Check(readings.Count == 1 && readings[0].Index == 2 && readings[0].Percent == 64 && readings[0].Charging, "Logitech unified battery");
      Check(readings.Count == 1 && readings[0].Name == "Logitech MX Master 3S" && readings[0].Kind == "mouse", "Logitech name and type");
      Equal(DeviceKind.Mouse, DeviceArt.Kind(@"receiver:\\?\HID#VID_046D#X#HIDPP02-MOUSE", "Logitech MX Master 3S"), "Logitech kind from id");
      var request0 = LogitechBattery.Request(2, 8, 1);
      var error = new byte[20];
      error[0] = 0x11; error[1] = 2; error[2] = 0xFF; error[3] = 8; error[4] = request0[3];
      Equal(-1, LogitechBattery.Matches(request0, error, 20), "HID++ error reply");
      int percent; bool charging;
      Check(LogitechBattery.TryStatus(new byte[] { 0x11, 1, 5, 0x0B, 55, 50, 0, 0 }, out percent, out charging) && percent == 55 && !charging, "Battery Status discharging");
      Check(LogitechBattery.TryUnified(new byte[] { 0x11, 1, 5, 0x1B, 0, 2, 0, 0 }, out percent, out charging) && percent == 20, "Unified level without percentage");
    }

    static void Updates() {
      string json = "{\"tag_name\":\"v9.1.0\",\"body\":\"## Notes\\n- **Bold** [link](https://x)\\n- Second\",\"assets\":[{\"browser_download_url\":\"https://github.com/TutsGita/Volti/releases/download/v9.1.0/Volti-9.1.0-Setup.exe\"}]}";
      var release = Updater.Parse(json, new Version(0, 6, 0, 0));
      Check(release != null && release.SetupName == "Volti-9.1.0-Setup.exe", "newer release found");
      Check(release != null && release.Notes == "• Bold link" + Environment.NewLine + "• Second", "release highlights");
      Check(Updater.Parse(json, new Version(9, 1, 0, 0)) == null, "same version ignored");
      Check(Updater.Parse(json.Replace("Setup.exe", "Other.exe"), new Version(0, 6, 0, 0)) == null, "missing setup asset");
      Check(Updater.Parse(json.Replace("v9.1.0\",", "v9.1.0-beta\","), new Version(0, 6, 0, 0)) == null, "pre-release tag ignored");
      string hash = new string('a', 64);
      Equal(hash, Updater.ExpectedHash("x  other.zip\n" + hash + "  Volti-9.1.0-Setup.exe\n", "Volti-9.1.0-Setup.exe"), "checksum line");
    }

    static void Themes() {
      foreach (var theme in Theme.All) {
        Theme.Apply(theme.Name);
        Equal(theme.Low.ToArgb(), Theme.Battery(0).ToArgb(), theme.Name + " empty colour");
        Equal(theme.High.ToArgb(), Theme.Battery(100).ToArgb(), theme.Name + " full colour");
      }
      Theme.Apply("Unknown");
      Equal(Theme.DefaultName, Theme.Current.Name, "unknown theme falls back");
    }

    // Layout choice, short names, the departure board's times and the tray icon styles.
    static void Looks() {
      Settings.SessionLayout = "";
      Equal("tiles", Settings.LayoutOrDefault, "no layout chosen yet means tiles");
      Settings.SessionLayout = "board";
      Equal("board", Settings.LayoutOrDefault, "board layout");
      Settings.SessionLayout = "raid";
      Equal("tiles", Settings.LayoutOrDefault, "unknown layout falls back");
      Settings.SessionLayout = null;
      Equal("Basilisk V3", FrameModel.Shorten("Razer Basilisk V3 Pro"), "brand dropped");
      Equal("Controller 1", FrameModel.Shorten("Controller 1"), "short name kept");
      Equal("G915 TKL", FrameModel.Shorten("Logitech G915 TKL"), "model kept");
      var now = new DateTime(2026, 12, 2, 20, 22, 0);
      Equal(L.F("in {0} min", 38), Battery.Until(now.AddMinutes(38), now), "minutes until");
      Equal(L.F("in {0} h {1}", 3, "05"), Battery.Until(now.AddMinutes(185), now), "hours until");
      Equal(L.T("tomorrow"), Battery.Until(now.AddHours(5), now), "past midnight");
      Equal("≈ 5 h 12 min", Battery.Left(312), "time left");
      Equal("≈ 21 h", Battery.Left(1260), "long time left rounds to hours");
      Theme.Apply("Dracula");
      foreach (string style in new[] { "ring", "battery" })
        using (var icon = TrayIcons.DrawStyled(style, 37, true, DeviceKind.Mouse)) Equal(32, icon.Width, style + " icon size");
      using (var icon = TrayIcons.DrawStyled("ring", 4, false, null)) Equal(32, icon.Height, "ring with number");
    }

    // Tray icons sit on the Windows taskbar, whose colour does not follow the Volti theme.
    static void Legibility() {
      Check(Math.Abs(Theme.Contrast(System.Drawing.Color.Black, System.Drawing.Color.White) - 21) < 0.01, "black on white is 21:1");
      foreach (var theme in Theme.All)
        foreach (var ground in new[] { TrayIcons.DarkTaskbar, TrayIcons.LightTaskbar })
          foreach (int level in new[] { 0, 20, 50, 75, 100 }) {
            double ratio = Theme.Contrast(Theme.Legible(theme.Battery(level), ground), ground);
            Check(ratio >= 3, theme.Name + " at " + level + "% on " + ground.Name + " taskbar (" + ratio.ToString("0.00", CultureInfo.InvariantCulture) + ")");
          }
      var mint = System.Drawing.Color.FromArgb(80, 250, 123);
      Equal(mint, Theme.Legible(mint, TrayIcons.DarkTaskbar), "a legible colour is kept");
      // The drawn icon, not only the helper, has to be legible: the level bar of the number style is solid.
      Theme.Apply("Dracula");
      using (var icon = TrayIcons.DrawLevel(50, false, true))
        Check(Theme.Contrast(icon.GetPixel(6, 28), TrayIcons.LightTaskbar) >= 3, "number icon on a light taskbar");
      foreach (string style in new[] { "ring", "battery" })
        using (var light = TrayIcons.DrawStyled(style, 50, false, DeviceKind.Mouse, true))
        using (var dark = TrayIcons.DrawStyled(style, 50, false, DeviceKind.Mouse, false))
          Check(light.GetPixel(style == "ring" ? 28 : 6, 16) != dark.GetPixel(style == "ring" ? 28 : 6, 16), style + " icon follows the taskbar");
    }

    // Nothing in a tile overlaps, and channel names break between words.
    static void Fit() {
      // Measuring text needs Segoe UI and, on Mono, a display that CI does not have.
      bool measures = Environment.OSVersion.Platform == PlatformID.Win32NT;
      if (!measures) Console.WriteLine("SKIP tile level text (Windows only)");
      foreach (int width in new[] { 162, 206, 240 }) {
        var tile = new System.Drawing.Rectangle(0, 0, Dpi.S(width), Dpi.S(DeviceLook.TileHeight));
        // The number is drawn at 20 pt; "100%" is the widest percentage.
        var number = DeviceLook.TileNumber(tile);
        Check(!DeviceLook.TileIcon(tile).IntersectsWith(number), "tile icon clear of the number at " + width);
        if (measures) foreach (string level in new[] { "100%", "Empty", "Low", "Medium", "Full", "Vazio", "Baixo", "M\u00e9dio", "Cheio" }) {
          int text = System.Windows.Forms.TextRenderer.MeasureText(level, DeviceLook.TileFont(level, number.Width), System.Drawing.Size.Empty,
            System.Windows.Forms.TextFormatFlags.NoPadding | System.Windows.Forms.TextFormatFlags.NoPrefix).Width;
          Check(text <= number.Width, level + " fits a tile " + width + " wide");
        }
        Check(tile.Contains(number) && tile.Contains(DeviceLook.TileIcon(tile)), "tile content inside at " + width);
      }
      Func<string, int> measure = s => s.Length * 6;
      Equal("Basilisk|V3", string.Join("|", DeviceLook.SplitName("Basilisk V3", measure, 52)), "name on two lines");
      Equal("Mouse", string.Join("|", DeviceLook.SplitName("Mouse", measure, 52)), "short name on one line");
      Equal("G915 TKL", string.Join("|", DeviceLook.SplitName("G915 TKL", measure, 52)), "words that fit stay together");
      Equal("Cloud|Stinger II X", string.Join("|", DeviceLook.SplitName("Cloud Stinger II X", measure, 52)), "the rest goes on the second line");
      Equal("Longestnameever", string.Join("|", DeviceLook.SplitName("Longestnameever", measure, 52)), "one long word stays whole");
      Equal("", string.Join("|", DeviceLook.SplitName("", measure, 52)), "empty name");
    }

    // Every literal passed to L.T or L.F must exist in each catalog.
    static void Translations(string root) {
      var keys = new SortedSet<string>(StringComparer.Ordinal);
      foreach (string file in Directory.GetFiles(Path.Combine(root, "src"), "*.cs", SearchOption.AllDirectories))
        foreach (Match m in Regex.Matches(File.ReadAllText(file), @"\bL\.[TF]\(""((?:[^""\\]|\\.)*)"""))
          keys.Add(Regex.Unescape(m.Groups[1].Value));
      // Values translated through variables.
      keys.UnionWith(new[] { "Ready", "Monitor offline", "Bluetooth detection failed", "Disconnected", "Waiting for reading", "No response",
        "Access denied", "Empty", "Low", "Medium", "Full", "Overview", "Settings", "Themes", "Appearance", "Alerts", "Tray", "Layout", "Theme",
        "Quiet during games", "Hold low battery notices while a game, video or presentation fills the screen. Critical ones still show; the rest appear when you leave full screen.",
        "Icon style", "How each tray icon shows the level.", "tomorrow", "in a few days", "Solarized Dark", "Solarized Light", "GitHub Dark", "GitHub Light", "Terminal Green", "Default order", "Lowest battery first", "Name",
        "General", "Language", "Devices", "About", "Start with Windows", "Listed in Windows Startup apps.", "Battery notifications",
        "Alerts for each device, with its own limits.", "Single tray icon", "One icon with the lowest battery level instead of one per device.", "Test battery notification", "Detect devices",
        "Search USB receivers, Bluetooth and Razer Synapse now.", "Tray icons", "Choose which icons stay next to the clock.", "Updates",
        "Stable releases are verified with SHA-256 before installing.", "No battery readings yet",
        "Connect a supported receiver or Bluetooth device, then select Detect devices.", "The monitor is not running, so readings are paused.",
        "Start monitor", "Black", "White" });
      foreach (string code in new[] { "pt-BR", "zh-CN" }) {
        var catalog = new System.Web.Script.Serialization.JavaScriptSerializer()
          .Deserialize<Dictionary<string, string>>(File.ReadAllText(Path.Combine(root, "assets", "lang", code + ".json")));
        foreach (string key in keys) Check(catalog.ContainsKey(key), code + " translates \"" + key + "\"");
      }
    }
  }
}
