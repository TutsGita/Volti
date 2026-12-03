// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Windows.Forms;

namespace Volti {
  // Volti.UI.exe: shows the panel and mirrors the monitor's snapshots. Closing it ends the process;
  // monitoring continues in Volti.exe.
  sealed class PanelApp : ApplicationContext {
    readonly MonitorConnection connection;
    readonly Timer bridge = new Timer { Interval = 250 };
    readonly System.Drawing.Icon appIcon = AppIcon.Load();
    readonly PanelWindow window;
    bool stopping, closed;

    internal PanelApp(MonitorConnection connection) {
      this.connection = connection;
      L.Load();
      // The demo keeps layout choices in memory; "--layout" picks one for captures.
      if (connection.IsDemo) {
        var demoArgs = Environment.GetCommandLineArgs();
        int layoutAt = Array.IndexOf(demoArgs, "--layout");
        Settings.SessionLayout = layoutAt > 0 && layoutAt + 1 < demoArgs.Length ? demoArgs[layoutAt + 1] : Settings.ReadString("Layout", "");
      }
      Theme.Load();
      window = new PanelWindow(connection, appIcon, () => CheckForUpdate(true));
      window.PreferencesChanged += (s, e) => connection.PreferencesChanged();
      window.FormClosed += (s, e) => { closed = true; ExitThread(); };
      connection.Poll();
      window.ShowSnapshot(connection.Snapshot, connection.Online);
      bridge.Tick += (s, e) => Sync();
      bridge.Start();
      window.Show();
      window.Activate();
      if (connection.IsDemo) {
        var args = Environment.GetCommandLineArgs();
        int at = Array.IndexOf(args, "--capture");
        if (at > 0 && at + 1 < args.Length) {
          // Wait for the message loop, then save and close.
          var once = new Timer { Interval = 300 };
          once.Tick += (s, e) => {
            once.Dispose();
            try { window.SaveScreenshots(args[at + 1]); }
            catch (Exception ex) { Console.Error.WriteLine(ex.Message); Environment.Exit(1); }
            finally { window.Close(); }
          };
          once.Start();
        }
        return;
      }
      Settings.MarkPanelOpened();
      CheckForUpdate(false);
    }

    void CheckForUpdate(bool manual) {
      Updater.Check(window, manual, () => stopping, () => { connection.ExitForUpdate(); ExitThread(); });
    }

    void Sync() {
      if (connection.ActivateRequested()) {
        if (window.WindowState == FormWindowState.Minimized) window.WindowState = FormWindowState.Normal;
        window.Show();
        window.Activate();
      }
      if (connection.Poll()) window.ShowSnapshot(connection.Snapshot, connection.Online);
    }

    protected override void ExitThreadCore() {
      stopping = true;
      bridge.Dispose();
      if (!closed && !window.IsDisposed) window.Dispose(); // A closed window is disposed by WinForms.
      connection.Dispose();
      appIcon.Dispose();
      base.ExitThreadCore();
    }
  }
}
