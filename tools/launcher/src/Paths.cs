namespace Mugimido;

/// <summary>Fixed machine paths and names (see ..\SPEC.md).</summary>
internal static class Paths
{
    public const string WsaDir = @"D:\WSA-Next";
    public const string BackupDir = @"D:\GameRunner\backup";
    public const string DefaultForkDir = @"D:\GameRunner\angle\dist";
    public const string Adb = @"D:\GameRunner\sdk\platform-tools\adb.exe";
    public const string Serial = "127.0.0.1:58526";
    public const string Package = "com.zy.wqmt.global";
    public const string Activity = Package + "/com.papegames.gamelib_unity.BaseUnityImplActivity";
    public const int Cores = 4;
    public const string CpuInfoSrc = @"D:\GameRunner\bench\cpuinfo\cpuinfo.arm64.4.txt";

    public const string Gles = "libGLESv2.dll";
    public const string Egl = "libEGL.dll";
    public const string Gfx = "gfxstream_backend.dll";

    public static string LocalAppData => Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    public static string DataDir => Path.Combine(LocalAppData, "WSA-Next");
    public static string Ini => Path.Combine(DataDir, "mugimido.ini");
    public static string LauncherJson => Path.Combine(DataDir, "launcher.json");
    public static string BlobCache => Path.Combine(DataDir, "angle-blob-cache");
    public static string TextureCache => Path.Combine(DataDir, "angle-texture-cache");
    public static string Trace => Path.Combine(DataDir, "angle-trace");

    public static string WsaNextExe =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "WSA-Next", "WSA-Next.exe");

    public static string WsaClientAlias => Path.Combine(LocalAppData, "Microsoft", "WindowsApps",
        "MicrosoftCorporationII.WindowsSubsystemForAndroid_8wekyb3d8bbwe", "WsaClient.exe");

    public static string Installed(string name) => Path.Combine(WsaDir, name);
    public static string Orig(string name) => Path.Combine(BackupDir, name + ".orig");
}
