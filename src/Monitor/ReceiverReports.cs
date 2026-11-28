// SPDX-License-Identifier: AGPL-3.0-only
// Protocols adapted for Volti on 2026-11-20. See THIRD_PARTY_NOTICES.md.
using System;
using System.Collections.Generic;
using System.Text;

namespace Volti {
  static class ReceiverReports {
    internal static bool TrySharedMouse(byte[] report, uint length, out string name, out int percent) {
      name = null;
      percent = 0;
      if(length != 5 || report[0] != 0x03 || report[2] != 0x40) return false;
      switch(report[1]) {
        case 0x10:
          name = "Attack Shark R1";
          percent = report[4] * 10;
          return percent <= 100;
        case 0x85: name = "Attack Shark X6"; break;
        case 0x55: name = "Attack Shark X11"; break;
        case 0x07: name = "Attack Shark X11 SE"; break;
        case 0x20: name = "DELUX M600 Pro"; break;
        default: return false;
      }
      percent = report[1] == 0x85 ? report[4] * 10 : report[4];
      return report[3] == 0x01 && percent <= 100;
    }

    internal static int Rapoo(byte[] report, uint length) {
      return length == 7 && report[0] == 0xBB && report[1] == 0xB0 &&
        report[3] == 0x40 && report[6] <= 100 ? report[6] : -1;
    }

    internal static int Quantum910(byte[] report, uint length) {
      return length >= 2 && report[0] == 0x08 && report[1] <= 100 ? report[1] : -1;
    }

    // Added to a parsed percentage when the device reports that it is charging.
    internal const int ChargingFlag = 0x100;

    // Sony controllers by USB or Bluetooth path. Bluetooth paths spell the IDs as VID&0002054C_PID&09CC.
    internal static string SonyModel(string path) {
      string[][] models = {
        new[] {"05C4", "DualShock 4"}, new[] {"09CC", "DualShock 4"}, new[] {"0BA0", "DualShock 4 (USB adapter)"},
        new[] {"0CE6", "DualSense"}, new[] {"0DF2", "DualSense Edge"}
      };
      foreach (var model in models)
        if (path.IndexOf("VID_054C&PID_" + model[0], StringComparison.OrdinalIgnoreCase) >= 0 ||
            path.IndexOf("VID&0002054C_PID&" + model[0], StringComparison.OrdinalIgnoreCase) >= 0)
          return "Sony " + model[1] + " Wireless Controller";
      return null;
    }

    // DualShock 4 input report: 01 over USB with the status byte at 30, 11 over Bluetooth at 32.
    // The low nibble counts tenths of charge; bit 4 means the cable is connected.
    internal static int DualShock4(byte[] report, uint length) {
      int offset = report[0] == 0x01 && length >= 64 ? 30 : report[0] == 0x11 && length >= 78 ? 32 : -1;
      if (offset < 0) return -1;
      int level = report[offset] & 0x0F;
      bool cable = (report[offset] & 0x10) != 0;
      if (!cable) return Math.Min(100, level * 10 + 5);
      if (level < 10) return (level * 10 + 5) | ChargingFlag;
      return level <= 11 ? 100 : -1;
    }

    // DualSense input report: 01 over USB with the status byte at 53, 31 over Bluetooth at 54.
    // Low nibble: tenths of charge. High nibble: 0 discharging, 1 charging, 2 full.
    internal static int DualSense(byte[] report, uint length) {
      int offset = report[0] == 0x01 && length >= 64 ? 53 : report[0] == 0x31 && length >= 78 ? 54 : -1;
      if (offset < 0) return -1;
      int level = report[offset] & 0x0F, state = report[offset] >> 4;
      switch (state) {
        case 0: return Math.Min(100, level * 10 + 5);
        case 1: return Math.Min(100, level * 10 + 5) | ChargingFlag;
        case 2: return 100;
        default: return -1;
      }
    }
  }
}
