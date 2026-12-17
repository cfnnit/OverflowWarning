using System.Drawing.Drawing2D;

namespace Mugimido;

internal enum ButtonKind { Primary, Secondary, Text }

/// <summary>Flat owner-drawn button (keeps Button's keyboard, DialogResult and accessibility behavior).</summary>
internal class FlatButton : Button
{
    private bool _hover, _pressed;

    public ButtonKind Kind { get; set; } = ButtonKind.Secondary;
    /// <summary>Small uppercase English line under the text (primary buttons only).</summary>
    public string? SubText { get; set; }
    /// <summary>Optional glyph drawn before the text (Segoe UI Symbol), e.g. a gear.</summary>
    public string? Glyph { get; set; }
    public int Chamfer { get; set; }

    public FlatButton(string text, ButtonKind kind = ButtonKind.Secondary)
    {
        Text = text;
        Kind = kind;
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer |
                 ControlStyles.ResizeRedraw | ControlStyles.SupportsTransparentBackColor, true);
        FlatStyle = FlatStyle.Flat;
        FlatAppearance.BorderSize = 0;
        Font = Theme.Body;
        ForeColor = Theme.Text;
        BackColor = Color.Transparent;
        Cursor = Cursors.Hand;
        UseVisualStyleBackColor = false;
        Margin = Theme.Pad(0, 0, 8, 0);
    }

    public override Size GetPreferredSize(Size proposedSize)
    {
        var t = TextRenderer.MeasureText(Text, Font, Size.Empty, TextFormatFlags.NoPrefix);
        var glyph = Glyph != null ? TextRenderer.MeasureText(Glyph, GlyphFont, Size.Empty).Width : 0;
        var pad = Kind == ButtonKind.Text ? Theme.Px(6) : Theme.Px(16);
        return new Size(t.Width + glyph + pad * 2, Math.Max(Theme.Px(Kind == ButtonKind.Text ? 26 : 30), t.Height + Theme.Px(10)));
    }

    private Font GlyphFont => Theme.Exact("Segoe UI Symbol", Font.Size, FontStyle.Regular);

    protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
    protected override void OnMouseLeave(EventArgs e) { _hover = false; _pressed = false; Invalidate(); base.OnMouseLeave(e); }
    protected override void OnMouseDown(MouseEventArgs e) { if (e.Button == MouseButtons.Left) { _pressed = true; Invalidate(); } base.OnMouseDown(e); }
    protected override void OnMouseUp(MouseEventArgs e) { _pressed = false; Invalidate(); base.OnMouseUp(e); }
    protected override void OnEnabledChanged(EventArgs e) { Cursor = Enabled ? Cursors.Hand : Cursors.Default; Invalidate(); base.OnEnabledChanged(e); }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        var r = ClientRectangle;
        Color fill, text, border;
        switch (Kind)
        {
            case ButtonKind.Primary:
                fill = !Enabled ? Theme.AccentDisabled : _pressed ? Theme.AccentPressed : _hover ? Theme.AccentHover : Theme.Accent;
                text = Enabled ? Color.White : Theme.TextDim;
                border = fill;
                break;
            case ButtonKind.Secondary:
                fill = !Enabled ? Theme.Surface : _pressed ? Theme.Bg : _hover ? Color.FromArgb(0x29, 0x29, 0x32) : Theme.SurfaceHi;
                text = Enabled ? Theme.Text : Theme.TextDisabled;
                border = Enabled && (_hover || Focused) ? Theme.Accent : Theme.Line;
                break;
            default:
                fill = Color.Transparent;
                text = !Enabled ? Theme.TextDisabled : _pressed ? Theme.Accent : _hover ? Theme.AccentText : Theme.TextDim;
                border = Color.Transparent;
                break;
        }

        if (fill.A > 0)
        {
            g.SmoothingMode = Chamfer > 0 ? SmoothingMode.AntiAlias : SmoothingMode.None;
            using var b = new SolidBrush(fill);
            if (Chamfer > 0)
            {
                using var path = Theme.Chamfer(new Rectangle(0, 0, r.Width - 1, r.Height - 1), Chamfer);
                g.FillPath(b, path);
            }
            else
            {
                g.FillRectangle(b, r);
                if (border != fill) Theme.Border(g, r, border);
            }
            g.SmoothingMode = SmoothingMode.None;
        }

        var flags = TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding;
        if (Kind == ButtonKind.Primary && SubText != null)
        {
            // two lines: Korean label + spaced English subline, centered
            var sub = Theme.Label(9);
            var subW = Theme.MeasureSpaced(g, SubText, sub, 2.5f);
            var mainRect = new Rectangle(0, Theme.Px(2), r.Width, (int)(r.Height * 0.62f));
            TextRenderer.DrawText(g, Text, Font, mainRect, text, flags | TextFormatFlags.HorizontalCenter);
            var subColor = Enabled ? Color.FromArgb(0xF2, 0xC6, 0xCD) : Theme.TextDisabled;
            Theme.DrawSpaced(g, SubText, sub, subColor, (r.Width - subW) / 2, mainRect.Bottom - Theme.Px(1), 2.5f);
        }
        else if (Glyph != null)
        {
            var gw = TextRenderer.MeasureText(g, Glyph, GlyphFont, Size.Empty, flags).Width;
            var tw = TextRenderer.MeasureText(g, Text, Font, Size.Empty, flags).Width;
            var gap = Theme.Px(6);
            var x = Kind == ButtonKind.Text ? Theme.Px(6) : (r.Width - gw - gap - tw) / 2;
            TextRenderer.DrawText(g, Glyph, GlyphFont, new Rectangle(x, 0, gw, r.Height), text, flags);
            TextRenderer.DrawText(g, Text, Font, new Rectangle(x + gw + gap, 0, tw + 2, r.Height), text, flags);
        }
        else
        {
            TextRenderer.DrawText(g, Text, Font, r, text, flags | TextFormatFlags.HorizontalCenter);
        }

        if (Focused && ShowFocusCues)
        {
            var fr = Rectangle.Inflate(r, -Theme.Px(3), -Theme.Px(3));
            using var p = new Pen(Kind == ButtonKind.Primary ? Color.FromArgb(160, Color.White) : Theme.LineHi) { DashStyle = DashStyle.Dot };
            g.DrawRectangle(p, fr.X, fr.Y, fr.Width - 1, fr.Height - 1);
        }
    }
}

/// <summary>Check box with a flat square box; crimson when checked.</summary>
internal sealed class DarkCheckBox : CheckBox
{
    private bool _hover;

    public DarkCheckBox(string text)
    {
        Text = text;
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer |
                 ControlStyles.ResizeRedraw | ControlStyles.SupportsTransparentBackColor, true);
        AutoSize = true;
        Font = Theme.Body;
        ForeColor = Theme.Text;
        BackColor = Color.Transparent;
        Cursor = Cursors.Hand;
        Margin = Theme.Pad(0, 8, 0, 2);
    }

    private int Box => Theme.Px(14);
    private int Gap => Theme.Px(8);

    public override Size GetPreferredSize(Size proposedSize)
    {
        var t = TextRenderer.MeasureText(Text, Font, Size.Empty, TextFormatFlags.NoPrefix | TextFormatFlags.NoPadding);
        return new Size(Box + Gap + t.Width + Theme.Px(2), Math.Max(Box, t.Height) + Theme.Px(4));
    }

    protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
    protected override void OnMouseLeave(EventArgs e) { _hover = false; Invalidate(); base.OnMouseLeave(e); }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        var y = (Height - Box) / 2;
        var box = new Rectangle(0, y, Box, Box);
        using (var b = new SolidBrush(Checked ? (Enabled ? Theme.Accent : Theme.AccentDisabled) : Theme.SurfaceHi))
            g.FillRectangle(b, box);
        if (!Checked) Theme.Border(g, box, Enabled && (_hover || Focused) ? Theme.Accent : Theme.LineHi);
        if (Checked)
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using var p = new Pen(Color.White, Math.Max(1.5f, 1.6f * Theme.S)) { StartCap = LineCap.Round, EndCap = LineCap.Round };
            float s = Box;
            g.DrawLines(p, new[]
            {
                new PointF(box.X + s * 0.22f, box.Y + s * 0.52f),
                new PointF(box.X + s * 0.42f, box.Y + s * 0.72f),
                new PointF(box.X + s * 0.78f, box.Y + s * 0.30f),
            });
            g.SmoothingMode = SmoothingMode.None;
        }
        var textRect = new Rectangle(Box + Gap, 0, Width - Box - Gap, Height);
        TextRenderer.DrawText(g, Text, Font, textRect, Enabled ? ForeColor : Theme.TextDisabled,
            TextFormatFlags.NoPrefix | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding | TextFormatFlags.SingleLine);
        if (Focused && ShowFocusCues)
        {
            using var p = new Pen(Theme.LineHi) { DashStyle = DashStyle.Dot };
            g.DrawRectangle(p, Box + Gap - 2, 1, Width - Box - Gap + 1, Height - 3);
        }
    }
}

/// <summary>A borderless TextBox inside a 1-px framed panel (the stock border is light gray).</summary>
internal class BoxedText : Panel
{
    public readonly TextBox Inner = new() { BorderStyle = BorderStyle.None };

    public BoxedText(int logicalWidth)
    {
        SetStyle(ControlStyles.ResizeRedraw | ControlStyles.OptimizedDoubleBuffer, true);
        BackColor = Theme.SurfaceHi;
        Inner.BackColor = Theme.SurfaceHi;
        Inner.ForeColor = Theme.Text;
        Font = Theme.Body;
        Margin = Theme.Pad(0, 2, 8, 2);
        Width = Theme.Px(logicalWidth);
        Controls.Add(Inner);
        Inner.GotFocus += (_, _) => Invalidate();
        Inner.LostFocus += (_, _) => Invalidate();
        Click += (_, _) => Inner.Focus();
        Relayout();
    }

    protected override void OnFontChanged(EventArgs e) { base.OnFontChanged(e); Inner.Font = Font; Relayout(); }
    protected override void OnResize(EventArgs e) { base.OnResize(e); Relayout(); }

    private bool _inLayout;
    private void Relayout()
    {
        if (_inLayout) return;
        _inLayout = true;
        var padX = Theme.Px(8);
        var h = Inner.PreferredHeight + Theme.Px(12);
        if (Height != h) Height = h;
        Inner.SetBounds(padX, (Height - Inner.PreferredHeight) / 2, Math.Max(10, Width - padX * 2), Inner.PreferredHeight);
        _inLayout = false;
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        base.OnPaint(e);
        Theme.Border(e.Graphics, ClientRectangle, Inner.Focused ? Theme.Accent : Theme.Line);
    }

    [System.Diagnostics.CodeAnalysis.AllowNull] public override string Text { get => Inner.Text; set => Inner.Text = value ?? ""; }
}

/// <summary>Numeric input without the gray spin buttons. Same Value/Minimum/Maximum contract as NumericUpDown.</summary>
internal sealed class DarkNumber : BoxedText
{
    private decimal _value;
    public decimal Minimum { get; }
    public decimal Maximum { get; }

    public DarkNumber(int min, int max, int value) : base(120)
    {
        Minimum = min;
        Maximum = max;
        Inner.TextAlign = HorizontalAlignment.Right;
        Inner.KeyPress += (_, e) => { if (!char.IsControl(e.KeyChar) && !char.IsDigit(e.KeyChar)) e.Handled = true; };
        Inner.KeyDown += (_, e) =>
        {
            if (e.KeyCode == Keys.Enter) { Commit(); e.SuppressKeyPress = true; }
            else if (e.KeyCode == Keys.Up) { Value = Math.Min(Maximum, Value + 1); e.Handled = true; }
            else if (e.KeyCode == Keys.Down) { Value = Math.Max(Minimum, Value - 1); e.Handled = true; }
        };
        Inner.Leave += (_, _) => Commit();
        Value = value;
    }

    public decimal Value
    {
        get { Commit(); return _value; }
        set
        {
            if (value < Minimum || value > Maximum) throw new ArgumentOutOfRangeException(nameof(value));
            _value = value;
            Inner.Text = value.ToString("N0");
        }
    }

    /// <summary>Parses the text (ignoring separators) and clamps it, like NumericUpDown does on leave.</summary>
    private void Commit()
    {
        var digits = new string(Inner.Text.Where(char.IsDigit).ToArray());
        var v = digits.Length == 0 ? _value : decimal.TryParse(digits, out var d) ? d : _value;
        v = Math.Clamp(v, Minimum, Maximum);
        _value = v;
        var t = v.ToString("N0");
        if (Inner.Text != t) Inner.Text = t;
    }
}

/// <summary>Two-or-more option toggle (replaces a drop-down list). SelectedItem works like ComboBox's.</summary>
internal sealed class Segmented : Control
{
    private readonly List<string> _items = new();
    private int _selected = -1, _hover = -1;

    public Segmented(params string[] items)
    {
        _items.AddRange(items);
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer |
                 ControlStyles.ResizeRedraw | ControlStyles.Selectable, true);
        TabStop = true;
        Font = Theme.Body;
        BackColor = Theme.SurfaceHi;
        Cursor = Cursors.Hand;
        Margin = Theme.Pad(0, 2, 8, 2);
        Size = new Size(Theme.Px(90) * items.Length, Theme.Px(30));
    }

    public object? SelectedItem
    {
        get => _selected >= 0 ? _items[_selected] : null;
        set { _selected = value is string s ? _items.IndexOf(s) : -1; Invalidate(); }
    }

    private Rectangle Seg(int i)
    {
        var w = Width / _items.Count;
        return new Rectangle(i * w, 0, i == _items.Count - 1 ? Width - i * w : w, Height);
    }

    private int HitTest(Point p) { for (var i = 0; i < _items.Count; i++) if (Seg(i).Contains(p)) return i; return -1; }

    protected override void OnMouseMove(MouseEventArgs e) { var h = HitTest(e.Location); if (h != _hover) { _hover = h; Invalidate(); } base.OnMouseMove(e); }
    protected override void OnMouseLeave(EventArgs e) { _hover = -1; Invalidate(); base.OnMouseLeave(e); }
    protected override void OnMouseDown(MouseEventArgs e) { Focus(); var h = HitTest(e.Location); if (h >= 0) { _selected = h; Invalidate(); } base.OnMouseDown(e); }
    protected override void OnGotFocus(EventArgs e) { Invalidate(); base.OnGotFocus(e); }
    protected override void OnLostFocus(EventArgs e) { Invalidate(); base.OnLostFocus(e); }
    protected override bool IsInputKey(Keys k) => k is Keys.Left or Keys.Right || base.IsInputKey(k);

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode == Keys.Left && _selected > 0) { _selected--; Invalidate(); }
        if (e.KeyCode == Keys.Right && _selected < _items.Count - 1) { _selected++; Invalidate(); }
        base.OnKeyDown(e);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.Clear(Theme.SurfaceHi);
        for (var i = 0; i < _items.Count; i++)
        {
            var r = Seg(i);
            if (i == _selected) { using var b = new SolidBrush(Theme.Accent); g.FillRectangle(b, r); }
            else if (i == _hover) { using var b = new SolidBrush(Color.FromArgb(0x29, 0x29, 0x32)); g.FillRectangle(b, r); }
            TextRenderer.DrawText(g, _items[i], Font, r, i == _selected ? Color.White : Theme.TextDim,
                TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix);
        }
        Theme.Border(g, ClientRectangle, Focused ? Theme.AccentText : Theme.Line);
    }
}

/// <summary>Vertical section list (replaces the tab headers).</summary>
internal sealed class NavList : Control
{
    private readonly List<(string ko, string en)> _items = new();
    private int _hover = -1;
    public int Selected { get; private set; }
    public event Action<int>? SelectedChanged;

    public NavList()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer |
                 ControlStyles.ResizeRedraw | ControlStyles.Selectable, true);
        TabStop = true;
        BackColor = Theme.Surface;
        Font = Theme.Body;
    }

    public void Add(string ko, string en) => _items.Add((ko, en));
    private int ItemH => Theme.Px(52);
    private int Top0 => Theme.Px(20);
    private Rectangle Item(int i) => new(0, Top0 + i * ItemH, Width, ItemH);

    public void Select(int i)
    {
        if (i < 0 || i >= _items.Count) return;
        Selected = i;
        Invalidate();
        SelectedChanged?.Invoke(i);
    }

    private int HitTest(Point p) { for (var i = 0; i < _items.Count; i++) if (Item(i).Contains(p)) return i; return -1; }
    protected override void OnMouseMove(MouseEventArgs e) { var h = HitTest(e.Location); Cursor = h >= 0 ? Cursors.Hand : Cursors.Default; if (h != _hover) { _hover = h; Invalidate(); } base.OnMouseMove(e); }
    protected override void OnMouseLeave(EventArgs e) { _hover = -1; Invalidate(); base.OnMouseLeave(e); }
    protected override void OnMouseDown(MouseEventArgs e) { Focus(); var h = HitTest(e.Location); if (h >= 0) Select(h); base.OnMouseDown(e); }
    protected override bool IsInputKey(Keys k) => k is Keys.Up or Keys.Down || base.IsInputKey(k);
    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode == Keys.Up) Select(Selected - 1);
        if (e.KeyCode == Keys.Down) Select(Selected + 1);
        base.OnKeyDown(e);
    }
    protected override void OnGotFocus(EventArgs e) { Invalidate(); base.OnGotFocus(e); }
    protected override void OnLostFocus(EventArgs e) { Invalidate(); base.OnLostFocus(e); }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.Clear(BackColor);
        var small = Theme.Label(8.5f);
        for (var i = 0; i < _items.Count; i++)
        {
            var r = Item(i);
            var sel = i == Selected;
            if (sel) { using var b = new SolidBrush(Color.FromArgb(0x20, 0x20, 0x27)); g.FillRectangle(b, r); }
            else if (i == _hover) { using var b = new SolidBrush(Color.FromArgb(0x1C, 0x1C, 0x22)); g.FillRectangle(b, r); }
            if (sel) { using var b = new SolidBrush(Theme.Accent); g.FillRectangle(b, 0, r.Y, Theme.Px(3), r.Height); }
            var x = Theme.Px(22);
            var num = (i + 1).ToString("00");
            Theme.DrawSpaced(g, num, small, sel ? Theme.AccentText : Theme.TextDisabled, x, r.Y + Theme.Px(9), 1);
            Theme.DrawSpaced(g, _items[i].en, small, sel ? Theme.AccentText : Theme.TextDim, x + Theme.Px(24), r.Y + Theme.Px(9), 1.6f);
            TextRenderer.DrawText(g, _items[i].ko, Font, new Point(x, r.Y + Theme.Px(24)), sel ? Theme.Text : Theme.TextDim,
                TextFormatFlags.NoPrefix | TextFormatFlags.NoPadding);
            if (sel && Focused && ShowFocusCues)
            {
                using var p = new Pen(Theme.LineHi) { DashStyle = DashStyle.Dot };
                g.DrawRectangle(p, Theme.Px(6), r.Y + 2, r.Width - Theme.Px(12), r.Height - 5);
            }
        }
        using (var b = new SolidBrush(Theme.Line)) g.FillRectangle(b, Width - 1, 0, 1, Height);
    }
}

/// <summary>Dark replacement for MessageBox (Yes/No or OK). Same default-button behavior as before.</summary>
internal static class DarkDialog
{
    public static Form Shell(string title, Form? owner)
    {
        var f = new Form
        {
            Text = title,
            BackColor = Theme.Surface,
            ForeColor = Theme.Text,
            Font = Theme.Body,
            FormBorderStyle = FormBorderStyle.FixedDialog,
            StartPosition = owner != null ? FormStartPosition.CenterParent : FormStartPosition.CenterScreen,
            MinimizeBox = false,
            MaximizeBox = false,
            ShowInTaskbar = false,
            AutoScaleMode = AutoScaleMode.None,
            AutoSize = true,
            AutoSizeMode = AutoSizeMode.GrowAndShrink,
            Padding = Theme.Pad(22, 20, 22, 16),
        };
        f.HandleCreated += (_, _) => Theme.DarkTitleBar(f.Handle);
        f.Paint += (_, e) => { using var b = new SolidBrush(Theme.Accent); e.Graphics.FillRectangle(b, 0, 0, Theme.Px(3), f.ClientSize.Height); };
        return f;
    }

    public static Label Text(string text, int maxLogicalWidth = 420) => new()
    {
        Text = text, AutoSize = true, ForeColor = Theme.Text, Font = Theme.Body, BackColor = Color.Transparent,
        MaximumSize = new Size(Theme.Px(maxLogicalWidth), 0), Margin = Theme.Pad(0, 0, 0, 16), UseMnemonic = false,
    };

    /// <summary>true = Yes. "No" is the default button, as with the old MessageBoxDefaultButton.Button2.</summary>
    public static bool Confirm(IWin32Window? owner, string text, string title)
    {
        using var f = Shell(title, owner as Form);
        var yes = new FlatButton("예", ButtonKind.Primary) { DialogResult = DialogResult.Yes, MinimumSize = new Size(Theme.Px(84), 0) };
        var no = new FlatButton("아니요") { DialogResult = DialogResult.No, MinimumSize = new Size(Theme.Px(84), 0), Margin = Theme.Pad(0) };
        yes.AutoSize = no.AutoSize = true;
        f.Controls.Add(Layout(Text(text), Buttons(yes, no)));
        f.AcceptButton = no;
        f.CancelButton = no;
        f.Shown += (_, _) => no.Focus();
        return f.ShowDialog(owner) == DialogResult.Yes;
    }

    public static void Info(IWin32Window? owner, string text, string title)
    {
        using var f = Shell(title, owner as Form);
        var ok = new FlatButton("확인", ButtonKind.Primary) { DialogResult = DialogResult.OK, AutoSize = true, MinimumSize = new Size(Theme.Px(84), 0), Margin = Theme.Pad(0) };
        f.Controls.Add(Layout(Text(text), Buttons(ok)));
        f.AcceptButton = ok;
        f.CancelButton = ok;
        f.ShowDialog(owner);
    }

    public static FlowLayoutPanel Layout(params Control[] cs)
    {
        var p = new FlowLayoutPanel { FlowDirection = FlowDirection.TopDown, AutoSize = true, WrapContents = false, BackColor = Color.Transparent, Margin = Theme.Pad(0) };
        p.Controls.AddRange(cs);
        return p;
    }

    public static FlowLayoutPanel Buttons(params Control[] cs)
    {
        var p = new FlowLayoutPanel { FlowDirection = FlowDirection.LeftToRight, AutoSize = true, WrapContents = false, BackColor = Color.Transparent, Margin = Theme.Pad(0), Anchor = AnchorStyles.Right };
        p.Controls.AddRange(cs);
        return p;
    }
}
