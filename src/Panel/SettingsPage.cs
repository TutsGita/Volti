// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;

namespace Volti {
  // A setting with a title, an optional description and a control on the right. Rows of one section
  // join into a single group with hairline separators, like Windows 11 Settings.
  sealed class SettingRow : Control {
    readonly string title, description;
    internal readonly Control Action;
    internal bool First = true, Last = true;
    readonly Font titleFont = UiFont.Semibold(10f);
    readonly Font detailFont = new Font("Segoe UI", 9f);
    const TextFormatFlags Wrap = TextFormatFlags.Left | TextFormatFlags.WordBreak | TextFormatFlags.NoPrefix | TextFormatFlags.TextBoxControl;

    internal SettingRow(string title, string description, Control action) {
      SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
      this.title = title;
      this.description = description ?? "";
      Action = action;
      AccessibleName = title;
      AccessibleDescription = description;
      if (action != null) {
        if (string.IsNullOrEmpty(action.AccessibleName)) action.AccessibleName = title;
        Controls.Add(action);
      }
      Height = Dpi.S(56);
    }

    int TextWidth(int width) {
      int actionWidth = Action == null ? 0 : (Action is FlatButton ? Math.Min(((FlatButton)Action).PreferredWidth, width / 2) : Action.Width) + Dpi.S(16);
      return Math.Max(Dpi.S(80), width - Dpi.S(32) - actionWidth);
    }

    // Height that fits the title and the wrapped description at this width.
    internal int HeightFor(int width) {
      if (description.Length == 0) return Dpi.S(52);
      int text = TextRenderer.MeasureText(description, detailFont, new Size(TextWidth(width), int.MaxValue), Wrap).Height;
      return Math.Max(Dpi.S(60), Dpi.S(12) + Dpi.S(22) + text + Dpi.S(12));
    }

    protected override void OnResize(EventArgs e) {
      base.OnResize(e);
      if (Action == null) return;
      var button = Action as FlatButton;
      if (button != null) button.Width = Math.Min(button.PreferredWidth, Width / 2);
      Action.Location = new Point(Width - Dpi.S(16) - Action.Width, (Height - Action.Height) / 2);
    }

    protected override void OnPaint(PaintEventArgs e) {
      var g = e.Graphics;
      g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
      g.Clear(Parent == null || Parent.BackColor.A == 0 ? Theme.Surface : Parent.BackColor);
      var card = new RectangleF(0, 0, Width - 1, Height - (Last ? 1 : 0));
      using (var path = GraphicsExtensions.RoundedPath(card, Dpi.S(8f), First, Last)) {
        using (var b = new SolidBrush(Theme.Card)) g.FillPath(b, path);
        // Inside a group the top edge is the inset separator below, not the outline.
        var state = g.Save();
        if (!First) g.ExcludeClip(new Rectangle(0, 0, Width, 1));
        using (var pen = new Pen(Theme.Line)) g.DrawPath(pen, path);
        g.Restore(state);
      }
      if (!First) using (var pen = new Pen(Theme.Line)) g.DrawLine(pen, Dpi.S(16), 0, Width - Dpi.S(16), 0);
      int textWidth = TextWidth(Width);
      const TextFormatFlags flags = TextFormatFlags.Left | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine;
      if (description.Length == 0) {
        TextRenderer.DrawText(g, title, titleFont, new Rectangle(Dpi.S(16), 0, textWidth, Height), Theme.Ink, flags);
        return;
      }
      TextRenderer.DrawText(g, title, titleFont, new Rectangle(Dpi.S(16), Dpi.S(11), textWidth, Dpi.S(22)), Theme.Ink, flags);
      TextRenderer.DrawText(g, description, detailFont, new Rectangle(Dpi.S(16), Dpi.S(34), textWidth, Height - Dpi.S(40)), Theme.Muted, Wrap);
    }

    protected override void Dispose(bool disposing) { if (disposing) { titleFont.Dispose(); detailFont.Dispose(); } base.Dispose(disposing); }
  }

  sealed class SettingsPage : Control {
    readonly ScrollPanel scroll = new ScrollPanel();
    readonly List<Control> stack = new List<Control>();
    readonly Font sectionFont = UiFont.Semibold(10f);
    readonly Toggle startup, alerts, quiet, lowestOnly;
    readonly ContextMenuStrip languageMenu = new ContextMenuStrip();
    internal event EventHandler PreferencesChanged, LanguageChanged, TestNotice, Detect, CheckUpdates;

    internal SettingsPage() {
      Controls.Add(scroll);

      Section("General");
      startup = new Toggle(L.T("Start with Windows"));
      startup.Set(Settings.StartupEnabled);
      startup.CheckedChanged += (s, e) => SetStartup(startup.Checked);
      Row("Start with Windows", "Listed in Windows Startup apps.", startup);
      string current = L.Languages.Where(l => l[0] == L.Language).Select(l => l[1]).FirstOrDefault() ?? L.Language;
      var language = new FlatButton(current, Glyph.Chevron) { AccessibleName = L.T("Language") };
      language.Click += (s, e) => ShowLanguageMenu(language);
      Row("Language", null, language);
      var detect = new FlatButton(L.T("Detect"), Glyph.Refresh);
      detect.Click += (s, e) => Raise(Detect);
      Row("Detect devices", "Search USB receivers, Bluetooth and Razer Synapse now.", detect);

      Section("Alerts");
      alerts = new Toggle(L.T("Battery notifications"));
      alerts.Set(Settings.AlertsEnabled);
      alerts.CheckedChanged += (s, e) => { Settings.AlertsEnabled = alerts.Checked; Raise(PreferencesChanged); };
      Row("Battery notifications", "Alerts for each device, with its own limits.", alerts);
      quiet = new Toggle(L.T("Quiet during games"));
      quiet.Set(Settings.QuietInGames);
      quiet.CheckedChanged += (s, e) => { Settings.QuietInGames = quiet.Checked; Raise(PreferencesChanged); };
      Row("Quiet during games", "Hold low battery notices while a game, video or presentation fills the screen. Critical ones still show; the rest appear when you leave full screen.", quiet);
      var test = new FlatButton(L.T("Test"), Glyph.Bell);
      test.Click += (s, e) => Raise(TestNotice);
      Row("Test battery notification", null, test);

      Section("Tray");
      lowestOnly = new Toggle(L.T("Single tray icon"));
      lowestOnly.Set(Settings.TrayLowestOnly);
      lowestOnly.CheckedChanged += (s, e) => { Settings.TrayLowestOnly = lowestOnly.Checked; Raise(PreferencesChanged); };
      Row("Single tray icon", "One icon with the lowest battery level instead of one per device.", lowestOnly);
      string[] styles = { "ring", "number", "battery" };
      var style = new Segmented(L.T("Icon style"), new[] { L.T("Ring"), L.T("Number"), L.T("Battery") }, Math.Max(0, Array.IndexOf(styles, Settings.TrayIconStyle)));
      style.SelectedChanged += (s, e) => { Settings.TrayIconStyle = styles[style.Selected]; Raise(PreferencesChanged); };
      Row("Icon style", "How each tray icon shows the level.", style);
      var taskbar = new FlatButton(L.T("Open"), Glyph.Gear);
      taskbar.Click += (s, e) => OpenTaskbarSettings();
      Row("Tray icons", "Choose which icons stay next to the clock.", taskbar);

      Section("About");
      var github = new FlatButton("GitHub", Glyph.Info, ButtonStyle.Subtle);
      github.Click += (s, e) => { try { using (Process.Start(AppInfo.RepositoryUrl)) {} } catch (Exception) {} };
      Row(L.F("Version {0}", AppInfo.Version), "tutsgita · AGPL-3.0-only", github);
      var updates = new FlatButton(L.T("Check for updates"), Glyph.Refresh);
      updates.Click += (s, e) => Raise(CheckUpdates);
      Row("Updates", "Stable releases are verified with SHA-256 before installing.", updates);
    }

    void ShowLanguageMenu(Control anchor) {
      languageMenu.Items.Clear();
      languageMenu.Renderer = new MenuRenderer();
      languageMenu.BackColor = Theme.Surface;
      foreach (var language in L.Languages) {
        string code = language[0];
        var item = new ToolStripMenuItem(language[1]) { Checked = code == L.Language, ForeColor = Theme.Ink };
        item.Click += (s, e) => {
          if (code == L.Language) return;
          L.SetLanguage(code);
          Raise(PreferencesChanged);
          Raise(LanguageChanged);
        };
        languageMenu.Items.Add(item);
      }
      languageMenu.Show(anchor, new Point(0, anchor.Height));
    }

    void Raise(EventHandler handler) { if (handler != null) handler(this, EventArgs.Empty); }

    static void OpenTaskbarSettings() {
      try { using (Process.Start(new ProcessStartInfo("ms-settings:taskbar") { UseShellExecute = true })) {} }
      catch (Exception) { MessageBox.Show(L.T("Could not open Windows taskbar settings."), AppInfo.Name); }
    }

    void SetStartup(bool enable) {
      try { Settings.SetStartup(enable); }
      catch (Exception ex) {
        startup.Set(Settings.StartupEnabled);
        MessageBox.Show(FindForm(), ex.Message, L.T("Volti startup"), MessageBoxButtons.OK, MessageBoxIcon.Warning);
      }
    }

    void Section(string text) {
      var label = new Label { Text = L.T(text), Font = sectionFont, AutoEllipsis = true, Tag = "section", TextAlign = ContentAlignment.BottomLeft };
      Add(label, Dpi.S(38));
    }

    void Row(string title, string description, Control action) {
      Add(new SettingRow(L.T(title), description == null ? null : L.T(description), action), 0);
    }

    void Add(Control control, int height) {
      if (height > 0) control.Height = height;
      stack.Add(control);
      scroll.Content.Controls.Add(control);
    }

    protected override void OnResize(EventArgs e) { base.OnResize(e); Arrange(); }

    void Arrange() {
      scroll.SetBounds(Dpi.S(14), 0, ClientSize.Width - Dpi.S(14), ClientSize.Height);
      int width = Math.Max(Dpi.S(200), ClientSize.Width - Dpi.S(40)), y = Dpi.S(4);
      for (int i = 0; i < stack.Count; i++) {
        var control = stack[i];
        var row = control as SettingRow;
        // Buttons measure their text only once they have the page font.
        foreach (var button in control.Controls.OfType<FlatButton>()) if (Equals(control.Tag, "flow")) button.Width = button.PreferredWidth;
        if (row != null) {
          row.First = i == 0 || !(stack[i - 1] is SettingRow);
          row.Last = i == stack.Count - 1 || !(stack[i + 1] is SettingRow);
          control.Height = row.HeightFor(width);
        }
        control.SetBounds(Dpi.S(6), y, width, control.Height);
        y += control.Height + (row == null ? Dpi.S(4) : row.Last ? Dpi.S(12) : 0);
      }
      scroll.ContentHeight = y + Dpi.S(8);
    }

    internal void ApplyTheme() {
      BackColor = scroll.BackColor = scroll.Content.BackColor = Theme.Surface;
      foreach (var control in stack) {
        control.BackColor = control is SettingRow ? Theme.Card : Theme.Surface;
        control.ForeColor = Equals(control.Tag, "section") ? Theme.Muted : Theme.Ink;
      }
      Invalidate(true);
    }

    protected override void Dispose(bool disposing) { if (disposing) { sectionFont.Dispose(); languageMenu.Dispose(); } base.Dispose(disposing); }
  }
}
