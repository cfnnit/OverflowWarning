//! First-run setup: checks, self-install, adb download, and the elevated DLL copy helper.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::paths::{self, EGL, GLES, PACKAGE, SERIAL};
use crate::proc::{self, Cancelled};
use crate::wsa;

pub const WSA_NEXT_RELEASES: &str = "https://github.com/wesmar/wsa-next/releases/latest";
const PLATFORM_TOOLS_URL: &str = "https://dl.google.com/android/repository/platform-tools-latest-windows.zip";
pub const EXE_NAME: &str = "OverflowWarning.exe";

#[derive(Clone, Debug, Default)]
pub struct SetupState {
    /// Running from %LOCALAPPDATA%\Mugimido\OverflowWarning.exe.
    pub self_installed: bool,
    pub wsa_package: bool,
    pub wsa_next_exe: bool,
    /// None = could not ask (WSA-Next.exe missing).
    pub dev_mode: Option<bool>,
    pub adb: bool,
    /// None = WSA not running, not checked.
    pub game: Option<bool>,
    pub oww: bool,
    /// The Oww DLLs exist in the Oww DLL folder.
    pub oww_available: bool,
    pub avx2: bool,
}

pub fn avx2() -> bool {
    use windows_sys::Win32::System::Threading::IsProcessorFeaturePresent;
    unsafe { IsProcessorFeaturePresent(40) != 0 } // PF_AVX2_INSTRUCTIONS_AVAILABLE
}

pub fn current_exe() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

pub fn installed_exe() -> PathBuf {
    paths::app_dir().join(EXE_NAME)
}

fn same_path(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    n(a) == n(b)
}

pub fn is_self_installed() -> bool {
    current_exe().is_some_and(|e| same_path(&e, &installed_exe()))
}

/// "dll" next to the running exe, when it holds both Oww DLLs.
pub fn bundled_dll_dir() -> Option<PathBuf> {
    let d = current_exe()?.parent()?.join("dll");
    (d.join(GLES).is_file() && d.join(EGL).is_file()).then_some(d)
}

/// `WSA-Next.exe developer-mode` prints e.g. "Developer mode (adb 127.0.0.1:58526): on".
pub fn dev_mode() -> Option<bool> {
    let exe = paths::wsa_next_exe();
    if !exe.is_file() {
        return None;
    }
    let r = proc::run(&exe, &["developer-mode"], Duration::from_secs(20), true).ok()?;
    let line = r.stdout.lines().find(|l| l.to_lowercase().contains("developer mode"))?.trim().to_lowercase();
    Some(line.ends_with("on"))
}

/// Only while WSA runs (connects adb). None when WSA is off.
pub fn game_installed() -> Result<Option<bool>, Cancelled> {
    if !wsa::is_running() || !paths::adb().is_file() {
        return Ok(None);
    }
    wsa::adb(20, &["connect", SERIAL])?;
    let r = wsa::adb(20, &["-s", SERIAL, "shell", "pm", "list", "packages", PACKAGE])?;
    if r.code != 0 && r.stdout.trim().is_empty() {
        return Ok(None); // Android not reachable yet
    }
    Ok(Some(r.stdout.lines().any(|l| l.trim() == format!("package:{PACKAGE}"))))
}

pub fn check(fork_dir: &Path, with_game: bool) -> Result<SetupState, Cancelled> {
    paths::refresh_wsa_dir();
    let (_, from_pkg) = paths::wsa_dir_cached().unwrap_or((PathBuf::new(), false));
    let oww_available = fork_dir.join(GLES).is_file() && fork_dir.join(EGL).is_file();
    let oww = oww_available && wsa::dll_state(GLES, fork_dir) == wsa::DllState::Oww && wsa::dll_state(EGL, fork_dir) == wsa::DllState::Oww;
    Ok(SetupState {
        self_installed: is_self_installed(),
        wsa_package: from_pkg,
        wsa_next_exe: paths::wsa_next_exe().is_file(),
        dev_mode: dev_mode(),
        adb: paths::adb().is_file(),
        game: if with_game { game_installed()? } else { None },
        oww,
        oww_available,
        avx2: avx2(),
    })
}

// ---------------------------------------------------------------- Play Store

pub fn open_play_store(log: &dyn Fn(String)) -> Result<(), Cancelled> {
    if !wsa::start_android(log)? {
        return Ok(());
    }
    let r = wsa::shell(
        30,
        &format!("am start -a android.intent.action.VIEW -d 'market://details?id={PACKAGE}'"),
    )?;
    if r.all().to_lowercase().contains("error") {
        log(r.all());
    } else {
        log(tr!("Play 스토어를 열었습니다. 설치가 끝나면 「다시 확인」을 누르세요.", "Opened the Play Store. When the install is done, press \"Check again\".").into());
    }
    Ok(())
}

pub fn register(log: &dyn Fn(String)) -> Result<(), Cancelled> {
    let exe = paths::wsa_next_exe();
    if !exe.is_file() {
        log(tr!("WSA-Next.exe 가 없습니다.", "WSA-Next.exe is missing.").into());
        return Ok(());
    }
    log(tr!(
        "기기 ID를 복사하고 Google 페이지를 여는 중… (Android가 꺼져 있으면 먼저 켭니다)",
        "Copying the device ID and opening the Google page… (starts Android first if it is off)"
    )
    .into());
    match proc::run(&exe, &["register"], Duration::from_secs(240), false) {
        Ok(r) => {
            for l in r.all().lines().filter(|l| !l.trim().is_empty()).take(6) {
                log(l.trim().to_string());
            }
        }
        Err(e) => {
            if proc::cancelled() {
                return Err(Cancelled);
            }
            log(e);
        }
    }
    Ok(())
}

pub fn developer_mode_on(log: &dyn Fn(String)) -> Result<(), Cancelled> {
    let exe = paths::wsa_next_exe();
    match proc::run(&exe, &["developer-mode", "on"], Duration::from_secs(60), true) {
        Ok(r) => {
            let out = r.all();
            log(if out.is_empty() { tr!("개발자 모드를 켰습니다.", "Developer mode is on.").into() } else { out });
        }
        Err(e) => {
            if proc::cancelled() {
                return Err(Cancelled);
            }
            log(e);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- adb download

/// Extracts the `platform-tools/` entries of Google's zip into `dest` (other entries are ignored,
/// paths that would leave `dest` are refused). Returns the number of files written.
pub fn extract_platform_tools(zip_bytes: &[u8], dest: &Path) -> Result<usize, String> {
    let mut za = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|e| format!("zip: {e}"))?;
    let mut n = 0;
    for i in 0..za.len() {
        let mut f = za.by_index(i).map_err(|e| format!("zip: {e}"))?;
        let Some(rel) = f.enclosed_name() else { continue };
        if rel.components().next().map(|c| c.as_os_str() != "platform-tools").unwrap_or(true) {
            continue;
        }
        let out = dest.join(&rel);
        if f.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).map_err(|e| format!("zip: {e}"))?;
        std::fs::write(&out, buf).map_err(|e| format!("{}: {e}", out.display()))?;
        n += 1;
    }
    if n == 0 {
        return Err(tr!("zip 안에 platform-tools 가 없습니다.", "The zip has no platform-tools folder.").into());
    }
    Ok(n)
}

#[allow(deprecated)]
pub fn download_adb(progress: &dyn Fn(f32), log: &dyn Fn(String)) -> Result<(), Cancelled> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    log(tr!("Google platform-tools 내려받는 중… (dl.google.com)", "Downloading Google platform-tools… (dl.google.com)").into());
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(300))).build().into();
    let mut resp = match agent.get(PLATFORM_TOOLS_URL).header("User-Agent", "overflow-warning").call() {
        Ok(r) => r,
        Err(e) => {
            log(trf!("내려받기 실패: {e}", "Download failed: {e}"));
            return Ok(());
        }
    };
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
    let mut reader = resp.body_mut().as_reader();
    let mut data = Vec::with_capacity(total.unwrap_or(16 << 20) as usize);
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        if proc::cancelled() {
            return Err(Cancelled);
        }
        let n = match reader.read(&mut buf) {
            Ok(n) => n,
            Err(e) => {
                log(trf!("내려받기 실패: {e}", "Download failed: {e}"));
                return Ok(());
            }
        };
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        if data.len() > 128 << 20 {
            log(tr!("내려받기 실패: 파일이 너무 큽니다.", "Download failed: the file is too large.").into());
            return Ok(());
        }
        if let Some(t) = total {
            progress(data.len() as f32 / t as f32);
        }
    }
    progress(1.0);
    match extract_platform_tools(&data, &paths::app_dir()) {
        Ok(n) => log(trf!("adb 준비 완료 ({}개 파일, {}).", "adb is ready ({} files, {}).", n, paths::app_dir().join("platform-tools").display())),
        Err(e) => log(trf!("압축 풀기 실패: {e}", "Extracting failed: {e}")),
    }
    Ok(())
}

// ---------------------------------------------------------------- self-install

const SHORTCUT_PS1: &str = r#"param([string]$target)
$shell = New-Object -ComObject WScript.Shell
foreach ($dir in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {
    $l = $shell.CreateShortcut((Join-Path $dir 'Overflow Warning.lnk'))
    $l.TargetPath = $target
    $l.WorkingDirectory = Split-Path -Parent $target
    $l.IconLocation = "$target,0"
    $l.Description = 'Overflow Warning'
    $l.Save()
}
"#;

fn powershell() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("powershell.exe"))
}

/// Copies this exe (+ the bundled dll folder) to %LOCALAPPDATA%\Mugimido and creates the shortcuts.
/// Returns the installed exe path.
pub fn self_install(log: &dyn Fn(String)) -> Result<PathBuf, String> {
    let src = current_exe().ok_or(tr!("실행 파일 경로를 알 수 없습니다.", "The path of this exe is unknown."))?;
    let app = paths::app_dir();
    let dst = installed_exe();
    std::fs::create_dir_all(&app).map_err(|e| e.to_string())?;
    if !same_path(&src, &dst) {
        std::fs::copy(&src, &dst).map_err(|e| {
            trf!(
                "{} 복사 실패: {e} (이미 실행 중이면 닫고 다시 하세요)",
                "Copying {} failed: {e} (if it is already running, close it and try again)",
                dst.display()
            )
        })?;
        log(trf!("런처 복사: {}", "Launcher copied: {}", dst.display()));
    }
    if let Some(dll) = bundled_dll_dir() {
        let to = app.join("dll");
        std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
        for n in [GLES, EGL] {
            std::fs::copy(dll.join(n), to.join(n)).map_err(|e| trf!("{n} 복사 실패: {e}", "Copying {n} failed: {e}"))?;
        }
        log(trf!("Oww DLL 복사: {}", "Oww DLLs copied: {}", to.display()));
    }
    let script = std::env::temp_dir().join("overflow-warning-shortcuts.ps1");
    std::fs::write(&script, SHORTCUT_PS1).map_err(|e| e.to_string())?;
    let (s, d) = (script.to_string_lossy().to_string(), dst.to_string_lossy().to_string());
    match proc::run(&powershell(), &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", &s, &d], Duration::from_secs(30), true) {
        Ok(r) if r.code == 0 => log(
            tr!(
                "바탕 화면과 시작 메뉴에 「Overflow Warning」 바로가기를 만들었습니다.",
                "Created \"Overflow Warning\" shortcuts on the desktop and in the Start menu."
            )
            .into(),
        ),
        Ok(r) => log(trf!("바로가기를 만들지 못했습니다: {}", "Could not create the shortcuts: {}", r.all())),
        Err(e) => log(trf!("바로가기를 만들지 못했습니다: {e}", "Could not create the shortcuts: {e}")),
    }
    let _ = std::fs::remove_file(&script);
    Ok(dst)
}

// ---------------------------------------------------------------- elevation

/// True when a file can be created in `dir`.
pub fn writable(dir: &Path) -> bool {
    let probe = dir.join(".oww-write-test");
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn quote(a: &str) -> String {
    // Windows command line: paths cannot contain '"'; a trailing backslash would escape the quote.
    format!("\"{}\"", a.trim_end_matches('\\'))
}

/// Runs this exe elevated ("runas") with `args`, waits, returns its exit code.
pub fn run_elevated(args: &[String]) -> Result<u32, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    let exe = current_exe().ok_or(tr!("실행 파일 경로를 알 수 없습니다.", "The path of this exe is unknown."))?;
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let verb = w("runas");
    let file = w(&exe.to_string_lossy());
    let params = w(&args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" "));
    unsafe {
        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = file.as_ptr();
        sei.lpParameters = params.as_ptr();
        sei.nShow = 0; // SW_HIDE
        if ShellExecuteExW(&mut sei) == 0 || sei.hProcess.is_null() {
            let err = std::io::Error::last_os_error();
            return Err(if err.raw_os_error() == Some(1223) {
                tr!("관리자 권한 요청이 취소되었습니다.", "The administrator request was cancelled.").into()
            } else {
                trf!("관리자 권한으로 실행하지 못했습니다: {err}", "Could not run as administrator: {err}")
            });
        }
        loop {
            if WaitForSingleObject(sei.hProcess, 200) == WAIT_OBJECT_0 {
                break;
            }
        }
        let mut code = 1u32;
        GetExitCodeProcess(sei.hProcess, &mut code);
        CloseHandle(sei.hProcess);
        Ok(code)
    }
}

/// Hidden command-line modes (run elevated by the launcher). Returns the process exit code, or
/// None when the arguments are not one of these modes.
///   --oww-install <srcdir> <wsadir> <backupdir> <logfile>
///   --oww-restore <wsadir> <backupdir> <logfile>
pub fn cli(args: &[String]) -> Option<i32> {
    let mode = args.get(1)?.as_str();
    let (install, rest) = match mode {
        "--oww-install" if args.len() >= 6 => (true, &args[2..6]),
        "--oww-restore" if args.len() >= 5 => (false, &args[2..5]),
        _ => return None,
    };
    let logfile = PathBuf::from(rest.last().unwrap());
    let log = |s: String| {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&logfile) {
            let _ = writeln!(f, "{s}");
        }
    };
    let ok = if install {
        wsa::install_fork(Path::new(&rest[0]), Path::new(&rest[1]), Path::new(&rest[2]), &log)
    } else {
        wsa::restore_original(Path::new(&rest[0]), Path::new(&rest[1]), &log)
    };
    Some(if ok { 0 } else { 1 })
}

/// Install / restore with elevation when the WSA folder is not writable.
pub fn dll_op(install: bool, fork_dir: &Path, log: &dyn Fn(String)) {
    let wsa_dir = paths::wsa_dir();
    let backup = paths::backup_dir();
    if !wsa_dir.is_absolute() || !wsa_dir.is_dir() {
        log(trf!(
            "WSA 패키지 폴더를 찾지 못했습니다 ({}). WSA-Next 를 먼저 설치하세요.",
            "WSA package folder not found ({}). Install WSA-Next first.",
            paths::wsa_dir_text(&wsa_dir)
        ));
        return;
    }
    if writable(&wsa_dir) {
        if install {
            wsa::install_fork(fork_dir, &wsa_dir, &backup, log);
        } else {
            wsa::restore_original(&wsa_dir, &backup, log);
        }
        return;
    }
    log(trf!(
        "{} 에 쓰려면 관리자 권한이 필요합니다. 확인 창에서 「예」를 누르세요.",
        "Writing to {} needs administrator rights. Press \"Yes\" in the prompt.",
        wsa_dir.display()
    ));
    let logfile = std::env::temp_dir().join(format!("overflow-warning-{}.log", std::process::id()));
    let _ = std::fs::remove_file(&logfile);
    let s = |p: &Path| p.to_string_lossy().to_string();
    let mut args = vec![if install { "--oww-install" } else { "--oww-restore" }.to_string()];
    if install {
        args.push(s(fork_dir));
    }
    args.extend([s(&wsa_dir), s(&backup), s(&logfile)]);
    // the helper writes its log lines in the launcher's language
    args.extend(["--lang".to_string(), crate::i18n::current_key().to_string()]);
    let r = run_elevated(&args);
    if let Ok(text) = std::fs::read_to_string(&logfile) {
        for l in text.lines().filter(|l| !l.trim().is_empty()) {
            log(l.to_string());
        }
    }
    let _ = std::fs::remove_file(&logfile);
    match r {
        Ok(0) => {}
        Ok(code) => log(trf!("관리자 작업이 실패했습니다 (코드 {code}).", "The administrator task failed (code {code}).")),
        Err(e) => log(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn extracts_only_platform_tools() {
        let mut buf = Vec::new();
        {
            let mut w = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            w.add_directory("platform-tools/", o).unwrap();
            w.start_file("platform-tools/adb.exe", o).unwrap();
            w.write_all(b"fake adb").unwrap();
            w.start_file("platform-tools/lib/x.dll", o).unwrap();
            w.write_all(b"x").unwrap();
            w.start_file("other/readme.txt", o).unwrap();
            w.write_all(b"no").unwrap();
            w.start_file("../evil.txt", o).unwrap();
            w.write_all(b"no").unwrap();
            w.finish().unwrap();
        }
        let dir = std::env::temp_dir().join(format!("ow-zip-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let n = extract_platform_tools(&buf, &dir).unwrap();
        assert_eq!(n, 2);
        assert_eq!(std::fs::read(dir.join("platform-tools/adb.exe")).unwrap(), b"fake adb");
        assert!(dir.join("platform-tools/lib/x.dll").is_file());
        assert!(!dir.join("other").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quoting() {
        assert_eq!(quote(r"C:\Program Files\WSA-Next\"), "\"C:\\Program Files\\WSA-Next\"");
    }
}
