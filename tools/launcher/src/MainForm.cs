using System.Diagnostics;

namespace Mugimido;

internal sealed class MainForm : Form
{
    private readonly LauncherSettings _settings = LauncherSettings.Load();
    private readonly CancellationTokenSource _closing = new();
    private readonly bool _preview;
    private bool _busy;
    private bool _wsaRunning = true; // assume running until the first status refresh says otherwise
    private bool _loadingUi;

    // main view (what users see first)
    private readonly MainView _view = new() { Dock = DockStyle.Fill };
    private FlatButton _btnStart => _view.Start;
    private FlatButton _btnStop => _view.Stop;

    // advanced window + shared log
    private readonly TextBox _log = new() { Multiline = true, ReadOnly = true, ScrollBars = ScrollBars.Vertical };
    private readonly AdvancedForm _adv;
    private readonly List<Control> _actionButtons = new();

    // 시작 옵션
    private readonly DarkCheckBox _chkCores = new("4코어로 인식");
    private readonly DarkCheckBox _chkAudio = new("소리 스레드 우선순위");

    // 상태
    private readonly Label _stWsa = Val(), _stService = Val(), _stGles = Val(), _stEgl = Val(), _stGfx = Val(), _stVersion = Val();
    private readonly FlatButton _btnRefresh = Btn("새로 고침");

    // 캐시
    private readonly Label _blobInfo = Val(), _texInfo = Val(), _cacheNote = Note(Theme.Warning);
    private readonly FlatButton _btnClearBlob = Btn("비우기"), _btnClearTex = Btn("비우기"), _btnCacheRefresh = Btn("새로 고침");
    private readonly DarkNumber _numTexMaxCache = new(0, 10_000_000, 8192);
    private readonly FlatButton _btnSaveTexMax = Btn("저장");

    // 설정
    private readonly DarkCheckBox _chkDisk = new("셰이더 디스크 캐시 (disk_cache)");
    private readonly DarkCheckBox _chkGuestAstc = new("게스트 ASTC (guest_astc)");
    private readonly Segmented _cmbDecoder = new("fork", "gfxstream");
    private readonly DarkNumber _numThreads = new(1, 16, 4);
    private readonly DarkCheckBox _chkTexCache = new("텍스처 캐시 (texture_cache)");
    private readonly DarkNumber _numTexMax = new(0, 10_000_000, 8192);
    private readonly DarkNumber _numMinPixels = new(0, 1_000_000_000, 1048576);
    private readonly FlatButton _btnSaveIni = Btn("저장", ButtonKind.Primary), _btnReloadIni = Btn("다시 읽기"), _btnDefaults = Btn("기본값");
    private readonly DarkCheckBox _chkTrace = new("진단 기록 (angle-trace 폴더)");
    private readonly Label _traceInfo = Val(), _envNote = Note(Theme.Warning);
    private readonly FlatButton _btnOpenTrace = Btn("폴더 열기");

    // 관리
    private readonly BoxedText _txtForkDir = new(380);
    private readonly FlatButton _btnBrowse = Btn("찾아보기…");
    private readonly FlatButton _btnInstall = Btn("포크 DLL 설치", ButtonKind.Primary), _btnRestore = Btn("원본 복원");

    // 런처
    private readonly Label _bgPath = Val();
    private readonly FlatButton _btnBgBrowse = Btn("찾아보기…"), _btnBgClear = Btn("지우기");

    /// <param name="preview">Screenshot harness: no status refresh, no background picture, no system calls.</param>
    public MainForm(bool preview = false)
    {
        _preview = preview;
        if (!preview) Theme.S = DeviceDpi / 96f;

        Text = "무기미도 런처";
        AutoScaleMode = AutoScaleMode.None;
        Font = Theme.Body;
        BackColor = Theme.Bg;
        ForeColor = Theme.Text;
        FormBorderStyle = FormBorderStyle.FixedSingle;
        MaximizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        ClientSize = new Size(Theme.Px(MainView.LogicalWidth), Theme.Px(MainView.LogicalHeight));
        try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch { /* default icon */ }

        Controls.Add(_view);
        _adv = new AdvancedForm(_log);
        _adv.AddSection("시작 옵션", "START OPTIONS", BuildStartSection());
        _adv.AddSection("상태", "STATUS", BuildStatusSection());
        _adv.AddSection("캐시", "CACHE", BuildCacheSection());
        _adv.AddSection("설정", "GRAPHICS SETTINGS", BuildSettingsSection());
        _adv.AddSection("관리", "DLL MANAGEMENT", BuildManageSection());
        _adv.AddSection("런처", "LAUNCHER", BuildLauncherSection());

        _view.Advanced.Click += (_, _) => ShowAdvanced();
        _view.RefreshButton.Click += async (_, _) => await RefreshAllAsync();
        if (!preview) _view.Picture = LoadPicture(_settings.BackgroundImage, log: false);
        ShowBgPath();

        Load += (_, _) =>
        {
            LoadIniToUi();
            if (!_preview) _ = RefreshAllAsync();
        };
        FormClosing += OnClosing;

        _actionButtons.AddRange(new Control[] { _btnStart, _btnStop, _btnInstall, _btnRestore, _btnClearBlob, _btnClearTex });
    }

    /// <summary>For the screenshot harness.</summary>
    internal MainView View => _view;
    internal AdvancedForm Advanced => _adv;

    internal void PreviewState(bool wsaRunning, string gles, string version, string progress)
    {
        _wsaRunning = wsaRunning;
        _stWsa.Text = wsaRunning ? "실행 중" : "꺼짐";
        _stService.Text = wsaRunning ? "실행 중 (PID 1234)" : "중지됨";
        _stGles.Text = gles;
        _stEgl.Text = gles;
        _stGfx.Text = "원본";
        _stVersion.Text = version;
        ShowStatus(wsaRunning, gles, version);
        _blobInfo.Text = "212.4 MB, 파일 1,024개";
        _texInfo.Text = "1.3 GB, 파일 3,310개";
        _traceInfo.Text = "꺼짐";
        _view.Progress = progress;
        UpdateEnabled();
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        Theme.DarkTitleBar(Handle);
        // the window may open on a monitor whose DPI differs from the system DPI used in the constructor
        if (!_preview && Math.Abs(DeviceDpi / 96f - Theme.S) > 0.001f) ApplyDpi(DeviceDpi);
    }

    protected override void OnDpiChanged(DpiChangedEventArgs e)
    {
        base.OnDpiChanged(e);
        if (!_preview) ApplyDpi(e.DeviceDpiNew);
    }

    private void ApplyDpi(int dpi)
    {
        Theme.S = dpi / 96f;
        Font = Theme.Body;
        ClientSize = new Size(Theme.Px(MainView.LogicalWidth), Theme.Px(MainView.LogicalHeight));
        _view.ApplyScale();
        _adv.Rescale();
    }

    private void ShowAdvanced()
    {
        if (_adv.Visible)
        {
            if (_adv.WindowState == FormWindowState.Minimized) _adv.WindowState = FormWindowState.Normal;
            _adv.Activate();
            return;
        }
        var area = Screen.FromControl(this).WorkingArea;
        var x = Left + (Width - _adv.Width) / 2;
        var y = Top + (Height - _adv.Height) / 2;
        _adv.StartPosition = FormStartPosition.Manual;
        _adv.Location = new Point(Math.Clamp(x, area.Left, Math.Max(area.Left, area.Right - _adv.Width)),
            Math.Clamp(y, area.Top, Math.Max(area.Top, area.Bottom - _adv.Height)));
        _adv.Show(this);
    }

    // ================================================================ small UI helpers

    private static FlatButton Btn(string text, ButtonKind kind = ButtonKind.Secondary) => new(text, kind) { AutoSize = true };

    private static Label Val() => new()
    {
        AutoSize = true, ForeColor = Theme.Text, Font = Theme.Body, BackColor = Color.Transparent,
        Margin = Theme.Pad(0, 7, 12, 5), UseMnemonic = false,
    };

    private static Label Lbl(string text) => new()
    {
        Text = text, AutoSize = true, ForeColor = Theme.TextDim, Font = Theme.Body, BackColor = Color.Transparent,
        Margin = Theme.Pad(0, 7, 18, 5), UseMnemonic = false,
    };

    /// <summary>Wrapped explanation text under an option.</summary>
    private static Label Desc(string text, int indent = 22) => new()
    {
        Text = text, AutoSize = true, ForeColor = Theme.TextDim, Font = Theme.Small, BackColor = Color.Transparent,
        MaximumSize = new Size(Theme.Px(500 - indent), 0), Margin = Theme.Pad(indent, 0, 0, 10), UseMnemonic = false,
    };

    private static Label Note(Color color) => new()
    {
        AutoSize = true, ForeColor = color, Font = Theme.Small, BackColor = Color.Transparent,
        MaximumSize = new Size(Theme.Px(500), 0), Margin = Theme.Pad(0, 4, 0, 6), UseMnemonic = false,
    };

    /// <summary>Small spaced uppercase heading inside a section.</summary>
    private static Control Heading(string en)
    {
        var p = new Panel { Height = Theme.Px(30), Width = Theme.Px(500), BackColor = Color.Transparent, Margin = Theme.Pad(0, 10, 0, 2) };
        p.Paint += (_, e) =>
        {
            Theme.DrawSpaced(e.Graphics, en, Theme.Label(8.5f), Theme.TextDim, 0, Theme.Px(10), 2f);
            var w = Theme.MeasureSpaced(e.Graphics, en, Theme.Label(8.5f), 2f);
            Theme.HLine(e.Graphics, Theme.Line, w + Theme.Px(12), p.Width, Theme.Px(17));
        };
        return p;
    }

    private static FlowLayoutPanel Row(params Control[] cs)
    {
        var p = new FlowLayoutPanel
        {
            AutoSize = true, FlowDirection = FlowDirection.LeftToRight, WrapContents = false, Margin = Theme.Pad(0, 4, 0, 4),
            BackColor = Color.Transparent,
        };
        p.Controls.AddRange(cs);
        return p;
    }

    private static FlowLayoutPanel Stack(params Control[] rows)
    {
        var p = new FlowLayoutPanel
        {
            AutoSize = true, FlowDirection = FlowDirection.TopDown, WrapContents = false, Margin = Theme.Pad(0),
            BackColor = Color.Transparent,
        };
        p.Controls.AddRange(rows);
        return p;
    }

    private static TableLayoutPanel Grid(params (string label, Control value)[] rows)
    {
        var t = new TableLayoutPanel { AutoSize = true, ColumnCount = 2, Margin = Theme.Pad(0, 4, 0, 4), BackColor = Color.Transparent };
        foreach (var (label, value) in rows)
        {
            t.Controls.Add(Lbl(label));
            t.Controls.Add(value);
        }
        return t;
    }

    private void Log(string msg)
    {
        void Append()
        {
            _log.AppendText($"[{DateTime.Now:HH:mm:ss}] {msg}{Environment.NewLine}");
            _view.Progress = msg;
        }
        if (IsDisposed) return;
        if (InvokeRequired) { try { BeginInvoke(Append); } catch { /* closing */ } }
        else Append();
    }

    /// <summary>Dialogs belong to the advanced window while it is open (that is where the button was pressed).</summary>
    private Form DialogOwner => _adv.Visible ? _adv : this;

    private bool Confirm(string text) => DarkDialog.Confirm(DialogOwner, text, Text);

    private void UpdateEnabled()
    {
        foreach (var c in _actionButtons) c.Enabled = !_busy;
        _btnClearBlob.Enabled = _btnClearTex.Enabled = !_busy && !_wsaRunning;
        _cacheNote.Text = _wsaRunning ? "WSA 실행 중에는 비울 수 없습니다." : "";
        _btnRefresh.Enabled = _btnCacheRefresh.Enabled = _view.RefreshButton.Enabled = !_busy;
        _view.Busy = _busy;
    }

    /// <summary>Runs one long operation at a time on a background task.</summary>
    private async Task RunOp(string name, Func<CancellationToken, Task> op)
    {
        if (_busy) return;
        _busy = true;
        UpdateEnabled();
        Log(name + "…");
        try
        {
            await Task.Run(() => op(_closing.Token));
        }
        catch (OperationCanceledException) { Log(name + ": 취소됨."); }
        catch (Exception e) { Log($"{name} 실패: {e.Message}"); }
        finally
        {
            _busy = false;
            if (!IsDisposed)
            {
                UpdateEnabled();
                await RefreshAllAsync();
            }
        }
    }

    private void OnClosing(object? sender, FormClosingEventArgs e)
    {
        if (_busy && !DarkDialog.Confirm(this, "작업이 진행 중입니다. 중단하고 닫을까요?", Text))
        {
            e.Cancel = true;
            return;
        }
        _closing.Cancel();
    }

    // ================================================================ 시작

    private Control BuildStartSection()
    {
        _chkCores.Checked = _settings.FourCores;
        _chkAudio.Checked = _settings.AudioPriority;
        _chkCores.CheckedChanged += (_, _) => { _settings.FourCores = _chkCores.Checked; SaveSettings(); };
        _chkAudio.CheckedChanged += (_, _) => { _settings.AudioPriority = _chkAudio.Checked; SaveSettings(); };
        _btnStart.Click += async (_, _) =>
        {
            bool cores = _chkCores.Checked, audio = _chkAudio.Checked;
            await RunOp("게임 시작", ct => Wsa.StartGameAsync(cores, audio, Log, ct));
        };
        _btnStop.Click += async (_, _) => await StopWsaOp();

        return Stack(
            Desc("메인 화면의 「게임 시작」에 적용됩니다.", 0),
            _chkCores,
            Desc("Android 앱에 프로세서가 4개로 보이게 합니다 (WSA가 꺼지면 사라짐)."),
            _chkAudio,
            Desc("게임 시작 후 소리 스레드를 실시간 우선순위로 올립니다 (최대 60초 기다림)."));
    }

    private async Task<bool> StopWsaOp()
    {
        var stopped = false;
        await RunOp("WSA 끄기", async ct => stopped = await StopAndReport(ct));
        return stopped;
    }

    /// <summary>Background part of stopping; shows the admin command when the service hangs.</summary>
    private async Task<bool> StopAndReport(CancellationToken ct)
    {
        var (outcome, pid) = await Wsa.StopAsync(Log, ct);
        if (outcome == StopOutcome.StopPending)
            BeginInvoke(() => ShowAdminCommand(pid));
        return outcome == StopOutcome.Stopped;
    }

    private void ShowAdminCommand(int pid)
    {
        var cmd = pid > 0 ? $"taskkill /F /PID {pid}" : "taskkill /F /FI \"SERVICES eq WsaService\"";
        using var f = DarkDialog.Shell("WSA가 완전히 꺼지지 않았습니다", DialogOwner);
        var box = new BoxedText(360) { Text = cmd };
        box.Inner.ReadOnly = true;
        box.Font = Theme.Exact("Consolas", 13 * Theme.S, FontStyle.Regular);
        var copy = Btn("복사");
        copy.Click += (_, _) => { try { Clipboard.SetText(cmd); } catch { /* ignore */ } };
        var ok = Btn("닫기", ButtonKind.Primary);
        ok.DialogResult = DialogResult.OK;
        ok.Margin = Theme.Pad(0, 14, 0, 0);
        f.Controls.Add(DarkDialog.Layout(
            DarkDialog.Text("WsaService 가 StopPending 상태입니다.\n관리자 명령 프롬프트에서 아래 명령을 실행하세요:"),
            Row(box, copy),
            ok));
        f.AcceptButton = ok;
        f.CancelButton = ok;
        f.ShowDialog(DialogOwner);
    }

    // ================================================================ 상태

    private Control BuildStatusSection()
    {
        _btnRefresh.Click += async (_, _) => await RefreshAllAsync();
        return Stack(
            Grid(("WSA", _stWsa), ("WsaService", _stService), ("libGLESv2.dll", _stGles), ("libEGL.dll", _stEgl),
                ("gfxstream_backend.dll", _stGfx), ("WSA-Next 버전", _stVersion)),
            Row(_btnRefresh));
    }

    private bool _refreshing;

    private async Task RefreshAllAsync()
    {
        if (_preview || _refreshing || IsDisposed) return;
        _refreshing = true;
        try
        {
            var forkDir = _settings.ForkDllFolder;
            var statusTask = Task.Run(() => Wsa.StatusAsync(forkDir, _closing.Token));
            var cacheTask = Task.Run(() => (Wsa.Measure(Paths.BlobCache), Wsa.Measure(Paths.TextureCache), Wsa.Measure(Paths.Trace)));
            var (blob, tex, trace) = await cacheTask;
            ShowFolders(blob, tex, trace);
            _wsaRunning = Wsa.IsRunning();
            _stWsa.Text = _wsaRunning ? "실행 중" : "꺼짐";
            _view.Wsa = _wsaRunning ? WsaView.Running : WsaView.Off;
            UpdateEnabled();
            var st = await statusTask;
            if (IsDisposed) return;
            _wsaRunning = st.Running;
            _stWsa.Text = st.Running ? "실행 중" : "꺼짐";
            _stService.Text = Wsa.ServiceText(st.Service.State) + (st.Service.Pid > 0 ? $" (PID {st.Service.Pid})" : "");
            _stGles.Text = st.Gles;
            _stEgl.Text = st.Egl;
            _stGfx.Text = st.Gfx;
            _stVersion.Text = st.Version;
            ShowStatus(st.Running, st.Gles, st.Version);
            UpdateEnabled();
        }
        catch (OperationCanceledException) { }
        catch (Exception e) { Log("상태 읽기 실패: " + e.Message); }
        finally { _refreshing = false; }
    }

    /// <summary>The compact status on the main view.</summary>
    private void ShowStatus(bool running, string gles, string version)
    {
        _view.Wsa = running ? WsaView.Running : WsaView.Off;
        _view.Version = version;
        if (gles == "포크판") _view.SetGraphics(true, "그래픽 최적화 적용됨");
        else _view.SetGraphics(false, $"그래픽 최적화 미적용 — libGLESv2: {gles}");
    }

    private void ShowFolders(FolderInfo blob, FolderInfo tex, FolderInfo trace)
    {
        static string Desc(FolderInfo f) => f.Exists ? $"{Wsa.Human(f.Bytes)}, 파일 {f.Files:N0}개" : "없음";
        _blobInfo.Text = Desc(blob);
        _texInfo.Text = Desc(tex);
        _loadingUi = true;
        _chkTrace.Checked = trace.Exists;
        _loadingUi = false;
        _traceInfo.Text = trace.Exists ? $"켜짐 — {Desc(trace)}" : "꺼짐";
        _btnOpenTrace.Enabled = trace.Exists;
    }

    // ================================================================ 캐시

    private Control BuildCacheSection()
    {
        _btnClearBlob.Click += async (_, _) => await ClearCache(Paths.BlobCache, "셰이더 캐시");
        _btnClearTex.Click += async (_, _) => await ClearCache(Paths.TextureCache, "텍스처 캐시");
        _btnCacheRefresh.Click += async (_, _) => await RefreshAllAsync();
        _btnSaveTexMax.Click += (_, _) => SaveIniValues(new() { [IniKeys.TextureCacheMaxMb] = ((long)_numTexMaxCache.Value).ToString() });
        return Stack(
            Grid(("셰이더 캐시 (angle-blob-cache)", Row(_blobInfo, _btnClearBlob)),
                ("텍스처 캐시 (angle-texture-cache)", Row(_texInfo, _btnClearTex))),
            _cacheNote,
            Heading("TEXTURE CACHE LIMIT"),
            Row(Lbl("텍스처 캐시 최대 크기 (MB)"), _numTexMaxCache, _btnSaveTexMax),
            Row(_btnCacheRefresh));
    }

    private async Task ClearCache(string dir, string name)
    {
        if (Wsa.IsRunning())
        {
            _wsaRunning = true;
            UpdateEnabled();
            DarkDialog.Info(DialogOwner, "WSA가 실행 중입니다. 먼저 WSA를 끄세요.", Text);
            return;
        }
        if (!Confirm($"{name}를 비울까요?\n{dir}")) return;
        await RunOp(name + " 비우기", _ =>
        {
            if (Wsa.IsRunning()) { Log("WSA가 실행 중이라 취소했습니다."); return Task.CompletedTask; }
            var (ok, bad) = Wsa.ClearFolder(dir);
            Log($"{name}: {ok}개 지움" + (bad > 0 ? $", {bad}개 실패" : ""));
            return Task.CompletedTask;
        });
    }

    // ================================================================ 설정 (mugimido.ini)

    private Control BuildSettingsSection()
    {
        _btnSaveIni.Click += (_, _) => SaveIniValues(new()
        {
            [IniKeys.DiskCache] = _chkDisk.Checked ? "1" : "0",
            [IniKeys.GuestAstc] = _chkGuestAstc.Checked ? "1" : "0",
            [IniKeys.AstcDecoder] = (string?)_cmbDecoder.SelectedItem ?? "fork",
            [IniKeys.AstcThreads] = ((int)_numThreads.Value).ToString(),
            [IniKeys.TextureCache] = _chkTexCache.Checked ? "1" : "0",
            [IniKeys.TextureCacheMaxMb] = ((long)_numTexMax.Value).ToString(),
            [IniKeys.TextureCacheMinPixels] = ((long)_numMinPixels.Value).ToString(),
        });
        _btnReloadIni.Click += (_, _) => { LoadIniToUi(); Log("mugimido.ini 다시 읽음."); };
        _btnDefaults.Click += (_, _) => { ApplyToUi(IniFile.Parse("")); Log("기본값을 표시했습니다. 저장을 눌러야 적용됩니다."); };
        _chkTrace.CheckedChanged += (_, _) => { if (!_loadingUi) ToggleTrace(_chkTrace.Checked); };
        _btnOpenTrace.Click += (_, _) =>
        {
            if (Directory.Exists(Paths.Trace))
                Process.Start(new ProcessStartInfo("explorer.exe") { ArgumentList = { Paths.Trace }, UseShellExecute = false });
        };

        var note = Note(Theme.AccentText);
        note.Text = "설정은 다음 WSA 시작 때 적용됩니다.";
        return Stack(
            note,
            Heading("SHADERS / ASTC"),
            _chkDisk,
            _chkGuestAstc,
            Grid(("ASTC 디코더 (astc_decoder)", _cmbDecoder),
                ("ASTC 스레드 수 (astc_threads)", _numThreads)),
            Heading("TEXTURE CACHE"),
            _chkTexCache,
            Grid(("텍스처 캐시 최대 MB (texture_cache_max_mb)", _numTexMax),
                ("텍스처 캐시 최소 픽셀 수 (texture_cache_min_pixels)", _numMinPixels)),
            Row(_btnSaveIni, _btnReloadIni, _btnDefaults),
            _envNote,
            Heading("DIAGNOSTICS"),
            _chkTrace,
            Row(_traceInfo, _btnOpenTrace));
    }

    private void ApplyToUi(IniFile ini)
    {
        _chkDisk.Checked = IniFile.ParseBool(ini.Get(IniKeys.DiskCache), true);
        _chkGuestAstc.Checked = IniFile.ParseBool(ini.Get(IniKeys.GuestAstc), true);
        _cmbDecoder.SelectedItem = ini.Get(IniKeys.AstcDecoder) == "gfxstream" ? "gfxstream" : "fork";
        _numThreads.Value = Math.Clamp(IniFile.ParseInt(ini.Get(IniKeys.AstcThreads), 4), 1, 16);
        _chkTexCache.Checked = IniFile.ParseBool(ini.Get(IniKeys.TextureCache), true);
        var max = Math.Clamp(IniFile.ParseInt(ini.Get(IniKeys.TextureCacheMaxMb), 8192), 0, (long)_numTexMax.Maximum);
        _numTexMax.Value = max;
        _numTexMaxCache.Value = max;
        _numMinPixels.Value = Math.Clamp(IniFile.ParseInt(ini.Get(IniKeys.TextureCacheMinPixels), 1048576), 0, (long)_numMinPixels.Maximum);
    }

    private void LoadIniToUi()
    {
        try
        {
            ApplyToUi(IniFile.Load(Paths.Ini));
        }
        catch (Exception e)
        {
            Log("mugimido.ini 읽기 실패: " + e.Message);
        }
        var env = IniKeys.EnvOverrides.Where(k => !string.IsNullOrEmpty(Environment.GetEnvironmentVariable(k.env)))
            .Select(k => $"{k.env}={Environment.GetEnvironmentVariable(k.env)}").ToList();
        _envNote.Text = env.Count > 0 ? "환경 변수가 파일보다 우선합니다: " + string.Join(", ", env) : "";
    }

    private void SaveIniValues(Dictionary<string, string> values)
    {
        try
        {
            var ini = IniFile.Load(Paths.Ini); // re-read so unknown keys/comments edited elsewhere survive
            foreach (var (k, v) in values) ini.Set(k, v);
            ini.Save(Paths.Ini);
            Log("mugimido.ini 저장함. 다음 WSA 시작 때 적용됩니다.");
        }
        catch (Exception e)
        {
            Log("mugimido.ini 저장 실패: " + e.Message);
        }
        LoadIniToUi();
    }

    private void ToggleTrace(bool on)
    {
        try
        {
            if (on)
            {
                Directory.CreateDirectory(Paths.Trace);
                Log("진단 기록 켬 (다음 WSA 시작부터 기록).");
            }
            else if (Directory.Exists(Paths.Trace))
            {
                var info = Wsa.Measure(Paths.Trace);
                if (info.Files > 0 && !Confirm($"angle-trace 폴더와 기록 파일 {info.Files}개({Wsa.Human(info.Bytes)})를 지울까요?"))
                {
                    _loadingUi = true;
                    _chkTrace.Checked = true;
                    _loadingUi = false;
                    return;
                }
                Wsa.ClearFolder(Paths.Trace);
                Directory.Delete(Paths.Trace, false);
                Log("진단 기록 끔 (angle-trace 폴더 삭제).");
            }
        }
        catch (Exception e)
        {
            Log("진단 기록 변경 실패: " + e.Message + (Wsa.IsRunning() ? " (WSA 실행 중에는 파일이 잠겨 있을 수 있습니다)" : ""));
        }
        var t = Wsa.Measure(Paths.Trace);
        ShowFolders(Wsa.Measure(Paths.BlobCache), Wsa.Measure(Paths.TextureCache), t);
    }

    // ================================================================ 관리

    private Control BuildManageSection()
    {
        _txtForkDir.Text = _settings.ForkDllFolder;
        _txtForkDir.Inner.Leave += (_, _) => UpdateForkDir(_txtForkDir.Text);
        _btnBrowse.Click += (_, _) =>
        {
            using var dlg = new FolderBrowserDialog { SelectedPath = _txtForkDir.Text, Description = "포크 DLL 폴더", UseDescriptionForTitle = true };
            if (dlg.ShowDialog(DialogOwner) == DialogResult.OK) { _txtForkDir.Text = dlg.SelectedPath; UpdateForkDir(dlg.SelectedPath); }
        };
        _btnInstall.Click += async (_, _) => await DllOp(install: true);
        _btnRestore.Click += async (_, _) => await DllOp(install: false);

        return Stack(
            Lbl("포크 DLL 폴더"),
            Row(_txtForkDir, _btnBrowse),
            Row(_btnInstall, _btnRestore),
            Desc("설치: 폴더의 libGLESv2.dll, libEGL.dll 을 D:\\WSA-Next 로 복사하고 해시를 확인합니다.\n" +
                 "복원: D:\\GameRunner\\backup 의 .orig 파일로 되돌립니다 (gfxstream_backend.dll 포함).\n" +
                 "WSA가 켜져 있으면 먼저 끕니다.", 0));
    }

    private void UpdateForkDir(string path)
    {
        path = path.Trim();
        if (path.Length == 0) path = Paths.DefaultForkDir;
        if (path == _settings.ForkDllFolder) return;
        _settings.ForkDllFolder = path;
        SaveSettings();
        Log("포크 DLL 폴더: " + path);
        _ = RefreshAllAsync();
    }

    private void SaveSettings()
    {
        if (_preview) return;
        try { _settings.Save(); }
        catch (Exception e) { Log("launcher.json 저장 실패: " + e.Message); }
    }

    private async Task DllOp(bool install)
    {
        UpdateForkDir(_txtForkDir.Text);
        var forkDir = _settings.ForkDllFolder;
        var what = install ? "포크 DLL 설치" : "원본 복원";

        // Warn before overwriting a DLL that is neither the fork build nor the original.
        var states = await Task.Run(() => new[] { Wsa.DllState(Paths.Gles, forkDir), Wsa.DllState(Paths.Egl, forkDir) });
        if (states.Contains("알 수 없음") &&
            !Confirm($"지금 설치된 DLL이 포크판도 원본도 아닙니다 (libGLESv2: {states[0]}, libEGL: {states[1]}).\n덮어쓰고 {what}할까요?"))
            return;

        var running = Wsa.IsRunning();
        if (running && !Confirm($"{what}하려면 WSA를 꺼야 합니다. 게임도 종료됩니다.\nWSA를 끄고 계속할까요?")) return;
        if (!running && !Confirm($"{what}할까요?")) return;

        await RunOp(what, async ct =>
        {
            if (Wsa.IsRunning() && !await StopAndReport(ct))
            {
                Log("WSA가 꺼지지 않아 중단했습니다.");
                return;
            }
            if (install) Wsa.InstallFork(forkDir, Log);
            else Wsa.RestoreOriginal(Log);
        });
    }

    // ================================================================ 런처 (background picture)

    private Control BuildLauncherSection()
    {
        _bgPath.MaximumSize = new Size(Theme.Px(500), 0);
        _btnBgBrowse.Click += (_, _) =>
        {
            using var dlg = new OpenFileDialog
            {
                Title = "배경 이미지",
                Filter = "이미지 (*.png;*.jpg;*.jpeg;*.bmp;*.gif)|*.png;*.jpg;*.jpeg;*.bmp;*.gif|모든 파일 (*.*)|*.*",
                CheckFileExists = true,
            };
            var cur = _settings.BackgroundImage;
            if (!string.IsNullOrEmpty(cur) && Directory.Exists(Path.GetDirectoryName(cur))) dlg.InitialDirectory = Path.GetDirectoryName(cur);
            if (dlg.ShowDialog(DialogOwner) != DialogResult.OK) return;
            var pic = LoadPicture(dlg.FileName, log: true);
            if (pic == null) return;
            var old = _view.Picture;
            _view.Picture = pic;
            old?.Dispose();
            _settings.BackgroundImage = dlg.FileName;
            SaveSettings();
            ShowBgPath();
            Log("배경 이미지: " + dlg.FileName);
        };
        _btnBgClear.Click += (_, _) =>
        {
            var old = _view.Picture;
            _view.Picture = null;
            old?.Dispose();
            _settings.BackgroundImage = null;
            SaveSettings();
            ShowBgPath();
            Log("배경 이미지 지움 (기본 배경).");
        };

        return Stack(
            Heading("BACKGROUND"),
            Lbl("배경 이미지"),
            _bgPath,
            Row(_btnBgBrowse, _btnBgClear),
            Desc("메인 화면 뒤에 어둡게 깔립니다. 파일은 복사하지 않고 경로만 launcher.json 에 저장합니다.", 0));
    }

    private void ShowBgPath()
    {
        var p = _settings.BackgroundImage;
        _bgPath.Text = string.IsNullOrEmpty(p) ? "없음 — 기본 배경" : File.Exists(p) ? p : p + "  (파일 없음)";
        _bgPath.ForeColor = !string.IsNullOrEmpty(p) && !File.Exists(p) ? Theme.Warning : Theme.Text;
        _btnBgClear.Enabled = !string.IsNullOrEmpty(p);
    }

    /// <summary>Loads a copy (the file is not kept open). Large pictures are shrunk to save memory.</summary>
    private Image? LoadPicture(string? path, bool log)
    {
        if (string.IsNullOrEmpty(path) || !File.Exists(path)) return null;
        try
        {
            using var fs = File.OpenRead(path);
            using var img = Image.FromStream(fs);
            var max = 2560f;
            var k = Math.Min(1f, max / Math.Max(img.Width, img.Height));
            return new Bitmap(img, Math.Max(1, (int)(img.Width * k)), Math.Max(1, (int)(img.Height * k)));
        }
        catch (Exception e)
        {
            if (log) Log("배경 이미지를 열 수 없습니다: " + e.Message);
            return null;
        }
    }
}
