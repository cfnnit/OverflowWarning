//! WSA control, status and file management (port of Wsa.cs / play.ps1). Everything here may block:
//! call it from a worker thread only.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::paths::{self, ACTIVITY, CORES, EGL, GFX, GLES, PACKAGE, SERIAL};
use crate::proc::{self, Cancelled, ProcResult};

pub type Log<'a> = &'a dyn Fn(String);

// ---------------------------------------------------------------- processes / service

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Names (without .exe, lower case) of all running processes.
fn process_names() -> Vec<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    let mut names = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return names;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                let n = String::from_utf16_lossy(&e.szExeFile[..len]).to_lowercase();
                names.push(n.strip_suffix(".exe").unwrap_or(&n).to_string());
                if Process32NextW(snap, &mut e) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    names
}

fn process_exists(name: &str) -> bool {
    let n = name.to_lowercase();
    process_names().iter().any(|p| *p == n)
}

pub fn is_running() -> bool {
    let names = process_names();
    names.iter().any(|p| p == "vmmemwsa" || p == "wsaclient")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvcState {
    Unknown,
    Stopped,
    StartPending,
    StopPending,
    Running,
    Other(u32),
    Missing,
}

#[derive(Clone, Copy, Debug)]
pub struct ServiceInfo {
    pub state: SvcState,
    pub pid: u32,
}

pub fn query_service() -> ServiceInfo {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::*;
    let unknown = ServiceInfo { state: SvcState::Unknown, pid: 0 };
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return unknown;
        }
        let name = wide("WsaService");
        let svc = OpenServiceW(scm, name.as_ptr(), SERVICE_QUERY_STATUS);
        if svc.is_null() {
            let missing = GetLastError() == 1060;
            CloseServiceHandle(scm);
            return ServiceInfo { state: if missing { SvcState::Missing } else { SvcState::Unknown }, pid: 0 };
        }
        let mut st: SERVICE_STATUS_PROCESS = std::mem::zeroed();
        let mut needed = 0u32;
        let ok = QueryServiceStatusEx(
            svc,
            SC_STATUS_PROCESS_INFO,
            &mut st as *mut _ as *mut u8,
            std::mem::size_of::<SERVICE_STATUS_PROCESS>() as u32,
            &mut needed,
        );
        CloseServiceHandle(svc);
        CloseServiceHandle(scm);
        if ok == 0 {
            return unknown;
        }
        let state = match st.dwCurrentState {
            1 => SvcState::Stopped,
            2 => SvcState::StartPending,
            3 => SvcState::StopPending,
            4 => SvcState::Running,
            n => SvcState::Other(n),
        };
        ServiceInfo { state, pid: st.dwProcessId }
    }
}

pub fn service_text(s: SvcState) -> String {
    match s {
        SvcState::Stopped => "중지됨".into(),
        SvcState::Running => "실행 중".into(),
        SvcState::StartPending => "시작 중".into(),
        SvcState::StopPending => "중지 중(StopPending)".into(),
        SvcState::Missing => "없음".into(),
        SvcState::Unknown => "알 수 없음".into(),
        SvcState::Other(n) => format!("상태 {n}"),
    }
}

// ---------------------------------------------------------------- hashes / DLL state

pub fn sha256(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.finalize().iter().map(|b| format!("{b:02X}")).collect())
}

pub const FORK: &str = "Oww";
pub const ORIGINAL: &str = "WSA-Next 원본";
pub const UNKNOWN: &str = "알 수 없음";

/// "Oww" / "WSA-Next 원본" / "알 수 없음" / "없음" for libGLESv2.dll or libEGL.dll.
pub fn dll_state(name: &str, fork_dir: &Path) -> String {
    let Some(inst) = sha256(&paths::installed(name)) else { return "없음".into() };
    if Some(&inst) == sha256(&fork_dir.join(name)).as_ref() {
        return FORK.into();
    }
    if Some(&inst) == sha256(&paths::orig(name)).as_ref() {
        return ORIGINAL.into();
    }
    UNKNOWN.into()
}

pub fn gfx_state() -> String {
    let Some(inst) = sha256(&paths::installed(GFX)) else { return "없음".into() };
    match sha256(&paths::orig(GFX)) {
        Some(o) if o == inst => ORIGINAL.into(),
        Some(_) => "수정됨".into(),
        None if inst == paths::KNOWN_GFXSTREAM_SHA256 => "WSA-Next 원본 (알려진 버전)".into(),
        None => "알 수 없음 (백업 없음)".into(),
    }
}

fn file_version(path: &Path) -> Option<String> {
    use windows_sys::Win32::Storage::FileSystem::*;
    let w: Vec<u16> = path.as_os_str().encode_wide_z();
    unsafe {
        let size = GetFileVersionInfoSizeW(w.as_ptr(), std::ptr::null_mut());
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(w.as_ptr(), 0, size, data.as_mut_ptr() as _) == 0 {
            return None;
        }
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let root = wide("\\");
        if VerQueryValueW(data.as_ptr() as _, root.as_ptr(), &mut ptr, &mut len) == 0 || ptr.is_null() {
            return None;
        }
        let fi = &*(ptr as *const VS_FIXEDFILEINFO);
        Some(format!(
            "{}.{}.{}",
            fi.dwProductVersionMS >> 16,
            fi.dwProductVersionMS & 0xffff,
            fi.dwProductVersionLS >> 16
        ))
    }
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

#[derive(Clone, Debug, Default)]
pub struct WsaNextInfo {
    pub version: String,
    pub android_release: Option<String>,
}

/// `WSA-Next.exe status` is only run while WSA is already running: it reports Android details
/// (serial number), so it is not allowed to touch a stopped WSA. Otherwise the exe's file version.
pub fn wsa_next_info(running: bool) -> WsaNextInfo {
    let exe = paths::wsa_next_exe();
    if !exe.is_file() {
        return WsaNextInfo { version: "WSA-Next.exe 없음".into(), android_release: None };
    }
    let (mut front, mut package, mut release) = (None, None, None);
    let r = if running { proc::run(&exe, &["status"], Duration::from_secs(30), true).ok() } else { None };
    if let Some(r) = r {
        for raw in r.stdout.lines() {
            let line = raw.trim();
            if let Some(v) = line.strip_prefix("WSA-Next version") {
                front = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("WSA package") {
                package = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("Installed release") {
                release = Some(v.trim().to_string());
            }
        }
    }
    let front = front.or_else(|| file_version(&exe)).unwrap_or_else(|| "?".into());
    let version = match package {
        Some(p) => format!("{front} / 패키지 {p}"),
        None => front,
    };
    WsaNextInfo { version, android_release: release }
}

#[derive(Clone, Debug)]
pub struct StatusInfo {
    pub running: bool,
    pub service: ServiceInfo,
    pub gles: String,
    pub egl: String,
    pub gfx: String,
    pub wsa_next: WsaNextInfo,
}

pub fn status(fork_dir: &Path) -> StatusInfo {
    let running = is_running();
    let service = query_service();
    let gles = dll_state(GLES, fork_dir);
    let egl = dll_state(EGL, fork_dir);
    let gfx = gfx_state();
    let wsa_next = wsa_next_info(running);
    StatusInfo { running, service, gles, egl, gfx, wsa_next }
}

// ---------------------------------------------------------------- folders

#[derive(Clone, Copy, Debug, Default)]
pub struct FolderInfo {
    pub exists: bool,
    pub bytes: u64,
    pub files: u64,
}

pub fn measure(dir: &Path) -> FolderInfo {
    fn walk(d: &Path, info: &mut FolderInfo) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue; // reparse points are skipped
            }
            if ft.is_dir() {
                walk(&e.path(), info);
            } else if let Ok(m) = e.metadata() {
                info.bytes += m.len();
                info.files += 1;
            }
        }
    }
    if !dir.is_dir() {
        return FolderInfo::default();
    }
    let mut info = FolderInfo { exists: true, ..Default::default() };
    walk(dir, &mut info);
    info
}

pub fn human(bytes: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", U[i]) }
}

pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn folder_text(f: &FolderInfo) -> String {
    if f.exists { format!("{}, 파일 {}개", human(f.bytes), thousands(f.files)) } else { "없음".into() }
}

/// Deletes the contents of one of the launcher-owned data folders (keeps the folder).
pub fn clear_folder(dir: &Path) -> Result<(u32, u32), String> {
    let allowed = [paths::blob_cache(), paths::texture_cache(), paths::trace()];
    let norm = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    if !allowed.iter().any(|a| norm(a) == norm(dir)) {
        return Err(format!("허용되지 않은 폴더: {}", dir.display()));
    }
    if !dir.is_dir() {
        return Ok((0, 0));
    }
    let (mut ok, mut bad) = (0, 0);
    let rd = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else {
            bad += 1;
            continue;
        };
        let r = if ft.is_symlink() {
            // a junction / link: remove the link itself, never its target
            std::fs::remove_dir(&p).or_else(|_| std::fs::remove_file(&p))
        } else if ft.is_dir() {
            std::fs::remove_dir_all(&p)
        } else {
            if let Ok(m) = e.metadata() {
                let mut perm = m.permissions();
                if perm.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    perm.set_readonly(false);
                    let _ = std::fs::set_permissions(&p, perm);
                }
            }
            std::fs::remove_file(&p)
        };
        if r.is_ok() { ok += 1 } else { bad += 1 }
    }
    Ok((ok, bad))
}

// ---------------------------------------------------------------- stop

pub enum StopOutcome {
    Stopped,
    StopPending(u32),
    StillRunning,
}

/// The adb server keeps the TCP device from earlier `adb connect` calls and reconnects to it, and
/// WSA-Next's relay starts Android again on an incoming adb connection. Drop the device and stop the
/// server (only when an adb server is running, so no new one is started for nothing).
fn release_adb(_log: Log) -> Result<(), Cancelled> {
    if !process_exists("adb") || !paths::adb().is_file() {
        return Ok(());
    }
    adb(15, &["disconnect", SERIAL])?;
    adb(15, &["kill-server"])?;
    Ok(())
}

pub fn stop(log: Log) -> Result<StopOutcome, Cancelled> {
    release_adb(log)?;
    if !is_running() && matches!(query_service().state, SvcState::Stopped | SvcState::Missing) {
        log("WSA는 이미 꺼져 있습니다.".into());
        return Ok(StopOutcome::Stopped);
    }
    log("WSA 끄는 중… (WsaClient /shutdown)".into());
    match proc::run(&paths::wsa_client_alias(), &["/shutdown"], Duration::from_secs(60), true) {
        Ok(r) if r.timed_out => log("WsaClient /shutdown 이 60초 안에 끝나지 않았습니다.".into()),
        Ok(_) => {}
        Err(e) => {
            if proc::cancelled() {
                return Err(Cancelled);
            }
            log(format!("WsaClient 실행 실패: {e}"));
        }
    }
    let start = Instant::now();
    let mut svc = query_service();
    while start.elapsed() < Duration::from_secs(90) {
        svc = query_service();
        if !is_running() && matches!(svc.state, SvcState::Stopped | SvcState::Missing) {
            release_adb(log)?; // in case something reconnected while WSA was shutting down
            log(format!("WSA 꺼짐 ({}초).", start.elapsed().as_secs()));
            return Ok(StopOutcome::Stopped);
        }
        proc::sleep(Duration::from_secs(1))?;
    }
    if svc.state == SvcState::StopPending {
        log(format!("WsaService 가 StopPending 상태에 멈춰 있습니다 (PID {}).", svc.pid));
        return Ok(StopOutcome::StopPending(svc.pid));
    }
    log(format!(
        "WSA가 아직 꺼지지 않았습니다 (서비스: {}, 프로세스 남음: {}).",
        service_text(svc.state),
        if is_running() { "예" } else { "아니요" }
    ));
    Ok(StopOutcome::StillRunning)
}

// ---------------------------------------------------------------- start (port of play.ps1)

pub(crate) fn adb(timeout_s: u64, args: &[&str]) -> Result<ProcResult, Cancelled> {
    match proc::run(&paths::adb(), args, Duration::from_secs(timeout_s), true) {
        Ok(r) => Ok(r),
        Err(_) if proc::cancelled() => Err(Cancelled),
        Err(e) => Ok(ProcResult { code: -1, stderr: e, ..Default::default() }),
    }
}

pub(crate) fn shell(timeout_s: u64, script: &str) -> Result<ProcResult, Cancelled> {
    adb(timeout_s, &["-s", SERIAL, "shell", script])
}

fn wait_boot(log: Log, allow_launch_fallback: bool) -> Result<bool, Cancelled> {
    let mut launched = false;
    let exe = paths::wsa_next_exe();
    for i in 0..60 {
        adb(20, &["connect", SERIAL])?;
        let b = adb(15, &["-s", SERIAL, "shell", "getprop", "sys.boot_completed"])?;
        if b.out() == "1" {
            return Ok(true);
        }
        if i > 0 && i % 5 == 0 {
            log(format!("Android 부팅 기다리는 중… ({}초)", i * 3));
        }
        if allow_launch_fallback && !launched && i == 10 && !process_exists("vmmemWSA") && exe.is_file() {
            launched = true;
            log("adb connect 로 시작되지 않아 WSA-Next.exe launch 를 실행합니다.".into());
            if let Err(e) = proc::run(&exe, &["launch"], Duration::from_secs(60), false) {
                if proc::cancelled() {
                    return Err(Cancelled);
                }
                log(format!("WSA-Next.exe launch 실패: {e}"));
            }
        }
        proc::sleep(Duration::from_secs(3))?;
    }
    Ok(false)
}

fn root(on: bool, log: Log) -> Result<bool, Cancelled> {
    adb(30, &["-s", SERIAL, if on { "root" } else { "unroot" }])?;
    proc::sleep(Duration::from_secs(4))?;
    wait_boot(log, false)
}

fn check_adb(log: Log) -> bool {
    let a = paths::adb();
    if a.is_file() {
        return true;
    }
    log(format!("adb.exe 없음: {} (설치 프로그램을 다시 실행하세요)", a.display()));
    false
}

/// "WSA 켜기": starts Android only (adb connect, WSA-Next.exe launch fallback), waits for boot.
pub fn start_android(log: Log) -> Result<bool, Cancelled> {
    if !check_adb(log) {
        return Ok(false);
    }
    log(if is_running() { "WSA 실행 중. 연결 중…".into() } else { "WSA 시작 중…".into() });
    if !wait_boot(log, true)? {
        log("Android가 시작되지 않았습니다. 개발자 모드가 켜져 있나요? (WSA-Next.exe developer-mode on)".into());
        return Ok(false);
    }
    log("Android 준비됨.".into());
    Ok(true)
}

fn cpuinfo_file() -> Result<PathBuf, String> {
    let p = std::env::temp_dir().join(format!("mugimido-cpuinfo.arm64.{CORES}.txt"));
    std::fs::write(&p, paths::cpuinfo_4()).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(p)
}

pub fn start_game(four_cores: bool, audio_boost: bool, log: Log) -> Result<bool, Cancelled> {
    if !start_android(log)? {
        return Ok(false);
    }
    shell(30, &format!("am force-stop {PACKAGE}"))?;

    const CPU_COUNT: &str = "grep -c processor /system/etc/cpuinfo.arm64.txt";
    if four_cores {
        let now = shell(15, CPU_COUNT)?;
        if now.out() != CORES.to_string() {
            match cpuinfo_file() {
                Err(e) => log(format!("cpuinfo 파일을 만들 수 없습니다: {e}")),
                Ok(src) => {
                    log("4코어 cpuinfo 적용 중 (adb root)…".into());
                    if !root(true, log)? {
                        log("root 후 adb가 돌아오지 않았습니다.".into());
                        return Ok(false);
                    }
                    let remote = format!("/data/local/tmp/cpuinfo.arm64.{CORES}.txt");
                    let src_s = src.to_string_lossy().to_string();
                    adb(60, &["-s", SERIAL, "push", &src_s, &remote])?;
                    shell(
                        30,
                        &format!(
                            "chmod 644 {remote}; chcon u:object_r:system_file:s0 {remote}; \
                             nsenter -t 1 -m -- mount --bind {remote} /system/etc/cpuinfo.arm64.txt"
                        ),
                    )?;
                    root(false, log)?;
                }
            }
        }
    }
    let count = shell(15, CPU_COUNT)?;
    log(format!("ARM cpuinfo 프로세서 수: {}", count.out()));

    log("게임 시작…".into());
    let start = shell(30, &format!("am start -n {ACTIVITY}"))?;
    if start.all().to_lowercase().contains("error") {
        log(start.all());
    }

    proc::sleep(Duration::from_secs(12))?;
    let line = shell(20, "logcat -d | grep 'SystemInfo CPU' | tail -1")?;
    let line = line.out();
    if !line.is_empty() {
        let shown = match line.find("Unity") {
            Some(i) => {
                let rest = &line[i + 5..];
                format!("Unity: {}", rest.trim_start().trim_start_matches(':').trim_start())
            }
            None => line.to_string(),
        };
        log(shown);
    }

    if audio_boost {
        log("소리 스레드 우선순위 올리는 중 (adb root)…".into());
        if root(true, log)? {
            let script = format!(
                "p=$(pidof {PACKAGE}); for d in /proc/$p/task/*; do n=$(cat $d/comm 2>/dev/null); \
                 case \"$n\" in NativeThread|AudioTrack) chrt -f -p ${{d##*/}} 2 >/dev/null 2>&1; \
                 echo $n=$(awk '{{print $41}}' $d/stat);; esac; done"
            );
            let mut done = String::new();
            let t = Instant::now();
            while !done.contains("NativeThread") && t.elapsed() < Duration::from_secs(60) {
                proc::sleep(Duration::from_secs(2))?;
                let r = shell(20, &script)?;
                done = r.stdout.split('\n').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
            }
            log(if done.contains("NativeThread") {
                format!("소리 스레드 (1 = 실시간): {done}")
            } else {
                format!("NativeThread 를 60초 안에 찾지 못했습니다. {done}")
            });
            root(false, log)?;
        } else {
            log("root 후 adb가 돌아오지 않았습니다.".into());
        }
    }
    log("완료.".into());
    Ok(true)
}

// ---------------------------------------------------------------- DLL install / restore

fn copy_verified(src: &Path, dst_dir: &Path, name: &str, log: Log) -> bool {
    let dst = dst_dir.join(name);
    let Some(want) = sha256(src) else {
        log(format!("복사할 파일 없음: {}", src.display()));
        return false;
    };
    if sha256(&dst).as_deref() == Some(want.as_str()) {
        log(format!("{name}: 이미 같음."));
        return true;
    }
    if let Err(e) = std::fs::copy(src, &dst) {
        log(format!("{name}: 복사 실패 — {e}"));
        return false;
    }
    let got = sha256(&dst);
    if got.as_deref() != Some(want.as_str()) {
        log(format!("{name}: 해시가 다릅니다! ({})", got.unwrap_or_default()));
        return false;
    }
    log(format!("{name}: 복사 및 확인 완료."));
    true
}

/// Copies Oww's DLLs into the WSA folder. WSA-Next's own files are first kept in `backup_dir`
/// as <name>.orig (once; only when the installed file is not already Oww's).
pub fn install_fork(fork_dir: &Path, wsa_dir: &Path, backup_dir: &Path, log: Log) -> bool {
    if is_running() {
        log("WSA가 실행 중이라 설치할 수 없습니다.".into());
        return false;
    }
    for n in [GLES, EGL] {
        if !fork_dir.join(n).is_file() {
            log(format!("Oww DLL 없음: {}", fork_dir.join(n).display()));
            return false;
        }
    }
    for n in [GLES, EGL] {
        let installed = wsa_dir.join(n);
        let backup = backup_dir.join(format!("{n}.orig"));
        if !backup.is_file() && installed.is_file() && sha256(&installed) != sha256(&fork_dir.join(n)) {
            let r = std::fs::create_dir_all(backup_dir).and_then(|_| std::fs::copy(&installed, &backup));
            match r {
                Ok(_) => log(format!("{n}: WSA-Next 원본 백업 ({})", backup.display())),
                Err(e) => {
                    log(format!("{n}: 백업 실패 — {e}. 설치를 멈춥니다."));
                    return false;
                }
            }
        }
    }
    let mut ok = true;
    for n in [GLES, EGL] {
        ok &= copy_verified(&fork_dir.join(n), wsa_dir, n, log);
    }
    log(if ok { "Oww 설치 완료.".into() } else { "Oww 설치 중 문제가 있었습니다.".into() });
    ok
}

pub fn restore_original(wsa_dir: &Path, backup_dir: &Path, log: Log) -> bool {
    if is_running() {
        log("WSA가 실행 중이라 복원할 수 없습니다.".into());
        return false;
    }
    let orig = |n: &str| backup_dir.join(format!("{n}.orig"));
    for n in [GLES, EGL] {
        if !orig(n).is_file() {
            log(format!("백업 없음: {}", orig(n).display()));
            return false;
        }
    }
    let mut ok = true;
    for n in [GLES, EGL] {
        ok &= copy_verified(&orig(n), wsa_dir, n, log);
    }
    // gfxstream_backend.dll: the installer never changes it, so a backup exists only on the dev PC.
    if orig(GFX).is_file() {
        ok &= copy_verified(&orig(GFX), wsa_dir, GFX, log);
    }
    log(if ok { "WSA-Next 원본으로 복원 완료.".into() } else { "복원 중 문제가 있었습니다.".into() });
    ok
}
