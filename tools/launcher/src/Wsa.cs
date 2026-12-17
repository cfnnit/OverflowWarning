using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text.RegularExpressions;

namespace Mugimido;

internal enum ServiceState { Unknown = 0, Stopped = 1, StartPending = 2, StopPending = 3, Running = 4, ContinuePending = 5, PausePending = 6, Paused = 7, Missing = 100 }

internal sealed record ServiceInfo(ServiceState State, int Pid);

internal sealed record StatusInfo(bool Running, ServiceInfo Service, string Gles, string Egl, string Gfx, string Version);

internal sealed record FolderInfo(bool Exists, long Bytes, int Files);

internal enum StopOutcome { Stopped, StopPending, StillRunning }

/// <summary>WSA control, status and file management. Every method here may run on a background thread.</summary>
internal static class Wsa
{
    // ---------------------------------------------------------------- processes / service

    public static bool IsRunning() => ProcessExists("vmmemWSA") || ProcessExists("WsaClient");

    private static bool ProcessExists(string name)
    {
        var ps = Process.GetProcessesByName(name);
        foreach (var p in ps) p.Dispose();
        return ps.Length > 0;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct SERVICE_STATUS_PROCESS
    {
        public uint dwServiceType, dwCurrentState, dwControlsAccepted, dwWin32ExitCode, dwServiceSpecificExitCode,
            dwCheckPoint, dwWaitHint, dwProcessId, dwServiceFlags;
    }

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr OpenSCManagerW(string? machine, string? database, uint access);

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr OpenServiceW(IntPtr scm, string name, uint access);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool QueryServiceStatusEx(IntPtr service, int infoLevel, out SERVICE_STATUS_PROCESS status,
        int size, out int needed);

    [DllImport("advapi32.dll")]
    private static extern bool CloseServiceHandle(IntPtr h);

    public static ServiceInfo QueryService(string name = "WsaService")
    {
        var scm = OpenSCManagerW(null, null, 0x0001 /* SC_MANAGER_CONNECT */);
        if (scm == IntPtr.Zero) return new ServiceInfo(ServiceState.Unknown, 0);
        try
        {
            var svc = OpenServiceW(scm, name, 0x0004 /* SERVICE_QUERY_STATUS */);
            if (svc == IntPtr.Zero)
                return new ServiceInfo(Marshal.GetLastWin32Error() == 1060 ? ServiceState.Missing : ServiceState.Unknown, 0);
            try
            {
                return QueryServiceStatusEx(svc, 0, out var st, Marshal.SizeOf<SERVICE_STATUS_PROCESS>(), out _)
                    ? new ServiceInfo((ServiceState)st.dwCurrentState, (int)st.dwProcessId)
                    : new ServiceInfo(ServiceState.Unknown, 0);
            }
            finally { CloseServiceHandle(svc); }
        }
        finally { CloseServiceHandle(scm); }
    }

    public static string ServiceText(ServiceState s) => s switch
    {
        ServiceState.Stopped => "중지됨",
        ServiceState.Running => "실행 중",
        ServiceState.StartPending => "시작 중",
        ServiceState.StopPending => "중지 중(StopPending)",
        ServiceState.Missing => "없음",
        _ => s.ToString(),
    };

    // ---------------------------------------------------------------- hashes / DLL state

    public static string? Sha256(string path)
    {
        if (!File.Exists(path)) return null;
        using var f = File.Open(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
        return Convert.ToHexString(SHA256.HashData(f));
    }

    /// <summary>"포크판" / "원본" / "알 수 없음" / "없음" for libGLESv2.dll or libEGL.dll.</summary>
    public static string DllState(string name, string forkDir)
    {
        var installed = Sha256(Paths.Installed(name));
        if (installed == null) return "없음";
        if (installed == Sha256(Path.Combine(forkDir, name))) return "포크판";
        if (installed == Sha256(Paths.Orig(name))) return "원본";
        return "알 수 없음";
    }

    public static string GfxState()
    {
        var installed = Sha256(Paths.Installed(Paths.Gfx));
        if (installed == null) return "없음";
        var orig = Sha256(Paths.Orig(Paths.Gfx));
        if (orig == null) return "알 수 없음 (백업 없음)";
        return installed == orig ? "원본" : "수정됨";
    }

    public static async Task<string> VersionAsync(CancellationToken ct)
    {
        var exe = Paths.WsaNextExe;
        if (!File.Exists(exe)) return "WSA-Next.exe 없음";
        string? front = null, package = null;
        try
        {
            var r = await ProcRunner.RunAsync(exe, new[] { "status" }, TimeSpan.FromSeconds(30), ct);
            foreach (var raw in r.StdOut.Split('\n'))
            {
                var line = raw.Trim();
                var m = Regex.Match(line, @"^WSA-Next version\s+(.+)$");
                if (m.Success) front = m.Groups[1].Value.Trim();
                m = Regex.Match(line, @"^WSA package\s+(.+)$");
                if (m.Success) package = m.Groups[1].Value.Trim();
            }
        }
        catch (OperationCanceledException) { throw; }
        catch
        {
            // fall back to the file version
        }
        front ??= FileVersionInfo.GetVersionInfo(exe).ProductVersion ?? "?";
        return package != null ? $"{front} / 패키지 {package}" : front;
    }

    public static async Task<StatusInfo> StatusAsync(string forkDir, CancellationToken ct)
    {
        var running = IsRunning();
        var svc = QueryService();
        var gles = DllState(Paths.Gles, forkDir);
        var egl = DllState(Paths.Egl, forkDir);
        var gfx = GfxState();
        var version = await VersionAsync(ct);
        return new StatusInfo(running, svc, gles, egl, gfx, version);
    }

    // ---------------------------------------------------------------- folders

    public static FolderInfo Measure(string dir)
    {
        if (!Directory.Exists(dir)) return new FolderInfo(false, 0, 0);
        long bytes = 0;
        var files = 0;
        try
        {
            foreach (var f in new DirectoryInfo(dir).EnumerateFiles("*", new EnumerationOptions
                     { RecurseSubdirectories = true, IgnoreInaccessible = true, AttributesToSkip = FileAttributes.ReparsePoint }))
            {
                bytes += f.Length;
                files++;
            }
        }
        catch
        {
            // partial result is fine for display
        }
        return new FolderInfo(true, bytes, files);
    }

    public static string Human(long bytes)
    {
        string[] u = { "B", "KB", "MB", "GB", "TB" };
        double v = bytes;
        var i = 0;
        while (v >= 1024 && i < u.Length - 1) { v /= 1024; i++; }
        return i == 0 ? $"{bytes} B" : $"{v:0.0} {u[i]}";
    }

    /// <summary>Deletes the contents of one of the launcher-owned data folders (keeps the folder).</summary>
    public static (int deleted, int failed) ClearFolder(string dir)
    {
        var allowed = new[] { Paths.BlobCache, Paths.TextureCache, Paths.Trace };
        if (!allowed.Any(a => string.Equals(Path.GetFullPath(a), Path.GetFullPath(dir), StringComparison.OrdinalIgnoreCase)))
            throw new InvalidOperationException("허용되지 않은 폴더: " + dir);
        if (!Directory.Exists(dir)) return (0, 0);
        int ok = 0, bad = 0;
        var root = new DirectoryInfo(dir);
        foreach (var f in root.EnumerateFiles())
        {
            try { f.Attributes = FileAttributes.Normal; f.Delete(); ok++; } catch { bad++; }
        }
        foreach (var d in root.EnumerateDirectories())
        {
            try
            {
                if (d.Attributes.HasFlag(FileAttributes.ReparsePoint)) d.Delete(false);
                else d.Delete(true);
                ok++;
            }
            catch { bad++; }
        }
        return (ok, bad);
    }

    // ---------------------------------------------------------------- stop

    public static async Task<(StopOutcome outcome, int pid)> StopAsync(Action<string> log, CancellationToken ct)
    {
        if (!IsRunning() && QueryService().State is ServiceState.Stopped or ServiceState.Missing)
        {
            log("WSA는 이미 꺼져 있습니다.");
            return (StopOutcome.Stopped, 0);
        }
        log("WSA 끄는 중… (WsaClient /shutdown)");
        try
        {
            var r = await ProcRunner.RunAsync(Paths.WsaClientAlias, new[] { "/shutdown" }, TimeSpan.FromSeconds(60), ct);
            if (r.TimedOut) log("WsaClient /shutdown 이 60초 안에 끝나지 않았습니다.");
        }
        catch (OperationCanceledException) { throw; }
        catch (Exception e)
        {
            log("WsaClient 실행 실패: " + e.Message);
        }

        var sw = Stopwatch.StartNew();
        ServiceInfo svc = QueryService();
        while (sw.Elapsed < TimeSpan.FromSeconds(90))
        {
            svc = QueryService();
            var procs = IsRunning();
            if (!procs && svc.State is ServiceState.Stopped or ServiceState.Missing)
            {
                log($"WSA 꺼짐 ({sw.Elapsed.TotalSeconds:0}초).");
                return (StopOutcome.Stopped, 0);
            }
            await Task.Delay(1000, ct);
        }
        if (svc.State == ServiceState.StopPending)
        {
            log($"WsaService 가 StopPending 상태에 멈춰 있습니다 (PID {svc.Pid}).");
            return (StopOutcome.StopPending, svc.Pid);
        }
        log($"WSA가 아직 꺼지지 않았습니다 (서비스: {ServiceText(svc.State)}, 프로세스 남음: {IsRunning()}).");
        return (StopOutcome.StillRunning, svc.Pid);
    }

    // ---------------------------------------------------------------- start (port of play.ps1)

    private static Task<ProcResult> Adb(CancellationToken ct, int timeoutSec, params string[] args) =>
        ProcRunner.RunAsync(Paths.Adb, args, TimeSpan.FromSeconds(timeoutSec), ct);

    private static Task<ProcResult> Shell(CancellationToken ct, int timeoutSec, string script) =>
        Adb(ct, timeoutSec, "-s", Paths.Serial, "shell", script);

    private static async Task<bool> WaitBoot(Action<string> log, CancellationToken ct, bool allowLaunchFallback)
    {
        var launched = false;
        for (var i = 0; i < 60; i++)
        {
            await Adb(ct, 20, "connect", Paths.Serial);
            var b = await Adb(ct, 15, "-s", Paths.Serial, "shell", "getprop", "sys.boot_completed");
            if (b.Out == "1") return true;
            if (i > 0 && i % 5 == 0) log($"Android 부팅 기다리는 중… ({i * 3}초)");
            if (allowLaunchFallback && !launched && i == 10 && !ProcessExists("vmmemWSA") && File.Exists(Paths.WsaNextExe))
            {
                launched = true;
                log("adb connect 로 시작되지 않아 WSA-Next.exe launch 를 실행합니다.");
                try
                {
                    await ProcRunner.RunAsync(Paths.WsaNextExe, new[] { "launch" }, TimeSpan.FromSeconds(60), ct, killOnTimeout: false);
                }
                catch (OperationCanceledException) { throw; }
                catch (Exception e) { log("WSA-Next.exe launch 실패: " + e.Message); }
            }
            await Task.Delay(3000, ct);
        }
        return false;
    }

    private static async Task<bool> Root(bool on, Action<string> log, CancellationToken ct)
    {
        await Adb(ct, 30, "-s", Paths.Serial, on ? "root" : "unroot");
        await Task.Delay(4000, ct);
        return await WaitBoot(log, ct, false);
    }

    public static async Task<bool> StartGameAsync(bool fourCores, bool audioBoost, Action<string> log, CancellationToken ct)
    {
        if (!File.Exists(Paths.Adb)) { log("adb.exe 없음: " + Paths.Adb); return false; }
        if (fourCores && !File.Exists(Paths.CpuInfoSrc)) { log("파일 없음: " + Paths.CpuInfoSrc); return false; }

        log(IsRunning() ? "WSA 실행 중. 연결 중…" : "WSA 시작 중…");
        // adb connect also starts Android when it is not running (WSA-Next's relay).
        if (!await WaitBoot(log, ct, true))
        {
            log("Android가 시작되지 않았습니다. 개발자 모드가 켜져 있나요? (WSA-Next.exe developer-mode on)");
            return false;
        }
        log("Android 준비됨.");

        await Shell(ct, 30, $"am force-stop {Paths.Package}");

        const string cpuCount = "grep -c processor /system/etc/cpuinfo.arm64.txt";
        if (fourCores)
        {
            var now = (await Shell(ct, 15, cpuCount)).Out;
            if (now != Paths.Cores.ToString())
            {
                log("4코어 cpuinfo 적용 중 (adb root)…");
                if (!await Root(true, log, ct)) { log("root 후 adb가 돌아오지 않았습니다."); return false; }
                var remote = $"/data/local/tmp/cpuinfo.arm64.{Paths.Cores}.txt";
                await Adb(ct, 60, "-s", Paths.Serial, "push", Paths.CpuInfoSrc, remote);
                await Shell(ct, 30,
                    $"chmod 644 {remote}; chcon u:object_r:system_file:s0 {remote}; " +
                    $"nsenter -t 1 -m -- mount --bind {remote} /system/etc/cpuinfo.arm64.txt");
                await Root(false, log, ct);
            }
        }
        var count = (await Shell(ct, 15, cpuCount)).Out;
        log($"ARM cpuinfo 프로세서 수: {count}");

        log("게임 시작…");
        var start = await Shell(ct, 30, $"am start -n {Paths.Activity}");
        if (start.All.Contains("Error", StringComparison.OrdinalIgnoreCase)) log(start.All);

        await Task.Delay(12000, ct);
        var line = (await Shell(ct, 20, "logcat -d | grep 'SystemInfo CPU' | tail -1")).Out;
        if (line.Length > 0) log(Regex.Replace(line, @"^.*Unity\s+:\s*", "Unity: "));

        if (audioBoost)
        {
            log("소리 스레드 우선순위 올리는 중 (adb root)…");
            if (await Root(true, log, ct))
            {
                var done = "";
                var sw = Stopwatch.StartNew();
                var script =
                    $"p=$(pidof {Paths.Package}); for d in /proc/$p/task/*; do n=$(cat $d/comm 2>/dev/null); " +
                    "case \"$n\" in NativeThread|AudioTrack) chrt -f -p ${d##*/} 2 >/dev/null 2>&1; " +
                    "echo $n=$(awk '{print $41}' $d/stat);; esac; done";
                while (!done.Contains("NativeThread") && sw.Elapsed < TimeSpan.FromSeconds(60))
                {
                    await Task.Delay(2000, ct);
                    done = string.Join(' ', (await Shell(ct, 20, script)).StdOut
                        .Split('\n', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries));
                }
                log(done.Contains("NativeThread")
                    ? $"소리 스레드 (1 = 실시간): {done}"
                    : "NativeThread 를 60초 안에 찾지 못했습니다. " + done);
                await Root(false, log, ct);
            }
            else
            {
                log("root 후 adb가 돌아오지 않았습니다.");
            }
        }
        log("완료.");
        return true;
    }

    // ---------------------------------------------------------------- DLL install / restore

    private static bool CopyVerified(string src, string name, Action<string> log)
    {
        var dst = Paths.Installed(name);
        var want = Sha256(src);
        if (want == null) { log("원본 파일 없음: " + src); return false; }
        if (Sha256(dst) == want) { log($"{name}: 이미 같음."); return true; }
        try
        {
            File.Copy(src, dst, overwrite: true);
        }
        catch (Exception e)
        {
            log($"{name}: 복사 실패 — {e.Message}");
            return false;
        }
        var got = Sha256(dst);
        if (got != want) { log($"{name}: 해시가 다릅니다! ({got})"); return false; }
        log($"{name}: 복사 및 확인 완료.");
        return true;
    }

    public static bool InstallFork(string forkDir, Action<string> log)
    {
        if (IsRunning()) { log("WSA가 실행 중이라 설치할 수 없습니다."); return false; }
        foreach (var n in new[] { Paths.Gles, Paths.Egl })
            if (!File.Exists(Path.Combine(forkDir, n))) { log("포크 DLL 없음: " + Path.Combine(forkDir, n)); return false; }
        var ok = true;
        foreach (var n in new[] { Paths.Gles, Paths.Egl })
            ok &= CopyVerified(Path.Combine(forkDir, n), n, log);
        log(ok ? "포크 DLL 설치 완료." : "포크 DLL 설치 중 문제가 있었습니다.");
        return ok;
    }

    public static bool RestoreOriginal(Action<string> log)
    {
        if (IsRunning()) { log("WSA가 실행 중이라 복원할 수 없습니다."); return false; }
        foreach (var n in new[] { Paths.Gles, Paths.Egl, Paths.Gfx })
            if (!File.Exists(Paths.Orig(n))) { log("백업 없음: " + Paths.Orig(n)); return false; }
        var ok = true;
        foreach (var n in new[] { Paths.Gles, Paths.Egl, Paths.Gfx })
            ok &= CopyVerified(Paths.Orig(n), n, log);
        log(ok ? "원본 복원 완료." : "원본 복원 중 문제가 있었습니다.");
        return ok;
    }
}
