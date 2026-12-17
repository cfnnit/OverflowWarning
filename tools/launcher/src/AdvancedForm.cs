namespace Mugimido;

/// <summary>
/// "고급 설정" window: a section list on the left, one section at a time on the right, the log at the bottom.
/// The controls and their logic belong to MainForm; this is only the styled frame. Closing it hides it.
/// </summary>
internal sealed class AdvancedForm : Form
{
    private readonly NavList _nav = new();
    private readonly Panel _host = new() { BackColor = Theme.Bg };
    private readonly Panel _logFrame = new() { BackColor = Theme.Surface };
    private readonly Panel _logBox = new() { BackColor = Theme.Sunken };
    private readonly TextBox _log;
    private readonly List<(string ko, string en, Control body)> _sections = new();
    private float _dpiScale;

    public AdvancedForm(TextBox log)
    {
        _log = log;
        Text = "고급 설정 — 무기미도 런처";
        AutoScaleMode = AutoScaleMode.None;
        FormBorderStyle = FormBorderStyle.FixedSingle;
        MaximizeBox = false;
        MinimizeBox = true;
        ShowInTaskbar = false;
        StartPosition = FormStartPosition.CenterParent;
        BackColor = Theme.Bg;
        ForeColor = Theme.Text;
        Font = Theme.Body;
        KeyPreview = true;
        _dpiScale = Theme.S;
        ClientSize = new Size(Theme.Px(780), Theme.Px(640));

        _log.BorderStyle = BorderStyle.None;
        _log.BackColor = Theme.Sunken;
        _log.ForeColor = Theme.TextDim;
        _log.Font = Theme.Exact("Consolas", 12 * Theme.S, FontStyle.Regular);
        _log.Dock = DockStyle.Fill;
        Theme.DarkScrollBars(_log);
        _logBox.Padding = Theme.Pad(10, 6, 4, 6);
        _logBox.Controls.Add(_log);
        _logBox.Paint += (_, e) => Theme.Border(e.Graphics, _logBox.ClientRectangle, Theme.Line);
        _logFrame.Controls.Add(_logBox);
        _logFrame.Paint += (_, e) =>
        {
            Theme.HLine(e.Graphics, Theme.Line, 0, _logFrame.Width, 0);
            Theme.DrawSpaced(e.Graphics, "LOG", Theme.Label(8.5f), Theme.TextDim, Theme.Px(22), Theme.Px(12), 2f);
        };

        _host.Paint += PaintHeader;
        _nav.SelectedChanged += ShowSection;
        Controls.AddRange(new Control[] { _host, _nav, _logFrame });
        KeyDown += (_, e) => { if (e.KeyCode == Keys.Escape) { Hide(); e.Handled = true; } };
        Relayout();
    }

    public void AddSection(string ko, string en, Control body)
    {
        var scroller = new FlowLayoutPanel
        {
            FlowDirection = FlowDirection.TopDown, WrapContents = false, AutoScroll = true, BackColor = Theme.Bg,
            Padding = Theme.Pad(28, 4, 20, 20), Visible = false,
        };
        Theme.DarkScrollBars(scroller);
        scroller.Controls.Add(body);
        _sections.Add((ko, en, scroller));
        _nav.Add(ko, en);
        _host.Controls.Add(scroller);
        Relayout();
        if (_sections.Count == 1) _nav.Select(0);
    }

    public void SelectSection(int i) => _nav.Select(i);

    private void ShowSection(int i)
    {
        for (var k = 0; k < _sections.Count; k++) _sections[k].body.Visible = k == i;
        _host.Invalidate();
    }

    private int HeaderH => Theme.Px(84);
    private int LogH => Theme.Px(150);
    private int NavW => Theme.Px(190);

    private void Relayout()
    {
        var cs = ClientSize;
        _nav.SetBounds(0, 0, NavW, cs.Height - LogH);
        _host.SetBounds(NavW, 0, cs.Width - NavW, cs.Height - LogH);
        _logFrame.SetBounds(0, cs.Height - LogH, cs.Width, LogH);
        _logBox.SetBounds(Theme.Px(20), Theme.Px(32), cs.Width - Theme.Px(40), LogH - Theme.Px(48));
        foreach (var (_, _, body) in _sections)
            body.SetBounds(0, HeaderH, _host.Width, _host.Height - HeaderH);
    }

    private void PaintHeader(object? sender, PaintEventArgs e)
    {
        if (_sections.Count == 0) return;
        var (ko, en, _) = _sections[_nav.Selected];
        var g = e.Graphics;
        var x = Theme.Px(28);
        Theme.DrawSpaced(g, en, Theme.Label(9), Theme.AccentText, x, Theme.Px(22), 2.4f);
        TextRenderer.DrawText(g, ko, Theme.F(20, FontStyle.Bold), new Point(x - Theme.Px(1), Theme.Px(38)), Theme.Text,
            TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix);
        Theme.HLine(g, Theme.Line, x, _host.Width - Theme.Px(20), HeaderH - Theme.Px(8));
        Theme.HLine(g, Theme.Accent, x, x + Theme.Px(28), HeaderH - Theme.Px(8), Math.Max(1, Theme.Px(2)));
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        Theme.DarkTitleBar(Handle);
    }

    protected override void OnFormClosing(FormClosingEventArgs e)
    {
        if (e.CloseReason == CloseReason.UserClosing)
        {
            e.Cancel = true;
            Hide();
            Owner?.Activate();
        }
        base.OnFormClosing(e);
    }

    /// <summary>Called by MainForm after <see cref="Theme.S"/> changed (window moved to a monitor with another DPI).</summary>
    public void Rescale()
    {
        var ratio = Theme.S / _dpiScale;
        if (Math.Abs(ratio - 1) < 0.001f) return;
        _dpiScale = Theme.S;
        SuspendLayout();
        foreach (var (_, _, body) in _sections)
        {
            body.Padding = Theme.Pad(28, 4, 20, 20);
            foreach (Control c in body.Controls) c.Scale(new SizeF(ratio, ratio));
        }
        Theme.Rescale(this, ratio);
        _logBox.Padding = Theme.Pad(10, 6, 4, 6);
        ClientSize = new Size(Theme.Px(780), Theme.Px(640));
        Relayout();
        ResumeLayout(true);
        Invalidate(true);
    }

    protected override void OnClientSizeChanged(EventArgs e) { base.OnClientSizeChanged(e); Relayout(); }
}
