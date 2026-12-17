//! Paths, resolved at runtime (installed layout first, this development PC's folders as fallbacks).

use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::Duration;

pub const SERIAL: &str = "127.0.0.1:58526";
pub const PACKAGE: &str = "com.zy.wqmt.global";
pub const ACTIVITY: &str = "com.zy.wqmt.global/com.papegames.gamelib_unity.BaseUnityImplActivity";
pub const CORES: u32 = 4;

pub const GLES: &str = "libGLESv2.dll";
pub const EGL: &str = "libEGL.dll";
pub const GFX: &str = "gfxstream_backend.dll";

/// gfxstream_backend.dll of WSA 2407.40000.4.0 as shipped (same value as the installer checks).
pub const KNOWN_GFXSTREAM_SHA256: &str = "27714F31B4771A375FBF98E70E9018C207229C19630A44171E073865AB512778";

const FALLBACK_WSA_DIR: &str = r"D:\WSA-Next";
const FALLBACK_ADB: &str = r"D:\GameRunner\sdk\platform-tools\adb.exe";
const FALLBACK_BACKUP_DIR: &str = r"D:\GameRunner\backup";
const FALLBACK_FORK_DIR: &str = r"D:\GameRunner\angle\dist";

pub fn local_app_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Users\Default\AppData\Local"))
}

/// %LOCALAPPDATA%\Mugimido (installed launcher, dll\, backup\, platform-tools\, background.webp)
pub fn app_dir() -> PathBuf {
    local_app_data().join("Mugimido")
}

/// %LOCALAPPDATA%\WSA-Next (shared with the DLL, see SPEC.md)
pub fn data_dir() -> PathBuf {
    local_app_data().join("WSA-Next")
}
pub fn ini() -> PathBuf {
    data_dir().join("mugimido.ini")
}
pub fn launcher_json() -> PathBuf {
    data_dir().join("launcher.json")
}
pub fn blob_cache() -> PathBuf {
    data_dir().join("angle-blob-cache")
}
pub fn texture_cache() -> PathBuf {
    data_dir().join("angle-texture-cache")
}
pub fn trace() -> PathBuf {
    data_dir().join("angle-trace")
}

pub fn wsa_next_exe() -> PathBuf {
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    pf.join("WSA-Next").join("WSA-Next.exe")
}

pub fn wsa_client_alias() -> PathBuf {
    local_app_data()
        .join(r"Microsoft\WindowsApps\MicrosoftCorporationII.WindowsSubsystemForAndroid_8wekyb3d8bbwe\WsaClient.exe")
}

pub fn adb() -> PathBuf {
    let installed = app_dir().join(r"platform-tools\adb.exe");
    if installed.is_file() { installed } else { PathBuf::from(FALLBACK_ADB) }
}

/// Backups of WSA-Next's own DLLs: %LOCALAPPDATA%\Mugimido\backup (also where new backups go),
/// unless only the development PC's D:\GameRunner\backup has them.
pub fn backup_dir() -> PathBuf {
    let installed = app_dir().join("backup");
    let fallback = PathBuf::from(FALLBACK_BACKUP_DIR);
    if !installed.join(format!("{GLES}.orig")).is_file() && fallback.join(format!("{GLES}.orig")).is_file() {
        fallback
    } else {
        installed
    }
}

pub fn orig(name: &str) -> PathBuf {
    backup_dir().join(format!("{name}.orig"))
}

/// %LOCALAPPDATA%\Mugimido\dll, else "dll" next to the running exe (release zip), else the dev build folder.
pub fn default_fork_dir() -> PathBuf {
    let installed = app_dir().join("dll");
    if installed.join(GLES).is_file() {
        return installed;
    }
    if let Some(b) = crate::setup::bundled_dll_dir() {
        return b;
    }
    if installed.is_dir() { installed } else { PathBuf::from(FALLBACK_FORK_DIR) }
}

pub fn default_background() -> PathBuf {
    app_dir().join("background.webp")
}

static WSA_DIR: RwLock<Option<(PathBuf, bool)>> = RwLock::new(None);

/// WSA package folder: Get-AppxPackage InstallLocation (cached), else D:\WSA-Next.
/// May block (PowerShell): not on the UI thread.
pub fn wsa_dir() -> PathBuf {
    if let Some((p, _)) = wsa_dir_cached() {
        return p;
    }
    let r = resolve_wsa_dir();
    *WSA_DIR.write().unwrap() = Some(r.clone());
    r.0
}

/// Resolves again when the last answer did not come from the package registration (WSA-Next may
/// have been installed since). Blocks.
pub fn refresh_wsa_dir() {
    if !wsa_dir_cached().is_some_and(|(_, pkg)| pkg) {
        let r = resolve_wsa_dir();
        *WSA_DIR.write().unwrap() = Some(r);
    }
}

/// Non-blocking: None until the first resolution finished. The bool says whether it came from the
/// package registration.
pub fn wsa_dir_cached() -> Option<(PathBuf, bool)> {
    WSA_DIR.read().ok().and_then(|g| g.clone())
}

fn resolve_wsa_dir() -> (PathBuf, bool) {
    let ps = std::env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("powershell.exe"));
    let script = "(Get-AppxPackage -Name 'MicrosoftCorporationII.WindowsSubsystemForAndroid' | Select-Object -First 1).InstallLocation";
    if let Ok(r) = crate::proc::run(&ps, &["-NoProfile", "-NonInteractive", "-Command", script], Duration::from_secs(25), true) {
        let line = r.out().lines().next().unwrap_or("").trim().to_string();
        if !line.is_empty() && Path::new(&line).is_dir() {
            return (PathBuf::from(line), true);
        }
    }
    (PathBuf::from(FALLBACK_WSA_DIR), false)
}

pub fn installed(name: &str) -> PathBuf {
    wsa_dir().join(name)
}

/// The 4-processor ARM cpuinfo pushed by the "4코어로 인식" option (same bytes as play.ps1's
/// bench\cpuinfo\cpuinfo.arm64.4.txt; embedded so the launcher works on other PCs).
pub fn cpuinfo_4() -> String {
    (0..CORES)
        .map(|i| {
            format!(
                "processor\t: {i}\nBogoMIPS\t: 1.00\nFeatures\t: fp asimd aes pmull crc32 atomics\nCPU implementer\t: 0x41\n\
                 CPU architecture: 8\nCPU variant\t: 0x6\nCPU part\t: 0x802\nCPU revision\t: 13\n"
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    #[test]
    fn cpuinfo_matches_play_ps1_file() {
        let p = std::path::Path::new(r"D:\GameRunner\bench\cpuinfo\cpuinfo.arm64.4.txt");
        if let Ok(b) = std::fs::read(p) {
            assert_eq!(String::from_utf8_lossy(&b), super::cpuinfo_4());
        }
    }
}
