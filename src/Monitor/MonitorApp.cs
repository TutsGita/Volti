// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Threading;
using System.Windows.Forms;

namespace Volti {
  // Volti.exe: runs the readers, keeps the tray icons current, raises alerts and publishes
  // snapshots for the panel. Every member except the IReadingSink callbacks runs on the UI thread.
  sealed class MonitorApp : ApplicationContext, IReadingSink {
    readonly Control dispatcher = new Control();
    readonly PanelLink link = new PanelLink();
    readonly System.Windows.Forms.Timer bridge = new System.Windows.Forms.Timer { Interval = 250 };
    readonly BatteryHistory history = new BatteryHistory(Path.Combine(
      Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Volti", "battery-history.json"));
    readonly BatteryLog log = new BatteryLog(BatteryLog.DefaultPath);
    readonly AlertTracker alerts = new AlertTracker();
    readonly Icon appIcon = AppIcon.Load();
    readonly TrayIcons tray;
    readonly ReceiverReaders readers;
    readonly HyperXScanner hyperX;
    readonly DeviceChangeWindow deviceChanges;
    volatile bool stopping;

    // Receiver slots: 0 = DELUX mouse, 1 = JBL headset.
    readonly string[] slots = { Battery.NoValue, Battery.NoValue };
    readonly string[] slotTimes = { "", "" };
    readonly string[] queued = new string[2], queuedTimes = new string[2];
    readonly object queueLock = new object();
    readonly SortedDictionary<string, string> receiverRows = new SortedDictionary<string, string>();
    string bluetoothRows = "", synapseRows = "", status = "Ready";
    PanelSnapshot snapshot = PanelSnapshot.Offline();
    BatteryNotice notice;
    // A notice held back while a game or presentation has the screen: the device and its text.
    readonly Dictionary<string, string> held = new Dictionary<string, string>();
    bool alertsEnabled, scanningBluetooth, scanningSynapse, reportScan, publishPending;
    DateTime nextReceiverScan, nextBluetoothScan, nextSynapseScan, hardwareChangedAt = DateTime.MaxValue;

    internal MonitorApp() {
      L.Load();
      Theme.Load();
      alerts.Load();
      alertsEnabled = Settings.AlertsEnabled;
      var unused = dispatcher.Handle; // Create the handle so background threads can post.
      tray = new TrayIcons(appIcon, LaunchPanel, ExitThread);
      readers = new ReceiverReaders(this);
      hyperX = new HyperXScanner(Post, SetReceiver);
      bridge.Tick += (s, e) => Sync();
      bridge.Start();
      Microsoft.Win32.SystemEvents.UserPreferenceChanged += OnUserPreferenceChanged;
      Publish();
      DetectBluetooth();
      DetectSynapse();
      deviceChanges = new DeviceChangeWindow(() => hardwareChangedAt = DateTime.UtcNow.AddMilliseconds(650));
      DiscoverReceivers();
      if (AppInfo.HasSwitch(AppInfo.BackgroundSwitch)) return;
      // The first manual launch opens the panel; later launches only check for updates.
      if (!Settings.PanelOpened) LaunchPanel();
      else Updater.Check(null, false, () => stopping, ExitThread);
    }

    void Post(Action update) {
      if (stopping) return;
      try { dispatcher.BeginInvoke((Action)(() => { if (!stopping) update(); })); }
      catch (InvalidOperationException) {}
    }

    // IReadingSink, called from reader threads.
    public void SetSlot(int slot, string value) {
      int percent;
      string stamp = Battery.TryPercent(value, out percent) ? Battery.MinuteStamp(DateTime.UtcNow) : "";
      // Posting inside the lock keeps the UI thread's order equal to the queue's order.
      lock (queueLock) {
        if (queued[slot] == value && queuedTimes[slot] == stamp) return;
        queued[slot] = value;
        queuedTimes[slot] = stamp;
        Post(() => {
          slots[slot] = value;
          slotTimes[slot] = stamp;
          Publish();
        });
      }
    }

    public void SetReceiver(string path, string name, int percent) { SetReceiver(path, name, percent, false); }

    public void SetReceiver(string path, string name, int percent, bool charging) {
      string id = "receiver:" + path.ToUpperInvariant();
      Post(() => {
        if (name == null) {
          if (!receiverRows.Remove(id)) return;
        } else {
          string level = percent.ToString(System.Globalization.CultureInfo.InvariantCulture) + (charging && percent >= 0 ? "  " + Battery.Charging : "");
          string row = new DeviceReading(id, name, level, percent < 0 ? "" : Battery.MinuteStamp(DateTime.UtcNow)).Encode();
          string previous;
          if (receiverRows.TryGetValue(id, out previous) && previous == row) return;
          receiverRows[id] = row;
        }
        Publish();
      });
    }

    public void ReceiverPaths(string[] paths) { Post(() => hyperX.Scan(paths)); }
    public void Note(string value) { Post(() => { status = value; Publish(); }); }

    string DiscoveredRows() {
      var feeds = new List<string>();
      if (bluetoothRows.Length > 0) feeds.Add(bluetoothRows);
      feeds.AddRange(receiverRows.Values);
      if (synapseRows.Length > 0) feeds.Add(synapseRows);
      return string.Join("\n", feeds);
    }

    // Adds remaining-time estimates, shares the snapshot with the panel and refreshes the tray.
    void Publish() {
      var rows = new List<string>();
      foreach (var row in DeviceReading.Decode(DiscoveredRows()))
        rows.Add(new DeviceReading(row.Id, row.Name, row.Level, history.Observe(row.Id, row.Level, row.Observed)).Encode());
      snapshot = new PanelSnapshot {
        Mouse = slots[0], Headset = slots[1], Status = status, Devices = string.Join("\n", rows),
        MouseTime = history.Observe(DeviceCatalog.MouseId, slots[0], slotTimes[0]),
        HeadsetTime = history.Observe(DeviceCatalog.HeadsetId, slots[1], slotTimes[1])
      };
      history.FinishObservation();
      publishPending = !link.Publish(snapshot.Mouse, snapshot.Headset, snapshot.Status, snapshot.Devices, snapshot.MouseTime, snapshot.HeadsetTime);
      var devices = DeviceCatalog.From(snapshot);
      DateTime now = DateTime.UtcNow;
      foreach (var device in devices) if (device.HasPercent) log.Record(device.Id, device.Percent, device.Charging, now);
      tray.Update(devices);
      CheckAlerts(devices);
    }

    void Sync() {
      if (link.UpdateExit.WaitOne(0)) { ExitThread(); return; }
      if (publishPending) Publish();
      history.Save(false);
      log.Save(false);
      DateTime now = DateTime.UtcNow;
      bool manual = link.Detect.WaitOne(0);
      if (manual) reportScan = true;
      bool everything = manual || now >= hardwareChangedAt;
      if (everything) hardwareChangedAt = DateTime.MaxValue;
      if (everything || now >= nextReceiverScan) DiscoverReceivers();
      if (everything || now >= nextBluetoothScan) DetectBluetooth();
      if (everything || now >= nextSynapseScan) DetectSynapse();
      if (reportScan && !readers.Discovering && !scanningBluetooth && !scanningSynapse && !hyperX.Busy) {
        reportScan = false;
        link.ScanDone.Set();
      }
      if (link.Preferences.WaitOne(0)) ReloadPreferences();
      if (link.Preview.WaitOne(0)) ShowNotice(false, 20, L.T("This is a low battery notification preview."));
      if (held.Count > 0 && (!Settings.QuietInGames || !Win32.UserBusy)) ReleaseHeld();
    }

    // The automatic theme follows Windows light and dark mode, and the tray icons follow the taskbar.
    void OnUserPreferenceChanged(object sender, Microsoft.Win32.UserPreferenceChangedEventArgs e) {
      if (e.Category != Microsoft.Win32.UserPreferenceCategory.General || stopping) return;
      Post(() => {
        if (Settings.ThemeAuto && Theme.Current.Name != Theme.SavedName) ReloadPreferences();
        else tray.Update(DeviceCatalog.From(snapshot));
      });
    }

    // Once the screen is free, shows the most urgent held notice whose device is still low and not charging.
    void ReleaseHeld() {
      var waiting = new Dictionary<string, string>(held);
      held.Clear();
      if (!alertsEnabled) return;
      DeviceView worst = null;
      foreach (var device in DeviceCatalog.From(snapshot)) {
        if (!waiting.ContainsKey(device.Id) || !device.HasPercent || device.Charging) continue;
        int low, critical;
        Settings.LoadLimits(device.Id, out low, out critical);
        if (device.Percent <= low && (worst == null || device.Percent < worst.Percent)) worst = device;
      }
      if (worst == null) return;
      int lowLimit, criticalLimit;
      Settings.LoadLimits(worst.Id, out lowLimit, out criticalLimit);
      ShowNotice(worst.Percent <= criticalLimit, worst.Percent, waiting[worst.Id], worst.Id);
    }

    void ReloadPreferences() {
      L.Load();
      Theme.Load();
      alerts.Load();
      alertsEnabled = Settings.AlertsEnabled;
      tray.ApplyLanguage();
      tray.ApplyTheme();
      tray.Update(DeviceCatalog.From(snapshot));
      if (!alertsEnabled && notice != null) { notice.Dispose(); notice = null; }
      CheckAlerts(DeviceCatalog.From(snapshot));
    }

    void DiscoverReceivers() {
      // Retry shortly when a pass is still running, for example after several hardware changes.
      if (!readers.Discover()) { hardwareChangedAt = DateTime.UtcNow.AddSeconds(1); return; }
      nextReceiverScan = DateTime.UtcNow.AddMinutes(1);
    }

    void DetectBluetooth() {
      if (scanningBluetooth) return;
      scanningBluetooth = true;
      nextBluetoothScan = DateTime.UtcNow.AddMinutes(1);
      new Thread(() => {
        string observed = Battery.MinuteStamp(DateTime.UtcNow);
        string controllers = ControllerBattery.Scan(observed);
        string rows;
        try { rows = BluetoothReader.Scan(observed); }
        catch (Exception) { rows = ""; Note("Bluetooth detection failed"); }
        if (controllers.Length > 0) rows = rows.Length == 0 ? controllers : rows + "\n" + controllers;
        Post(() => {
          scanningBluetooth = false;
          if (bluetoothRows == rows) return;
          bluetoothRows = rows;
          Publish();
        });
      }) { IsBackground = true, Name = "Bluetooth battery discovery" }.Start();
    }

    void DetectSynapse() {
      if (scanningSynapse) return;
      scanningSynapse = true;
      nextSynapseScan = DateTime.UtcNow.AddSeconds(30);
      ThreadPool.QueueUserWorkItem(_ => {
        string rows = SynapseBattery.Scan();
        Post(() => {
          scanningSynapse = false;
          if (synapseRows == rows) return;
          synapseRows = rows;
          Publish();
        });
      });
    }

    // Every device with a percentage has its own thresholds. The most urgent new alert is shown.
    void CheckAlerts(IList<DeviceView> devices) {
      DeviceView worst = null;
      AlertLevel worstLevel = AlertLevel.None;
      foreach (var device in devices) {
        if (!device.HasAlerts || !device.HasPercent) continue;
        AlertLevel level = alerts.Check(device.Id, device.Percent, device.Charging);
        if (level > worstLevel || (level == worstLevel && level != AlertLevel.None && device.Percent < worst.Percent)) { worst = device; worstLevel = level; }
      }
      if (!alertsEnabled || worst == null) return;
      string advice = worstLevel == AlertLevel.Critical ? "" : Battery.Remaining(worst.RemainingMinutes);
      ShowNotice(worstLevel == AlertLevel.Critical, worst.Percent, worst.DisplayName + "\n" + (advice.Length == 0 ? L.T("Connect the charger") : advice), worst.Id);
    }

    // Low notices wait while a full-screen game, video or presentation runs; critical ones always show.
    void ShowNotice(bool critical, int percent, string message, string deviceId = null) {
      if (!critical && deviceId != null && Settings.QuietInGames && Win32.UserBusy) {
        held[deviceId] = message;
        return;
      }
      // A device that reached critical needs no second, older notice later.
      if (deviceId != null) held.Remove(deviceId);
      if (notice != null) notice.Dispose();
      notice = new BatteryNotice(Screen.FromPoint(Cursor.Position), percent + L.T("% remaining"), message,
        critical ? Theme.Current.Low : Theme.Current.Medium, percent);
      notice.Show();
    }

    void LaunchPanel() {
      try {
        using (Process.Start(new ProcessStartInfo(Path.Combine(Application.StartupPath, AppInfo.PanelExe)) { UseShellExecute = false })) {}
      } catch (Exception ex) {
        tray.Visible().ShowBalloonTip(5000, AppInfo.Name, ex.Message, ToolTipIcon.Warning);
      }
    }

    protected override void ExitThreadCore() {
      stopping = true;
      Microsoft.Win32.SystemEvents.UserPreferenceChanged -= OnUserPreferenceChanged;
      bridge.Dispose();
      history.Save(true);
      log.Save(true);
      if (notice != null) notice.Dispose();
      deviceChanges.DestroyHandle();
      tray.Dispose();
      link.Dispose();
      readers.Dispose();
      appIcon.Dispose();
      dispatcher.Dispose();
      base.ExitThreadCore();
    }
  }
}
