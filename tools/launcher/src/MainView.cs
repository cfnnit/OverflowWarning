using System.Drawing.Drawing2D;
using System.Drawing.Imaging;

namespace Mugimido;

internal enum WsaView { Checking, Off, Running }

/// <summary>
/// The first screen: title, status pill, the big start button, progress text and the two small links.
/// Everything is drawn in code (no game assets); an optional user-chosen picture can sit behind it.
/// Layout is in logical pixels for a 520x640 client area, scaled by <see cref="Theme.S"/>.
/// </summary>
internal sealed class MainView : Control
{
    public const int LogicalWidth = 520, LogicalHeight = 640;

    public readonly FlatButton Start = new("게임 시작", ButtonKind.Primary) { SubText = "GAME START", Chamfer = 1 };
    public readonly FlatButton Stop = new("WSA 끄기", ButtonKind.Text);
    public readonly FlatButton Advanced = new("고급 설정", ButtonKind.Text) { Glyph = "⚙" };
    public readonly FlatButton RefreshButton = new("", ButtonKind.Text) { Glyph = "↻" };

    private Image? _picture;
    private Bitmap? _bgCache;
    private readonly System.Windows.Forms.Timer _anim = new() { Interval = 33 };
    private float _phase;

    private WsaView _wsa = WsaView.Checking;
    private bool? _gfxOk;
    private string _gfxText = "", _progress = "준비", _version = "";
    private bool _busy;

    public MainView()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer |
                 ControlStyles.ResizeRedraw, true);
        BackColor = Theme.Bg;
        ForeColor = Theme.Text;
        Controls.AddRange(new Control[] { Start, Stop, Advanced, RefreshButton });
        RefreshButton.Text = "";
        RefreshButton.AccessibleName = "상태 새로 고침";
        _anim.Tick += (_, _) => { _phase = (_phase + 0.012f) % 1f; Invalidate(BusyBarRect()); };
        ApplyScale();
    }

    // ---------------------------------------------------------------- state from MainForm

    public WsaView Wsa { get => _wsa; set { _wsa = value; Invalidate(); } }
    public string Version { get => _version; set { _version = value; Invalidate(); } }
    public string Progress { get => _progress; set { _progress = value; Invalidate(); } }

    public void SetGraphics(bool? ok, string text) { _gfxOk = ok; _gfxText = text; Invalidate(); }

    public bool Busy
    {
        get => _busy;
        set
        {
            _busy = value;
            if (value && IsHandleCreated) _anim.Start(); else _anim.Stop();
            Invalidate();
        }
    }

    /// <summary>The optional picture shown behind everything (darkened). Null = code-drawn background only.</summary>
    public Image? Picture
    {
        get => _picture;
        set { _picture = value; DropCache(); Invalidate(true); }
    }

    /// <summary>Re-applies fonts/sizes after <see cref="Theme.S"/> changed.</summary>
    public void ApplyScale()
    {
        Start.Font = Theme.F(18, FontStyle.Bold);
        Stop.Font = Advanced.Font = Theme.F(12.5f);
        RefreshButton.Font = Theme.F(14);
        DropCache();
        PerformLayout();
        Invalidate(true);
    }

    private void DropCache() { _bgCache?.Dispose(); _bgCache = null; }

    protected override void Dispose(bool disposing)
    {
        if (disposing) { _anim.Dispose(); DropCache(); }
        base.Dispose(disposing);
    }

    // ---------------------------------------------------------------- layout

    private static int P(float v) => Theme.Px(v);
    private int W => Width;
    private Rectangle PillRect() => new((W - P(320)) / 2, P(366), P(320), P(38));
    private Rectangle BusyBarRect() => new(Start.Left, Start.Bottom + P(8), Start.Width, P(2));

    protected override void OnLayout(LayoutEventArgs e)
    {
        base.OnLayout(e);
        Start.SetBounds((W - P(300)) / 2, P(458), P(300), P(64));
        Start.Chamfer = P(14);
        var pill = PillRect();
        RefreshButton.SetBounds(pill.Right - P(36), pill.Top + P(5), P(28), pill.Height - P(10));
        var linkH = P(30);
        var y = P(596);
        var adv = Advanced.GetPreferredSize(Size.Empty);
        Advanced.SetBounds(P(24), y, adv.Width, linkH);
        var stop = Stop.GetPreferredSize(Size.Empty);
        Stop.SetBounds(W - P(24) - stop.Width, y, stop.Width, linkH);
    }

    protected override void OnSizeChanged(EventArgs e) { DropCache(); base.OnSizeChanged(e); }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        if (_busy) _anim.Start();
    }

    // ---------------------------------------------------------------- painting

    protected override void OnPaintBackground(PaintEventArgs e)
    {
        if (Width <= 0 || Height <= 0) return;
        _bgCache ??= BuildBackground(Width, Height);
        e.Graphics.DrawImageUnscaled(_bgCache, 0, 0);
    }

    private Bitmap BuildBackground(int w, int h)
    {
        var bmp = new Bitmap(w, h, PixelFormat.Format32bppPArgb);
        using var g = Graphics.FromImage(bmp);
        g.Clear(Theme.Bg);
        g.SmoothingMode = SmoothingMode.AntiAlias;

        if (_picture != null)
        {
            // scale to fill (cover), centered, then 72% black on top
            var scale = Math.Max((float)w / _picture.Width, (float)h / _picture.Height);
            var dw = _picture.Width * scale;
            var dh = _picture.Height * scale;
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.DrawImage(_picture, (w - dw) / 2f, (h - dh) / 2f, dw, dh);
            using var shade = new SolidBrush(Color.FromArgb(184, 0, 0, 0));
            g.FillRectangle(shade, 0, 0, w, h);
        }

        // soft cool spotlight in the middle (the title screen's mood), stronger without a picture
        using (var path = new GraphicsPath())
        {
            var r = new RectangleF(-w * 0.25f, h * 0.05f, w * 1.5f, h * 0.85f);
            path.AddEllipse(r);
            using var pg = new PathGradientBrush(path)
            {
                CenterPoint = new PointF(w * 0.5f, h * 0.48f),
                CenterColor = Color.FromArgb(_picture == null ? 150 : 70, 0x2A, 0x28, 0x3A),
                SurroundColors = new[] { Color.FromArgb(0, 0x0E, 0x0E, 0x12) },
            };
            g.FillRectangle(pg, r);
        }

        // dust specks (fixed seed: the same picture every time)
        var rnd = new Random(7);
        for (var i = 0; i < 46; i++)
        {
            var x = (float)rnd.NextDouble() * w;
            var y = (float)rnd.NextDouble() * h;
            var s = (0.8f + (float)rnd.NextDouble() * 1.4f) * Theme.S;
            using var b = new SolidBrush(Color.FromArgb(18 + rnd.Next(50), 0xE6, 0xE6, 0xF0));
            g.FillEllipse(b, x, y, s, s);
        }

        // faint ghost wordmark filling the middle
        var ghost = Theme.Exact("Segoe UI Light", 72 * Theme.S, FontStyle.Regular);
        var gw = Theme.MeasureSpaced(g, "NOWHERE", ghost, 10f);
        Theme.DrawSpaced(g, "NOWHERE", ghost, Color.FromArgb(_picture == null ? 0x1C : 0x22, 0x1C, 0x22), (w - gw) / 2, P(196), 10f);
        var cap = Theme.Label(8.5f);
        const string capText = "WSA-NEXT  ·  ANGLE FORK  ·  WINDOWS";
        var cw = Theme.MeasureSpaced(g, capText, cap, 2.2f);
        Theme.DrawSpaced(g, capText, cap, Color.FromArgb(0x4A, 0x4A, 0x55), (w - cw) / 2, P(300), 2.2f);
        // thin red threads
        void Thread(int alpha, float width, params PointF[] pts)
        {
            using var p = new Pen(Color.FromArgb(alpha, Theme.AccentHover), width * Theme.S);
            g.DrawBezier(p, pts[0], pts[1], pts[2], pts[3]);
        }
        Thread(150, 1.3f, new(-10, h * 0.25f), new(w * 0.30f, h * 0.02f), new(w * 0.58f, h * 0.44f), new(w + 10, h * 0.27f));
        Thread(85, 1f, new(w * 0.62f, -10), new(w * 0.70f, h * 0.22f), new(w * 1.05f, h * 0.30f), new(w * 0.88f, h * 0.52f));
        Thread(55, 1f, new(-10, h * 0.86f), new(w * 0.30f, h * 0.74f), new(w * 0.62f, h * 1.02f), new(w + 10, h * 0.84f));

        // title slash: one sharp crimson stroke behind the end of the title
        var title = Theme.F(40, FontStyle.Bold);
        var tw = TextRenderer.MeasureText(g, "무기미도", title, Size.Empty, TextFormatFlags.NoPadding).Width;
        var tx = P(34) + tw;
        using (var slash = new Pen(Color.FromArgb(220, Theme.Accent), 2.6f * Theme.S) { StartCap = LineCap.Triangle, EndCap = LineCap.Triangle })
            g.DrawLine(slash, tx - P(26), P(86), tx + P(22), P(18));
        using (var slash2 = new Pen(Color.FromArgb(120, Theme.Accent), 1f * Theme.S))
            g.DrawLine(slash2, tx - P(10), P(84), tx + P(30), P(30));

        // bottom rule
        Theme.HLine(g, Color.FromArgb(150, Theme.Line), P(24), w - P(24), P(586));
        Theme.HLine(g, Theme.Accent, P(24), P(24) + P(28), P(586), Math.Max(1, P(2)));
        return bmp;
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        const TextFormatFlags np = TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine;

        // header
        var title = Theme.F(40, FontStyle.Bold);
        TextRenderer.DrawText(g, "무기미도", title, new Point(P(32), P(26)), Theme.Text, np);
        var th = TextRenderer.MeasureText(g, "무기미도", title, Size.Empty, np).Height;
        Theme.DrawSpaced(g, "PATH TO NOWHERE  ·  PC", Theme.Label(10.5f), Theme.AccentText, P(35), P(26) + th + P(4), 3f);

        var tiny = Theme.Label(8.5f);
        var lw = Theme.MeasureSpaced(g, "LAUNCHER " + AppVersion, tiny, 1.6f);
        Theme.DrawSpaced(g, "LAUNCHER " + AppVersion, tiny, Theme.TextDim, W - P(24) - lw, P(30), 1.6f);
        if (_version.Length > 0)
        {
            var v = "WSA-Next " + _version.Split(" / ")[0];
            var small = Theme.F(11);
            var vw = TextRenderer.MeasureText(g, v, small, Size.Empty, np).Width;
            TextRenderer.DrawText(g, v, small, new Point(W - P(24) - vw, P(48)), Theme.TextDim, np);
        }

        g.SmoothingMode = SmoothingMode.AntiAlias;

        // status pill
        var pill = PillRect();
        using (var path = Rounded(pill, pill.Height / 2))
        {
            using var fill = new SolidBrush(Color.FromArgb(150, 0x08, 0x08, 0x0B));
            g.FillPath(fill, path);
            using var pen = new Pen(Color.FromArgb(46, 255, 255, 255));
            g.DrawPath(pen, path);
        }
        var dot = P(9);
        var dotRect = new Rectangle(pill.Left + P(18), pill.Top + (pill.Height - dot) / 2, dot, dot);
        var dotColor = _wsa switch { WsaView.Running => Color.FromArgb(0x4C, 0xC3, 0x8A), WsaView.Off => Theme.TextDim, _ => Theme.TextDisabled };
        if (_wsa == WsaView.Running)
        {
            using var glow = new SolidBrush(Color.FromArgb(60, dotColor));
            g.FillEllipse(glow, Rectangle.Inflate(dotRect, P(3), P(3)));
        }
        using (var db = new SolidBrush(dotColor)) g.FillEllipse(db, dotRect);
        var wsaText = _wsa switch { WsaView.Running => "WSA 실행 중", WsaView.Off => "WSA 꺼짐", _ => "상태 확인 중…" };
        TextRenderer.DrawText(g, wsaText, Theme.F(14), pill, Theme.Text,
            TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine);

        // graphics line under the pill
        if (_gfxText.Length > 0)
        {
            var f = Theme.F(12.5f);
            var color = _gfxOk == true ? Theme.TextDim : _gfxOk == false ? Theme.Warning : Theme.TextDisabled;
            var tw = TextRenderer.MeasureText(g, _gfxText, f, Size.Empty, np);
            var d = P(7);
            var total = d + P(8) + tw.Width;
            var x = (W - total) / 2;
            var y = pill.Bottom + P(14);
            Diamond(g, x + d / 2f, y + tw.Height / 2f, d / 2f, _gfxOk == true ? Theme.AccentText : color, filled: _gfxOk == true);
            TextRenderer.DrawText(g, _gfxText, f, new Point(x + d + P(8), y), color, np);
        }

        // busy bar under the start button
        var bar = BusyBarRect();
        using (var track = new SolidBrush(Color.FromArgb(120, Theme.Line))) g.FillRectangle(track, bar);
        if (_busy)
        {
            var seg = bar.Width / 4;
            var x0 = bar.Left - seg + (int)((bar.Width + seg) * _phase);
            var r = Rectangle.Intersect(bar, new Rectangle(x0, bar.Top, seg, bar.Height));
            using var b = new SolidBrush(Theme.AccentHover);
            if (r.Width > 0) g.FillRectangle(b, r);
        }

        // small diamond (like the title screen's marker) and the progress text
        Diamond(g, W / 2f, bar.Bottom + P(14), P(4), Color.FromArgb(150, 255, 255, 255), filled: false);
        var prog = Theme.F(12);
        var progRect = new Rectangle(P(40), bar.Bottom + P(26), W - P(80), P(20));
        TextRenderer.DrawText(g, _progress, prog, progRect, _busy ? Theme.Text : Theme.TextDim,
            TextFormatFlags.HorizontalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | TextFormatFlags.EndEllipsis);
        g.SmoothingMode = SmoothingMode.None;
    }

    public static string AppVersion =>
        typeof(MainView).Assembly.GetName().Version is { } v ? $"{v.Major}.{v.Minor}.{v.Build}" : "1.0.0";

    private static void Diamond(Graphics g, float cx, float cy, float r, Color c, bool filled)
    {
        var pts = new[] { new PointF(cx, cy - r), new PointF(cx + r, cy), new PointF(cx, cy + r), new PointF(cx - r, cy) };
        if (filled) { using var b = new SolidBrush(c); g.FillPolygon(b, pts); }
        else { using var p = new Pen(c, Math.Max(1f, Theme.S)); g.DrawPolygon(p, pts); }
    }

    private static GraphicsPath Rounded(Rectangle r, int radius)
    {
        var d = radius * 2;
        var p = new GraphicsPath();
        p.AddArc(r.Left, r.Top, d, d, 90, 180);
        p.AddArc(r.Right - d - 1, r.Top, d, d, 270, 180);
        p.CloseFigure();
        return p;
    }
}
