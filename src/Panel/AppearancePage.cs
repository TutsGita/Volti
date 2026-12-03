// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace Volti {
  // A theme preview: the chosen layout drawn in this palette, and the name.
  sealed class ThemeTile : ThemedControl {
    internal readonly ThemeInfo Info;
    internal Func<ThemeInfo, bool> IsSelected = info => Theme.Current == info;
    internal string View = Layouts.Tiles;
    readonly Font nameFont = UiFont.Semibold(9.75f);
    internal ThemeTile(ThemeInfo info) {
      Info = info;
      AccessibleName = L.T(info.Label);
      AccessibleRole = AccessibleRole.RadioButton;
      Size = Dpi.S(128, 96);
    }
    internal bool Selected { get { return IsSelected(Info); } }
    protected override void OnPaint(PaintEventArgs e) {
      var g = e.Graphics;
      g.SmoothingMode = SmoothingMode.AntiAlias;
      g.Clear(ParentBack);
      var card = new Rectangle(1, 1, Width - 3, Height - 3);
      float radius = Dpi.S(9f);
      g.FillRoundedRectangle(Info.Surface, card, radius);
      DeviceLook.PaintThumbnail(g, new Rectangle(card.X + Dpi.S(2), card.Y + Dpi.S(2), card.Width - Dpi.S(4), Dpi.S(58)), View, Info);
      TextRenderer.DrawText(g, L.T(Info.Label), nameFont, new Rectangle(card.X + Dpi.S(12), card.Bottom - Dpi.S(36), card.Width - Dpi.S(34), Dpi.S(30)),
        Info.Ink, TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix);
      Color outline = Selected ? Theme.Accent : Hover ? Theme.Mix(ParentBack, Theme.Ink, 0.35f) : Theme.Mix(ParentBack, Theme.Ink, 0.12f);
      g.DrawRoundedRectangle(outline, card, radius, Selected || ShowFocus ? Dpi.S(2.5f) : 1f);
      if (Selected) {
        var badge = new Rectangle(card.Right - Dpi.S(26), card.Bottom - Dpi.S(28), Dpi.S(18), Dpi.S(18));
        using (var b = new SolidBrush(Theme.Accent)) g.FillEllipse(b, badge);
        using (var pen = new Pen(Theme.OnAccent, Dpi.S(2f)))
          g.DrawLines(pen, new[] { new PointF(badge.X + badge.Width * 0.28f, badge.Y + badge.Height * 0.52f),
            new PointF(badge.X + badge.Width * 0.44f, badge.Y + badge.Height * 0.68f), new PointF(badge.X + badge.Width * 0.74f, badge.Y + badge.Height * 0.34f) });
      }
    }
    protected override void Dispose(bool disposing) { if (disposing) nameFont.Dispose(); base.Dispose(disposing); }
  }

  // Appearance: how the Overview lays out devices, and the colour theme (fixed, or following Windows).
  sealed class AppearancePage : Control {
    readonly ScrollPanel scroll = new ScrollPanel();
    readonly List<ThemeTile> tiles = new List<ThemeTile>();
    readonly List<LayoutCard> layouts = new List<LayoutCard>();
    readonly Label layoutLabel, themeLabel, hint;
    readonly SettingRow autoRow;
    readonly Toggle auto;
    readonly Segmented filter;
    readonly Font sectionFont = UiFont.Semibold(10f);
    readonly Font hintFont = new Font("Segoe UI", 8.75f);
    internal event EventHandler ThemeChanged, LayoutChanged;

    internal AppearancePage() {
      Controls.Add(scroll);
      layoutLabel = Section("Layout");
      foreach (var layout in Layouts.All) {
        var card = new LayoutCard(layout) { Compact = true, Selected = layout == Settings.LayoutOrDefault };
        card.Click += (s, e) => ChooseLayout(card.View);
        layouts.Add(card);
        scroll.Content.Controls.Add(card);
      }
      themeLabel = Section("Theme");
      auto = new Toggle(L.T("Follow Windows mode"));
      auto.Set(Settings.ThemeAuto);
      auto.CheckedChanged += (s, e) => {
        Settings.ThemeAuto = auto.Checked;
        if (auto.Checked) {
          // The theme in use fills its half of the pair. If it does not match the Windows mode,
          // the other half takes over at once, as following Windows means.
          if (Theme.Current.IsLight) Settings.ThemeLight = Theme.Current.Name; else Settings.ThemeDark = Theme.Current.Name;
        } else Settings.Theme = Theme.Current.Name;
        ApplyChoice();
        filter.Selected = Theme.Current.IsLight ? 1 : 0;
      };
      autoRow = new SettingRow(L.T("Follow Windows mode"), L.T("Use one dark and one light theme, and switch when Windows does."), auto);
      scroll.Content.Controls.Add(autoRow);
      filter = new Segmented(L.T("Theme"), new[] { L.T("Dark"), L.T("Light") }, Theme.Current.IsLight ? 1 : 0);
      filter.SelectedChanged += (s, e) => Arrange();
      hint = new Label { Font = hintFont, AutoEllipsis = true, TextAlign = ContentAlignment.MiddleLeft };
      scroll.Content.Controls.Add(filter);
      scroll.Content.Controls.Add(hint);
      foreach (var info in Theme.All) {
        var tile = new ThemeTile(info) { IsSelected = IsChosen, View = Settings.LayoutOrDefault };
        tile.Click += (s, e) => ChooseTheme(tile.Info);
        tiles.Add(tile);
        scroll.Content.Controls.Add(tile);
      }
    }

    Label Section(string text) {
      var label = new Label { Text = L.T(text), Font = sectionFont, AutoEllipsis = true, TextAlign = ContentAlignment.BottomLeft };
      scroll.Content.Controls.Add(label);
      return label;
    }

    // With the automatic theme both halves of the pair are marked.
    bool IsChosen(ThemeInfo info) {
      if (!Settings.ThemeAuto) return Theme.Current == info;
      return info.Name == (info.IsLight ? Settings.ThemeLight : Settings.ThemeDark);
    }

    void ChooseLayout(string layout) {
      if (layout == Settings.LayoutOrDefault && Settings.Layout.Length > 0) return;
      Settings.Layout = layout;
      foreach (var card in layouts) { card.Selected = card.View == layout; card.Invalidate(); }
      foreach (var tile in tiles) { tile.View = layout; tile.Invalidate(); }
      if (LayoutChanged != null) LayoutChanged(this, EventArgs.Empty);
    }

    void ChooseTheme(ThemeInfo info) {
      if (Settings.ThemeAuto) {
        if (info.IsLight) Settings.ThemeLight = info.Name; else Settings.ThemeDark = info.Name;
      } else {
        if (Theme.Current == info) return;
        Settings.Theme = info.Name;
      }
      ApplyChoice();
    }

    void ApplyChoice() {
      string name = Theme.SavedName;
      if (Theme.Current.Name != name) Theme.Apply(name);
      foreach (var tile in tiles) tile.Invalidate();
      UpdateHint();
      if (ThemeChanged != null) ThemeChanged(this, EventArgs.Empty);
    }

    // Called when Windows switches between light and dark.
    internal void SyncWithWindows() {
      if (!Settings.ThemeAuto) return;
      filter.Selected = Theme.Current.IsLight ? 1 : 0;
      foreach (var tile in tiles) tile.Invalidate();
    }

    void UpdateHint() {
      if (!Settings.ThemeAuto) { hint.Text = ""; return; }
      var dark = Theme.Find(Settings.ThemeDark) ?? Theme.Find(Theme.DefaultName);
      var light = Theme.Find(Settings.ThemeLight) ?? Theme.Find("White");
      hint.Text = L.F("Dark: {0}  ·  Light: {1}", L.T(dark.Label), L.T(light.Label));
    }

    protected override void OnResize(EventArgs e) { base.OnResize(e); Arrange(); }

    void Arrange() {
      scroll.SetBounds(Dpi.S(14), 0, ClientSize.Width - Dpi.S(14), ClientSize.Height);
      int x0 = Dpi.S(6), width = Math.Max(Dpi.S(200), ClientSize.Width - Dpi.S(40)), gap = Dpi.S(10), y = Dpi.S(4);
      layoutLabel.SetBounds(x0, y, width, Dpi.S(30));
      y += Dpi.S(34);
      int cardWidth = (width - gap * 2) / 3, cardHeight = layouts[0].HeightFor(cardWidth);
      for (int i = 0; i < layouts.Count; i++) layouts[i].SetBounds(x0 + i * (cardWidth + gap), y, cardWidth, cardHeight);
      y += cardHeight + Dpi.S(14);
      themeLabel.SetBounds(x0, y, width, Dpi.S(30));
      y += Dpi.S(34);
      autoRow.SetBounds(x0, y, width, autoRow.HeightFor(width));
      y = autoRow.Bottom + Dpi.S(12);
      filter.Width = filter.PreferredWidth;
      filter.Location = new Point(x0, y);
      UpdateHint();
      hint.SetBounds(filter.Right + Dpi.S(12), y, Math.Max(0, x0 + width - filter.Right - Dpi.S(12)), filter.Height);
      y = filter.Bottom + Dpi.S(10);
      bool light = filter.Selected == 1;
      int columns = Math.Max(1, (width + gap) / (Dpi.S(120) + gap));
      int tileWidth = (width - gap * (columns - 1)) / columns, n = 0;
      foreach (var tile in tiles) {
        tile.Visible = tile.Info.IsLight == light;
        if (!tile.Visible) continue;
        tile.SetBounds(x0 + (n % columns) * (tileWidth + gap), y + (n / columns) * (tile.Height + gap), tileWidth, tile.Height);
        n++;
      }
      int rows = (n + columns - 1) / columns;
      scroll.ContentHeight = y + rows * (Dpi.S(96) + gap) + Dpi.S(8);
    }

    internal void ApplyTheme() {
      BackColor = scroll.BackColor = scroll.Content.BackColor = Theme.Surface;
      foreach (var label in new[] { layoutLabel, themeLabel, hint }) { label.BackColor = Theme.Surface; label.ForeColor = Theme.Muted; }
      autoRow.BackColor = Theme.Card;
      Invalidate(true);
    }

    protected override void Dispose(bool disposing) { if (disposing) { sectionFont.Dispose(); hintFont.Dispose(); } base.Dispose(disposing); }
  }

  // First run: choose how the Overview looks. Covers the pages until a layout is picked.
  sealed class LayoutChooser : Control {
    readonly List<LayoutCard> cards = new List<LayoutCard>();
    readonly Label heading, text;
    readonly FlatButton start;
    readonly Font headingFont = UiFont.Semibold(15f);
    string choice = Layouts.Tiles;
    internal event EventHandler Chosen;

    internal LayoutChooser() {
      SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
      heading = new Label { Text = L.T("How should Volti show your devices?"), Font = headingFont, AutoEllipsis = true };
      text = new Label { Text = L.T("Pick a layout. You can change it any time in Appearance.") };
      Controls.AddRange(new Control[] { heading, text });
      foreach (var layout in Layouts.All) {
        var card = new LayoutCard(layout) { Selected = layout == choice };
        card.Click += (s, e) => { choice = card.View; foreach (var c in cards) { c.Selected = c.View == choice; c.Invalidate(); } };
        card.DoubleClick += (s, e) => Finish();
        cards.Add(card);
        Controls.Add(card);
      }
      start = new FlatButton(L.T("Start"), Glyph.None, ButtonStyle.Primary);
      start.Click += (s, e) => Finish();
      Controls.Add(start);
    }

    internal string Choice { get { return choice; } }

    void Finish() {
      Settings.Layout = choice;
      if (Chosen != null) Chosen(this, EventArgs.Empty);
    }

    protected override void OnResize(EventArgs e) {
      base.OnResize(e);
      int pad = Dpi.S(20), width = Math.Max(Dpi.S(200), ClientSize.Width - pad * 2), y = Dpi.S(18);
      heading.SetBounds(pad, y, width, Dpi.S(32));
      y += Dpi.S(34);
      text.SetBounds(pad + 1, y, width, Dpi.S(40));
      text.Height = TextRenderer.MeasureText(text.Text, text.Font, new Size(width, int.MaxValue), TextFormatFlags.WordBreak).Height + Dpi.S(4);
      y = text.Bottom + Dpi.S(12);
      foreach (var card in cards) { card.SetBounds(pad, y, width, card.HeightFor(width)); y = card.Bottom + Dpi.S(8); }
      start.Width = Math.Max(Dpi.S(120), start.PreferredWidth);
      start.Location = new Point(pad + width - start.Width, Math.Max(y + Dpi.S(8), ClientSize.Height - Dpi.S(20) - start.Height));
    }

    protected override void OnVisibleChanged(EventArgs e) {
      base.OnVisibleChanged(e);
      if (Visible && cards.Count > 0 && IsHandleCreated) BeginInvoke((Action)(() => { var c = cards.Find(x => x.Selected); if (c != null) c.Focus(); }));
    }

    internal void ApplyTheme() {
      BackColor = Theme.Surface;
      heading.BackColor = text.BackColor = Theme.Surface;
      heading.ForeColor = Theme.Ink;
      text.ForeColor = Theme.Muted;
      Invalidate(true);
    }

    protected override void OnPaint(PaintEventArgs e) { e.Graphics.Clear(Theme.Surface); }
    protected override void Dispose(bool disposing) { if (disposing) headingFont.Dispose(); base.Dispose(disposing); }
  }
}
