using System.Text.Json;

namespace Mugimido;

/// <summary>Launcher-only settings, stored in %LOCALAPPDATA%\WSA-Next\launcher.json.</summary>
internal sealed class LauncherSettings
{
    public string ForkDllFolder { get; set; } = Paths.DefaultForkDir;
    public bool FourCores { get; set; } = true;  // measured: battle fps 23.7 -> 39.0 (2026-12-17)
    public bool AudioPriority { get; set; } = true;
    /// <summary>Optional picture behind the main view (path only; the file is not copied). Null = none.</summary>
    public string? BackgroundImage { get; set; }

    private static readonly JsonSerializerOptions Options = new() { WriteIndented = true };

    public static LauncherSettings Load()
    {
        try
        {
            if (File.Exists(Paths.LauncherJson))
            {
                var s = JsonSerializer.Deserialize<LauncherSettings>(File.ReadAllText(Paths.LauncherJson), Options);
                if (s != null)
                {
                    if (string.IsNullOrWhiteSpace(s.ForkDllFolder)) s.ForkDllFolder = Paths.DefaultForkDir;
                    return s;
                }
            }
        }
        catch
        {
            // fall back to defaults
        }
        return new LauncherSettings();
    }

    public void Save()
    {
        Directory.CreateDirectory(Paths.DataDir);
        File.WriteAllText(Paths.LauncherJson, JsonSerializer.Serialize(this, Options));
    }
}
