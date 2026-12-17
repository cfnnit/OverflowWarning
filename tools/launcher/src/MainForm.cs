using System.Diagnostics;

namespace Mugimido;

internal sealed class MainForm : Form
{
    private readonly LauncherSettings _settings = LauncherSettings.Load();
    private readonly CancellationTokenSource _closing = new();
    private bool _busy;
    private bool _wsaRunning = true; // assume running until the first status refresh says otherwise
    private bool _loadingUi;

    // shared
    private readonly TextBox _log = new() { Multiline = true, ReadOnly = true, ScrollBars = ScrollBars.Vertical, Dock = DockStyle.Fill, BackColor = SystemColors.Window };
    private readonly Label _statusLine = new() { Dock = DockStyle.Bottom, Height = 24, TextAlign = ContentAlignment.MiddleLeft, Text = "준비" };
    private readonly List<Control> _actionButtons = new();

    // 시작
    private readonly Button _btnStart = Btn("게임 시작", 140, 40);
    private readonly Button _btnStop = Btn("WSA 끄기", 140, 40);
    private readonly CheckBox _chkCores = Chk("4코어로 인식");
    private readonly CheckBox _chkAudio = Chk("소리 스레드 우선순위");

    // 상태
    private readonly Label _stWsa = Val(), _stService = Val(), _stGles = Val(), _stEgl = Val(), _stGfx = Val(), _stVersion = Val();
    private readonly Button _btnRefresh = Btn("새로 고침");

    // 캐시
    private readonly Label _blobInfo = Val(), _texInfo = Val(), _cacheNote = Val();
    private readonly Button _btnClearBlob = Btn("비우기"), _btnClearTex = Btn("비우기"), _btnCacheRefresh = Btn("새로 고침");
    private readonly NumericUpDown _numTexMaxCache = Num(0, 10_000_000, 8192);
    private readonly Button _btnSaveTexMax = Btn("저장");

    // 설정
    private readonly CheckBox _chkDisk = Chk("셰이더 디스크 캐시 (disk_cache)");
    private readonly CheckBox _chkGuestAstc = Chk("게스트 ASTC (guest_astc)");
    private readonly ComboBox _cmbDecoder = new() { DropDownStyle = ComboBoxStyle.DropDownList, Width = 120 };
    private readonly NumericUpDown _numThreads = Num(1, 16, 4);
    private readonly CheckBox _chkTexCache = Chk("텍스처 캐시 (texture_cache)");
    private readonly NumericUpDown _numTexMax = Num(0, 10_000_000, 8192);
    private readonly NumericUpDown _numMinPixels = Num(0, 1_000_000_000, 1048576);
    private readonly Button _btnSaveIni = Btn("저장"), _btnReloadIni = Btn("다시 읽기"), _btnDefaults = Btn("기본값");
    private readonly CheckBox _chkTrace = Chk("진단 기록 (angle-trace 폴더)");
    private readonly Label _traceInfo = Val(), _envNote = Val();
    private readonly Button _btnOpenTrace = Btn("폴더 열기");

    // 관리
    private readonly TextBox _txtForkDir = new() { Width = 360 };
    private readonly Button _btnBrowse = Btn("찾아보기…");
    private readonly Button _btnInstall = Btn("포크 DLL 설치", 140, 34), _btnRestore = Btn("원본 복원", 140, 34);

    public MainForm()
    {
        Text = "무기미도 런처";
        Font = new Font("Malgun Gothic", 9f);
        AutoScaleMode = AutoScaleMode.Font;
        ClientSize = new Size(640, 720);
        MinimumSize = new Size(560, 520);
        StartPosition = FormStartPosition.CenterScreen;
        try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch { /* default icon */ }

        var tabs = new TabControl { Dock = DockStyle.Fill };
        tabs.TabPages.Add(BuildStartTab());
        tabs.TabPages.Add(BuildStatusTab());
        tabs.TabPages.Add(BuildCacheTab());
        tabs.TabPages.Add(BuildSettingsTab());
        tabs.TabPages.Add(BuildManageTab());

        var split = new SplitContainer { Dock = DockStyle.Fill, Orientation = Orientation.Horizontal, FixedPanel = FixedPanel.Panel2 };
        split.Panel1.Controls.Add(tabs);
        split.Panel2.Controls.Add(_log);
        Controls.Add(split);
        Controls.Add(_statusLine);
        Load += (_, _) =>
        {
            split.SplitterDistance = Math.Max(200, split.Height - 150);
            LoadIniToUi();
            _ = RefreshAllAsync();
        };
        FormClosing += OnClosing;

        _actionButtons.AddRange(new Control[] { _btnStart, _btnStop, _btnInstall, _btnRestore, _btnClearBlob, _btnClearTex });
    }

    // ================================================================ small UI helpers

    private static Button Btn(string text, int w = 0, int h = 0)
    {
        var b = new Button { Text = text, AutoSize = w == 0, Margin = new Padding(4) };
        if (w > 0) b.Size = new Size(w, h);
        return b;
    }

    private static CheckBox Chk(string text) => new() { Text = text, AutoSize = true, Margin = new Padding(4, 6, 4, 4) };
    private static Label Val() => new() { AutoSize = true, Margin = new Padding(4, 8, 4, 4) };
    private static Label Lbl(string text) => new() { Text = text, AutoSize = true, Margin = new Padding(4, 8, 4, 4) };

    private static NumericUpDown Num(int min, int max, int value) =>
        new() { Minimum = min, Maximum = max, Value = value, Width = 120, ThousandsSeparator = true, Margin = new Padding(4) };

    private static FlowLayoutPanel Row(params Control[] cs)
    {
        var p = new FlowLayoutPanel { AutoSize = true, FlowDirection = FlowDirection.LeftToRight, WrapContents = false, Margin = new Padding(0) };
        p.Controls.AddRange(cs);
        return p;
    }

    private static TabPage Page(string title, params Control[] rows)
    {
        var flow = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown, WrapContents = false, AutoScroll = true, Padding = new Padding(8) };
        flow.Controls.AddRange(rows);
        var page = new TabPage(title);
        page.Controls.Add(flow);
        return page;
    }

    private static TableLayoutPanel Grid(params (string label, Control value)[] rows)
    {
        var t = new TableLayoutPanel { AutoSize = true, ColumnCount = 2, Margin = new Padding(0, 4, 0, 4) };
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
            _statusLine.Text = msg;
        }
        if (IsDisposed) return;
        if (InvokeRequired) { try { BeginInvoke(Append); } catch { /* closing */ } }
        else Append();
    }

    private bool Confirm(string text) =>
        MessageBox.Show(this, text, Text, MessageBoxButtons.YesNo, MessageBoxIcon.Question, MessageBoxDefaultButton.Button2) == DialogResult.Yes;

    private void UpdateEnabled()
    {
        foreach (var c in _actionButtons) c.Enabled = !_busy;
        _btnClearBlob.Enabled = _btnClearTex.Enabled = !_busy && !_wsaRunning;
        _cacheNote.Text = _wsaRunning ? "WSA 실행 중에는 비울 수 없습니다." : "";
        _btnRefresh.Enabled = _btnCacheRefresh.Enabled = !_busy;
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
        if (_busy && !Confirm("작업이 진행 중입니다. 중단하고 닫을까요?"))
        {
            e.Cancel = true;
            return;
        }
        _closing.Cancel();
    }

    // ================================================================ 시작

    private TabPage BuildStartTab()
    {
        _chkCores.Checked = _settings.FourCores;
        _chkAudio.Checked = _settings.AudioPriority;
        _chkCores.CheckedChanged += (_, _) => { _settings.FourCores = _chkCores.Checked; SaveSettings(); };
        _chkAudio.CheckedChanged += (_, _) => { _settings.AudioPriority = _chkAudio.Checked; SaveSettings(); };
        _btnStart.Font = new Font(Font.FontFamily, 11f, FontStyle.Bold);
        _btnStart.Click += async (_, _) =>
        {
            bool cores = _chkCores.Checked, audio = _chkAudio.Checked;
            await RunOp("게임 시작", ct => Wsa.StartGameAsync(cores, audio, Log, ct));
        };
        _btnStop.Click += async (_, _) => await StopWsaOp();

        return Page("시작",
            Row(_btnStart, _btnStop),
            Lbl("옵션"),
            _chkCores,
            Lbl("    Android 앱에 프로세서가 4개로 보이게 합니다 (WSA가 꺼지면 사라짐)."),
            _chkAudio,
            Lbl("    게임 시작 후 소리 스레드를 실시간 우선순위로 올립니다 (최대 60초 기다림)."));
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
        using var f = new Form
        {
            Text = "WSA가 완전히 꺼지지 않았습니다", Font = Font, FormBorderStyle = FormBorderStyle.FixedDialog,
            StartPosition = FormStartPosition.CenterParent, MinimizeBox = false, MaximizeBox = false, AutoSize = true,
            AutoSizeMode = AutoSizeMode.GrowAndShrink, Padding = new Padding(10),
        };
        var box = new TextBox { Text = cmd, ReadOnly = true, Width = 360, Font = new Font(FontFamily.GenericMonospace, 10f) };
        var copy = Btn("복사");
        copy.Click += (_, _) => { try { Clipboard.SetText(cmd); } catch { /* ignore */ } };
        var ok = Btn("닫기");
        ok.DialogResult = DialogResult.OK;
        var flow = new FlowLayoutPanel { FlowDirection = FlowDirection.TopDown, AutoSize = true, WrapContents = false };
        flow.Controls.Add(Lbl("WsaService 가 StopPending 상태입니다.\n관리자 명령 프롬프트에서 아래 명령을 실행하세요:"));
        flow.Controls.Add(Row(box, copy));
        flow.Controls.Add(ok);
        f.Controls.Add(flow);
        f.AcceptButton = ok;
        f.ShowDialog(this);
    }

    // ================================================================ 상태

    private TabPage BuildStatusTab()
    {
        _btnRefresh.Click += async (_, _) => await RefreshAllAsync();
        return Page("상태",
            Grid(("WSA", _stWsa), ("WsaService", _stService), ("libGLESv2.dll", _stGles), ("libEGL.dll", _stEgl),
                ("gfxstream_backend.dll", _stGfx), ("WSA-Next 버전", _stVersion)),
            _btnRefresh);
    }

    private bool _refreshing;

    private async Task RefreshAllAsync()
    {
        if (_refreshing || IsDisposed) return;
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
            UpdateEnabled();
        }
        catch (OperationCanceledException) { }
        catch (Exception e) { Log("상태 읽기 실패: " + e.Message); }
        finally { _refreshing = false; }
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

    private TabPage BuildCacheTab()
    {
        _btnClearBlob.Click += async (_, _) => await ClearCache(Paths.BlobCache, "셰이더 캐시");
        _btnClearTex.Click += async (_, _) => await ClearCache(Paths.TextureCache, "텍스처 캐시");
        _btnCacheRefresh.Click += async (_, _) => await RefreshAllAsync();
        _btnSaveTexMax.Click += (_, _) => SaveIniValues(new() { [IniKeys.TextureCacheMaxMb] = ((long)_numTexMaxCache.Value).ToString() });
        return Page("캐시",
            Grid(("셰이더 캐시 (angle-blob-cache)", Row(_blobInfo, _btnClearBlob)),
                ("텍스처 캐시 (angle-texture-cache)", Row(_texInfo, _btnClearTex))),
            _cacheNote,
            Row(Lbl("텍스처 캐시 최대 크기 (MB)"), _numTexMaxCache, _btnSaveTexMax),
            _btnCacheRefresh);
    }

    private async Task ClearCache(string dir, string name)
    {
        if (Wsa.IsRunning())
        {
            _wsaRunning = true;
            UpdateEnabled();
            MessageBox.Show(this, "WSA가 실행 중입니다. 먼저 WSA를 끄세요.", Text);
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

    private TabPage BuildSettingsTab()
    {
        _cmbDecoder.Items.AddRange(new object[] { "fork", "gfxstream" });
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

        var note = Lbl("설정은 다음 WSA 시작 때 적용됩니다.");
        note.ForeColor = Color.DarkBlue;
        _envNote.ForeColor = Color.DarkRed;
        return Page("설정",
            note,
            _chkDisk,
            _chkGuestAstc,
            Grid(("ASTC 디코더 (astc_decoder)", _cmbDecoder),
                ("ASTC 스레드 수 (astc_threads)", _numThreads)),
            _chkTexCache,
            Grid(("텍스처 캐시 최대 MB (texture_cache_max_mb)", _numTexMax),
                ("텍스처 캐시 최소 픽셀 수 (texture_cache_min_pixels)", _numMinPixels)),
            Row(_btnSaveIni, _btnReloadIni, _btnDefaults),
            _envNote,
            Lbl(" "),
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

    private TabPage BuildManageTab()
    {
        _txtForkDir.Text = _settings.ForkDllFolder;
        _txtForkDir.Leave += (_, _) => UpdateForkDir(_txtForkDir.Text);
        _btnBrowse.Click += (_, _) =>
        {
            using var dlg = new FolderBrowserDialog { SelectedPath = _txtForkDir.Text, Description = "포크 DLL 폴더", UseDescriptionForTitle = true };
            if (dlg.ShowDialog(this) == DialogResult.OK) { _txtForkDir.Text = dlg.SelectedPath; UpdateForkDir(dlg.SelectedPath); }
        };
        _btnInstall.Click += async (_, _) => await DllOp(install: true);
        _btnRestore.Click += async (_, _) => await DllOp(install: false);

        return Page("관리",
            Lbl("포크 DLL 폴더"),
            Row(_txtForkDir, _btnBrowse),
            Row(_btnInstall, _btnRestore),
            Lbl("설치: 폴더의 libGLESv2.dll, libEGL.dll 을 D:\\WSA-Next 로 복사하고 해시를 확인합니다.\n" +
                "복원: D:\\GameRunner\\backup 의 .orig 파일로 되돌립니다 (gfxstream_backend.dll 포함).\n" +
                "WSA가 켜져 있으면 먼저 끕니다."));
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
}
