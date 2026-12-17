//! Paths, resolved at runtime (installed layout first; optional OWW_DEV_ROOT / OWW_WSA_DIR
//! environment overrides for development).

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

/// gfxstream_backend.dll of WSA 2407.40000.4.0 as shipped.
pub const KNOWN_GFXSTREAM_SHA256: &str = "27714F31B4771A375FBF98E70E9018C207229C19630A44171E073865AB512778";

/// Optional development override: a folder holding `sdk\platform-tools\adb.exe`, `backup\` and
/// `angle\dist\`. Used only where the installed layout has nothing.
pub const DEV_ROOT_ENV: &str = "OWW_DEV_ROOT";
/// Optional WSA package folder, used only when Get-AppxPackage finds no package.
pub const WSA_DIR_ENV: &str = "OWW_WSA_DIR";
/// Shown as the WSA folder when no package was found (not a real folder).
pub const WSA_DIR_UNKNOWN: &str = "<WSA package not found>";

fn dev_path(rel: &str) -> Option<PathBuf> {
    env_nonempty(DEV_ROOT_ENV).map(|r| r.join(rel))
}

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
/// Perf-trace folder: always in %LOCALAPPDATA%\WSA-Next (not moved by cache_dir).
pub fn trace() -> PathBuf {
    data_dir().join("angle-trace")
}

// ---------------------------------------------------------------- caches (SPEC.md: cache_dir)

pub const CACHE_DIR_ENV: &str = "ANGLE_WSA_CACHE_DIR";
/// Blob cache folder itself (holds the v<hex> folders); wins over cache_dir for the blob cache only.
pub const BLOB_CACHE_DIR_ENV: &str = "ANGLE_WSA_DISK_CACHE_DIR";
pub const BLOB_CACHE: &str = "angle-blob-cache";
pub const TEXTURE_CACHE: &str = "angle-texture-cache";
/// The only folders anyone deletes inside a cache root.
pub const CACHE_SUBDIRS: [&str; 2] = [BLOB_CACHE, TEXTURE_CACHE];

fn env_nonempty(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// `cache_dir` as written in mugimido.ini (None when missing or empty). Reads the file.
pub fn cache_dir_setting() -> Option<String> {
    crate::ini::IniFile::load(&ini()).ok().and_then(|f| f.get(crate::ini::CACHE_DIR))
}

/// ANGLE_WSA_CACHE_DIR as the DLL reads it: surrounding whitespace removed; whitespace-only counts
/// as unset (then the ini value applies). When set it wins over the file.
pub fn cache_dir_env() -> Option<PathBuf> {
    std::env::var(CACHE_DIR_ENV).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Longest cache root the DLL accepts (UTF-16 units, after trailing separators are removed); a
/// longer one would push cache file paths past MAX_PATH, so the DLL uses the default instead.
pub const MAX_CACHE_ROOT_CHARS: usize = 160;

/// Cache root exactly as the DLL decides it (angle patch: ConfiguredCacheRoot/CacheRoot), except
/// that the DLL also falls back to the default when it cannot create the folder at WSA start:
/// the trimmed env value if non-empty, else the trimmed ini value; empty = default. The chosen
/// value must be absolute as written ("D:\" yes, "D:" or "\x" no) and at most 160 characters
/// without trailing separators, otherwise the default (%LOCALAPPDATA%\WSA-Next) is used.
pub fn cache_root_from(env: Option<&str>, setting: Option<&str>) -> PathBuf {
    let configured = env
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .or_else(|| setting.map(str::trim).filter(|v| !v.is_empty()));
    let Some(c) = configured else { return data_dir() };
    let stripped = c.trim_end_matches(['\\', '/']);
    let usable = Path::new(c).is_absolute() && !stripped.is_empty() && stripped.encode_utf16().count() <= MAX_CACHE_ROOT_CHARS;
    if !usable {
        return data_dir();
    }
    if stripped.len() == 2 && stripped.as_bytes()[1] == b':' {
        PathBuf::from(format!("{stripped}\\"))
    } else {
        PathBuf::from(stripped)
    }
}

/// The one place every cache path comes from: the configured cache root. Reads mugimido.ini.
pub fn cache_root() -> PathBuf {
    let env = cache_dir_env().map(|p| p.to_string_lossy().to_string());
    cache_root_from(env.as_deref(), cache_dir_setting().as_deref())
}

/// Shader blob cache (`angle-blob-cache`, holds `v<hex>`); ANGLE_WSA_DISK_CACHE_DIR wins.
pub fn blob_cache() -> PathBuf {
    env_nonempty(BLOB_CACHE_DIR_ENV).unwrap_or_else(|| cache_root().join(BLOB_CACHE))
}

/// True when the blob cache folder comes from ANGLE_WSA_DISK_CACHE_DIR (the launcher never clears it).
pub fn blob_cache_from_env() -> bool {
    env_nonempty(BLOB_CACHE_DIR_ENV).is_some()
}

/// Texture cache (`angle-texture-cache`, holds `v1`).
pub fn texture_cache() -> PathBuf {
    cache_root().join(TEXTURE_CACHE)
}

fn norm(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\");
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s).to_string();
    s.trim_end_matches('\\').to_lowercase()
}

/// `p` equals `dir` or lies inside it (case-insensitive, by path text).
pub fn is_within(p: &Path, dir: &Path) -> bool {
    let (p, d) = (norm(p), norm(dir));
    !d.is_empty() && (p == d || p.starts_with(&format!("{d}\\")))
}

/// Same folder (case-insensitive, trailing separators ignored).
pub fn same_dir(a: &Path, b: &Path) -> bool {
    norm(a) == norm(b)
}

/// Checks a folder picked as the new cache root, without touching the disk: absolute, storable in
/// mugimido.ini, not inside the WSA install folder, %LOCALAPPDATA%\Mugimido, or a cache folder.
/// `forbidden` = WSA install folders; `old_root` = the current cache root.
pub fn check_cache_dir_text(p: &Path, forbidden: &[PathBuf], old_root: &Path) -> Result<(), String> {
    let Some(s) = p.to_str() else { return Err(tr!("경로에 쓸 수 없는 문자가 있습니다.", "The path has characters that cannot be stored.").into()) };
    if !p.is_absolute() || s.starts_with(r"\\?\") {
        return Err(tr!("드라이브 문자부터 시작하는 전체 경로여야 합니다.", "It must be a full path starting with a drive letter.").into());
    }
    if s.contains('#') || s.contains('\n') || s.contains('\r') || s.contains('"') || s.trim() != s {
        return Err(tr!("경로에 # 또는 따옴표가 있으면 mugimido.ini 에 저장할 수 없습니다.", "A path with # or quotes cannot be stored in mugimido.ini.").into());
    }
    if s.trim_end_matches(['\\', '/']).encode_utf16().count() > MAX_CACHE_ROOT_CHARS {
        return Err(trf!("경로가 너무 깁니다 ({MAX_CACHE_ROOT_CHARS}자 이하).", "The path is too long (at most {MAX_CACHE_ROOT_CHARS} characters)."));
    }
    for w in forbidden {
        if is_within(p, w) {
            return Err(trf!("WSA 설치 폴더 안에는 둘 수 없습니다 ({}).", "It cannot be inside the WSA install folder ({}).", w.display()));
        }
    }
    let app = app_dir();
    if is_within(p, &app) {
        return Err(trf!("{} 안에는 둘 수 없습니다.", "It cannot be inside {}.", app.display()));
    }
    for root in [old_root.to_path_buf(), data_dir()] {
        for sub in CACHE_SUBDIRS {
            if is_within(p, &root.join(sub)) {
                return Err(trf!("캐시 폴더({sub}) 안에는 둘 수 없습니다.", "It cannot be inside a cache folder ({sub})."));
            }
        }
    }
    if is_within(p, &trace()) {
        return Err(tr!("진단 기록 폴더 안에는 둘 수 없습니다.", "It cannot be inside the diagnostic log folder.").into());
    }
    Ok(())
}

/// Creates the folder if needed and writes + deletes a small test file (opened with create_new,
/// so an existing file of that name is never touched). Returns the topmost folder created here
/// (so a cancelled change can remove the created chain again), or None if `p` already existed.
pub fn prepare_cache_dir(p: &Path) -> Result<Option<PathBuf>, String> {
    let mut top = None;
    let mut cur = Some(p);
    while let Some(c) = cur {
        if c.exists() {
            break;
        }
        top = Some(c.to_path_buf());
        cur = c.parent();
    }
    std::fs::create_dir_all(p).map_err(|e| trf!("폴더를 만들 수 없습니다: {e}", "Cannot create the folder: {e}"))?;
    let probe = p.join(".oww-cache-write-test");
    let r = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .and_then(|mut f| std::io::Write::write_all(&mut f, b"oww"))
        .and_then(|_| std::fs::remove_file(&probe));
    if let Err(e) = r {
        if e.kind() != std::io::ErrorKind::AlreadyExists {
            let _ = std::fs::remove_file(&probe);
        }
        if let Some(t) = &top {
            remove_created_dirs(p, t);
        }
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            return Err(tr!(
                "폴더에 .oww-cache-write-test 파일이 이미 있어 쓰기 확인을 할 수 없습니다.",
                "The folder already has a .oww-cache-write-test file, so writing cannot be tested."
            )
            .into());
        }
        return Err(trf!("이 폴더에 쓸 수 없습니다: {e}", "Cannot write to this folder: {e}"));
    }
    Ok(top)
}

/// Removes the empty folders from `leaf` up to and including `top` (stops at the first one that
/// is not empty or cannot be removed).
pub fn remove_created_dirs(leaf: &Path, top: &Path) {
    let mut cur = Some(leaf);
    while let Some(c) = cur {
        if std::fs::remove_dir(c).is_err() || same_dir(c, top) || !is_within(c, top) {
            break;
        }
        cur = c.parent();
    }
}

/// Size of angle-blob-cache + angle-texture-cache in the default location
/// (%LOCALAPPDATA%\WSA-Next) when the configured root is elsewhere: (bytes, files), None when the
/// root is the default or nothing is there. The DLL writes there when the configured folder
/// cannot be used at WSA start.
pub fn default_leftover(root: &Path) -> Option<(u64, u64)> {
    let d = data_dir();
    if same_dir(root, &d) {
        return None;
    }
    let (mut bytes, mut files, mut exists) = (0, 0, false);
    for sub in CACHE_SUBDIRS {
        let f = crate::wsa::measure(&d.join(sub));
        bytes += f.bytes;
        files += f.files;
        exists |= f.exists;
    }
    exists.then_some((bytes, files))
}

/// Free bytes on the drive holding `p` (walks up to the nearest existing folder).
pub fn free_space(p: &Path) -> Option<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut cur = Some(p);
    while let Some(c) = cur {
        if c.is_dir() {
            let w: Vec<u16> = c.as_os_str().encode_wide_z();
            let mut free: u64 = 0;
            let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
            return (ok != 0).then_some(free);
        }
        cur = c.parent();
    }
    None
}

trait WideZ {
    fn encode_wide_z(&self) -> Vec<u16>;
}
impl WideZ for std::ffi::OsStr {
    fn encode_wide_z(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain(std::iter::once(0)).collect()
    }
}

/// Deletes `<root>\angle-blob-cache` and `<root>\angle-texture-cache` (nothing else in `root`).
/// A link in their place is removed as a link, never followed. Returns one log line per folder.
pub fn delete_cache_subdirs(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for sub in CACHE_SUBDIRS {
        let p = root.join(sub);
        let Ok(meta) = std::fs::symlink_metadata(&p) else {
            out.push(trf!("{sub}: 없음", "{sub}: not there"));
            continue;
        };
        let r = if meta.file_type().is_symlink() {
            std::fs::remove_dir(&p).or_else(|_| std::fs::remove_file(&p))
        } else if meta.is_dir() {
            std::fs::remove_dir_all(&p)
        } else {
            out.push(trf!("{sub}: 폴더가 아니라 건드리지 않음", "{sub}: not a folder, left alone"));
            continue;
        };
        out.push(match r {
            Ok(()) => trf!("{sub}: 지움 ({})", "{sub}: deleted ({})", p.display()),
            Err(e) => trf!("{sub}: 지우지 못함 ({e}) — 일부 파일이 남았을 수 있습니다", "{sub}: could not delete ({e}); some files may be left"),
        });
    }
    out
}

pub fn wsa_next_exe() -> PathBuf {
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    pf.join("WSA-Next").join("WSA-Next.exe")
}

pub fn wsa_client_alias() -> PathBuf {
    local_app_data()
        .join(r"Microsoft\WindowsApps\MicrosoftCorporationII.WindowsSubsystemForAndroid_8wekyb3d8bbwe\WsaClient.exe")
}

/// %LOCALAPPDATA%\Mugimido\platform-tools\adb.exe (OWW_DEV_ROOT's copy only when that is missing).
pub fn adb() -> PathBuf {
    let installed = app_dir().join(r"platform-tools\adb.exe");
    if installed.is_file() {
        return installed;
    }
    dev_path(r"sdk\platform-tools\adb.exe").filter(|p| p.is_file()).unwrap_or(installed)
}

/// Backups of WSA-Next's own DLLs: %LOCALAPPDATA%\Mugimido\backup (also where new backups go),
/// unless only OWW_DEV_ROOT\backup has them.
pub fn backup_dir() -> PathBuf {
    let installed = app_dir().join("backup");
    if installed.join(format!("{GLES}.orig")).is_file() {
        return installed;
    }
    dev_path("backup").filter(|d| d.join(format!("{GLES}.orig")).is_file()).unwrap_or(installed)
}

pub fn orig(name: &str) -> PathBuf {
    backup_dir().join(format!("{name}.orig"))
}

/// %LOCALAPPDATA%\Mugimido\dll, else "dll" next to the running exe (release zip), else
/// OWW_DEV_ROOT\angle\dist when set and present.
pub fn default_fork_dir() -> PathBuf {
    let installed = app_dir().join("dll");
    if installed.join(GLES).is_file() {
        return installed;
    }
    if let Some(b) = crate::setup::bundled_dll_dir() {
        return b;
    }
    if installed.is_dir() {
        return installed;
    }
    dev_path(r"angle\dist").filter(|d| d.join(GLES).is_file()).unwrap_or(installed)
}

pub fn default_background() -> PathBuf {
    app_dir().join("background.webp")
}

static WSA_DIR: RwLock<Option<(PathBuf, bool)>> = RwLock::new(None);

/// WSA package folder: Get-AppxPackage InstallLocation (cached), else OWW_WSA_DIR, else the
/// WSA_DIR_UNKNOWN placeholder (not a folder; installing refuses it).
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
    (env_nonempty(WSA_DIR_ENV).unwrap_or_else(|| PathBuf::from(WSA_DIR_UNKNOWN)), false)
}

/// A WSA folder for display: the placeholder becomes a sentence in the UI language.
pub fn wsa_dir_text(p: &Path) -> String {
    if p == Path::new(WSA_DIR_UNKNOWN) {
        tr!("WSA 패키지를 찾지 못함", "WSA package not found").to_string()
    } else {
        p.display().to_string()
    }
}

pub fn installed(name: &str) -> PathBuf {
    wsa_dir().join(name)
}

/// The 4-processor ARM cpuinfo pushed by the "4코어로 인식" option (generated, no file needed).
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
    use super::*;

    #[test]
    fn cache_root_rules() {
        assert_eq!(cache_root_from(None, None), data_dir());
        assert_eq!(cache_root_from(None, Some("  ")), data_dir());
        assert_eq!(cache_root_from(None, Some("relative\\x")), data_dir());
        assert_eq!(cache_root_from(None, Some(r"E:\캐시")), PathBuf::from(r"E:\캐시"));
        assert_eq!(cache_root_from(Some(r"F:\env"), Some(r"E:\캐시")), PathBuf::from(r"F:\env"));
        assert_eq!(cache_root_from(Some(" F:\\env\\ "), None), PathBuf::from(r"F:\env"));
        assert_eq!(cache_root_from(Some("   "), Some(r"E:\캐시")), PathBuf::from(r"E:\캐시"));
        assert_eq!(cache_root_from(Some("cache"), Some(r"E:\캐시")), data_dir());
        assert_eq!(cache_root_from(None, Some("E:")), data_dir());
        assert_eq!(cache_root_from(None, Some(r"\foo")), data_dir());
        assert_eq!(cache_root_from(None, Some(r"E:\")), PathBuf::from(r"E:\"));
        let long = format!(r"E:\{}", "a".repeat(200));
        assert_eq!(cache_root_from(None, Some(&long)), data_dir());
    }

    #[test]
    fn cache_dir_checks() {
        let wsa = vec![PathBuf::from(r"C:\Program Files\WSA-Next")];
        let old = PathBuf::from(r"E:\Cache");
        assert!(check_cache_dir_text(Path::new(r"E:\게임\캐시"), &wsa, &old).is_ok());
        assert!(check_cache_dir_text(Path::new(r"E:\"), &wsa, &old).is_ok());
        assert!(check_cache_dir_text(Path::new(r"cache"), &wsa, &old).is_err());
        assert!(check_cache_dir_text(Path::new(r"E:\C#\cache"), &wsa, &old).is_err());
        assert!(check_cache_dir_text(Path::new(r"c:\program files\wsa-next\x"), &wsa, &old).is_err());
        assert!(check_cache_dir_text(Path::new(r"C:\Program Files\WSA-Next2"), &wsa, &old).is_ok());
        assert!(check_cache_dir_text(&app_dir().join("c"), &wsa, &old).is_err());
        assert!(check_cache_dir_text(Path::new(r"E:\Cache\angle-blob-cache\x"), &wsa, &old).is_err());
        assert!(check_cache_dir_text(&data_dir().join("angle-texture-cache"), &wsa, &old).is_err());
        assert!(check_cache_dir_text(&data_dir().join("other"), &wsa, &old).is_ok());
        assert!(check_cache_dir_text(Path::new(&format!(r"E:\{}", "a".repeat(200))), &wsa, &old).is_err());
    }

    #[test]
    fn delete_only_cache_subdirs() {
        let root = std::env::temp_dir().join(format!("oww-cache-test-{}", std::process::id()));
        for d in ["angle-blob-cache\\v1", "angle-texture-cache\\v1", "keep"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("angle-blob-cache\\v1\\a.bin"), b"x").unwrap();
        std::fs::write(root.join("keep\\b.txt"), b"x").unwrap();
        std::fs::write(root.join("c.txt"), b"x").unwrap();
        let log = delete_cache_subdirs(&root);
        assert_eq!(log.len(), 2);
        assert!(!root.join("angle-blob-cache").exists() && !root.join("angle-texture-cache").exists());
        assert!(root.join("keep\\b.txt").is_file() && root.join("c.txt").is_file());
        assert_eq!(prepare_cache_dir(&root.join("새 폴더")).unwrap(), Some(root.join("새 폴더")));
        assert_eq!(prepare_cache_dir(&root.join("새 폴더")).unwrap(), None);
        let deep = root.join("a\\b\\c");
        let top = prepare_cache_dir(&deep).unwrap().unwrap();
        assert_eq!(top, root.join("a"));
        remove_created_dirs(&deep, &top);
        assert!(!root.join("a").exists() && root.is_dir());
        std::fs::write(root.join("keep\\.oww-cache-write-test"), b"mine").unwrap();
        assert!(prepare_cache_dir(&root.join("keep")).is_err());
        assert_eq!(std::fs::read(root.join("keep\\.oww-cache-write-test")).unwrap(), b"mine");
        assert!(free_space(&root.join("없는\\폴더")).is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cpuinfo_4_has_four_processors() {
        let c = cpuinfo_4();
        let procs: Vec<&str> = c.lines().filter(|l| l.starts_with("processor\t: ")).collect();
        assert_eq!(procs, ["processor\t: 0", "processor\t: 1", "processor\t: 2", "processor\t: 3"]);
        assert!(c.ends_with('\n') && !c.contains('\r'));
        assert_eq!(c.matches("CPU part\t: 0x802").count(), 4);
    }
}
