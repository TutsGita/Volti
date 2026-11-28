// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Collections.Generic;

namespace Volti {
  enum AlertLevel { None = 0, Low = 1, Critical = 2 }

  // Low and critical thresholds for every device with a percentage. A level fires when the battery
  // enters its range and rearms once the battery rises above it or the device starts charging.
  sealed class AlertTracker {
    readonly Dictionary<string, int[]> limits = new Dictionary<string, int[]>(StringComparer.Ordinal);
    readonly Dictionary<string, AlertLevel> states = new Dictionary<string, AlertLevel>(StringComparer.Ordinal);
    readonly Func<string, int[]> load;

    internal AlertTracker() : this(id => { int low, critical; Settings.LoadLimits(id, out low, out critical); return new[] { low, critical }; }) {}
    internal AlertTracker(Func<string, int[]> load) { this.load = load; }

    // Forgets cached thresholds so that changes made in the panel apply.
    internal void Load() { limits.Clear(); }

    internal void SetLimits(string id, int lowLimit, int criticalLimit) { limits[id] = new[] { lowLimit, criticalLimit }; }

    int[] Limits(string id) {
      int[] value;
      if (!limits.TryGetValue(id, out value)) { value = load(id); limits[id] = value; }
      return value;
    }

    // Returns the level to announce, or None when nothing new happened. Statuses without a
    // percentage keep the previous state.
    internal AlertLevel Check(string id, string value) {
      int percent;
      if (!Battery.TryPercent(value, out percent) && !int.TryParse((value ?? "").Split(' ')[0], out percent)) return AlertLevel.None;
      return Check(id, percent, value != null && value.Contains(Battery.Charging));
    }

    internal AlertLevel Check(string id, int percent, bool charging) {
      if (percent < 0 || percent > 100) return AlertLevel.None;
      int[] limit = Limits(id);
      AlertLevel state = charging ? AlertLevel.None : percent <= limit[1] ? AlertLevel.Critical : percent <= limit[0] ? AlertLevel.Low : AlertLevel.None;
      AlertLevel previous;
      states.TryGetValue(id, out previous);
      states[id] = state;
      return state != AlertLevel.None && state > previous ? state : AlertLevel.None;
    }
  }
}
