// SPDX-License-Identifier: AGPL-3.0-only
// HID++ 2.0 battery features as documented by the Solaar project. See THIRD_PARTY_NOTICES.md.
using System;
using System.Collections.Generic;
using System.Text;

namespace Volti {
  // Logitech HID++ 2.0 over the long (20 byte) vendor collection of Unifying, Bolt and Lightspeed
  // receivers, and of devices connected by cable or Bluetooth.
  static class LogitechBattery {
    internal const int ReportLength = 20;
    const byte LongReport = 0x11, SoftwareId = 0x0B;
    const int RootFeature = 0x0000, DeviceName = 0x0005, BatteryStatus = 0x1000, UnifiedBattery = 0x1004;

    // Logitech vendor ID in USB paths and in Bluetooth LE paths.
    internal static bool IsLogitech(string path) {
      return path.IndexOf("VID_046D", StringComparison.OrdinalIgnoreCase) >= 0 ||
             path.IndexOf("VID&02046D", StringComparison.OrdinalIgnoreCase) >= 0;
    }

    internal static bool IsLongCollection(Win32.HidCaps caps) {
      return caps.UsagePage == 0xFF00 && caps.Usage == 0x0002 && caps.InputLength == ReportLength && caps.OutputLength == ReportLength;
    }

    internal static byte[] Request(byte device, byte feature, int function, params byte[] parameters) {
      var report = new byte[ReportLength];
      report[0] = LongReport;
      report[1] = device;
      report[2] = feature;
      report[3] = (byte)((function << 4) | SoftwareId);
      Array.Copy(parameters, 0, report, 4, Math.Min(parameters.Length, ReportLength - 4));
      return report;
    }

    // 1 when the report answers the request, -1 for an HID++ 2.0 error about it, 0 when unrelated.
    internal static int Matches(byte[] request, byte[] reply, uint length) {
      if (length < 7 || reply[0] != LongReport || reply[1] != request[1]) return 0;
      if (reply[2] == 0xFF && reply[3] == request[2] && reply[4] == request[3]) return -1;
      return reply[2] == request[2] && reply[3] == request[3] ? 1 : 0;
    }

    // Unified Battery (0x1004) get_status reply: state of charge, level flags, charging status, external power.
    internal static bool TryUnified(byte[] reply, out int percent, out bool charging) {
      percent = -1; charging = false;
      if (reply.Length < 8) return false;
      int status = reply[6];
      percent = reply[4];
      if (percent == 0 || percent > 100) {
        // Devices without a percentage report only a level: 8 full, 4 good, 2 low, 1 critical.
        int flags = reply[5];
        percent = (flags & 8) != 0 ? 100 : (flags & 4) != 0 ? 60 : (flags & 2) != 0 ? 20 : (flags & 1) != 0 ? 5 : -1;
      }
      charging = status == 1 || status == 2;
      if (status == 3) percent = 100;
      return percent >= 0 && percent <= 100 && status != 4;
    }

    // Battery Status (0x1000) get_level_status reply: level, next level, status.
    internal static bool TryStatus(byte[] reply, out int percent, out bool charging) {
      percent = reply.Length > 4 ? reply[4] : -1;
      int status = reply.Length > 6 ? reply[6] : 0xFF;
      charging = status == 1 || status == 2 || status == 4;
      if (status == 3) percent = 100;
      return percent > 0 && percent <= 100 && status <= 4;
    }

    // Asks every device behind the collection for its battery. transfer sends a request and
    // returns the matching reply, or null on error or timeout.
    internal static List<Reading> Query(Func<byte[], byte[]> transfer) {
      var readings = new List<Reading>();
      // 0xFF addresses a device connected directly; 1 to 6 are receiver pairing slots.
      foreach (byte index in new byte[] { 0xFF, 1, 2, 3, 4, 5, 6 }) {
        Reading reading = QueryDevice(transfer, index);
        if (reading != null) readings.Add(reading);
        if (reading != null && index == 0xFF) break;
      }
      return readings;
    }

    internal sealed class Reading {
      internal byte Index;
      internal string Name;
      internal int Percent;
      internal bool Charging;
      internal string Kind = "device";
    }

    // Device type from feature 0x0005 function 2, as a word DeviceArt understands.
    internal static string KindWord(int type) {
      switch (type) {
        case 0: case 2: return "keyboard";
        case 3: case 4: case 5: return "mouse";
        case 8: return "headset";
        default: return "device";
      }
    }

    static string Kind(Func<byte[], byte[]> transfer, byte device) {
      int index = FeatureIndex(transfer, device, DeviceName);
      if (index <= 0) return "device";
      byte[] reply = transfer(Request(device, (byte)index, 2));
      return reply == null ? "device" : KindWord(reply[4]);
    }

    static int FeatureIndex(Func<byte[], byte[]> transfer, byte device, int feature) {
      byte[] reply = transfer(Request(device, 0, 0, (byte)(feature >> 8), (byte)feature));
      return reply == null || reply[4] == 0 ? -1 : reply[4];
    }

    static Reading QueryDevice(Func<byte[], byte[]> transfer, byte device) {
      int percent = -1;
      bool charging = false;
      int index = FeatureIndex(transfer, device, UnifiedBattery);
      if (index > 0) {
        byte[] reply = transfer(Request(device, (byte)index, 1));
        if (reply == null || !TryUnified(reply, out percent, out charging)) percent = -1;
      } else {
        index = FeatureIndex(transfer, device, BatteryStatus);
        if (index <= 0) return null;
        byte[] reply = transfer(Request(device, (byte)index, 0));
        if (reply == null || !TryStatus(reply, out percent, out charging)) percent = -1;
      }
      if (percent < 0) return null;
      return new Reading { Index = device, Percent = percent, Charging = charging, Name = Name(transfer, device), Kind = Kind(transfer, device) };
    }

    static string Name(Func<byte[], byte[]> transfer, byte device) {
      string fallback = "Logitech " + (device == 0xFF ? "device" : "device " + device);
      int index = FeatureIndex(transfer, device, DeviceName);
      if (index <= 0) return fallback;
      byte[] reply = transfer(Request(device, (byte)index, 0));
      if (reply == null) return fallback;
      int length = Math.Min((int)reply[4], 64);
      var name = new List<byte>();
      while (name.Count < length) {
        reply = transfer(Request(device, (byte)index, 1, (byte)name.Count));
        if (reply == null) break;
        int before = name.Count;
        for (int i = 4; i < ReportLength && name.Count < length; i++) name.Add(reply[i]);
        if (name.Count == before) break;
      }
      string text = Encoding.UTF8.GetString(name.ToArray()).TrimEnd('\0').Trim();
      if (text.Length == 0) return fallback;
      return text.StartsWith("Logitech", StringComparison.OrdinalIgnoreCase) ? text : "Logitech " + text;
    }
  }
}
