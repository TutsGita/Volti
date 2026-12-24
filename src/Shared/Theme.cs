// SPDX-License-Identifier: AGPL-3.0-only
using System;
using System.Drawing;

namespace Volti {
  sealed class ThemeInfo {
    internal readonly string Name, Label;
    internal readonly Color Surface, Card, Accent, Ink, Low, Medium, High;
    internal ThemeInfo(string name, string label, string surface, string card, string accent, string ink,
                       string low, string medium, string high) {
      Name = name; Label = label;
      Surface = Hex(surface); Card = Hex(card); Accent = Hex(accent); Ink = Hex(ink);
      Low = Hex(low); Medium = Hex(medium); High = Hex(high);
    }
    static Color Hex(string value) { return ColorTranslator.FromHtml(value); }
    internal bool IsLight { get { return Surface.GetBrightness() > 0.6f; } }

    // Red at 0 %, yellow at 50 % and green at 100 %, in this palette's colours.
    internal Color Battery(int percent) {
      int p = Math.Max(0, Math.Min(100, percent));
      return p < 50 ? Theme.Mix(Low, Medium, p / 50f) : Theme.Mix(Medium, High, (p - 50) / 50f);
    }
  }

  // The active palette. Both processes read it; the panel also changes it.
  static class Theme {
    internal const string DefaultName = "Dracula";

    internal static readonly ThemeInfo[] All = {
      new ThemeInfo("Dracula", "Dracula", "#282A36", "#44475A", "#BD93F9", "#F8F8F2", "#FF737D", "#F1FA8C", "#50FA7B"),
      new ThemeInfo("Black", "Black", "#202020", "#323232", "#0078D4", "#FFFFFF", "#FF757C", "#FFC45A", "#68DC96"),
      new ThemeInfo("White", "White", "#F3F3F3", "#FFFFFF", "#0078D4", "#202020", "#AC2536", "#825600", "#217543"),
      new ThemeInfo("Gruvbox", "Gruvbox", "#282828", "#3C3836", "#D79921", "#EBDBB2", "#FB8072", "#FABD2F", "#B8BB26"),
      new ThemeInfo("Nord", "Nord", "#2E3440", "#3B4252", "#88C0D0", "#ECEFF4", "#EF909A", "#EBCB8B", "#A3BE8C"),
      new ThemeInfo("Frutiger Aero", "Frutiger Aero", "#C8EEFB", "#ECFCFF", "#007EA7", "#11384E", "#A83836", "#825600", "#207A3A"),
      new ThemeInfo("Blackout", "Blackout", "#000000", "#101010", "#D2D2D2", "#F1F1F1", "#FF7883", "#F5C478", "#9DD8B4"),
      new ThemeInfo("Rosé Pine", "Rosé Pine", "#191724", "#26233A", "#EBBCBA", "#E0DEF4", "#EB6F92", "#F6C177", "#9CCFD8"),
      new ThemeInfo("Catppuccin Macchiato", "Macchiato", "#24273A", "#363A4F", "#F5BDE6", "#CAD3F5", "#ED8796", "#EED49F", "#A6DA95"),
      new ThemeInfo("Catppuccin Latte", "Latte", "#EFF1F5", "#E6E9EF", "#8839EF", "#4C4F69", "#A6194A", "#865213", "#277143"),
      new ThemeInfo("SynthWave 84", "SynthWave 84", "#241B2F", "#38274B", "#FF7EDB", "#F4EDF9", "#FF6486", "#FFCC83", "#7AF0D8"),
      new ThemeInfo("Tokyo Night", "Tokyo Night", "#1A1B26", "#24283B", "#BB9AF7", "#C0CAF5", "#F7768E", "#E0AF68", "#9ECE6A"),
      // Code editors.
      new ThemeInfo("One Dark", "One Dark", "#282C34", "#3A3F4B", "#61AFEF", "#DCDFE4", "#E06C75", "#E5C07B", "#98C379"),
      new ThemeInfo("Monokai", "Monokai", "#2D2A2E", "#403E41", "#AB9DF2", "#FCFCFA", "#FF6188", "#FFD866", "#A9DC76"),
      new ThemeInfo("Solarized Dark", "Solarized Dark", "#002B36", "#073642", "#268BD2", "#EEE8D5", "#F0625E", "#D3A520", "#9DB82A"),
      new ThemeInfo("Solarized Light", "Solarized Light", "#EEE8D5", "#FDF6E3", "#268BD2", "#073642", "#B4231F", "#7A5A00", "#4D6B00"),
      new ThemeInfo("GitHub Dark", "GitHub Dark", "#0D1117", "#161B22", "#58A6FF", "#E6EDF3", "#FF7B72", "#E3B341", "#3FB950"),
      new ThemeInfo("GitHub Light", "GitHub Light", "#F6F8FA", "#FFFFFF", "#0969DA", "#1F2328", "#CF222E", "#9A6700", "#1A7F37"),
      // Nature.
      new ThemeInfo("Everforest", "Everforest", "#2D353B", "#3D484D", "#83C092", "#D3C6AA", "#E67E80", "#DBBC7F", "#A7C080"),
      new ThemeInfo("Kanagawa", "Kanagawa", "#1F1F28", "#2A2A37", "#7E9CD8", "#DCD7BA", "#E46876", "#E6C384", "#98BB6C"),
      new ThemeInfo("Ayu Mirage", "Ayu Mirage", "#1F2430", "#2D3343", "#73D0FF", "#CCCAC2", "#F28779", "#FFD173", "#D5FF80"),
      new ThemeInfo("Rosé Pine Dawn", "Rosé Pine Dawn", "#FAF4ED", "#FFFAF3", "#907AA9", "#575279", "#B4637A", "#A06B12", "#286983"),
      // Neon.
      new ThemeInfo("Cyberpunk", "Cyberpunk", "#0D0D17", "#1A1A2E", "#00F0FF", "#F2F2F2", "#FF2A6D", "#FCEE0A", "#39FF88"),
      new ThemeInfo("Terminal Green", "Terminal Green", "#050A05", "#0E1A0F", "#33FF66", "#B6FFB8", "#FF5F56", "#E6E65C", "#33FF66"),
      new ThemeInfo("Outrun", "Outrun", "#1A0B2E", "#2B1A4A", "#FF8C42", "#F5E9FF", "#FF3F81", "#FFC857", "#4DEEEA")
    };

    internal static ThemeInfo Current = All[0];
    internal static Color Surface, Card, Accent, Ink;

    internal static ThemeInfo Find(string name) {
      foreach (var theme in All) if (theme.Name == name) return theme;
      return null;
    }

    // The saved theme, or with automatic mode the dark or light choice that matches Windows.
    internal static string SavedName {
      get { return Settings.ThemeAuto ? (Settings.WindowsLight ? Settings.ThemeLight : Settings.ThemeDark) : Settings.Theme; }
    }

    internal static void Load() { Apply(SavedName); }

    internal static void Apply(string name) {
      Current = Find(name) ?? Find(DefaultName);
      Surface = Current.Surface; Card = Current.Card; Accent = Current.Accent; Ink = Current.Ink;
      Color windows;
      if ((Current.Name == "Black" || Current.Name == "White") && Settings.TryWindowsAccent(out windows)) Accent = windows;
    }

    // Derived tones used by the panel.
    internal static Color Muted { get { return Mix(Surface, Ink, 0.62f); } }
    internal static Color Line { get { return Mix(Card, Ink, 0.14f); } }
    internal static Color Raised { get { return Mix(Card, Ink, 0.05f); } }
    internal static Color Hover { get { return Mix(Card, Accent, 0.16f); } }
    internal static Color Pressed { get { return Mix(Card, Accent, 0.28f); } }
    internal static Color OnAccent { get { return Accent.GetBrightness() > 0.55f ? Color.FromArgb(24, 24, 28) : Color.White; } }

    // Red at 0 %, yellow at 50 % and green at 100 %, in the current theme's colours.
    internal static Color Battery(int percent) { return Current.Battery(percent); }

    // WCAG contrast ratio, from 1 (same) to 21 (black on white).
    internal static double Contrast(Color a, Color b) {
      double x = Luminance(a), y = Luminance(b);
      return (Math.Max(x, y) + 0.05) / (Math.Min(x, y) + 0.05);
    }

    static double Luminance(Color c) { return 0.2126 * Linear(c.R) + 0.7152 * Linear(c.G) + 0.0722 * Linear(c.B); }

    static double Linear(byte channel) {
      double v = channel / 255.0;
      return v <= 0.04045 ? v / 12.92 : Math.Pow((v + 0.055) / 1.055, 2.4);
    }

    // The colour itself, or the nearest shade of it that reaches 3:1 on the ground.
    internal static Color Legible(Color color, Color ground) {
      Color end = Luminance(ground) > 0.18 ? Color.Black : Color.White;
      Color result = color;
      for (int step = 1; step <= 20 && Contrast(result, ground) < 3; step++) result = Mix(color, end, step / 20f);
      return result;
    }

    internal static Color Mix(Color a, Color b, float t) {
      return Color.FromArgb((int)(a.R + (b.R - a.R) * t), (int)(a.G + (b.G - a.G) * t), (int)(a.B + (b.B - a.B) * t));
    }
  }
}
