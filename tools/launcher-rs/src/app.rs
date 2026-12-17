//! The launcher window: main view (picture + diagonal panel) and the 고급 설정 overlay.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, Mesh, Rect, RichText, Sense, Shape, Stroke, TextureHandle,
    TextureOptions, Ui, UiBuilder, pos2, vec2,
};

use crate::ini::{self, IniValues};
use crate::paths::{self, EGL, GFX, GLES};
use crate::proc::{self, Cancelled};
use crate::settings::Settings;
use crate::theme::{self as t, Kind};
use crate::setup::{self, SetupState};
use crate::update::{self, LauncherUpdate, UpdateReport};
use crate::wsa::{self, FolderInfo, StatusInfo, StopOutcome};

pub const WIDTH: f32 = 880.0;
pub const HEIGHT: f32 = 540.0;
pub const TITLE: &str = "Overflow Warning";
/// Feedback channel (the only other link the launcher opens).
pub const DISCORD_INVITE: &str = "https://discord.gg/H3dVYcMAyx";
const DISCLAIMER: [&str; 2] = [
    "* 모든 게임 이미지 및 리소스의 저작권은 AISNO Games에 있습니다.",
    "* 본 프로그램은 비영리 목적의 팬 메이드 도구이며, 공식 서비스와 무관합니다.",
];

// ================================================================ messages from worker threads

enum Msg {
    Log(String),
    Running(bool),
    Status(Box<StatusInfo>),
    Folders(FolderInfo, FolderInfo, FolderInfo),
    OpDone,
    AdminCmd(u32),
    Update(Box<UpdateReport>),
    Background(Option<ColorImage>, Option<String>),
    Setup(Box<SetupState>),
    Download(Option<f32>),
    Restart(PathBuf),
}

#[derive(Clone)]
struct Bus {
    tx: Sender<Msg>,
    ctx: egui::Context,
}

impl Bus {
    fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        self.ctx.request_repaint();
    }
    fn log(&self, s: String) {
        self.send(Msg::Log(s));
    }
}

// ================================================================ dialogs

#[derive(Clone)]
enum Action {
    ClearCache(PathBuf, &'static str),
    DeleteTrace,
    /// After the "neither fork nor original" warning.
    DllConfirm(bool),
    DllRun(bool),
    CloseWhileBusy,
}

enum Dialog {
    Confirm(String, Action),
    Info(String),
    AdminCmd(u32),
    Update(Box<UpdateReport>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Start,
    Status,
    Cache,
    Settings,
    Manage,
    Launcher,
}

const SECTIONS: [(Section, &str); 6] = [
    (Section::Start, "시작 옵션"),
    (Section::Status, "상태"),
    (Section::Cache, "캐시"),
    (Section::Settings, "그래픽 설정"),
    (Section::Manage, "관리"),
    (Section::Launcher, "런처"),
];

// ================================================================ screenshot mode

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    MainOff,
    MainOn,
    MainBusy,
    AdvStatus,
    AdvSettings,
    AdvLauncher,
    AdvStart,
    AdvCache,
    AdvManage,
    SetupMissing,
    SetupDone,
}

impl Scene {
    pub fn parse(s: &str) -> Option<Scene> {
        Some(match s {
            "main-off" => Scene::MainOff,
            "main-on" => Scene::MainOn,
            "main-busy" => Scene::MainBusy,
            "adv-status" => Scene::AdvStatus,
            "adv-settings" => Scene::AdvSettings,
            "adv-launcher" => Scene::AdvLauncher,
            "adv-start" => Scene::AdvStart,
            "adv-cache" => Scene::AdvCache,
            "adv-manage" => Scene::AdvManage,
            "setup-missing" => Scene::SetupMissing,
            "setup-done" => Scene::SetupDone,
            _ => return None,
        })
    }
}

pub struct Shot {
    pub scene: Scene,
    pub out: PathBuf,
    frames: u32,
    requested: bool,
    done: Arc<AtomicBool>,
}

impl Shot {
    pub fn new(scene: Scene, out: PathBuf) -> Shot {
        Shot { scene, out, frames: 0, requested: false, done: Arc::new(AtomicBool::new(false)) }
    }
}

// ================================================================ app

pub struct App {
    bus: Bus,
    rx: Receiver<Msg>,
    settings: Settings,
    shot: Option<Shot>,
    hwnd: Option<isize>,

    busy: bool,
    refreshing: bool,
    wsa_running: bool,
    status: Option<StatusInfo>,
    folders: Option<(FolderInfo, FolderInfo, FolderInfo)>,
    progress: String,
    log: Vec<String>,

    ini: IniValues,
    /// What mugimido.ini held at the last load (to save edits made in a text field once).
    ini_file: IniValues,
    env_note: String,
    fork_dir_text: String,

    advanced: Option<Section>,
    setup: Option<SetupState>,
    setup_open: bool,
    setup_auto_done: bool,
    download: Option<f32>,
    dialog: Option<Dialog>,
    close_confirmed: bool,

    bg: Option<TextureHandle>,
    bg_loading: bool,
    bg_error: Option<String>,
}

fn now_hms() -> String {
    // local time via Win32 (no chrono dependency)
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    format!("{:02}:{:02}:{:02}", st.wHour, st.wMinute, st.wSecond)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shot: Option<Shot>) -> App {
        t::install_fonts(&cc.egui_ctx);
        t::apply_visuals(&cc.egui_ctx);
        let hwnd = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            match cc.window_handle().map(|h| h.as_raw()) {
                Ok(RawWindowHandle::Win32(w)) => Some(w.hwnd.get()),
                _ => None,
            }
        };
        if let Some(h) = hwnd {
            t::dark_title_bar(h);
        }
        let (tx, rx) = channel();
        let bus = Bus { tx, ctx: cc.egui_ctx.clone() };
        let preview = shot.is_some();
        let settings = if preview { Settings::default() } else { Settings::load() };
        let mut app = App {
            bus,
            rx,
            fork_dir_text: settings.fork_dll_folder.clone().unwrap_or_default(),
            settings,
            shot,
            hwnd,
            busy: false,
            refreshing: false,
            wsa_running: false,
            status: None,
            folders: None,
            progress: String::new(),
            log: Vec::new(),
            ini: IniValues::defaults(),
            ini_file: IniValues::defaults(),
            env_note: String::new(),
            advanced: None,
            setup: None,
            setup_open: false,
            setup_auto_done: false,
            download: None,
            dialog: None,
            close_confirmed: false,
            bg: None,
            bg_loading: false,
            bg_error: None,
        };
        app.load_background();
        if preview {
            app.preview_state();
        } else {
            app.load_ini_to_ui();
            app.wsa_running = wsa::is_running();
            app.refresh_all();
            app.start_running_poll();
            app.check_setup();
        }
        app
    }

    fn preview(&self) -> bool {
        self.shot.is_some()
    }

    fn fork_dir(&self) -> PathBuf {
        self.settings.fork_dll_folder.as_deref().map(PathBuf::from).unwrap_or_else(paths::default_fork_dir)
    }

    // ------------------------------------------------------------ log / ops

    fn add_log(&mut self, msg: String) {
        self.log.push(format!("[{}] {msg}", now_hms()));
        if self.log.len() > 2000 {
            self.log.drain(..500);
        }
        self.progress = msg;
    }

    /// Runs one long operation at a time on a worker thread.
    fn run_op(&mut self, name: &str, op: impl FnOnce(&Bus) -> Result<(), Cancelled> + Send + 'static) {
        if self.busy || self.preview() {
            return;
        }
        self.busy = true;
        self.add_log(format!("{name}…"));
        let bus = self.bus.clone();
        let name = name.to_string();
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| op(&bus)));
            match r {
                Ok(Ok(())) => {}
                Ok(Err(Cancelled)) => bus.log(format!("{name}: 취소됨.")),
                Err(_) => bus.log(format!("{name} 실패: 내부 오류")),
            }
            bus.send(Msg::OpDone);
        });
    }

    fn refresh_all(&mut self) {
        if self.preview() || self.refreshing {
            return;
        }
        self.refreshing = true;
        let bus = self.bus.clone();
        let fork = self.fork_dir();
        std::thread::spawn(move || {
            bus.send(Msg::Folders(
                wsa::measure(&paths::blob_cache()),
                wsa::measure(&paths::texture_cache()),
                wsa::measure(&paths::trace()),
            ));
            bus.send(Msg::Running(wsa::is_running()));
            let st = wsa::status(&fork);
            bus.send(Msg::Status(Box::new(st)));
        });
    }

    /// Cheap process check every 3 s, so the main view follows WSA started/stopped elsewhere.
    fn start_running_poll(&self) {
        let bus = self.bus.clone();
        std::thread::spawn(move || {
            loop {
                if proc::sleep(Duration::from_secs(3)).is_err() {
                    return;
                }
                bus.send(Msg::Running(wsa::is_running()));
            }
        });
    }

    fn handle_messages(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Log(s) => self.add_log(s),
                Msg::Running(r) => {
                    if r != self.wsa_running {
                        self.wsa_running = r;
                        if let Some(st) = &mut self.status {
                            st.running = r;
                        }
                    }
                }
                Msg::Status(st) => {
                    self.wsa_running = st.running;
                    self.status = Some(*st);
                    self.refreshing = false;
                }
                Msg::Folders(a, b, c) => self.folders = Some((a, b, c)),
                Msg::OpDone => {
                    self.busy = false;
                    self.download = None;
                    self.refresh_all();
                    if self.setup_open {
                        self.check_setup();
                    }
                }
                Msg::AdminCmd(pid) => self.dialog = Some(Dialog::AdminCmd(pid)),
                Msg::Update(r) => self.dialog = Some(Dialog::Update(r)),
                Msg::Setup(st) => {
                    let mut st = *st;
                    if st.game.is_none() && self.wsa_running {
                        st.game = self.setup.as_ref().and_then(|o| o.game);
                    }
                    if st.game == Some(true) && !self.settings.game_seen {
                        self.settings.game_seen = true;
                        self.save_settings();
                    }
                    if !self.setup_auto_done {
                        self.setup_auto_done = true;
                        if self.setup_needed(&st) {
                            self.setup_open = true;
                        }
                    }
                    self.setup = Some(st);
                }
                Msg::Download(p) => self.download = p,
                Msg::Restart(exe) => {
                    self.settings.fork_dll_folder = None; // the default is now %LOCALAPPDATA%\Mugimido\dll
                    self.fork_dir_text.clear();
                    self.save_settings();
                    let _ = std::process::Command::new(&exe).spawn();
                    self.close_confirmed = true;
                    proc::CANCEL.store(true, Ordering::Relaxed);
                    self.bus.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Msg::Background(img, err) => {
                    self.bg_loading = false;
                    self.bg_error = err;
                    self.bg = img.map(|i| self.bus.ctx.load_texture("background", i, TextureOptions::LINEAR));
                }
            }
        }
    }

    // ------------------------------------------------------------ background picture

    fn background_path(&self) -> Option<PathBuf> {
        match &self.settings.background_image {
            Some(p) => Some(PathBuf::from(p)),
            None => Some(paths::default_background()).filter(|p| p.is_file()),
        }
    }

    fn load_background(&mut self) {
        let Some(path) = self.background_path() else {
            self.bg = None;
            self.bg_error = None;
            return;
        };
        self.bg_loading = true;
        let bus = self.bus.clone();
        std::thread::spawn(move || {
            let r = (|| -> Result<ColorImage, String> {
                let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                let mut img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
                const MAX: u32 = 2560;
                if img.width() > MAX || img.height() > MAX {
                    img = img.resize(MAX, MAX, image::imageops::FilterType::Triangle);
                }
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                Ok(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
            })();
            match r {
                Ok(img) => bus.send(Msg::Background(Some(img), None)),
                Err(e) => bus.send(Msg::Background(None, Some(format!("배경 이미지를 열 수 없습니다: {e}")))),
            }
        });
    }

    // ------------------------------------------------------------ ini

    fn load_ini_to_ui(&mut self) {
        match ini::IniFile::load(&paths::ini()) {
            Ok(f) => {
                self.ini = IniValues::from_ini(&f);
                self.ini_file = self.ini.clone();
            }
            Err(e) => self.add_log(format!("mugimido.ini 읽기 실패: {e}")),
        }
        let env = ini::env_overrides();
        self.env_note =
            if env.is_empty() { String::new() } else { format!("환경 변수가 파일보다 우선합니다: {}", env.join(", ")) };
    }

    fn save_ini_values(&mut self, values: Vec<(&'static str, String)>) {
        if self.preview() {
            return;
        }
        match ini::save_values(&paths::ini(), &values) {
            Ok(()) => self.add_log("mugimido.ini 저장함. 다음 WSA 시작 때 적용됩니다.".into()),
            Err(e) => self.add_log(format!("mugimido.ini 저장 실패: {e}")),
        }
        self.load_ini_to_ui();
    }

    fn save_settings(&mut self) {
        if self.preview() {
            return;
        }
        if let Err(e) = self.settings.save() {
            self.add_log(format!("launcher.json 저장 실패: {e}"));
        }
    }

    // ------------------------------------------------------------ actions

    fn start_game(&mut self) {
        let (cores, audio) = (self.settings.four_cores, self.settings.audio_priority);
        self.run_op("게임 실행", move |bus| {
            let log = |s: String| bus.log(s);
            wsa::start_game(cores, audio, &log).map(|_| ())
        });
    }

    fn start_wsa(&mut self) {
        self.run_op("WSA 켜기", |bus| {
            let log = |s: String| bus.log(s);
            wsa::start_android(&log).map(|_| ())
        });
    }

    fn stop_wsa(&mut self) {
        self.run_op("WSA 끄기", |bus| stop_and_report(bus).map(|_| ()));
    }

    fn check_updates(&mut self) {
        self.run_op("업데이트 확인", |bus| {
            let r = update::check();
            bus.send(Msg::Update(Box::new(r)));
            bus.log("업데이트 확인 끝.".into());
            Ok(())
        });
    }

    fn ask_clear_cache(&mut self, dir: PathBuf, name: &'static str) {
        if wsa::is_running() {
            self.wsa_running = true;
            self.dialog = Some(Dialog::Info("WSA가 실행 중입니다. 먼저 WSA를 끄세요.".into()));
            return;
        }
        self.dialog = Some(Dialog::Confirm(format!("{name}를 비울까요?\n{}", dir.display()), Action::ClearCache(dir, name)));
    }

    fn ask_dll_op(&mut self, install: bool) {
        self.commit_fork_dir();
        let what = if install { "Oww 설치" } else { "WSA-Next 원본 복원" };
        if let Some(st) = &self.status {
            if st.gles == wsa::UNKNOWN || st.egl == wsa::UNKNOWN {
                self.dialog = Some(Dialog::Confirm(
                    format!(
                        "지금 설치된 DLL이 Oww도 WSA-Next 원본도 아닙니다 (libGLESv2: {}, libEGL: {}).\n덮어쓰고 {what}할까요?",
                        st.gles, st.egl
                    ),
                    Action::DllConfirm(install),
                ));
                return;
            }
        }
        self.dll_confirm(install);
    }

    fn dll_confirm(&mut self, install: bool) {
        let what = if install { "Oww 설치" } else { "WSA-Next 원본 복원" };
        let text = if wsa::is_running() {
            format!("{what}하려면 WSA를 꺼야 합니다. 게임도 종료됩니다.\nWSA를 끄고 계속할까요?")
        } else {
            format!("{what}할까요?")
        };
        self.dialog = Some(Dialog::Confirm(text, Action::DllRun(install)));
    }

    fn do_action(&mut self, a: Action, ctx: &egui::Context) {
        match a {
            Action::ClearCache(dir, name) => self.run_op(&format!("{name} 비우기"), move |bus| {
                if wsa::is_running() {
                    bus.log("WSA가 실행 중이라 취소했습니다.".into());
                    return Ok(());
                }
                match wsa::clear_folder(&dir) {
                    Ok((ok, bad)) => bus.log(format!(
                        "{name}: {ok}개 지움{}",
                        if bad > 0 { format!(", {bad}개 실패") } else { String::new() }
                    )),
                    Err(e) => bus.log(e),
                }
                Ok(())
            }),
            Action::DeleteTrace => self.delete_trace(),
            Action::DllConfirm(install) => self.dll_confirm(install),
            Action::DllRun(install) => {
                let fork = self.fork_dir();
                let what = if install { "Oww 설치" } else { "WSA-Next 원본 복원" };
                self.run_op(what, move |bus| {
                    let log = |s: String| bus.log(s);
                    if wsa::is_running() && !stop_and_report(bus)? {
                        bus.log("WSA가 꺼지지 않아 중단했습니다.".into());
                        return Ok(());
                    }
                    setup::dll_op(install, &fork, &log);
                    Ok(())
                });
            }
            Action::CloseWhileBusy => {
                self.close_confirmed = true;
                proc::CANCEL.store(true, Ordering::Relaxed);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn toggle_trace(&mut self, on: bool) {
        if self.preview() {
            return;
        }
        if on {
            match std::fs::create_dir_all(paths::trace()) {
                Ok(()) => self.add_log("진단 기록 켬 (다음 WSA 시작부터 기록).".into()),
                Err(e) => self.add_log(format!("진단 기록 변경 실패: {e}")),
            }
        } else if paths::trace().is_dir() {
            let info = wsa::measure(&paths::trace());
            if info.files > 0 {
                self.dialog = Some(Dialog::Confirm(
                    format!("angle-trace 폴더와 기록 파일 {}개({})를 지울까요?", info.files, wsa::human(info.bytes)),
                    Action::DeleteTrace,
                ));
                return;
            }
            self.delete_trace();
        }
        self.update_folders_now();
    }

    fn delete_trace(&mut self) {
        let r = wsa::clear_folder(&paths::trace()).and_then(|_| std::fs::remove_dir(paths::trace()).map_err(|e| e.to_string()));
        match r {
            Ok(()) => self.add_log("진단 기록 끔 (angle-trace 폴더 삭제).".into()),
            Err(e) => self.add_log(format!(
                "진단 기록 변경 실패: {e}{}",
                if wsa::is_running() { " (WSA 실행 중에는 파일이 잠겨 있을 수 있습니다)" } else { "" }
            )),
        }
        self.update_folders_now();
    }

    fn update_folders_now(&mut self) {
        let bus = self.bus.clone();
        std::thread::spawn(move || {
            bus.send(Msg::Folders(
                wsa::measure(&paths::blob_cache()),
                wsa::measure(&paths::texture_cache()),
                wsa::measure(&paths::trace()),
            ))
        });
    }

    fn commit_fork_dir(&mut self) {
        let text = self.fork_dir_text.trim().to_string();
        let new = if text.is_empty() { None } else { Some(text) };
        if new == self.settings.fork_dll_folder {
            return;
        }
        self.settings.fork_dll_folder = new;
        self.save_settings();
        self.add_log(format!("포크 DLL 폴더: {}", self.fork_dir().display()));
        self.refresh_all();
    }

    fn parent(&self) -> Option<ParentWindow> {
        self.hwnd.map(ParentWindow)
    }

    fn browse_fork_dir(&mut self) {
        let mut d = rfd::FileDialog::new().set_title("Oww DLL 폴더");
        let cur = self.fork_dir();
        if cur.is_dir() {
            d = d.set_directory(&cur);
        }
        if let Some(p) = self.parent() {
            d = d.set_parent(&p);
        }
        if let Some(dir) = d.pick_folder() {
            self.fork_dir_text = dir.to_string_lossy().to_string();
            self.commit_fork_dir();
        }
    }

    fn browse_background(&mut self) {
        let mut d = rfd::FileDialog::new()
            .set_title("배경 이미지")
            .add_filter("이미지 (webp, png, jpg)", &["webp", "png", "jpg", "jpeg"])
            .add_filter("모든 파일", &["*"]);
        if let Some(dir) = self.background_path().and_then(|p| p.parent().map(Path::to_path_buf)).filter(|d| d.is_dir()) {
            d = d.set_directory(dir);
        }
        if let Some(p) = self.parent() {
            d = d.set_parent(&p);
        }
        if let Some(file) = d.pick_file() {
            self.settings.background_image = Some(file.to_string_lossy().to_string());
            self.save_settings();
            self.add_log(format!("배경 이미지: {}", file.display()));
            self.load_background();
        }
    }

    // ------------------------------------------------------------ screenshot fakes

    fn preview_state(&mut self) {
        let Some(shot) = &self.shot else { return };
        let scene = shot.scene;
        let on = !matches!(scene, Scene::MainOff);
        self.wsa_running = on;
        let svc = if on {
            wsa::ServiceInfo { state: wsa::SvcState::Running, pid: 4321 }
        } else {
            wsa::ServiceInfo { state: wsa::SvcState::Stopped, pid: 0 }
        };
        let gles = if matches!(scene, Scene::MainOff) { wsa::ORIGINAL } else { wsa::FORK };
        self.status = Some(StatusInfo {
            running: on,
            service: svc,
            gles: gles.into(),
            egl: gles.into(),
            gfx: "WSA-Next 원본 (알려진 버전)".into(),
            wsa_next: wsa::WsaNextInfo {
                version: "0.4.5 (x64) / 패키지 2407.40000.4.0 (D:\\WSA-Next)".into(),
                android_release: Some("15.0.20261215".into()),
            },
        });
        let f = |bytes, files| FolderInfo { exists: true, bytes, files };
        self.folders = Some((f(222_700_000, 1024), f(1_395_000_000, 3310), FolderInfo::default()));
        self.ini = IniValues::defaults();
        self.add_log("WSA 시작 중…".into());
        self.add_log("Android 준비됨.".into());
        if scene == Scene::MainBusy {
            self.busy = true;
            self.add_log("Android 부팅 기다리는 중… (15초)".into());
        } else {
            self.add_log("완료.".into());
        }
        if matches!(scene, Scene::SetupMissing | Scene::SetupDone) {
            let done = scene == Scene::SetupDone;
            self.setup_open = true;
            self.wsa_running = done;
            self.settings.play_registered = done;
            self.settings.game_seen = done;
            self.setup = Some(SetupState {
                self_installed: done,
                wsa_package: true,
                wsa_next_exe: true,
                dev_mode: Some(true),
                adb: done,
                game: if done { Some(true) } else { None },
                oww: done,
                oww_available: true,
                avx2: true,
            });
            if !done {
                self.download = Some(0.42);
                self.busy = true;
                self.add_log("Google platform-tools 내려받는 중… (dl.google.com)".into());
            }
        }
        self.advanced = match scene {
            Scene::AdvStatus => Some(Section::Status),
            Scene::AdvSettings => Some(Section::Settings),
            Scene::AdvLauncher => Some(Section::Launcher),
            Scene::AdvStart => Some(Section::Start),
            Scene::AdvCache => Some(Section::Cache),
            Scene::AdvManage => Some(Section::Manage),
            _ => None,
        };
    }

    fn drive_shot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.shot else { return };
        if shot.done.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        shot.frames += 1;
        ctx.request_repaint();
        if !shot.requested && shot.frames > 15 && !self.bg_loading {
            shot.requested = true;
            let out = shot.out.clone();
            let done = shot.done.clone();
            let c = ctx.clone();
            ctx.request_screenshot(move |img| {
                let [w, h] = img.resolution();
                let mut buf = Vec::with_capacity(w * h * 4);
                for p in img.pixels() {
                    buf.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
                }
                if let Some(b) = image::RgbaImage::from_raw(w as u32, h as u32, buf) {
                    let _ = b.save(&out);
                }
                done.store(true, Ordering::Relaxed);
                c.request_repaint();
            });
        }
    }

    // ============================================================ main view

    fn main_view(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let (w, h) = (full.width(), full.height());
        let painter = ui.painter().clone();
        painter.rect_filled(full, 0.0, t::BG);

        // the panel's left edge: a gentle diagonal from 55% of the width at the top to 47% at the bottom
        let x_top = full.left() + w * 0.55;
        let x_bot = full.left() + w * 0.47;

        // picture on the left only, scaled to cover that area, top-aligned (keeps the logo)
        let pic = Rect::from_min_max(full.min, pos2(x_top, full.bottom()));
        if let Some(tex) = &self.bg {
            let [iw, ih] = tex.resolution().map(|v| v as f32);
            let s = (pic.width() / iw).max(pic.height() / ih);
            let (vw, vh) = (pic.width() / (iw * s), pic.height() / (ih * s)); // visible fraction
            let uv = Rect::from_min_size(pos2((1.0 - vw) / 2.0, 0.0), vec2(vw.min(1.0), vh.min(1.0)));
            painter.image(tex.id(), pic, uv, Color32::WHITE);

            // top gradient over the picture: black 60% at the top, 0 at 18%
            let g_bottom = full.top() + h * 0.18;
            let mut mesh = Mesh::default();
            mesh.colored_vertex(pic.left_top(), Color32::from_black_alpha(153));
            mesh.colored_vertex(pic.right_top(), Color32::from_black_alpha(153));
            mesh.colored_vertex(pos2(pic.right(), g_bottom), Color32::TRANSPARENT);
            mesh.colored_vertex(pos2(pic.left(), g_bottom), Color32::TRANSPARENT);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(Shape::mesh(mesh));
        }

        // soft shadow band left of the edge so the picture blends into the panel
        let band = 40.0;
        let mut shade = Mesh::default();
        shade.colored_vertex(pos2(x_top - band, full.top()), Color32::TRANSPARENT);
        shade.colored_vertex(pos2(x_top, full.top()), Color32::from_black_alpha(110));
        shade.colored_vertex(pos2(x_bot, full.bottom()), Color32::from_black_alpha(110));
        shade.colored_vertex(pos2(x_bot - band, full.bottom()), Color32::TRANSPARENT);
        shade.add_triangle(0, 1, 2);
        shade.add_triangle(0, 2, 3);
        painter.add(Shape::mesh(shade));
        painter.add(Shape::convex_polygon(
            vec![pos2(x_top, full.top()), full.right_top(), full.right_bottom(), pos2(x_bot, full.bottom())],
            t::BG, // fully opaque: one shape, no seam against the picture
            Stroke::NONE,
        ));
        painter.line_segment([pos2(x_top, full.top()), pos2(x_bot, full.bottom())], Stroke::new(2.0, t::ACCENT));

        painter.text(
            pos2(full.right() - 18.0, full.top() + 14.0),
            Align2::RIGHT_TOP,
            format!("v{}", update::VERSION),
            t::body(12.0),
            t::TEXT_DIM,
        );

        // ---- panel content (a column right of the diagonal)
        let x0 = x_top + 40.0;
        let cw = full.right() - 44.0 - x0;
        let enabled = !self.busy;

        // (no title: the logo in the picture names the game) - the block is centered vertically
        let mut y = full.top() + h * 0.29;

        // status: WSA
        let (dot, wsa_text) = if self.wsa_running { (t::OK, "WSA 실행 중") } else { (t::TEXT_DIM, "WSA 꺼짐") };
        painter.circle_filled(pos2(x0 + 4.0, y + 10.0), 4.5, dot);
        painter.text(pos2(x0 + 18.0, y), Align2::LEFT_TOP, wsa_text, t::body(15.0), t::TEXT);
        y += 26.0;
        let (gfx_color, gfx_text) = match &self.status {
            None => (t::TEXT_DIM, "그래픽: 확인 중…".to_string()),
            Some(st) if st.gles == wsa::FORK => (t::TEXT_DIM, "그래픽: Oww 적용됨".to_string()),
            Some(st) if st.gles == wsa::ORIGINAL => (t::WARNING, "그래픽: WSA-Next 원본".to_string()),
            Some(st) => (t::WARNING, format!("그래픽: {} (libGLESv2)", st.gles)),
        };
        if gfx_color == t::WARNING {
            painter.text(pos2(x0 + 4.0, y + 10.0), Align2::CENTER_CENTER, "!", t::bold(14.0), t::WARNING);
        } else if self.status.is_some() {
            let c = pos2(x0 + 4.0, y + 10.0);
            let s = Stroke::new(1.8, t::ACCENT_TEXT);
            painter.line_segment([c + vec2(-4.0, 0.0), c + vec2(-1.2, 3.0)], s);
            painter.line_segment([c + vec2(-1.2, 3.0), c + vec2(4.0, -3.5)], s);
        }
        painter.text(pos2(x0 + 18.0, y), Align2::LEFT_TOP, gfx_text, t::body(15.0), gfx_color);
        y += 44.0;

        // primary
        let r = Rect::from_min_size(pos2(x0, y), vec2(cw, 58.0));
        if t::button_at(ui, r, "게임 실행", t::bold(20.0), Kind::Primary, enabled).clicked() {
            self.start_game();
        }
        y += 58.0 + 12.0;

        // secondary row
        let half = (cw - 12.0) / 2.0;
        let r1 = Rect::from_min_size(pos2(x0, y), vec2(half, 46.0));
        let r2 = Rect::from_min_size(pos2(x0 + half + 12.0, y), vec2(half, 46.0));
        let toggle = if self.wsa_running { "WSA 끄기" } else { "WSA 켜기" };
        if t::button_at(ui, r1, toggle, t::body(15.0), Kind::Secondary, enabled).clicked() {
            if self.wsa_running { self.stop_wsa() } else { self.start_wsa() }
        }
        if t::button_at(ui, r2, "업데이트 확인", t::body(15.0), Kind::Secondary, enabled).clicked() {
            self.check_updates();
        }
        y += 46.0 + 16.0;

        // progress bar + one status line
        let bar = Rect::from_min_size(pos2(x0, y), vec2(cw, 2.0));
        if self.busy {
            painter.rect_filled(bar, 0.0, t::LINE);
            let time = if self.preview() { 0.35 } else { ui.input(|i| i.time) as f32 * 0.6 % 1.0 };
            let seg = cw * 0.3;
            let sx = bar.left() - seg + (cw + seg) * time;
            let seg_rect = Rect::from_x_y_ranges(sx.max(bar.left())..=(sx + seg).min(bar.right()), bar.y_range());
            painter.rect_filled(seg_rect, 0.0, t::ACCENT);
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
        y += 8.0;
        if !self.progress.is_empty() {
            let r = Rect::from_min_size(pos2(x0, y), vec2(cw, 20.0));
            let color = if self.busy { t::TEXT } else { t::TEXT_DIM };
            let mut lui = ui.new_child(UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
            lui.add(egui::Label::new(RichText::new(&self.progress).font(t::body(13.5)).color(color)).truncate());
        }

        // bottom-left corner of the panel: Discord feedback (mirrors the advanced-settings link)
        // hugs the diagonal: 16 px right of where the line is at the icon's top
        let icon_top = full.bottom() - 18.0 - 23.0;
        let line_x = x_top + (x_bot - x_top) * (icon_top - full.top()) / h;
        let icon = Rect::from_min_size(pos2(line_x + 16.0, icon_top), vec2(23.0, 23.0));
        let resp = ui.allocate_rect(icon.expand(3.0), Sense::click());
        let color = if resp.hovered() { t::TEXT } else { t::TEXT_DIM };
        t::discord_logo(&painter, icon, color, Color32::from_rgb(0x0E, 0x0E, 0x12));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.on_hover_text("피드백 · Discord").clicked() {
            open_url(DISCORD_INVITE);
        }

        // bottom-right corner: advanced settings
        let pos = pos2(full.right() - 22.0, full.bottom() - 18.0);
        let resp = t::link_at(ui, pos, Align2::RIGHT_BOTTOM, "     고급 설정", 14.0, true);
        let gear_color = if resp.hovered() { t::TEXT } else { t::TEXT_DIM };
        t::gear(&painter, pos2(resp.rect.left() + 13.0, resp.rect.center().y), 6.5, gear_color, Color32::from_rgb(0x0E, 0x0E, 0x12));
        if resp.clicked() {
            self.advanced = Some(Section::Start);
        }
    }

    // ============================================================ first-run setup

    fn setup_needed(&self, st: &SetupState) -> bool {
        !st.self_installed
            || !(st.wsa_package && st.wsa_next_exe)
            || st.dev_mode != Some(true)
            || !st.adb
            || !self.settings.play_registered
            || !(self.settings.game_seen || st.game == Some(true))
            || (st.avx2 && !st.oww)
    }

    /// Checks without adb (no Android contact); runs in the background.
    fn check_setup(&mut self) {
        if self.preview() {
            return;
        }
        let bus = self.bus.clone();
        let fork = self.fork_dir();
        std::thread::spawn(move || {
            if let Ok(st) = setup::check(&fork, false) {
                bus.send(Msg::Setup(Box::new(st)));
            }
        });
    }

    /// Full check including "is the game installed" (connects adb; WSA must be running).
    fn check_setup_with_game(&mut self, start_wsa: bool) {
        let fork = self.fork_dir();
        self.run_op("설정 확인", move |bus| {
            let log = |s: String| bus.log(s);
            if start_wsa && !wsa::start_android(&log)? {
                return Ok(());
            }
            let st = setup::check(&fork, true)?;
            if st.game == Some(true) {
                bus.log("무기미도가 설치되어 있습니다.".into());
            } else if st.game == Some(false) {
                bus.log("무기미도가 아직 설치되지 않았습니다.".into());
            }
            bus.send(Msg::Setup(Box::new(st)));
            Ok(())
        });
    }

    fn setup_view(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, t::BG);
        let st = self.setup.clone().unwrap_or_default();
        let needed = self.setup.is_some() && self.setup_needed(&st);

        let left = full.left() + 32.0;
        let back = if needed { "← 나중에 하기" } else { "← 메인으로" };
        if t::link_at(ui, pos2(full.right() - 24.0, full.top() + 30.0), Align2::RIGHT_CENTER, back, 14.0, true).clicked() {
            self.setup_open = false;
            return;
        }
        ui.painter().text(pos2(left, full.top() + 18.0), Align2::LEFT_TOP, "처음 설정", t::bold(22.0), t::TEXT);
        let sub = if self.setup.is_none() {
            "확인 중…"
        } else if needed {
            "아래 단계를 위에서부터 차례로 마치세요. 각 단계가 끝나면 자동으로 다시 확인합니다."
        } else {
            "모든 준비가 끝났습니다. 메인 화면에서 「게임 실행」을 누르세요."
        };
        ui.painter().text(pos2(left, full.top() + 52.0), Align2::LEFT_TOP, sub, t::body(13.5), t::TEXT_DIM);

        let bottom_h = 64.0;
        let list = Rect::from_min_max(pos2(left, full.top() + 84.0), pos2(full.right() - 24.0, full.bottom() - bottom_h));
        let enabled = !self.busy;
        let mut action: Option<u8> = None;
        let mut cui = ui.new_child(UiBuilder::new().max_rect(list).layout(egui::Layout::top_down(egui::Align::Min)));
        egui::ScrollArea::vertical().id_salt("setup").auto_shrink([false, false]).show(&mut cui, |ui| {
            ui.set_width(list.width() - 14.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            if !st.avx2 && self.setup.is_some() {
                ui.label(
                    RichText::new("이 CPU는 AVX2를 지원하지 않아 Oww 그래픽 모듈을 쓸 수 없습니다. 게임은 WSA-Next 원본으로 실행할 수 있습니다.")
                        .font(t::body(13.5))
                        .color(t::WARNING),
                );
            }
            let mut n = 0;
            let mut row = |ui: &mut Ui, state: RowState, title: &str, desc: &str, btn: Option<(&str, bool)>, id: u8| {
                n += 1;
                if setup_row(ui, n, state, title, desc, btn) {
                    action = Some(id);
                }
            };
            if !st.self_installed {
                row(
                    ui,
                    RowState::Todo,
                    "이 PC에 설치",
                    "지금은 압축을 푼 폴더에서 실행 중입니다. %LOCALAPPDATA%\\Mugimido 에 복사하고 바탕 화면·시작 메뉴에 「Overflow Warning」 바로가기를 만든 뒤 그곳에서 다시 시작합니다.",
                    Some(("이 PC에 설치", enabled)),
                    0,
                );
            }
            let wsa_ok = st.wsa_package && st.wsa_next_exe;
            let wsa_dir = paths::wsa_dir_cached().map(|(p, _)| p.display().to_string()).unwrap_or_default();
            row(
                ui,
                if wsa_ok { RowState::Done } else { RowState::Todo },
                "WSA-Next 설치",
                &if wsa_ok {
                    if wsa_dir.is_empty() { "설치됨".to_string() } else { format!("설치됨 ({wsa_dir})") }
                } else {
                    "Windows 11용 Android인 WSA-Next를 설치하세요. 받은 MSI를 실행하면 기본으로 C:\\Program Files\\WSA-Next 에 설치됩니다 (관리자 권한, Windows 11, 가상 머신 플랫폼 필요). 설치 후 「다시 확인」.".to_string()
                },
                (!wsa_ok).then_some(("WSA-Next 받기", true)),
                1,
            );
            let dev_ok = st.dev_mode == Some(true);
            row(
                ui,
                if dev_ok { RowState::Done } else { RowState::Todo },
                "개발자 모드 (adb)",
                if dev_ok { "켜져 있음" } else { "런처가 adb로 Android에 연결하려면 WSA-Next의 개발자 모드가 켜져 있어야 합니다." },
                (!dev_ok).then_some(("켜기", enabled && st.wsa_next_exe)),
                2,
            );
            row(
                ui,
                if st.adb { RowState::Done } else { RowState::Todo },
                "adb 도구",
                &if st.adb {
                    format!("준비됨 ({})", paths::adb().display())
                } else {
                    match self.download {
                        Some(p) => format!("Google 공식 platform-tools 내려받는 중… {:.0}%", p * 100.0),
                        None => "Google의 공식 Android 도구(platform-tools, 약 15 MB)를 dl.google.com 에서 받아 %LOCALAPPDATA%\\Mugimido 에 풉니다.".into(),
                    }
                },
                (!st.adb).then_some(("받기", enabled)),
                3,
            );
            if let (false, Some(p)) = (st.adb, self.download) {
                t::usage_bar_only(ui, p);
            }
            let reg_ok = self.settings.play_registered;
            row(
                ui,
                if reg_ok { RowState::Done } else { RowState::Todo },
                "Google Play 기기 등록",
                if reg_ok {
                    "완료 (다시 등록해야 하면 「등록 시작」)"
                } else {
                    "「등록 시작」을 누르면 기기 ID가 클립보드에 복사되고 Google 페이지가 열립니다. 로그인 → ID 붙여넣기 → Register → 몇 분 기다린 뒤 Play 스토어를 열어 로그인하세요. 끝나면 아래 「완료했어요」를 체크하세요."
                },
                Some(("등록 시작", enabled && st.wsa_next_exe)),
                4,
            );
            ui.horizontal(|ui| {
                ui.add_space(46.0);
                let mut v = self.settings.play_registered;
                if t::check(ui, &mut v, "완료했어요").changed() {
                    self.settings.play_registered = v;
                    self.save_settings();
                }
            });
            let game_ok = st.game == Some(true) || self.settings.game_seen;
            let (gdesc, gbtn, gid): (&str, Option<(&str, bool)>, u8) = if game_ok {
                ("설치됨", None, 5)
            } else if !self.wsa_running {
                ("WSA를 켜야 확인할 수 있습니다.", Some(("WSA 켜고 확인", enabled && st.adb)), 5)
            } else if st.game == Some(false) {
                ("Play 스토어에서 무기미도(Path to Nowhere)를 설치하세요. 설치가 끝나면 「다시 확인」.", Some(("Play 스토어에서 설치", enabled && st.adb)), 6)
            } else {
                ("WSA가 켜져 있습니다. 설치되어 있는지 확인하세요.", Some(("확인", enabled && st.adb)), 7)
            };
            row(ui, if game_ok { RowState::Done } else { RowState::Todo }, "무기미도 설치", gdesc, gbtn, gid);
            let (ostate, odesc, obtn) = if !st.avx2 {
                (RowState::Warn, "이 CPU(AVX2 없음)에서는 사용할 수 없습니다.".to_string(), None)
            } else if st.oww {
                (RowState::Done, "설치됨".to_string(), None)
            } else if !st.oww_available {
                (RowState::Warn, format!("Oww DLL을 찾을 수 없습니다 ({}).", self.fork_dir().display()), None)
            } else {
                (
                    RowState::Todo,
                    "Oww의 DLL과 커스텀 그래픽 모듈을 WSA 폴더에 설치합니다. WSA가 켜져 있으면 끄고, 필요하면 관리자 권한을 묻습니다.".to_string(),
                    Some(("Oww 설치", enabled)),
                )
            };
            row(ui, ostate, "Oww 그래픽 모듈", &odesc, obtn, 8);
        });

        // bottom bar: one status line + 다시 확인
        let bar_y = full.bottom() - bottom_h + 16.0;
        ui.painter().hline(full.x_range(), full.bottom() - bottom_h + 4.0, Stroke::new(1.0, t::LINE));
        if !self.progress.is_empty() {
            let r = Rect::from_min_size(pos2(left, bar_y), vec2(full.width() - 260.0, 32.0));
            let mut lui = ui.new_child(UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
            lui.add(egui::Label::new(RichText::new(&self.progress).font(t::body(13.5)).color(if self.busy { t::TEXT } else { t::TEXT_DIM })).truncate());
        }
        let r = Rect::from_min_size(pos2(full.right() - 24.0 - 130.0, bar_y), vec2(130.0, 34.0));
        if t::button_at(ui, r, "다시 확인", t::body(15.0), Kind::Secondary, enabled).clicked() {
            if self.wsa_running { self.check_setup_with_game(false) } else { self.check_setup() }
        }
        if self.busy {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }

        match action {
            Some(0) => self.run_op("이 PC에 설치", |bus| {
                let log = |s: String| bus.log(s);
                match setup::self_install(&log) {
                    Ok(exe) => {
                        bus.log("설치한 곳에서 다시 시작합니다…".into());
                        bus.send(Msg::Restart(exe));
                    }
                    Err(e) => bus.log(e),
                }
                Ok(())
            }),
            Some(1) => open_url(setup::WSA_NEXT_RELEASES),
            Some(2) => self.run_op("개발자 모드 켜기", |bus| {
                let log = |s: String| bus.log(s);
                setup::developer_mode_on(&log)
            }),
            Some(3) => self.run_op("adb 도구 받기", |bus| {
                let log = |s: String| bus.log(s);
                let progress = |p: f32| bus.send(Msg::Download(Some(p)));
                setup::download_adb(&progress, &log)
            }),
            Some(4) => self.run_op("Google Play 기기 등록", |bus| {
                let log = |s: String| bus.log(s);
                setup::register(&log)
            }),
            Some(5) => self.check_setup_with_game(true),
            Some(6) => self.run_op("Play 스토어 열기", |bus| {
                let log = |s: String| bus.log(s);
                setup::open_play_store(&log)
            }),
            Some(7) => self.check_setup_with_game(false),
            Some(8) => self.ask_dll_op(true),
            _ => {}
        }
    }

    // ============================================================ advanced view (whole window, like the C# window)

    fn advanced_view(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, t::BG);

        // left column: back link + section list
        let side_w = 190.0;
        let side = Rect::from_min_max(full.min, pos2(full.left() + side_w, full.bottom()));
        ui.painter().rect_filled(side, 0.0, Color32::from_rgb(0x12, 0x12, 0x17));
        ui.painter().vline(side.right(), full.y_range(), Stroke::new(1.0, t::LINE));
        if t::link_at(ui, pos2(side.left() + 20.0, full.top() + 30.0), Align2::LEFT_CENTER, "← 뒤로", 15.0, true).clicked() {
            self.commit_fork_dir();
            self.advanced = None;
            return;
        }
        ui.painter().text(pos2(side.left() + 26.0, full.top() + 68.0), Align2::LEFT_TOP, "고급 설정", t::bold(18.0), t::TEXT);

        let mut cur = self.advanced.unwrap_or(Section::Start);
        for (i, (sec, label)) in SECTIONS.iter().enumerate() {
            let r = Rect::from_min_size(pos2(side.left(), full.top() + 112.0 + i as f32 * 44.0), vec2(side_w, 40.0));
            let resp = ui.allocate_rect(r, Sense::click());
            let selected = *sec == cur;
            if selected {
                ui.painter().rect_filled(r, 0.0, t::SURFACE);
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), 0.0, t::ACCENT);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 0.0, Color32::from_rgb(0x16, 0x16, 0x1B));
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            ui.painter().text(pos2(r.left() + 26.0, r.center().y), Align2::LEFT_CENTER, *label, t::body(15.0), if selected {
                t::TEXT
            } else {
                t::TEXT_DIM
            });
            if resp.clicked() {
                if cur == Section::Manage {
                    self.commit_fork_dir();
                }
                cur = *sec;
            }
        }
        self.advanced = Some(cur);

        // right: section title, content, log at the bottom
        let right = Rect::from_min_max(pos2(side.right() + 28.0, full.top()), pos2(full.right() - 24.0, full.bottom()));
        let title = SECTIONS.iter().find(|(s, _)| *s == cur).map(|(_, l)| *l).unwrap_or("");
        ui.painter().text(pos2(right.left(), full.top() + 22.0), Align2::LEFT_TOP, title, t::bold(20.0), t::TEXT);

        let log_h = 104.0;
        let content = Rect::from_min_max(pos2(right.left(), full.top() + 62.0), pos2(right.right(), full.bottom() - log_h - 22.0));
        let log_rect = Rect::from_min_max(pos2(right.left(), content.bottom() + 10.0), pos2(right.right(), full.bottom() - 14.0));

        let mut cui = ui.new_child(UiBuilder::new().max_rect(content).layout(egui::Layout::top_down(egui::Align::Min)));
        let to_bottom = self.shot.as_ref().is_some_and(|s| s.scene == Scene::AdvLauncher);
        egui::ScrollArea::vertical().id_salt(("section", cur as u8)).auto_shrink([false, false]).show(&mut cui, |ui| {
            ui.set_width(content.width() - 14.0);
            match cur {
                Section::Start => self.sec_start(ui),
                Section::Status => self.sec_status(ui),
                Section::Cache => self.sec_cache(ui),
                Section::Settings => self.sec_settings(ui),
                Section::Manage => self.sec_manage(ui),
                Section::Launcher => self.sec_launcher(ui),
            }
            ui.add_space(8.0);
            if to_bottom {
                ui.scroll_to_cursor(Some(egui::Align::BOTTOM)); // review render: show the 정보 part
            }
        });

        // log
        ui.painter().rect(log_rect, CornerRadius::same(3), Color32::from_rgb(0x0A, 0x0A, 0x0D), Stroke::new(1.0, t::LINE), egui::StrokeKind::Inside);
        let mut lui = ui.new_child(UiBuilder::new().max_rect(log_rect.shrink(8.0)).layout(egui::Layout::top_down(egui::Align::Min)));
        lui.label(RichText::new("로그").font(t::bold(12.5)).color(t::TEXT_DIM));
        egui::ScrollArea::vertical().id_salt("log").stick_to_bottom(true).auto_shrink([false, false]).show(&mut lui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for l in &self.log {
                ui.label(RichText::new(l).font(t::body(12.5)).color(t::TEXT_DIM));
            }
        });
    }

    fn sec_start(&mut self, ui: &mut Ui) {
        t::desc(ui, "메인 화면의 「게임 실행」에 적용됩니다.");
        ui.add_space(4.0);
        if t::check(ui, &mut self.settings.four_cores, "4코어로 인식").changed() {
            self.save_settings();
        }
        indent_desc(ui, "Android 앱에 프로세서가 4개로 보이게 합니다 (WSA가 꺼지면 사라짐).");
        if t::check(ui, &mut self.settings.audio_priority, "소리 스레드 우선순위").changed() {
            self.save_settings();
        }
        indent_desc(ui, "게임 시작 후 소리 스레드를 실시간 우선순위로 올립니다 (최대 60초 기다림).");
    }

    fn sec_status(&mut self, ui: &mut Ui) {
        let st = self.status.clone();
        let v = |f: &dyn Fn(&StatusInfo) -> String| st.as_ref().map(f).unwrap_or_else(|| "확인 중…".into());
        let rows: Vec<(&str, String)> = vec![
            ("WSA", if self.wsa_running { "실행 중".into() } else { "꺼짐".into() }),
            (
                "WsaService",
                v(&|s| {
                    format!(
                        "{}{}",
                        wsa::service_text(s.service.state),
                        if s.service.pid > 0 { format!(" (PID {})", s.service.pid) } else { String::new() }
                    )
                }),
            ),
            (GLES, v(&|s| s.gles.clone())),
            (EGL, v(&|s| s.egl.clone())),
            (GFX, v(&|s| s.gfx.clone())),
            ("WSA-Next 버전", v(&|s| s.wsa_next.version.clone())),
            (
                "Android 릴리스",
                v(&|s| {
                    s.wsa_next.android_release.clone().unwrap_or_else(|| {
                        if s.running { "?".into() } else { "WSA 실행 중에만 확인".into() }
                    })
                }),
            ),
        ];
        grid(ui, "status", &rows);
        ui.add_space(6.0);
        if t::button(ui, "새로 고침", Kind::Secondary, !self.busy && !self.refreshing).clicked() {
            self.refresh_all();
        }
    }

    fn sec_cache(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("바꾼 설정은 바로 저장되며 다음 WSA 시작 때 적용됩니다.").font(t::body(13.5)).color(t::ACCENT_TEXT));
        let (blob, tex) = match self.folders {
            Some((b, t, _)) => (Some(b), Some(t)),
            None => (None, None),
        };
        let can_clear = !self.busy && !self.wsa_running;
        const GB: f64 = 1024.0 * 1024.0 * 1024.0;

        // ---- shader cache
        t::heading(ui, "셰이더 캐시");
        let mut disk = self.ini.disk_cache;
        if t::check(ui, &mut disk, "셰이더 캐시 사용 (disk_cache)").changed() {
            self.ini.disk_cache = disk;
            self.save_ini_values(vec![(ini::DISK_CACHE, if disk { "1" } else { "0" }.into())]);
        }
        let (frac, text) = match blob {
            Some(f) if f.exists => (f.bytes as f64 / GB, format!("{} · 파일 {}개", wsa::human(f.bytes), wsa::thousands(f.files))),
            Some(_) => (0.0, "비어 있음".into()),
            None => (0.0, "확인 중…".into()),
        };
        if t::usage_row(ui, frac as f32, &text, can_clear) {
            self.ask_clear_cache(paths::blob_cache(), "셰이더 캐시");
        }

        // ---- texture cache
        t::heading(ui, "텍스처 캐시");
        const SIZES: [i64; 4] = [4096, 8192, 12288, 32768];
        let mut labels: Vec<String> = vec!["끔".into(), "4GB".into(), "8GB".into(), "12GB".into(), "32GB".into()];
        let cur_mb = self.ini.texture_cache_max_mb;
        let selected = if !self.ini.texture_cache || cur_mb == 0 {
            Some(0)
        } else if let Some(i) = SIZES.iter().position(|&m| m == cur_mb) {
            Some(i + 1)
        } else {
            labels.push(format!("사용자 지정 ({} MB)", cur_mb));
            Some(5)
        };
        if let Some(i) = t::choice_row(ui, &labels, selected) {
            if i == 0 {
                self.ini.texture_cache = false;
                self.save_ini_values(vec![(ini::TEXTURE_CACHE, "0".into())]);
            } else if i <= 4 {
                let mb = SIZES[i - 1];
                self.ini.texture_cache = true;
                self.ini.texture_cache_max_mb = mb;
                self.save_ini_values(vec![(ini::TEXTURE_CACHE, "1".into()), (ini::TEXTURE_CACHE_MAX_MB, mb.to_string())]);
            }
        }
        let on = self.ini.texture_cache && cur_mb > 0;
        let limit = cur_mb as f64 * 1024.0 * 1024.0;
        let (frac, text) = match tex {
            Some(f) => {
                let used = if f.exists { wsa::human(f.bytes) } else { "0 B".into() };
                if on {
                    (f.bytes as f64 / limit, format!("{used} / {}", human_limit(cur_mb)))
                } else {
                    (0.0, format!("{used} (꺼짐)"))
                }
            }
            None => (0.0, "확인 중…".into()),
        };
        if t::usage_row(ui, frac as f32, &text, can_clear) {
            self.ask_clear_cache(paths::texture_cache(), "텍스처 캐시");
        }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("캐시할 최소 텍스처 크기 (픽셀 수)").font(t::body(13.5)).color(t::TEXT_DIM));
            let r = t::number(ui, "min_pixels", &mut self.ini.texture_cache_min_pixels, 0..=ini::MAX_PIXELS, 100.0);
            if r.lost_focus() && self.ini.texture_cache_min_pixels != self.ini_file.texture_cache_min_pixels {
                let v = self.ini.texture_cache_min_pixels;
                self.save_ini_values(vec![(ini::TEXTURE_CACHE_MIN_PIXELS, v.to_string())]);
            }
        });
        indent_desc(ui, "기본 1048576 (1024 x 1024). 이보다 작은 텍스처는 캐시하지 않습니다.");

        if self.wsa_running {
            ui.label(RichText::new("WSA 실행 중에는 캐시를 비울 수 없습니다.").font(t::body(13.5)).color(t::WARNING));
        }
        if !self.env_note.is_empty() {
            ui.label(RichText::new(&self.env_note).font(t::body(13.5)).color(t::WARNING));
        }
        ui.add_space(6.0);
        if t::button(ui, "새로 고침", Kind::Secondary, !self.busy && !self.refreshing).clicked() {
            self.refresh_all();
        }
    }

    fn sec_settings(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("설정은 다음 WSA 시작 때 적용됩니다. 캐시 설정은 「캐시」에 있습니다.").font(t::body(13.5)).color(t::ACCENT_TEXT));
        t::heading(ui, "ASTC 압축 텍스처");
        t::check(ui, &mut self.ini.guest_astc, "게스트 ASTC (guest_astc)");
        ui.horizontal(|ui| {
            ui.label(RichText::new("ASTC 디코더 (astc_decoder)").color(t::TEXT_DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.scope(|ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        t::segmented(ui, &mut self.ini.decoder_gfxstream, "Oww", "WSA-Next");
                    });
                });
            });
        });
        num_row(ui, "ASTC 스레드 수 (astc_threads)", &mut self.ini.astc_threads, 1..=16, 60.0);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if t::button(ui, "저장", Kind::Primary, true).clicked() {
                let keys = [ini::GUEST_ASTC, ini::ASTC_DECODER, ini::ASTC_THREADS];
                let pairs = self.ini.pairs().into_iter().filter(|(k, _)| keys.contains(k)).collect();
                self.save_ini_values(pairs);
            }
            if t::button(ui, "다시 읽기", Kind::Secondary, true).clicked() {
                self.load_ini_to_ui();
                self.add_log("mugimido.ini 다시 읽음.".into());
            }
            if t::button(ui, "기본값", Kind::Secondary, true).clicked() {
                let d = IniValues::defaults();
                self.ini.guest_astc = d.guest_astc;
                self.ini.decoder_gfxstream = d.decoder_gfxstream;
                self.ini.astc_threads = d.astc_threads;
                self.add_log("기본값을 표시했습니다. 저장을 눌러야 적용됩니다.".into());
            }
        });
        if !self.env_note.is_empty() {
            ui.label(RichText::new(&self.env_note).font(t::body(13.5)).color(t::WARNING));
        }
        t::heading(ui, "진단 기록");
        let trace = self.folders.map(|f| f.2).unwrap_or_default();
        let mut on = trace.exists;
        if t::check(ui, &mut on, "진단 기록 (angle-trace 폴더)").changed() {
            self.toggle_trace(on);
        }
        ui.horizontal(|ui| {
            let txt = if trace.exists { format!("켜짐 — {}", wsa::folder_text(&trace)) } else { "꺼짐".into() };
            ui.label(RichText::new(txt).color(t::TEXT));
            if t::button(ui, "폴더 열기", Kind::Secondary, trace.exists).clicked() && paths::trace().is_dir() {
                let p = paths::trace().to_string_lossy().to_string();
                proc::spawn_detached("explorer.exe", &[&p]);
            }
        });
    }

    fn sec_manage(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Oww DLL 폴더").color(t::TEXT_DIM));
        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.fork_dir_text)
                    .hint_text(paths::default_fork_dir().to_string_lossy())
                    .desired_width(ui.available_width() - 110.0)
                    .background_color(t::SURFACE)
                    .text_color(t::TEXT),
            );
            if resp.lost_focus() {
                self.commit_fork_dir();
            }
            if t::button(ui, "찾아보기…", Kind::Secondary, true).clicked() {
                self.browse_fork_dir();
            }
        });
        indent_desc(ui, "비워 두면 기본 폴더를 씁니다.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if t::button(ui, "Oww 설치", Kind::Primary, !self.busy).clicked() {
                self.ask_dll_op(true);
            }
            if t::button(ui, "WSA-Next 원본으로 복원", Kind::Secondary, !self.busy).clicked() {
                self.ask_dll_op(false);
            }
        });
        let wsa_dir = paths::wsa_dir_cached().map(|(p, _)| p.display().to_string()).unwrap_or_else(|| "WSA 폴더".into());
        t::desc(
            ui,
            &format!(
                "Oww 설치: Oww의 DLL과 커스텀 그래픽 모듈을 사용합니다.\n\
                 (Oww DLL 폴더의 libGLESv2.dll, libEGL.dll 을 {wsa_dir} 에 복사하고 해시를 확인합니다.)\n\
                 WSA-Next 원본으로 복원: WSA-Next 원본 그래픽 모듈로 되돌립니다 (백업 .orig 사용).\n\
                 WSA가 켜져 있으면 먼저 끕니다."
            ),
        );
    }

    fn sec_launcher(&mut self, ui: &mut Ui) {
        t::heading(ui, "배경 이미지");
        let (text, warn) = match &self.settings.background_image {
            Some(p) if Path::new(p).is_file() => (p.clone(), false),
            Some(p) => (format!("{p}  (파일 없음)"), true),
            None => {
                let d = paths::default_background();
                if d.is_file() {
                    (format!("기본: {}", d.display()), false)
                } else {
                    ("없음 — 어두운 배경".into(), false)
                }
            }
        };
        ui.label(RichText::new(text).color(if warn { t::WARNING } else { t::TEXT }));
        if let Some(e) = &self.bg_error {
            ui.label(RichText::new(e).font(t::body(13.5)).color(t::WARNING));
        }
        ui.horizontal(|ui| {
            if t::button(ui, "찾아보기…", Kind::Secondary, true).clicked() {
                self.browse_background();
            }
            if t::button(ui, "기본으로", Kind::Secondary, self.settings.background_image.is_some()).clicked() {
                self.settings.background_image = None;
                self.save_settings();
                self.add_log("배경 이미지: 기본값".into());
                self.load_background();
            }
        });
        indent_desc(ui, "파일은 복사하지 않고 경로만 launcher.json 에 저장합니다.");

        t::heading(ui, "경로");
        let wsa = match paths::wsa_dir_cached() {
            Some((p, true)) => (p.to_path_buf(), "패키지 등록"),
            Some((p, false)) => (p.to_path_buf(), "기본값"),
            None => (PathBuf::from("확인 중…"), ""),
        };
        let fork = self.fork_dir();
        let rows: Vec<(String, PathBuf, String)> = vec![
            ("WSA 폴더".into(), wsa.0.clone(), wsa.1.into()),
            ("adb".into(), paths::adb(), String::new()),
            ("Oww DLL 폴더".into(), fork, if self.settings.fork_dll_folder.is_some() { "설정".into() } else { "기본값".into() }),
            ("백업 libGLESv2".into(), paths::orig(GLES), String::new()),
            ("백업 libEGL".into(), paths::orig(EGL), String::new()),
            ("백업 gfxstream".into(), paths::orig(GFX), String::new()),
            ("WSA-Next.exe".into(), paths::wsa_next_exe(), String::new()),
            ("데이터 폴더".into(), paths::data_dir(), String::new()),
            ("launcher.json".into(), paths::launcher_json(), String::new()),
            ("mugimido.ini".into(), paths::ini(), String::new()),
        ];
        egui::Grid::new("paths").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
            for (label, p, note) in rows {
                let exists = p.exists() || self.preview();
                let label = if note.is_empty() { label } else { format!("{label} ({note})") };
                ui.label(RichText::new(label).font(t::body(13.5)).color(t::TEXT_DIM));
                let mut s = p.display().to_string();
                if !exists {
                    s.push_str("  (없음)");
                }
                ui.add(egui::Label::new(RichText::new(s).font(t::body(13.5)).color(if exists { t::TEXT } else { t::WARNING })).wrap());
                ui.end_row();
            }
        });
        t::heading(ui, "처음 설정");
        ui.horizontal(|ui| {
            if t::button(ui, "설정 다시 확인", Kind::Secondary, !self.busy).clicked() {
                self.setup_open = true;
                self.advanced = None;
                self.check_setup();
            }
            ui.label(RichText::new("WSA-Next, adb, Play 등록, 게임, Oww 설치 상태를 다시 점검합니다.").font(t::body(13.5)).color(t::TEXT_DIM));
        });

        t::heading(ui, "정보");
        ui.label(RichText::new(format!("Overflow Warning v{}", update::VERSION)).font(t::body(13.5)).color(t::TEXT_DIM));
        for line in DISCLAIMER {
            ui.add(egui::Label::new(RichText::new(line).font(t::body(13.0)).color(t::TEXT_DIM)).wrap());
        }
    }

    // ============================================================ dialogs

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(d) = self.dialog.take() else { return };
        let mut keep = true;
        let mut run: Option<Action> = None;
        let modal = egui::Modal::new(egui::Id::unique("dialog"))
            .backdrop_color(Color32::from_black_alpha(150))
            .frame(
                egui::Frame::new()
                    .fill(t::SURFACE)
                    .stroke(Stroke::new(1.0, t::LINE))
                    .corner_radius(4)
                    .inner_margin(20),
            );
        let resp = modal.show(ctx, |ui| {
            ui.set_width(340.0);
            match &d {
                Dialog::Confirm(text, action) => {
                    ui.label(RichText::new(text).color(t::TEXT));
                    ui.add_space(14.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // "아니요" is the default (Enter/Escape = no)
                        if t::button(ui, "아니요", Kind::Secondary, true).clicked() {
                            keep = false;
                        }
                        if t::button(ui, "예", Kind::Primary, true).clicked() {
                            keep = false;
                            run = Some(action.clone());
                        }
                    });
                }
                Dialog::Info(text) => {
                    ui.label(RichText::new(text).color(t::TEXT));
                    ui.add_space(14.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if t::button(ui, "확인", Kind::Primary, true).clicked() {
                            keep = false;
                        }
                    });
                }
                Dialog::AdminCmd(pid) => {
                    let cmd = if *pid > 0 {
                        format!("taskkill /F /PID {pid}")
                    } else {
                        "taskkill /F /FI \"SERVICES eq WsaService\"".to_string()
                    };
                    ui.label(RichText::new("WSA가 완전히 꺼지지 않았습니다").font(t::bold(15.0)).color(t::TEXT));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("WsaService 가 StopPending 상태입니다.\n관리자 명령 프롬프트에서 아래 명령을 실행하세요:")
                            .color(t::TEXT_DIM),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let mut c = cmd.clone();
                        ui.add(
                            egui::TextEdit::singleline(&mut c)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(240.0)
                                .background_color(t::BG)
                                .text_color(t::TEXT),
                        );
                        if t::button(ui, "복사", Kind::Secondary, true).clicked() {
                            ui.ctx().copy_text(cmd.clone());
                        }
                    });
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if t::button(ui, "닫기", Kind::Primary, true).clicked() {
                            keep = false;
                        }
                    });
                }
                Dialog::Update(r) => {
                    ui.label(RichText::new("업데이트 확인").font(t::bold(15.0)).color(t::TEXT));
                    ui.add_space(8.0);
                    ui.label(RichText::new("런처").font(t::bold(13.0)).color(t::TEXT_DIM));
                    let (line, color, url) = match &r.launcher {
                        LauncherUpdate::Newer { tag, url } => {
                            (format!("새 버전 {tag} 이(가) 있습니다 (현재 v{}).", update::VERSION), t::ACCENT_TEXT, Some(url.clone()))
                        }
                        LauncherUpdate::UpToDate { tag } => {
                            (format!("최신입니다 (v{}, 최신 릴리스 {tag}).", update::VERSION), t::TEXT, None)
                        }
                        LauncherUpdate::Unknown(why) => (why.clone(), t::WARNING, None),
                    };
                    ui.label(RichText::new(line).color(color));
                    ui.add_space(8.0);
                    ui.label(RichText::new("WSA-Next / Android").font(t::bold(13.0)).color(t::TEXT_DIM));
                    for l in &r.wsa_lines {
                        ui.label(RichText::new(l).font(t::body(13.0)).color(t::TEXT));
                    }
                    ui.add_space(14.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if t::button(ui, "닫기", Kind::Secondary, true).clicked() {
                            keep = false;
                        }
                        if let Some(u) = &url {
                            if t::button(ui, "릴리스 페이지 열기", Kind::Primary, true).clicked() {
                                open_url(u);
                                keep = false;
                            }
                        }
                    });
                }
            }
        });
        if resp.should_close() {
            keep = false;
        }
        if keep {
            self.dialog = Some(d);
        } else if let Some(a) = run {
            self.do_action(a, ctx);
        }
    }
}

/// Background part of stopping; shows the admin command when the service hangs.
fn stop_and_report(bus: &Bus) -> Result<bool, Cancelled> {
    let log = |s: String| bus.log(s);
    match wsa::stop(&log)? {
        StopOutcome::Stopped => Ok(true),
        StopOutcome::StopPending(pid) => {
            bus.send(Msg::AdminCmd(pid));
            Ok(false)
        }
        StopOutcome::StillRunning => Ok(false),
    }
}

fn open_url(url: &str) {
    if !(url.starts_with("https://github.com/") || url == DISCORD_INVITE) {
        return;
    }
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (op, u) = (w("open"), w(url));
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), u.as_ptr(), std::ptr::null(), std::ptr::null(), 1);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum RowState {
    Done,
    Todo,
    Warn,
}

/// One checklist row: status mark, title, one-line explanation, optional button. Returns true on click.
fn setup_row(ui: &mut Ui, n: usize, state: RowState, title: &str, desc: &str, btn: Option<(&str, bool)>) -> bool {
    let mut clicked = false;
    egui::Frame::new()
        .fill(t::SURFACE)
        .stroke(Stroke::new(1.0, t::LINE))
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                let c = r.center();
                let p = ui.painter();
                match state {
                    RowState::Done => {
                        p.circle_filled(c, 11.0, t::OK);
                        let s = Stroke::new(2.2, t::BG);
                        p.line_segment([c + vec2(-5.0, 0.0), c + vec2(-1.5, 3.8)], s);
                        p.line_segment([c + vec2(-1.5, 3.8), c + vec2(5.0, -4.0)], s);
                    }
                    RowState::Todo => {
                        p.circle_stroke(c, 10.5, Stroke::new(1.5, t::TEXT_DIM));
                        p.text(c, Align2::CENTER_CENTER, n.to_string(), t::bold(12.0), t::TEXT_DIM);
                    }
                    RowState::Warn => {
                        p.circle_filled(c, 11.0, t::WARNING);
                        p.text(c, Align2::CENTER_CENTER, "!", t::bold(14.0), t::BG);
                    }
                }
                ui.add_space(8.0);
                let text_w = ui.available_width() - if btn.is_some() { 180.0 } else { 0.0 };
                ui.vertical(|ui| {
                    ui.set_width(text_w);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(RichText::new(title).font(t::bold(15.0)).color(t::TEXT));
                    let color = if state == RowState::Warn { t::WARNING } else { t::TEXT_DIM };
                    ui.add(egui::Label::new(RichText::new(desc).font(t::body(13.0)).color(color)).wrap());
                });
                if let Some((label, enabled)) = btn {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let kind = if state == RowState::Todo { Kind::Primary } else { Kind::Secondary };
                        if t::button(ui, label, kind, enabled).clicked() {
                            clicked = true;
                        }
                    });
                }
            });
        });
    clicked
}

fn human_limit(mb: i64) -> String {
    if mb % 1024 == 0 { format!("{} GB", mb / 1024) } else { format!("{mb} MB") }
}

fn indent_desc(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.add(egui::Label::new(RichText::new(text).font(t::body(13.5)).color(t::TEXT_DIM)).wrap());
    });
    ui.add_space(4.0);
}

fn num_row(ui: &mut Ui, label: &str, v: &mut i64, range: std::ops::RangeInclusive<i64>, width: f32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(t::TEXT_DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            t::number(ui, label, v, range, width);
        });
    });
}

fn grid(ui: &mut Ui, id: &str, rows: &[(&str, String)]) {
    egui::Grid::new(id).num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
        for (k, v) in rows {
            ui.label(RichText::new(*k).color(t::TEXT_DIM));
            let warn = v == wsa::UNKNOWN || v.starts_with("없음") || v == "수정됨";
            ui.add(egui::Label::new(RichText::new(v).color(if warn { t::WARNING } else { t::TEXT })).wrap());
            ui.end_row();
        }
    });
}

/// Lets rfd parent its dialogs to the launcher window.
struct ParentWindow(isize);

impl raw_window_handle::HasWindowHandle for ParentWindow {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let nz = std::num::NonZeroIsize::new(self.0).ok_or(raw_window_handle::HandleError::Unavailable)?;
        let raw = raw_window_handle::RawWindowHandle::Win32(raw_window_handle::Win32WindowHandle::new(nz));
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

impl raw_window_handle::HasDisplayHandle for ParentWindow {
    fn display_handle(&self) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        Ok(raw_window_handle::DisplayHandle::windows())
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_messages();

        // closing while an operation runs: ask first
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.busy && !self.close_confirmed && !self.preview() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.dialog = Some(Dialog::Confirm("작업이 진행 중입니다. 중단하고 닫을까요?".into(), Action::CloseWhileBusy));
            } else {
                proc::CANCEL.store(true, Ordering::Relaxed);
            }
        }

        if self.setup_open {
            self.setup_view(ui);
        } else if self.advanced.is_some() {
            self.advanced_view(ui);
        } else {
            self.main_view(ui);
        }
        self.dialogs(&ctx);
        self.drive_shot(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        t::BG.to_normalized_gamma_f32()
    }
}
