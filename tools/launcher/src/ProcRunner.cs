using System.Diagnostics;
using System.Text;

namespace Mugimido;

internal sealed record ProcResult(int ExitCode, string StdOut, string StdErr, bool TimedOut)
{
    public string Out => StdOut.Trim();
    public string All => (StdOut + StdErr).Trim();
}

/// <summary>Runs an executable with an argument list (no shell), captures output, enforces a timeout.</summary>
internal static class ProcRunner
{
    public static async Task<ProcResult> RunAsync(string exe, IEnumerable<string> args, TimeSpan timeout,
        CancellationToken ct, bool killOnTimeout = true)
    {
        var psi = new ProcessStartInfo(exe)
        {
            UseShellExecute = false,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            RedirectStandardInput = true,
            CreateNoWindow = true,
            StandardOutputEncoding = Encoding.UTF8,
            StandardErrorEncoding = Encoding.UTF8,
        };
        foreach (var a in args) psi.ArgumentList.Add(a);

        var stdout = new StringBuilder();
        var stderr = new StringBuilder();
        var outDone = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var errDone = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var exited = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);

        using var p = new Process { StartInfo = psi, EnableRaisingEvents = true };
        p.OutputDataReceived += (_, e) => { if (e.Data == null) outDone.TrySetResult(); else lock (stdout) stdout.AppendLine(e.Data); };
        p.ErrorDataReceived += (_, e) => { if (e.Data == null) errDone.TrySetResult(); else lock (stderr) stderr.AppendLine(e.Data); };
        p.Exited += (_, _) => exited.TrySetResult();

        p.Start();
        try { p.StandardInput.Close(); } catch { /* ignore */ }
        p.BeginOutputReadLine();
        p.BeginErrorReadLine();

        var timedOut = false;
        var delay = Task.Delay(timeout, ct);
        var first = await Task.WhenAny(exited.Task, delay).ConfigureAwait(false);
        if (first != exited.Task)
        {
            timedOut = true;
            if (killOnTimeout)
            {
                try { p.Kill(); } catch { /* already gone */ }
            }
            ct.ThrowIfCancellationRequested();
        }
        else
        {
            // A child that inherited the pipes (e.g. the adb server daemon) can keep them open:
            // give the readers a short grace period instead of waiting for EOF forever.
            await Task.WhenAny(Task.WhenAll(outDone.Task, errDone.Task), Task.Delay(1500, CancellationToken.None))
                .ConfigureAwait(false);
        }

        int code;
        try { code = p.HasExited ? p.ExitCode : -1; } catch { code = -1; }
        string o, e2;
        lock (stdout) o = stdout.ToString();
        lock (stderr) e2 = stderr.ToString();
        return new ProcResult(code, o, e2, timedOut);
    }
}
