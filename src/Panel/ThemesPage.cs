// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace Volti {
  // A theme preview: its four colours, the battery gradient and the name.
  sealed class ThemeTile : ThemedControl {
    internal readonly ThemeInfo Info;
    readonly Font nameFont = UiFont.Semibold(9.75f);
    internal ThemeTile(ThemeInfo info) {
      Info = info;
      AccessibleName = L.T(info.Label);
      AccessibleRole = AccessibleRole.RadioButton;
      Size = Dpi.S(128, 96);
    }
    internal bool Selected { get { return Theme.Current == Info; } }
    protected override void OnPaint(PaintEventArgs e) {
      var g = e.Graphics;
      g.SmoothingMode = SmoothingMode.AntiAlias;
      g.Clear(ParentBack);
      var card = new Rectangle(1, 1, Width - 3, Height - 3);
      float radius = Dpi.S(9f);
      g.FillRoundedRectangle(Info.Surface, card, radius);
      // A miniature party in this palette: three frames at different levels.
      var roster = new Rectangle(card.X + Dpi.S(10), card.Y + Dpi.S(10), card.Width - Dpi.S(20), Dpi.S(44));
      int frame = (roster.Height - Dpi.S(8)) / 3;
      int[] levels = { 86, 47, 14 };
      for (int i = 0; i < levels.Length; i++)
        RaidFrame.PaintMini(g, new Rectangle(roster.X, roster.Y + i * (frame + Dpi.S(4)), roster.Width, frame), levels[i], Info);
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

  sealed class ThemesPage : Control {
    readonly ScrollPanel scroll = new ScrollPanel();
    readonly List<ThemeTile> tiles = new List<ThemeTile>();
    internal event EventHandler ThemeChanged;

    internal ThemesPage() {
      Controls.Add(scroll);
      foreach (var info in Theme.All) {
        var tile = new ThemeTile(info);
        tile.Click += (s, e) => {
          if (Theme.Current == tile.Info) return;
          Settings.Theme = tile.Info.Name;
          Theme.Apply(tile.Info.Name);
          if (ThemeChanged != null) ThemeChanged(this, EventArgs.Empty);
        };
        tiles.Add(tile);
        scroll.Content.Controls.Add(tile);
      }
    }

    protected override void OnResize(EventArgs e) { base.OnResize(e); Arrange(); }

    void Arrange() {
      scroll.SetBounds(Dpi.S(14), 0, ClientSize.Width - Dpi.S(14), ClientSize.Height);
      int width = Math.Max(Dpi.S(140), ClientSize.Width - Dpi.S(40)), gap = Dpi.S(10);
      int columns = Math.Max(1, (width + gap) / (Dpi.S(120) + gap));
      int tileWidth = (width - gap * (columns - 1)) / columns;
      for (int i = 0; i < tiles.Count; i++) {
        tiles[i].SetBounds(Dpi.S(6) + (i % columns) * (tileWidth + gap), Dpi.S(8) + (i / columns) * (tiles[i].Height + gap), tileWidth, tiles[i].Height);
      }
      int rows = (tiles.Count + columns - 1) / columns;
      scroll.ContentHeight = Dpi.S(16) + rows * (Dpi.S(96) + gap);
    }

    internal void ApplyTheme() {
      BackColor = scroll.BackColor = scroll.Content.BackColor = Theme.Surface;
      Invalidate(true);
    }
  }
}
