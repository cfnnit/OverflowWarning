using System.Drawing.Drawing2D;
using System.Runtime.InteropServices;

namespace Mugimido;

/// <summary>Colors, fonts and native helpers for the dark launcher look. Drawn in code only (no assets).</summary>
internal static class Theme
{
    // ---------------------------------------------------------------- palette
    public static readonly Color Bg = Hex(0x0E0E12);
    public static readonly Color Surface = Hex(0x17171C);
    public static readonly Color SurfaceHi = Hex(0x1F1F26);   // inputs, secondary buttons
    public static readonly Color Sunken = Hex(0x0A0A0D);      // log box
    public static readonly Color Line = Hex(0x2A2A33);
    public static readonly Color LineHi = Hex(0x44444F);
    public static readonly Color Accent = Hex(0xC8102E);
    public static readonly Color AccentHover = Hex(0xE0213F);
    public static readonly Color AccentPressed = Hex(0x9E0C24);
    public static readonly Color AccentDisabled = Hex(0x3A1A20);
    /// <summary>Accent for small text on the dark background (#C8102E is only ~3.3:1 there; this is ~4.8:1).</summary>
    public static readonly Color AccentText = Hex(0xEA3A55);
    public static readonly Color Text = Hex(0xEDEDED);
    public static readonly Color TextDim = Hex(0x9A9AA5);
    public static readonly Color TextDisabled = Hex(0x5C5C66);
    public static readonly Color Warning = Hex(0xE0A43A);

    private static Color Hex(int rgb) => Color.FromArgb(255, (rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF);

    // ---------------------------------------------------------------- scale + fonts
    /// <summary>UI scale (1.0 = 96 DPI). Set from the main window's DPI; the screenshot harness sets it directly.</summary>
    public static float S { get; set; } = 1f;

    public static int Px(float logical) => (int)Math.Round(logical * S);
    public static Padding Pad(int l, int t, int r, int b) => new(Px(l), Px(t), Px(r), Px(b));
    public static Padding Pad(int all) => new(Px(all));

    public const string Korean = "Malgun Gothic";
    public const string Latin = "Segoe UI";
    public const string LatinSemibold = "Segoe UI Semibold";

    private static readonly Dictionary<(string, float, FontStyle), Font> Fonts = new();

    /// <summary>A font sized in logical pixels (scaled by <see cref="S"/>); cached.</summary>
    public static Font F(float logicalPx, FontStyle style = FontStyle.Regular, string family = Korean) =>
        Exact(family, logicalPx * S, style);

    public static Font Exact(string family, float px, FontStyle style)
    {
        px = (float)Math.Round(px, 2);
        lock (Fonts)
        {
            if (!Fonts.TryGetValue((family, px, style), out var f))
            {
                f = new Font(family, px, style, GraphicsUnit.Pixel);
                Fonts[(family, px, style)] = f;
            }
            return f;
        }
    }

    public static Font Body => F(13);
    public static Font Small => F(12);
    public static Font Label(float px = 10) => F(px, FontStyle.Regular, LatinSemibold);

    /// <summary>Same family/style, size multiplied (used when the DPI changes).</summary>
    public static Font Rescaled(Font f, float ratio) =>
        Exact(f.FontFamily.Name, f.Unit == GraphicsUnit.Pixel ? f.Size * ratio : f.SizeInPoints * 96f / 72f * S, f.Style);

    // ---------------------------------------------------------------- drawing helpers
    /// <summary>Draws text with extra spacing between letters (for the small uppercase English labels).</summary>
    public static int DrawSpaced(Graphics g, string text, Font font, Color color, int x, int y, float spacingLogical)
    {
        var sp = spacingLogical * S;
        float cx = x;
        const TextFormatFlags flags = TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine;
        foreach (var ch in text)
        {
            var s = ch.ToString();
            TextRenderer.DrawText(g, s, font, new Point((int)Math.Round(cx), y), color, flags);
            var w = ch == ' ' ? font.Size * 0.3f : TextRenderer.MeasureText(g, s, font, Size.Empty, flags).Width;
            cx += w + sp;
        }
        return (int)Math.Round(cx - sp) - x;
    }

    public static int MeasureSpaced(Graphics g, string text, Font font, float spacingLogical)
    {
        var sp = spacingLogical * S;
        const TextFormatFlags flags = TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine;
        float w = 0;
        foreach (var ch in text)
            w += (ch == ' ' ? font.Size * 0.3f : TextRenderer.MeasureText(g, ch.ToString(), font, Size.Empty, flags).Width) + sp;
        return (int)Math.Round(Math.Max(0, w - sp));
    }

    public static void HLine(Graphics g, Color c, int x1, int x2, int y, int thickness = 1)
    {
        using var b = new SolidBrush(c);
        g.FillRectangle(b, x1, y, x2 - x1, thickness);
    }

    public static void Border(Graphics g, Rectangle r, Color c)
    {
        using var p = new Pen(c);
        g.DrawRectangle(p, r.X, r.Y, r.Width - 1, r.Height - 1);
    }

    /// <summary>Rectangle with the top-right corner cut off (the launcher's button / panel shape).</summary>
    public static GraphicsPath Chamfer(Rectangle r, int cut)
    {
        var p = new GraphicsPath();
        p.AddPolygon(new[]
        {
            new Point(r.Left, r.Top), new Point(r.Right - cut, r.Top), new Point(r.Right, r.Top + cut),
            new Point(r.Right, r.Bottom), new Point(r.Left, r.Bottom),
        });
        return p;
    }

    // ---------------------------------------------------------------- native
    [DllImport("dwmapi.dll")]
    private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int value, int size);

    [DllImport("uxtheme.dll", CharSet = CharSet.Unicode)]
    private static extern int SetWindowTheme(IntPtr hwnd, string? appName, string? idList);

    /// <summary>Dark title bar (Windows 10 1809+ / 11); caption + border colors on Windows 11. Failures are ignored.</summary>
    public static void DarkTitleBar(IntPtr hwnd)
    {
        try
        {
            var on = 1;
            if (DwmSetWindowAttribute(hwnd, 20, ref on, 4) != 0) // DWMWA_USE_IMMERSIVE_DARK_MODE
                DwmSetWindowAttribute(hwnd, 19, ref on, 4);    // pre-20H1 value
            var caption = ColorRef(Bg);
            DwmSetWindowAttribute(hwnd, 35, ref caption, 4);    // DWMWA_CAPTION_COLOR (Windows 11)
            var border = ColorRef(Line);
            DwmSetWindowAttribute(hwnd, 34, ref border, 4);     // DWMWA_BORDER_COLOR (Windows 11)
        }
        catch
        {
            // older Windows: keep the default title bar
        }
    }

    private static int ColorRef(Color c) => c.R | (c.G << 8) | (c.B << 16);

    /// <summary>Dark scroll bars for text boxes / scrolling panels.</summary>
    public static void DarkScrollBars(Control c)
    {
        void Apply() { try { SetWindowTheme(c.Handle, "DarkMode_Explorer", null); } catch { /* ignore */ } }
        if (c.IsHandleCreated) Apply();
        c.HandleCreated += (_, _) => Apply();
    }

    /// <summary>Sets fonts/colors on plain controls of a tree (labels, panels); custom widgets draw themselves.</summary>
    public static void Style(Control root)
    {
        foreach (Control c in root.Controls)
        {
            switch (c)
            {
                case Label l when l.ForeColor == SystemColors.ControlText:
                    l.ForeColor = TextDim;
                    break;
            }
            if (c is FlowLayoutPanel or TableLayoutPanel or Panel && c.BackColor == SystemColors.Control)
                c.BackColor = Color.Transparent;
            Style(c);
        }
    }

    /// <summary>After a DPI change: scale bounds/margins and re-create fonts at the new size.</summary>
    public static void Rescale(Control root, float ratio)
    {
        root.Font = Rescaled(root.Font, ratio);
        foreach (Control c in root.Controls) RescaleFonts(c, ratio);
    }

    private static void RescaleFonts(Control c, float ratio)
    {
        c.Font = Rescaled(c.Font, ratio);
        if (c is Label l && l.MaximumSize.Width > 0)
            l.MaximumSize = new Size((int)(l.MaximumSize.Width * ratio), 0);
        foreach (Control k in c.Controls) RescaleFonts(k, ratio);
    }
}
