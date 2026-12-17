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

use crate::i18n::{self, Lang};
use crate::ini::{self, IniValues};
use crate::paths::{self, EGL, GFX, GLES};
use crate::proc::{self, Cancelled};
use crate::settings::Settings;
use crate::theme::{self as t, Kind};
use crate::setup::{self, SetupState};
use crate::update::{self, LauncherUpdate, UpdateReport};
use crate::wsa::{self, DllState, FolderInfo, StatusInfo, StopOutcome};

pub const WIDTH: f32 = 880.0;
pub const HEIGHT: f32 = 540.0;
pub const TITLE: &str = "Overflow Warning";
/// Feedback channel (the only other link the launcher opens).
pub const DISCORD_INVITE: &str = "https://discord.gg/H3dVYcMAyx";
fn disclaimer() -> [&'static str; 2] {
    [
        tr!(
            "* 모든 게임 이미지 및 리소스의 저작권은 AISNO Games에 있습니다.",
            "* All game images and resources are the property of AISNO Games."
        ),
        tr!(
            "* 본 프로그램은 비영리 목적의 팬 메이드 도구이며, 공식 서비스와 무관합니다.",
            "* This program is a non-commercial fan-made tool and is not affiliated with the official service."
        ),
    ]
}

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
    /// Free space, existence of the cache root, and caches left in the default location.
    CacheDisk(CacheDisk),
    /// mugimido.ini was changed by a worker; reload the values shown.
    IniReload,
    /// The picked cache folder passed the checks: ask how to change.
    CacheMoveAsk(Box<CacheMove>),
    /// The picked cache folder failed the checks (message for the log).
    CacheMoveFail(String),
}

/// Disk facts about the configured cache root, measured off the UI thread.
#[derive(Clone, Copy, Default)]
struct CacheDisk {
    /// Free bytes on the root's drive; None = the drive was not found.
    free: Option<u64>,
    root_exists: bool,
    /// angle-blob-cache + angle-texture-cache in %LOCALAPPDATA%\WSA-Next while the root is
    /// elsewhere (bytes, files): written there when the configured folder could not be used.
    leftover: Option<(u64, u64)>,
}

/// A pending cache-location change (see SPEC.md: cache_dir).
#[derive(Clone)]
struct CacheMove {
    /// None = back to the default (%LOCALAPPDATA%\WSA-Next).
    new: Option<PathBuf>,
    new_root: PathBuf,
    old_root: PathBuf,
    /// angle-blob-cache + angle-texture-cache in the old root.
    old_bytes: u64,
    old_files: u64,
    old_exists: bool,
    /// Topmost folder created by the check (the chain is removed again on cancel while empty).
    created: Option<PathBuf>,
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
    /// Delete angle-blob-cache and angle-texture-cache in %LOCALAPPDATA%\WSA-Next (only those two).
    ClearDefaultCaches,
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
    CacheMove(Box<CacheMove>),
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

const SECTIONS: [Section; 6] = [Section::Start, Section::Status, Section::Cache, Section::Settings, Section::Manage, Section::Launcher];

impl Section {
    fn label(self) -> &'static str {
        match self {
            Section::Start => tr!("시작 옵션", "Start options"),
            Section::Status => tr!("상태", "Status"),
            Section::Cache => tr!("캐시", "Cache"),
            Section::Settings => tr!("그래픽 설정", "Graphics"),
            Section::Manage => tr!("관리", "Manage"),
            Section::Launcher => tr!("런처", "Launcher"),
        }
    }
}

// ================================================================ screenshot mode

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    MainOff,
    MainOn,
    MainBusy,
    AdvStatus,
    AdvSettings,
    AdvLauncher,
    /// The 런처 section scrolled to the top (language choice).
    AdvLauncherTop,
    AdvStart,
    AdvCache,
    /// The cache view with WSA stopped (location buttons enabled).
    AdvCacheOff,
    /// The cache view scrolled to the bottom (texture cache part).
    AdvCacheBottom,
    /// The cache-location confirmation.
    AdvCacheMove,
    AdvManage,
    SetupMissing,
    /// The setup checklist with missing steps, scrolled to the bottom.
    SetupMissingBottom,
    SetupDone,
    /// WSA-Next missing, "설치 방법" opened.
    SetupWsaHelp,
    /// The update-check result dialog over the main view.
    DialogUpdate,
    /// The "installed DLLs are neither build" confirmation over the 관리 section.
    DialogConfirm,
    /// The StopPending dialog with the taskkill command.
    DialogAdmin,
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
            "adv-launcher-top" => Scene::AdvLauncherTop,
            "dialog-update" => Scene::DialogUpdate,
            "dialog-confirm" => Scene::DialogConfirm,
            "dialog-admin" => Scene::DialogAdmin,
            "adv-start" => Scene::AdvStart,
            "adv-cache" => Scene::AdvCache,
            "adv-cache-off" => Scene::AdvCacheOff,
            "adv-cache-bottom" => Scene::AdvCacheBottom,
            "setup-missing-bottom" => Scene::SetupMissingBottom,
            "adv-cache-move" => Scene::AdvCacheMove,
            "setup-wsa-help" => Scene::SetupWsaHelp,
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
    /// UI language of the render (`--lang`).
    pub lang: Lang,
    /// `--no-system-fonts`: render with egui's own fonts only (as on a PC without Malgun Gothic).
    pub no_system_fonts: bool,
    frames: u32,
    requested: bool,
    done: Arc<AtomicBool>,
}

impl Shot {
    pub fn new(scene: Scene, out: PathBuf, lang: Lang, no_system_fonts: bool) -> Shot {
        Shot { scene, out, lang, no_system_fonts, frames: 0, requested: false, done: Arc::new(AtomicBool::new(false)) }
    }
}

// ================================================================ app

pub struct App {
    bus: Bus,
    rx: Receiver<Msg>,
    settings: Settings,
    shot: Option<Shot>,
    hwnd: Option<isize>,
    /// Fonts come from C:\Windows\Fonts (false only in `--no-system-fonts` renders).
    system_fonts: bool,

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
    /// ANGLE_WSA_* environment variables that override mugimido.ini (the note is built when drawn,
    /// so it follows a language switch)
    env_overrides: Vec<String>,
    fork_dir_text: String,
    /// cache_dir as written in mugimido.ini (None = default).
    cache_setting: Option<String>,
    /// ANGLE_WSA_CACHE_DIR seen by the launcher (wins over the file).
    cache_env: Option<PathBuf>,
    /// Where the caches are (paths::cache_root at the last ini load).
    cache_root: PathBuf,
    cache_disk: Option<CacheDisk>,
    /// A picked cache folder is being checked on a worker thread.
    cache_checking: bool,
    /// "설치 방법" opened in the WSA-Next setup row.
    wsa_help_open: bool,

    advanced: Option<Section>,
    setup: Option<SetupState>,
    setup_open: bool,
    setup_auto_done: bool,
    download: Option<f32>,
    dialog: Option<Dialog>,
    close_confirmed: bool,

    bg: Option<TextureHandle>,
    bg_loading: bool,
    /// why the background picture could not be loaded (OS / decoder text; the sentence around it
    /// is built when drawn)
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
        let mut settings = if preview { Settings::default() } else { Settings::load() };
        if let Some(s) = &shot {
            settings.language = s.lang;
        }
        i18n::apply(settings.language);
        let system_fonts = !shot.as_ref().is_some_and(|s| s.no_system_fonts);
        t::install_fonts(&cc.egui_ctx, system_fonts, i18n::en());
        let mut app = App {
            bus,
            rx,
            fork_dir_text: settings.fork_dll_folder.clone().unwrap_or_default(),
            settings,
            shot,
            hwnd,
            system_fonts,
            busy: false,
            refreshing: false,
            wsa_running: false,
            status: None,
            folders: None,
            progress: String::new(),
            log: Vec::new(),
            ini: IniValues::defaults(),
            ini_file: IniValues::defaults(),
            env_overrides: Vec::new(),
            cache_setting: None,
            cache_env: None,
            cache_root: paths::data_dir(),
            cache_disk: None,
            cache_checking: false,
            wsa_help_open: false,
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
                Ok(Err(Cancelled)) => bus.log(trf!("{name}: 취소됨.", "{name}: cancelled.")),
                Err(_) => bus.log(trf!("{name} 실패: 내부 오류", "{name} failed: internal error")),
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
            send_folders(&bus);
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
                Msg::CacheDisk(d) => self.cache_disk = Some(d),
                Msg::IniReload => self.load_ini_to_ui(),
                Msg::CacheMoveAsk(m) => {
                    self.cache_checking = false;
                    if self.busy || self.wsa_running || self.dialog.is_some() {
                        self.add_log(tr!("다른 작업이 시작되어 캐시 위치 변경을 멈췄습니다.", "Another task started, so the cache location was not changed.").into());
                        self.cancel_cache_move(&m);
                    } else {
                        self.dialog = Some(Dialog::CacheMove(m));
                    }
                }
                Msg::CacheMoveFail(e) => {
                    self.cache_checking = false;
                    self.add_log(e);
                }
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
                Err(e) => bus.send(Msg::Background(None, Some(e))),
            }
        });
    }

    // ------------------------------------------------------------ ini

    fn load_ini_to_ui(&mut self) {
        match ini::IniFile::load(&paths::ini()) {
            Ok(f) => {
                self.ini = IniValues::from_ini(&f);
                self.ini_file = self.ini.clone();
                self.cache_setting = f.get(ini::CACHE_DIR);
            }
            Err(e) => self.add_log(trf!("mugimido.ini 읽기 실패: {e}", "Could not read mugimido.ini: {e}")),
        }
        self.cache_env = paths::cache_dir_env();
        let env = self.cache_env.as_ref().map(|p| p.to_string_lossy().to_string());
        self.cache_root = paths::cache_root_from(env.as_deref(), self.cache_setting.as_deref());
        self.env_overrides = ini::env_overrides();
    }

    /// Warning shown in Cache and Graphics when environment variables override mugimido.ini.
    fn env_note(&self) -> Option<String> {
        (!self.env_overrides.is_empty()).then(|| {
            trf!("환경 변수가 파일보다 우선합니다: {}", "Environment variables override the file: {}", self.env_overrides.join(", "))
        })
    }

    fn save_ini_values(&mut self, values: Vec<(&'static str, String)>) {
        if self.preview() {
            return;
        }
        match ini::save_values(&paths::ini(), &values) {
            Ok(()) => self.add_log(tr!("mugimido.ini 저장함. 다음 WSA 시작 때 적용됩니다.", "mugimido.ini saved. Applies at the next WSA start.").into()),
            Err(e) => self.add_log(trf!("mugimido.ini 저장 실패: {e}", "Could not save mugimido.ini: {e}")),
        }
        self.load_ini_to_ui();
    }

    fn save_settings(&mut self) {
        if self.preview() {
            return;
        }
        if let Err(e) = self.settings.save() {
            self.add_log(trf!("launcher.json 저장 실패: {e}", "Could not save launcher.json: {e}"));
        }
    }

    // ------------------------------------------------------------ actions

    fn start_game(&mut self) {
        let (cores, audio) = (self.settings.four_cores, self.settings.audio_priority);
        self.run_op(tr!("게임 실행", "Start game"), move |bus| {
            let log = |s: String| bus.log(s);
            wsa::start_game(cores, audio, &log).map(|_| ())
        });
    }

    fn start_wsa(&mut self) {
        self.run_op(tr!("WSA 켜기", "Start WSA"), |bus| {
            let log = |s: String| bus.log(s);
            wsa::start_android(&log).map(|_| ())
        });
    }

    fn stop_wsa(&mut self) {
        self.run_op(tr!("WSA 끄기", "Stop WSA"), |bus| stop_and_report(bus).map(|_| ()));
    }

    fn check_updates(&mut self) {
        self.run_op(tr!("업데이트 확인", "Check updates"), |bus| {
            let r = update::check();
            bus.send(Msg::Update(Box::new(r)));
            bus.log(tr!("업데이트 확인 끝.", "Update check finished.").into());
            Ok(())
        });
    }

    fn ask_clear_cache(&mut self, dir: PathBuf, name: &'static str) {
        if wsa::is_running() {
            self.wsa_running = true;
            self.dialog = Some(Dialog::Info(tr!("WSA가 실행 중입니다. 먼저 WSA를 끄세요.", "WSA is running. Stop WSA first.").into()));
            return;
        }
        self.dialog = Some(Dialog::Confirm(trf!("{name}를 비울까요?\n{}", "Clear the {name}?\n{}", dir.display()), Action::ClearCache(dir, name)));
    }

    // ------------------------------------------------------------ cache location

    fn cache_change_allowed(&self) -> bool {
        !self.busy && !self.wsa_running && !self.cache_checking && self.cache_env.is_none() && !self.preview()
    }

    fn pick_cache_dir(&mut self) {
        let mut d = rfd::FileDialog::new().set_title(tr!(
            "캐시 위치 (이 폴더 안에 angle-blob-cache, angle-texture-cache 가 생깁니다)",
            "Cache location (angle-blob-cache and angle-texture-cache are created in this folder)"
        ));
        if self.cache_root.is_dir() {
            d = d.set_directory(&self.cache_root);
        }
        if let Some(p) = self.parent() {
            d = d.set_parent(&p);
        }
        if let Some(dir) = d.pick_folder() {
            let new = if paths::same_dir(&dir, &paths::data_dir()) { None } else { Some(dir) };
            self.check_cache_move(new);
        }
    }

    /// Checks the new location and measures the old caches on a worker thread, then asks.
    fn check_cache_move(&mut self, new: Option<PathBuf>) {
        if !self.cache_change_allowed() {
            return;
        }
        if wsa::is_running() {
            self.wsa_running = true;
            self.dialog = Some(Dialog::Info(tr!("WSA가 실행 중입니다. 먼저 WSA를 끄세요.", "WSA is running. Stop WSA first.").into()));
            return;
        }
        let new_root = new.clone().unwrap_or_else(paths::data_dir);
        let old_root = self.cache_root.clone();
        if paths::same_dir(&new_root, &old_root) {
            let stored = self.cache_setting.as_deref().map(str::trim).is_some_and(|v| !v.is_empty());
            if new.is_none() && stored {
                // the stored value already means the default (not a full path, or the default
                // folder written out): just clear it, nothing to delete
                let m = CacheMove { new: None, new_root, old_root, old_bytes: 0, old_files: 0, old_exists: false, created: None };
                self.apply_cache_move(m, false);
            } else {
                self.add_log(trf!("캐시 위치가 이미 {} 입니다.", "The cache location already is {}.", new_root.display()));
            }
            return;
        }
        self.cache_checking = true;
        self.add_log(trf!("캐시 위치 확인 중… ({})", "Checking the cache location… ({})", new_root.display()));
        let bus = self.bus.clone();
        std::thread::spawn(move || {
            let r = (|| -> Result<CacheMove, String> {
                let mut created = None;
                if new.is_some() {
                    let mut forbidden = vec![paths::wsa_dir()];
                    if let Some(p) = paths::wsa_next_exe().parent() {
                        forbidden.push(p.to_path_buf());
                    }
                    paths::check_cache_dir_text(&new_root, &forbidden, &old_root)?;
                    created = paths::prepare_cache_dir(&new_root)?;
                }
                let (mut bytes, mut files, mut exists) = (0, 0, false);
                for sub in paths::CACHE_SUBDIRS {
                    let f = wsa::measure(&old_root.join(sub));
                    bytes += f.bytes;
                    files += f.files;
                    exists |= f.exists;
                }
                Ok(CacheMove { new, new_root: new_root.clone(), old_root, old_bytes: bytes, old_files: files, old_exists: exists, created })
            })();
            match r {
                Ok(m) => bus.send(Msg::CacheMoveAsk(Box::new(m))),
                Err(e) => bus.send(Msg::CacheMoveFail(trf!(
                    "이 폴더는 캐시 위치로 쓸 수 없습니다: {e} ({})",
                    "This folder cannot be the cache location: {e} ({})",
                    new_root.display()
                ))),
            }
        });
    }

    fn cancel_cache_move(&mut self, m: &CacheMove) {
        if let Some(top) = &m.created {
            paths::remove_created_dirs(&m.new_root, top); // only while still empty
        }
        self.add_log(tr!("캐시 위치를 바꾸지 않았습니다.", "The cache location was not changed.").into());
    }

    /// Writes cache_dir, then (if asked) deletes only angle-blob-cache and angle-texture-cache in
    /// the old root. Nothing is moved or copied.
    fn apply_cache_move(&mut self, m: CacheMove, delete_old: bool) {
        if self.busy || self.preview() {
            self.add_log(
                tr!(
                    "다른 작업 중이라 캐시 위치를 바꾸지 않았습니다. 작업이 끝난 뒤 다시 하세요.",
                    "Another task is running, so the cache location was not changed. Try again when it is done."
                )
                .into(),
            );
            self.cancel_cache_move(&m);
            return;
        }
        self.run_op(tr!("캐시 위치 변경", "Change cache location"), move |bus| {
            if wsa::is_running() {
                bus.log(tr!("WSA가 실행 중이라 캐시 위치를 바꾸지 않았습니다.", "WSA is running, so the cache location was not changed.").into());
                return Ok(());
            }
            let value = m.new.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            if let Err(e) = ini::save_values(&paths::ini(), &[(ini::CACHE_DIR, value)]) {
                bus.log(trf!("mugimido.ini 저장 실패: {e} (캐시 위치는 그대로입니다)", "Could not save mugimido.ini: {e} (the cache location is unchanged)"));
                return Ok(());
            }
            bus.send(Msg::IniReload);
            bus.log(trf!(
                "캐시 위치: {}{}. 다음 WSA 시작 때 적용됩니다.",
                "Cache location: {}{}. Applies at the next WSA start.",
                m.new_root.display(),
                if m.new.is_none() { tr!(" (기본)", " (default)") } else { "" }
            ));
            if delete_old {
                for line in paths::delete_cache_subdirs(&m.old_root) {
                    bus.log(trf!("이전 캐시 {line}", "Old cache {line}"));
                }
            } else if m.old_exists {
                bus.log(trf!("이전 캐시 파일은 그대로 두었습니다 ({}).", "The old cache files were left in place ({}).", m.old_root.display()));
            }
            Ok(())
        });
    }

    fn ask_dll_op(&mut self, install: bool) {
        self.commit_fork_dir();
        if let Some(st) = &self.status {
            if st.gles == DllState::Unknown || st.egl == DllState::Unknown {
                let text = if install {
                    trf!(
                        "지금 설치된 DLL이 Oww도 WSA-Next 원본도 아닙니다 (libGLESv2: {}, libEGL: {}).\n덮어쓰고 Oww 설치할까요?",
                        "The installed DLLs are neither Oww nor the WSA-Next original (libGLESv2: {}, libEGL: {}).\nOverwrite them and install Oww?",
                        st.gles.text(),
                        st.egl.text()
                    )
                } else {
                    trf!(
                        "지금 설치된 DLL이 Oww도 WSA-Next 원본도 아닙니다 (libGLESv2: {}, libEGL: {}).\n덮어쓰고 WSA-Next 원본 복원할까요?",
                        "The installed DLLs are neither Oww nor the WSA-Next original (libGLESv2: {}, libEGL: {}).\nOverwrite them and restore the WSA-Next original?",
                        st.gles.text(),
                        st.egl.text()
                    )
                };
                self.dialog = Some(Dialog::Confirm(
                    text,
                    Action::DllConfirm(install),
                ));
                return;
            }
        }
        self.dll_confirm(install);
    }

    fn dll_confirm(&mut self, install: bool) {
        let text = match (install, wsa::is_running()) {
            (true, true) => tr!(
                "Oww 설치하려면 WSA를 꺼야 합니다. 게임도 종료됩니다.\nWSA를 끄고 계속할까요?",
                "Installing Oww needs WSA stopped. The game closes too.\nStop WSA and continue?"
            ),
            (false, true) => tr!(
                "WSA-Next 원본 복원하려면 WSA를 꺼야 합니다. 게임도 종료됩니다.\nWSA를 끄고 계속할까요?",
                "Restoring the WSA-Next original needs WSA stopped. The game closes too.\nStop WSA and continue?"
            ),
            (true, false) => tr!("Oww 설치할까요?", "Install Oww?"),
            (false, false) => tr!("WSA-Next 원본 복원할까요?", "Restore the WSA-Next original?"),
        }
        .to_string();
        self.dialog = Some(Dialog::Confirm(text, Action::DllRun(install)));
    }

    fn do_action(&mut self, a: Action, ctx: &egui::Context) {
        match a {
            Action::ClearCache(dir, name) => self.run_op(&trf!("{name} 비우기", "Clear {name}"), move |bus| {
                if wsa::is_running() {
                    bus.log(tr!("WSA가 실행 중이라 취소했습니다.", "Cancelled: WSA is running.").into());
                    return Ok(());
                }
                match wsa::clear_folder(&dir) {
                    Ok((ok, bad)) => bus.log(trf!(
                        "{name}: {ok}개 지움{}",
                        "{name}: {ok} deleted{}",
                        if bad > 0 { trf!(", {bad}개 실패", ", {bad} failed") } else { String::new() }
                    )),
                    Err(e) => bus.log(e),
                }
                Ok(())
            }),
            Action::ClearDefaultCaches => self.run_op(tr!("기본 위치 캐시 지우기", "Delete caches in the default location"), move |bus| {
                if wsa::is_running() {
                    bus.log(tr!("WSA가 실행 중이라 취소했습니다.", "Cancelled: WSA is running.").into());
                    return Ok(());
                }
                let root = paths::data_dir();
                if paths::same_dir(&root, &paths::cache_root()) {
                    bus.log(
                        tr!(
                            "기본 위치가 지금 캐시 위치라 지우지 않았습니다. 위의 비우기 버튼을 쓰세요.",
                            "The default location is the cache location now, so nothing was deleted. Use the Clear buttons above."
                        )
                        .into(),
                    );
                    return Ok(());
                }
                for line in paths::delete_cache_subdirs(&root) {
                    bus.log(trf!("기본 위치 캐시 {line}", "Default-location cache {line}"));
                }
                Ok(())
            }),
            Action::DeleteTrace => self.delete_trace(),
            Action::DllConfirm(install) => self.dll_confirm(install),
            Action::DllRun(install) => {
                let fork = self.fork_dir();
                let what = if install { tr!("Oww 설치", "Install Oww") } else { tr!("WSA-Next 원본 복원", "Restore WSA-Next original") };
                self.run_op(what, move |bus| {
                    let log = |s: String| bus.log(s);
                    if wsa::is_running() && !stop_and_report(bus)? {
                        bus.log(tr!("WSA가 꺼지지 않아 중단했습니다.", "Stopped: WSA did not turn off.").into());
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
                Ok(()) => self.add_log(tr!("진단 기록 켬 (다음 WSA 시작부터 기록).", "Diagnostic log on (records from the next WSA start).").into()),
                Err(e) => self.add_log(trf!("진단 기록 변경 실패: {e}", "Could not change the diagnostic log: {e}")),
            }
        } else if paths::trace().is_dir() {
            let info = wsa::measure(&paths::trace());
            if info.files > 0 {
                self.dialog = Some(Dialog::Confirm(
                    trf!(
                        "angle-trace 폴더와 기록 파일 {}개({})를 지울까요?",
                        "Delete the angle-trace folder and its {} log files ({})?",
                        info.files,
                        wsa::human(info.bytes)
                    ),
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
            Ok(()) => self.add_log(tr!("진단 기록 끔 (angle-trace 폴더 삭제).", "Diagnostic log off (angle-trace folder deleted).").into()),
            Err(e) => self.add_log(trf!(
                "진단 기록 변경 실패: {e}{}",
                "Could not change the diagnostic log: {e}{}",
                if wsa::is_running() {
                    tr!(" (WSA 실행 중에는 파일이 잠겨 있을 수 있습니다)", " (files may be locked while WSA runs)")
                } else {
                    ""
                }
            )),
        }
        self.update_folders_now();
    }

    fn update_folders_now(&mut self) {
        let bus = self.bus.clone();
        std::thread::spawn(move || send_folders(&bus));
    }

    fn commit_fork_dir(&mut self) {
        let text = self.fork_dir_text.trim().to_string();
        let new = if text.is_empty() { None } else { Some(text) };
        if new == self.settings.fork_dll_folder {
            return;
        }
        self.settings.fork_dll_folder = new;
        self.save_settings();
        self.add_log(trf!("Oww DLL 폴더: {}", "Oww DLL folder: {}", self.fork_dir().display()));
        self.refresh_all();
    }

    fn parent(&self) -> Option<ParentWindow> {
        self.hwnd.map(ParentWindow)
    }

    fn browse_fork_dir(&mut self) {
        let mut d = rfd::FileDialog::new().set_title(tr!("Oww DLL 폴더", "Oww DLL folder"));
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
            .set_title(tr!("배경 이미지", "Background picture"))
            .add_filter(tr!("이미지 (webp, png, jpg)", "Pictures (webp, png, jpg)"), &["webp", "png", "jpg", "jpeg"])
            .add_filter(tr!("모든 파일", "All files"), &["*"]);
        if let Some(dir) = self.background_path().and_then(|p| p.parent().map(Path::to_path_buf)).filter(|d| d.is_dir()) {
            d = d.set_directory(dir);
        }
        if let Some(p) = self.parent() {
            d = d.set_parent(&p);
        }
        if let Some(file) = d.pick_file() {
            self.settings.background_image = Some(file.to_string_lossy().to_string());
            self.save_settings();
            self.add_log(trf!("배경 이미지: {}", "Background picture: {}", file.display()));
            self.load_background();
        }
    }

    // ------------------------------------------------------------ screenshot fakes

    fn preview_state(&mut self) {
        let Some(shot) = &self.shot else { return };
        let scene = shot.scene;
        let on = !matches!(scene, Scene::MainOff | Scene::AdvCacheOff | Scene::AdvCacheMove);
        self.wsa_running = on;
        let svc = if on {
            wsa::ServiceInfo { state: wsa::SvcState::Running, pid: 4321 }
        } else {
            wsa::ServiceInfo { state: wsa::SvcState::Stopped, pid: 0 }
        };
        let gles = match scene {
            Scene::MainOff => DllState::Original,
            Scene::DialogConfirm => DllState::Unknown,
            _ => DllState::Oww,
        };
        self.status = Some(StatusInfo {
            running: on,
            service: svc,
            gles,
            egl: gles,
            gfx: wsa::GfxState::KnownOriginal,
            wsa_next: wsa::WsaNextInfo {
                exe_missing: false,
                version: "0.4.5 (x64)".into(),
                package: Some("2407.40000.4.0 (C:\\Program Files\\WSA-Next)".into()),
                android_release: Some("15.0.20261215".into()),
            },
        });
        let f = |bytes, files| FolderInfo { exists: true, bytes, files };
        self.folders = Some((f(222_700_000, 1024), f(1_395_000_000, 3310), FolderInfo::default()));
        self.cache_disk = Some(CacheDisk { free: Some(412_300_000_000), root_exists: true, leftover: None });
        if scene == Scene::AdvCacheMove {
            let new_root = PathBuf::from(tr!(r"E:\게임 캐시\Oww", r"E:\Game cache\Oww"));
            self.dialog = Some(Dialog::CacheMove(Box::new(CacheMove {
                new: Some(new_root.clone()),
                new_root,
                old_root: PathBuf::from(r"C:\Users\user\AppData\Local\WSA-Next"), // no real user name in renders
                old_bytes: 1_617_700_000,
                old_files: 4334,
                old_exists: true,
                created: None,
            })));
        }
        self.ini = IniValues::defaults();
        self.add_log(tr!("WSA 시작 중…", "Starting WSA…").into());
        self.add_log(tr!("Android 준비됨.", "Android is ready.").into());
        if scene == Scene::MainBusy {
            self.busy = true;
            self.add_log(tr!("Android 부팅 기다리는 중… (15초)", "Waiting for Android to boot… (15 s)").into());
        } else {
            self.add_log(tr!("완료.", "Done.").into());
        }
        match scene {
            Scene::DialogUpdate => {
                self.dialog = Some(Dialog::Update(Box::new(UpdateReport {
                    launcher: LauncherUpdate::Newer { tag: "v1.1.0".into(), url: update::RELEASES_PAGE.into() },
                    wsa_lines: update::parse_wsa_check(
                        "WSA-Next 15.0.20261216.2  Android 15 (BP1A)  Google Play\nUpdate  WSA-Next 0.4.8 is available (this is 0.4.5)\n  system      system.vhdx   410.8 MB ->    1.02 GB  download\nTo download: 1.06 GB, unpacked: 3.23 GB\n",
                    )
                    .0,
                    wsa_update: true,
                })));
            }
            Scene::DialogConfirm => self.ask_dll_op(true),
            Scene::DialogAdmin => self.dialog = Some(Dialog::AdminCmd(4321)),
            _ => {}
        }
        if scene == Scene::SetupWsaHelp {
            self.setup_open = true;
            self.wsa_running = false;
            self.wsa_help_open = true;
            self.setup = Some(SetupState {
                self_installed: true,
                wsa_package: false,
                wsa_next_exe: false,
                dev_mode: None,
                adb: true,
                game: None,
                oww: false,
                oww_available: true,
                avx2: true,
            });
        }
        if matches!(scene, Scene::SetupMissing | Scene::SetupMissingBottom | Scene::SetupDone) {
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
                self.add_log(tr!("Google platform-tools 내려받는 중… (dl.google.com)", "Downloading Google platform-tools… (dl.google.com)").into());
            }
        }
        self.advanced = match scene {
            Scene::AdvStatus => Some(Section::Status),
            Scene::AdvSettings => Some(Section::Settings),
            Scene::AdvLauncher | Scene::AdvLauncherTop => Some(Section::Launcher),
            Scene::DialogConfirm => Some(Section::Manage),
            Scene::AdvStart => Some(Section::Start),
            Scene::AdvCache | Scene::AdvCacheOff | Scene::AdvCacheMove | Scene::AdvCacheBottom => Some(Section::Cache),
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
        let (dot, wsa_text) =
            if self.wsa_running { (t::OK, tr!("WSA 실행 중", "WSA running")) } else { (t::TEXT_DIM, tr!("WSA 꺼짐", "WSA off")) };
        painter.circle_filled(pos2(x0 + 4.0, y + 10.0), 4.5, dot);
        painter.text(pos2(x0 + 18.0, y), Align2::LEFT_TOP, wsa_text, t::body(15.0), t::TEXT);
        y += 26.0;
        let (gfx_color, gfx_text) = match &self.status {
            None => (t::TEXT_DIM, tr!("그래픽: 확인 중…", "Graphics: checking…").to_string()),
            Some(st) if st.gles == DllState::Oww => (t::TEXT_DIM, tr!("그래픽: Oww 적용됨", "Graphics: Oww active").to_string()),
            Some(st) if st.gles == DllState::Original => {
                (t::WARNING, tr!("그래픽: WSA-Next 원본", "Graphics: WSA-Next original").to_string())
            }
            Some(st) => (t::WARNING, trf!("그래픽: {} (libGLESv2)", "Graphics: {} (libGLESv2)", st.gles.text())),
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
        if t::button_at(ui, r, tr!("게임 실행", "Start game"), t::bold(20.0), Kind::Primary, enabled).clicked() {
            self.start_game();
        }
        y += 58.0 + 12.0;

        // secondary row
        let half = (cw - 12.0) / 2.0;
        let r1 = Rect::from_min_size(pos2(x0, y), vec2(half, 46.0));
        let r2 = Rect::from_min_size(pos2(x0 + half + 12.0, y), vec2(half, 46.0));
        let toggle = if self.wsa_running { tr!("WSA 끄기", "Stop WSA") } else { tr!("WSA 켜기", "Start WSA") };
        if t::button_at(ui, r1, toggle, t::body(15.0), Kind::Secondary, enabled).clicked() {
            if self.wsa_running { self.stop_wsa() } else { self.start_wsa() }
        }
        if t::button_at(ui, r2, tr!("업데이트 확인", "Check updates"), t::body(15.0), Kind::Secondary, enabled).clicked() {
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
        if resp.on_hover_text(tr!("피드백 · Discord", "Feedback · Discord")).clicked() {
            open_url(DISCORD_INVITE);
        }

        // bottom-right corner: advanced settings
        let pos = pos2(full.right() - 22.0, full.bottom() - 18.0);
        let resp = t::link_at(ui, pos, Align2::RIGHT_BOTTOM, tr!("     고급 설정", "       Advanced"), 14.0, true);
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
        self.run_op(tr!("설정 확인", "Setup check"), move |bus| {
            let log = |s: String| bus.log(s);
            if start_wsa && !wsa::start_android(&log)? {
                return Ok(());
            }
            let st = setup::check(&fork, true)?;
            if st.game == Some(true) {
                bus.log(tr!("무기미도가 설치되어 있습니다.", "Path to Nowhere is installed.").into());
            } else if st.game == Some(false) {
                bus.log(tr!("무기미도가 아직 설치되지 않았습니다.", "Path to Nowhere is not installed yet.").into());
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
        let back = format!("{} {}", t::back_arrow(), if needed { tr!("나중에 하기", "Later") } else { tr!("메인으로", "Main") });
        if t::link_at(ui, pos2(full.right() - 24.0, full.top() + 30.0), Align2::RIGHT_CENTER, &back, 14.0, true).clicked() {
            self.setup_open = false;
            return;
        }
        ui.painter().text(pos2(left, full.top() + 18.0), Align2::LEFT_TOP, tr!("처음 설정", "Setup"), t::bold(22.0), t::TEXT);
        let sub = if self.setup.is_none() {
            tr!("확인 중…", "Checking…")
        } else if needed {
            tr!(
                "아래 단계를 위에서부터 차례로 마치세요. 각 단계가 끝나면 자동으로 다시 확인합니다.",
                "Finish the steps below from the top. Each step is checked again when it finishes."
            )
        } else {
            tr!("모든 준비가 끝났습니다. 메인 화면에서 「게임 실행」을 누르세요.", "All set. Press \"Start game\" on the main screen.")
        };
        ui.painter().text(pos2(left, full.top() + 52.0), Align2::LEFT_TOP, sub, t::body(13.5), t::TEXT_DIM);

        let bottom_h = 64.0;
        let list = Rect::from_min_max(pos2(left, full.top() + 84.0), pos2(full.right() - 24.0, full.bottom() - bottom_h));
        let enabled = !self.busy;
        let mut action: Option<u8> = None;
        let to_bottom = self.shot.as_ref().is_some_and(|s| s.scene == Scene::SetupMissingBottom);
        let mut cui = ui.new_child(UiBuilder::new().max_rect(list).layout(egui::Layout::top_down(egui::Align::Min)));
        egui::ScrollArea::vertical().id_salt("setup").auto_shrink([false, false]).show(&mut cui, |ui| {
            ui.set_width(list.width() - 14.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            if !st.avx2 && self.setup.is_some() {
                ui.label(
                    RichText::new(tr!(
                        "이 CPU는 AVX2를 지원하지 않아 Oww 그래픽 모듈을 쓸 수 없습니다. 게임은 WSA-Next 원본으로 실행할 수 있습니다.",
                        "This CPU has no AVX2, so the Oww graphics module cannot be used. The game runs with the WSA-Next original."
                    ))
                        .font(t::body(13.5))
                        .color(t::WARNING),
                );
            }
            let mut n = 0;
            let mut row = |ui: &mut Ui, state: RowState, title: &str, desc: &str, btn: Option<(&str, bool)>, id: u8, help: Option<&mut bool>| {
                n += 1;
                if setup_row(ui, n, state, title, desc, btn, help) {
                    action = Some(id);
                }
            };
            if !st.self_installed {
                row(
                    ui,
                    RowState::Todo,
                    tr!("이 PC에 설치", "Install on this PC"),
                    tr!(
                        "지금은 압축을 푼 폴더에서 실행 중입니다. %LOCALAPPDATA%\\Mugimido 에 복사하고 바탕 화면·시작 메뉴에 「Overflow Warning」 바로가기를 만든 뒤 그곳에서 다시 시작합니다.",
                        "Running from the unzipped folder. Copies the launcher to %LOCALAPPDATA%\\Mugimido, creates \"Overflow Warning\" shortcuts on the desktop and in the Start menu, and restarts from there."
                    ),
                    Some((tr!("이 PC에 설치", "Install"), enabled)),
                    0,
                    None,
                );
            }
            let wsa_ok = st.wsa_package && st.wsa_next_exe;
            let wsa_dir = paths::wsa_dir_cached().map(|(p, _)| p.display().to_string()).unwrap_or_default();
            row(
                ui,
                if wsa_ok { RowState::Done } else { RowState::Todo },
                tr!("WSA-Next 설치", "Install WSA-Next"),
                &if wsa_ok {
                    if wsa_dir.is_empty() { tr!("설치됨", "Installed").to_string() } else { trf!("설치됨 ({wsa_dir})", "Installed ({wsa_dir})") }
                } else if st.wsa_next_exe {
                    tr!(
                        "WSA-Next 프로그램은 설치됨. WSA-Next를 열고 Install 을 누르세요 (아래 ③).",
                        "The WSA-Next program is installed. Open WSA-Next and press Install (step 3 below)."
                    )
                    .to_string()
                } else {
                    tr!(
                        "아직 설치되지 않았습니다. Windows 11용 Android인 WSA-Next를 설치하세요.",
                        "Not installed yet. Install WSA-Next, Android for Windows 11."
                    )
                    .to_string()
                },
                (!wsa_ok).then_some((tr!("WSA-Next 받기", "Get WSA-Next"), true)),
                1,
                (!wsa_ok).then_some(&mut self.wsa_help_open),
            );
            let dev_ok = st.dev_mode == Some(true);
            row(
                ui,
                if dev_ok { RowState::Done } else { RowState::Todo },
                tr!("개발자 모드 (adb)", "Developer mode (adb)"),
                if dev_ok {
                    tr!("켜져 있음", "On")
                } else {
                    tr!(
                        "런처가 adb로 Android에 연결하려면 WSA-Next의 개발자 모드가 켜져 있어야 합니다.",
                        "WSA-Next's developer mode must be on so the launcher can reach Android over adb."
                    )
                },
                (!dev_ok).then_some((tr!("켜기", "Turn on"), enabled && st.wsa_next_exe)),
                2,
                None,
            );
            row(
                ui,
                if st.adb { RowState::Done } else { RowState::Todo },
                tr!("adb 도구", "adb tools"),
                &if st.adb {
                    trf!("준비됨 ({})", "Ready ({})", paths::adb().display())
                } else {
                    match self.download {
                        Some(p) => trf!("Google 공식 platform-tools 내려받는 중… {:.0}%", "Downloading Google's platform-tools… {:.0}%", p * 100.0),
                        None => tr!(
                            "Google의 공식 Android 도구(platform-tools, 약 15 MB)를 dl.google.com 에서 받아 %LOCALAPPDATA%\\Mugimido 에 풉니다.",
                            "Downloads Google's official Android tools (platform-tools, about 15 MB) from dl.google.com into %LOCALAPPDATA%\\Mugimido."
                        )
                        .into(),
                    }
                },
                (!st.adb).then_some((tr!("받기", "Download"), enabled)),
                3,
                None,
            );
            if let (false, Some(p)) = (st.adb, self.download) {
                t::usage_bar_only(ui, p);
            }
            let reg_ok = self.settings.play_registered;
            row(
                ui,
                if reg_ok { RowState::Done } else { RowState::Todo },
                tr!("Google Play 기기 등록", "Google Play device registration"),
                if reg_ok {
                    tr!("완료 (다시 등록해야 하면 「등록 시작」)", "Done (press \"Register\" to register again)")
                } else {
                    tr!(
                        "「등록 시작」을 누르면 기기 ID가 클립보드에 복사되고 Google 페이지가 열립니다. 로그인 → ID 붙여넣기 → Register → 몇 분 기다린 뒤 Play 스토어를 열어 로그인하세요. 끝나면 아래 「완료했어요」를 체크하세요.",
                        "\"Register\" copies the device ID to the clipboard and opens Google's page. Sign in, paste the ID, press Register, wait a few minutes, then open the Play Store and sign in. When done, tick \"Done\" below."
                    )
                },
                Some((tr!("등록 시작", "Register"), enabled && st.wsa_next_exe)),
                4,
                None,
            );
            ui.horizontal(|ui| {
                ui.add_space(46.0);
                let mut v = self.settings.play_registered;
                if t::check(ui, &mut v, tr!("완료했어요", "Done")).changed() {
                    self.settings.play_registered = v;
                    self.save_settings();
                }
            });
            let game_ok = st.game == Some(true) || self.settings.game_seen;
            let (gdesc, gbtn, gid): (&str, Option<(&str, bool)>, u8) = if game_ok {
                (tr!("설치됨", "Installed"), None, 5)
            } else if !self.wsa_running {
                (
                    tr!("WSA를 켜야 확인할 수 있습니다.", "WSA must be running to check."),
                    Some((tr!("WSA 켜고 확인", "Start WSA, check"), enabled && st.adb)),
                    5,
                )
            } else if st.game == Some(false) {
                (
                    tr!(
                        "Play 스토어에서 무기미도(Path to Nowhere)를 설치하세요. 설치가 끝나면 「다시 확인」.",
                        "Install Path to Nowhere from the Play Store. When it is done, press \"Check again\"."
                    ),
                    Some((tr!("Play 스토어에서 설치", "Open Play Store"), enabled && st.adb)),
                    6,
                )
            } else {
                (
                    tr!("WSA가 켜져 있습니다. 설치되어 있는지 확인하세요.", "WSA is running. Check whether the game is installed."),
                    Some((tr!("확인", "Check"), enabled && st.adb)),
                    7,
                )
            };
            row(ui, if game_ok { RowState::Done } else { RowState::Todo }, tr!("무기미도 설치", "Install Path to Nowhere"), gdesc, gbtn, gid, None);
            let (ostate, odesc, obtn) = if !st.avx2 {
                (RowState::Warn, tr!("이 CPU(AVX2 없음)에서는 사용할 수 없습니다.", "Not usable on this CPU (no AVX2).").to_string(), None)
            } else if st.oww {
                (RowState::Done, tr!("설치됨", "Installed").to_string(), None)
            } else if !st.oww_available {
                (RowState::Warn, trf!("Oww DLL을 찾을 수 없습니다 ({}).", "Oww DLLs not found ({}).", self.fork_dir().display()), None)
            } else {
                (
                    RowState::Todo,
                    tr!(
                        "Oww의 DLL과 커스텀 그래픽 모듈을 WSA 폴더에 설치합니다. WSA가 켜져 있으면 끄고, 필요하면 관리자 권한을 묻습니다.",
                        "Installs Oww's DLLs and custom graphics module into the WSA folder. Stops WSA if it is running and asks for administrator rights if needed."
                    )
                    .to_string(),
                    Some((tr!("Oww 설치", "Install Oww"), enabled)),
                )
            };
            row(ui, ostate, tr!("Oww 그래픽 모듈", "Oww graphics module"), &odesc, obtn, 8, None);
            if to_bottom {
                ui.scroll_to_cursor(Some(egui::Align::BOTTOM)); // review render
            }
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
        if t::button_at(ui, r, tr!("다시 확인", "Check again"), t::body(15.0), Kind::Secondary, enabled).clicked() {
            if self.wsa_running { self.check_setup_with_game(false) } else { self.check_setup() }
        }
        if self.busy {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }

        match action {
            Some(0) => self.run_op(tr!("이 PC에 설치", "Install on this PC"), |bus| {
                let log = |s: String| bus.log(s);
                match setup::self_install(&log) {
                    Ok(exe) => {
                        bus.log(tr!("설치한 곳에서 다시 시작합니다…", "Restarting from the installed copy…").into());
                        bus.send(Msg::Restart(exe));
                    }
                    Err(e) => bus.log(e),
                }
                Ok(())
            }),
            Some(1) => open_url(setup::WSA_NEXT_RELEASES),
            Some(2) => self.run_op(tr!("개발자 모드 켜기", "Turn on developer mode"), |bus| {
                let log = |s: String| bus.log(s);
                setup::developer_mode_on(&log)
            }),
            Some(3) => self.run_op(tr!("adb 도구 받기", "Download adb tools"), |bus| {
                let log = |s: String| bus.log(s);
                let progress = |p: f32| bus.send(Msg::Download(Some(p)));
                setup::download_adb(&progress, &log)
            }),
            Some(4) => self.run_op(tr!("Google Play 기기 등록", "Google Play device registration"), |bus| {
                let log = |s: String| bus.log(s);
                setup::register(&log)
            }),
            Some(5) => self.check_setup_with_game(true),
            Some(6) => self.run_op(tr!("Play 스토어 열기", "Open Play Store"), |bus| {
                let log = |s: String| bus.log(s);
                setup::open_play_store(&log)
            }),
            Some(7) => self.check_setup_with_game(false),
            Some(8) => self.ask_dll_op(true),
            _ => {}
        }
    }

    // ============================================================ advanced view (whole window)

    fn advanced_view(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, t::BG);

        // left column: back link + section list
        let side_w = 190.0;
        let side = Rect::from_min_max(full.min, pos2(full.left() + side_w, full.bottom()));
        ui.painter().rect_filled(side, 0.0, Color32::from_rgb(0x12, 0x12, 0x17));
        ui.painter().vline(side.right(), full.y_range(), Stroke::new(1.0, t::LINE));
        if t::link_at(ui, pos2(side.left() + 20.0, full.top() + 30.0), Align2::LEFT_CENTER, &format!("{} {}", t::back_arrow(), tr!("뒤로", "Back")), 15.0, true).clicked() {
            self.commit_fork_dir();
            self.advanced = None;
            return;
        }
        ui.painter().text(pos2(side.left() + 26.0, full.top() + 68.0), Align2::LEFT_TOP, tr!("고급 설정", "Advanced"), t::bold(18.0), t::TEXT);

        let mut cur = self.advanced.unwrap_or(Section::Start);
        for (i, sec) in SECTIONS.iter().enumerate() {
            let label = sec.label();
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
            ui.painter().text(pos2(r.left() + 26.0, r.center().y), Align2::LEFT_CENTER, label, t::body(15.0), if selected {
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
        let title = cur.label();
        ui.painter().text(pos2(right.left(), full.top() + 22.0), Align2::LEFT_TOP, title, t::bold(20.0), t::TEXT);

        let log_h = 104.0;
        let content = Rect::from_min_max(pos2(right.left(), full.top() + 62.0), pos2(right.right(), full.bottom() - log_h - 22.0));
        let log_rect = Rect::from_min_max(pos2(right.left(), content.bottom() + 10.0), pos2(right.right(), full.bottom() - 14.0));

        let mut cui = ui.new_child(UiBuilder::new().max_rect(content).layout(egui::Layout::top_down(egui::Align::Min)));
        let to_bottom = self.shot.as_ref().is_some_and(|s| matches!(s.scene, Scene::AdvLauncher | Scene::AdvCacheBottom));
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
        lui.label(RichText::new(tr!("로그", "Log")).font(t::bold(12.5)).color(t::TEXT_DIM));
        egui::ScrollArea::vertical().id_salt("log").stick_to_bottom(true).auto_shrink([false, false]).show(&mut lui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for l in &self.log {
                ui.label(RichText::new(l).font(t::body(12.5)).color(t::TEXT_DIM));
            }
        });
    }

    fn sec_start(&mut self, ui: &mut Ui) {
        t::desc(ui, tr!("메인 화면의 「게임 실행」에 적용됩니다.", "Used by \"Start game\" on the main screen."));
        ui.add_space(4.0);
        if t::check(ui, &mut self.settings.four_cores, tr!("4코어로 인식", "Report 4 CPU cores")).changed() {
            self.save_settings();
        }
        indent_desc(ui, tr!("Android 앱에 프로세서가 4개로 보이게 합니다 (WSA가 꺼지면 사라짐).", "Android apps see 4 processors (until WSA stops)."));
        if t::check(ui, &mut self.settings.audio_priority, tr!("소리 스레드 우선순위", "Audio thread priority")).changed() {
            self.save_settings();
        }
        indent_desc(
            ui,
            tr!(
                "게임 시작 후 소리 스레드를 실시간 우선순위로 올립니다 (최대 60초 기다림).",
                "Raises the game's audio threads to real-time priority after start (waits up to 60 s)."
            ),
        );
    }

    fn sec_status(&mut self, ui: &mut Ui) {
        let st = self.status.clone();
        let v = |f: &dyn Fn(&StatusInfo) -> String| st.as_ref().map(f).unwrap_or_else(|| tr!("확인 중…", "checking…").into());
        let warn = |f: &dyn Fn(&StatusInfo) -> bool| st.as_ref().is_some_and(f);
        let rows: Vec<(&str, String, bool)> = vec![
            ("WSA", if self.wsa_running { tr!("실행 중", "running").into() } else { tr!("꺼짐", "off").into() }, false),
            (
                "WsaService",
                v(&|s| {
                    format!(
                        "{}{}",
                        wsa::service_text(s.service.state),
                        if s.service.pid > 0 { format!(" (PID {})", s.service.pid) } else { String::new() }
                    )
                }),
                warn(&|s| s.service.state == wsa::SvcState::Missing),
            ),
            (GLES, v(&|s| s.gles.text().into()), warn(&|s| s.gles.warn())),
            (EGL, v(&|s| s.egl.text().into()), warn(&|s| s.egl.warn())),
            (GFX, v(&|s| s.gfx.text().into()), warn(&|s| s.gfx.warn())),
            (tr!("WSA-Next 버전", "WSA-Next version"), v(&|s| s.wsa_next.text()), warn(&|s| s.wsa_next.exe_missing)),
            (
                tr!("Android 릴리스", "Android release"),
                v(&|s| {
                    s.wsa_next.android_release.clone().unwrap_or_else(|| {
                        if s.running { "?".into() } else { tr!("WSA 실행 중에만 확인", "checked only while WSA runs").into() }
                    })
                }),
                false,
            ),
        ];
        grid(ui, "status", &rows);
        ui.add_space(6.0);
        if t::button(ui, tr!("새로 고침", "Refresh"), Kind::Secondary, !self.busy && !self.refreshing).clicked() {
            self.refresh_all();
        }
    }

    fn sec_cache(&mut self, ui: &mut Ui) {
        ui.label(
            RichText::new(tr!("바꾼 설정은 바로 저장되며 다음 WSA 시작 때 적용됩니다.", "Changes are saved at once and apply at the next WSA start."))
                .font(t::body(13.5))
                .color(t::ACCENT_TEXT),
        );
        let (blob, tex) = match self.folders {
            Some((b, t, _)) => (Some(b), Some(t)),
            None => (None, None),
        };
        let can_clear = !self.busy && !self.wsa_running;
        const GB: f64 = 1024.0 * 1024.0 * 1024.0;

        // ---- location (cache_dir)
        t::heading(ui, tr!("캐시 위치", "Cache location"));
        let custom_owned = self.cache_setting.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
        let custom = custom_owned.as_deref();
        let (loc, note) = match (&self.cache_env, custom) {
            (Some(e), _) => (
                e.display().to_string(),
                Some(trf!(
                    "환경 변수 {}로 정해져 있어 여기서 바꿀 수 없습니다.",
                    "Set by the environment variable {}; it cannot be changed here.",
                    paths::CACHE_DIR_ENV
                )),
            ),
            (None, Some(v)) if Path::new(v).is_absolute() => (v.to_string(), None),
            (None, Some(v)) => (
                trf!("기본 ({})", "Default ({})", short_default_root()),
                Some(trf!(
                    "mugimido.ini 의 cache_dir 값 \"{v}\" 이 전체 경로가 아니라 기본 위치로 봅니다.",
                    "cache_dir \"{v}\" in mugimido.ini is not a full path, so the default location is used."
                )),
            ),
            (None, None) => (trf!("기본 ({})", "Default ({})", short_default_root()), None),
        };
        ui.add(egui::Label::new(RichText::new(&loc).color(t::TEXT)).wrap());
        let (free, free_color) = match self.cache_disk.map(|d| d.free) {
            Some(Some(b)) => (trf!("이 드라이브의 남은 공간: {}", "Free space on this drive: {}", wsa::human(b)), t::TEXT_DIM),
            Some(None) => (tr!("드라이브를 찾을 수 없음", "Drive not found").into(), t::WARNING),
            None => (tr!("남은 공간: 확인 중…", "Free space: checking…").into(), t::TEXT_DIM),
        };
        ui.label(RichText::new(free).font(t::body(13.5)).color(free_color));
        if let Some(d) = self.cache_disk {
            if !d.root_exists && !paths::same_dir(&self.cache_root, &paths::data_dir()) {
                ui.add(
                    egui::Label::new(
                        RichText::new(trf!(
                            "이 폴더가 없습니다. WSA 시작 때 만들 수 없으면 Oww는 기본 위치({})에 캐시를 씁니다.",
                            "This folder does not exist. If it cannot be created at WSA start, Oww writes the caches to the default location ({}).",
                            short_default_root()
                        ))
                        .font(t::body(13.5))
                        .color(t::WARNING),
                    )
                    .wrap(),
                );
            }
        }
        let can_move = self.cache_change_allowed() || (self.preview() && !self.wsa_running && !self.busy);
        ui.horizontal(|ui| {
            if t::button(ui, tr!("위치 변경…", "Change…"), Kind::Secondary, can_move).clicked() {
                self.pick_cache_dir();
            }
            let not_default = custom.is_some();
            if t::button(ui, tr!("기본으로", "Default"), Kind::Secondary, can_move && not_default).clicked() {
                self.check_cache_move(None);
            }
            if self.wsa_running && self.cache_env.is_none() {
                ui.label(RichText::new(tr!("WSA를 끈 뒤 바꿀 수 있습니다", "Stop WSA to change it")).font(t::body(13.5)).color(t::WARNING));
            }
        });
        if let Some(n) = note {
            ui.label(RichText::new(n).font(t::body(13.5)).color(t::WARNING));
        }
        indent_desc(
            ui,
            tr!(
                "셰이더·텍스처 캐시(angle-blob-cache, angle-texture-cache)가 이 폴더 안에 생깁니다. 다음 WSA 시작 때 적용됩니다. 캐시 파일은 옮기지 않습니다.",
                "The shader and texture caches (angle-blob-cache, angle-texture-cache) are created in this folder. Applies at the next WSA start. Cache files are not moved."
            ),
        );
        if let Some((bytes, files)) = self.cache_disk.and_then(|d| d.leftover) {
            ui.add(
                egui::Label::new(
                    RichText::new(trf!(
                        "기본 위치({})에도 캐시가 있습니다: {} · 파일 {}개. 예전 캐시이거나, 설정한 폴더를 쓸 수 없을 때 Oww가 대신 쓴 것입니다.",
                        "There are caches in the default location ({}) too: {} · {} files. They are old caches, or Oww wrote them there when the set folder could not be used.",
                        short_default_root(),
                        wsa::human(bytes),
                        wsa::thousands(files)
                    ))
                    .font(t::body(13.5))
                    .color(t::WARNING),
                )
                .wrap(),
            );
            if t::button(ui, tr!("기본 위치 캐시 지우기", "Delete default-location caches"), Kind::Secondary, can_clear).clicked() {
                if wsa::is_running() {
                    self.wsa_running = true;
                    self.dialog = Some(Dialog::Info(tr!("WSA가 실행 중입니다. 먼저 WSA를 끄세요.", "WSA is running. Stop WSA first.").into()));
                } else {
                    let d = paths::data_dir();
                    self.dialog = Some(Dialog::Confirm(
                        trf!(
                            "기본 위치의 캐시 폴더 두 개를 지울까요? ({})\n{}\n{}\n다른 파일은 건드리지 않습니다.",
                            "Delete the two cache folders in the default location? ({})\n{}\n{}\nNo other files are touched.",
                            wsa::human(bytes),
                            d.join(paths::BLOB_CACHE).display(),
                            d.join(paths::TEXTURE_CACHE).display()
                        ),
                        Action::ClearDefaultCaches,
                    ));
                }
            }
        }

        // ---- shader cache
        t::heading(ui, tr!("셰이더 캐시", "Shader cache"));
        let mut disk = self.ini.disk_cache;
        if t::check(ui, &mut disk, tr!("셰이더 캐시 사용 (disk_cache)", "Use the shader cache (disk_cache)")).changed() {
            self.ini.disk_cache = disk;
            self.save_ini_values(vec![(ini::DISK_CACHE, if disk { "1" } else { "0" }.into())]);
        }
        let (frac, text) = match blob {
            Some(f) if f.exists => (f.bytes as f64 / GB, trf!("{} · 파일 {}개", "{} · {} files", wsa::human(f.bytes), wsa::thousands(f.files))),
            Some(_) => (0.0, tr!("비어 있음", "empty").into()),
            None => (0.0, tr!("확인 중…", "checking…").into()),
        };
        let blob_env = !self.preview() && paths::blob_cache_from_env();
        if t::usage_row(ui, frac as f32, &text, can_clear && !blob_env) {
            self.ask_clear_cache(paths::blob_cache(), tr!("셰이더 캐시", "shader cache"));
        }
        if blob_env {
            indent_desc(
                ui,
                &trf!(
                    "{} 로 정한 폴더라 런처가 비우지 않습니다.",
                    "The launcher does not clear a folder set by {}.",
                    paths::BLOB_CACHE_DIR_ENV
                ),
            );
        }

        // ---- texture cache
        t::heading(ui, tr!("텍스처 캐시", "Texture cache"));
        const SIZES: [i64; 4] = [4096, 8192, 12288, 32768];
        let mut labels: Vec<String> = vec![tr!("끔", "Off").into(), "4GB".into(), "8GB".into(), "12GB".into(), "32GB".into()];
        let cur_mb = self.ini.texture_cache_max_mb;
        let selected = if !self.ini.texture_cache || cur_mb == 0 {
            Some(0)
        } else if let Some(i) = SIZES.iter().position(|&m| m == cur_mb) {
            Some(i + 1)
        } else {
            labels.push(trf!("사용자 지정 ({} MB)", "Custom ({} MB)", cur_mb));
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
                    (0.0, trf!("{used} (꺼짐)", "{used} (off)"))
                }
            }
            None => (0.0, tr!("확인 중…", "checking…").into()),
        };
        if t::usage_row(ui, frac as f32, &text, can_clear) {
            self.ask_clear_cache(paths::texture_cache(), tr!("텍스처 캐시", "texture cache"));
        }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tr!("캐시할 최소 텍스처 크기 (픽셀 수)", "Smallest texture to cache (pixels)"))
                    .font(t::body(13.5))
                    .color(t::TEXT_DIM),
            );
            let r = t::number(ui, "min_pixels", &mut self.ini.texture_cache_min_pixels, 0..=ini::MAX_PIXELS, 100.0);
            if r.lost_focus() && self.ini.texture_cache_min_pixels != self.ini_file.texture_cache_min_pixels {
                let v = self.ini.texture_cache_min_pixels;
                self.save_ini_values(vec![(ini::TEXTURE_CACHE_MIN_PIXELS, v.to_string())]);
            }
        });
        indent_desc(
            ui,
            tr!("기본 1048576 (1024 x 1024). 이보다 작은 텍스처는 캐시하지 않습니다.", "Default 1048576 (1024 x 1024). Smaller textures are not cached."),
        );

        if self.wsa_running {
            ui.label(RichText::new(tr!("WSA 실행 중에는 캐시를 비울 수 없습니다.", "Caches cannot be cleared while WSA runs.")).font(t::body(13.5)).color(t::WARNING));
        }
        if let Some(note) = self.env_note() {
            ui.label(RichText::new(note).font(t::body(13.5)).color(t::WARNING));
        }
        ui.add_space(6.0);
        if t::button(ui, tr!("새로 고침", "Refresh"), Kind::Secondary, !self.busy && !self.refreshing).clicked() {
            self.refresh_all();
        }
    }

    fn sec_settings(&mut self, ui: &mut Ui) {
        ui.label(
            RichText::new(tr!(
                "설정은 다음 WSA 시작 때 적용됩니다. 캐시 설정은 「캐시」에 있습니다.",
                "Settings apply at the next WSA start. Cache settings are under \"Cache\"."
            ))
            .font(t::body(13.5))
            .color(t::ACCENT_TEXT),
        );
        t::heading(ui, tr!("ASTC 압축 텍스처", "ASTC compressed textures"));
        t::check(ui, &mut self.ini.guest_astc, tr!("게스트 ASTC (guest_astc)", "Guest ASTC (guest_astc)"));
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("ASTC 디코더 (astc_decoder)", "ASTC decoder (astc_decoder)")).color(t::TEXT_DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.scope(|ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        t::segmented(ui, &mut self.ini.decoder_gfxstream, "Oww", "WSA-Next");
                    });
                });
            });
        });
        num_row(ui, "astc_threads", tr!("ASTC 스레드 수 (astc_threads)", "ASTC threads (astc_threads)"), &mut self.ini.astc_threads, 1..=16, 60.0);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if t::button(ui, tr!("저장", "Save"), Kind::Primary, true).clicked() {
                let keys = [ini::GUEST_ASTC, ini::ASTC_DECODER, ini::ASTC_THREADS];
                let pairs = self.ini.pairs().into_iter().filter(|(k, _)| keys.contains(k)).collect();
                self.save_ini_values(pairs);
            }
            if t::button(ui, tr!("다시 읽기", "Reload"), Kind::Secondary, true).clicked() {
                self.load_ini_to_ui();
                self.add_log(tr!("mugimido.ini 다시 읽음.", "mugimido.ini reloaded.").into());
            }
            if t::button(ui, tr!("기본값", "Defaults"), Kind::Secondary, true).clicked() {
                let d = IniValues::defaults();
                self.ini.guest_astc = d.guest_astc;
                self.ini.decoder_gfxstream = d.decoder_gfxstream;
                self.ini.astc_threads = d.astc_threads;
                self.add_log(tr!("기본값을 표시했습니다. 저장을 눌러야 적용됩니다.", "Showing the defaults. Press Save to apply them.").into());
            }
        });
        if let Some(note) = self.env_note() {
            ui.label(RichText::new(note).font(t::body(13.5)).color(t::WARNING));
        }
        t::heading(ui, tr!("진단 기록", "Diagnostic log"));
        let trace = self.folders.map(|f| f.2).unwrap_or_default();
        let mut on = trace.exists;
        if t::check(ui, &mut on, tr!("진단 기록 (angle-trace 폴더)", "Diagnostic log (angle-trace folder)")).changed() {
            self.toggle_trace(on);
        }
        ui.horizontal(|ui| {
            let txt = if trace.exists { trf!("켜짐 — {}", "On — {}", wsa::folder_text(&trace)) } else { tr!("꺼짐", "Off").into() };
            ui.label(RichText::new(txt).color(t::TEXT));
            if t::button(ui, tr!("폴더 열기", "Open folder"), Kind::Secondary, trace.exists).clicked() && paths::trace().is_dir() {
                let p = paths::trace().to_string_lossy().to_string();
                proc::spawn_detached("explorer.exe", &[&p]);
            }
        });
    }

    fn sec_manage(&mut self, ui: &mut Ui) {
        ui.label(RichText::new(tr!("Oww DLL 폴더", "Oww DLL folder")).color(t::TEXT_DIM));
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
            if t::button(ui, tr!("찾아보기…", "Browse…"), Kind::Secondary, true).clicked() {
                self.browse_fork_dir();
            }
        });
        indent_desc(ui, tr!("비워 두면 기본 폴더를 씁니다.", "Leave empty to use the default folder."));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if t::button(ui, tr!("Oww 설치", "Install Oww"), Kind::Primary, !self.busy).clicked() {
                self.ask_dll_op(true);
            }
            if t::button(ui, tr!("WSA-Next 원본으로 복원", "Restore WSA-Next original"), Kind::Secondary, !self.busy).clicked() {
                self.ask_dll_op(false);
            }
        });
        let wsa_dir = paths::wsa_dir_cached()
            .map(|(p, _)| paths::wsa_dir_text(&p))
            .unwrap_or_else(|| tr!("WSA 폴더", "the WSA folder").into());
        t::desc(
            ui,
            &trf!(
                "Oww 설치: Oww의 DLL과 커스텀 그래픽 모듈을 사용합니다.\n\
                 (Oww DLL 폴더의 libGLESv2.dll, libEGL.dll 을 {wsa_dir} 에 복사하고 해시를 확인합니다.)\n\
                 WSA-Next 원본으로 복원: WSA-Next 원본 그래픽 모듈로 되돌립니다 (백업 .orig 사용).\n\
                 WSA가 켜져 있으면 먼저 끕니다.",
                "Install Oww: uses Oww's DLLs and the custom graphics module.\n\
                 (Copies libGLESv2.dll and libEGL.dll from the Oww DLL folder to {wsa_dir} and checks their hashes.)\n\
                 Restore WSA-Next original: goes back to WSA-Next's original graphics module (uses the .orig backups).\n\
                 WSA is stopped first if it is running."
            ),
        );
    }

    fn sec_launcher(&mut self, ui: &mut Ui) {
        // the heading stays bilingual so the choice can be found in either language
        t::heading(ui, "언어 · Language");
        const LANGS: [Lang; 3] = [Lang::Auto, Lang::Ko, Lang::En];
        let labels: Vec<String> = vec![tr!("자동", "Auto").into(), "한국어".into(), "English".into()];
        let selected = LANGS.iter().position(|&l| l == self.settings.language);
        if let Some(i) = t::choice_row(ui, &labels, selected) {
            self.settings.language = LANGS[i];
            i18n::apply(LANGS[i]);
            t::install_fonts(ui.ctx(), self.system_fonts, i18n::en());
            self.save_settings();
            self.add_log(trf!("언어: {}", "Language: {}", labels[i]));
        }
        indent_desc(
            ui,
            tr!(
                "자동: Windows 표시 언어가 한국어면 한국어, 아니면 영어. 바로 적용됩니다.",
                "Auto: Korean if the Windows display language is Korean, otherwise English. Applies at once."
            ),
        );

        t::heading(ui, tr!("배경 이미지", "Background picture"));
        let (text, warn) = match &self.settings.background_image {
            Some(p) if Path::new(p).is_file() => (p.clone(), false),
            Some(p) => (trf!("{p}  (파일 없음)", "{p}  (file missing)"), true),
            None => {
                let d = paths::default_background();
                if d.is_file() {
                    (trf!("기본: {}", "Default: {}", d.display()), false)
                } else {
                    (tr!("없음 — 어두운 배경", "None — dark background").into(), false)
                }
            }
        };
        ui.label(RichText::new(text).color(if warn { t::WARNING } else { t::TEXT }));
        if let Some(e) = &self.bg_error {
            let text = trf!("배경 이미지를 열 수 없습니다: {e}", "Cannot open the background picture: {e}");
            ui.label(RichText::new(text).font(t::body(13.5)).color(t::WARNING));
        }
        ui.horizontal(|ui| {
            if t::button(ui, tr!("찾아보기…", "Browse…"), Kind::Secondary, true).clicked() {
                self.browse_background();
            }
            if t::button(ui, tr!("기본으로", "Default"), Kind::Secondary, self.settings.background_image.is_some()).clicked() {
                self.settings.background_image = None;
                self.save_settings();
                self.add_log(tr!("배경 이미지: 기본값", "Background picture: default").into());
                self.load_background();
            }
        });
        indent_desc(ui, tr!("파일은 복사하지 않고 경로만 launcher.json 에 저장합니다.", "The file is not copied; only its path is saved in launcher.json."));

        t::heading(ui, tr!("경로", "Paths"));
        let wsa = match paths::wsa_dir_cached() {
            Some((p, true)) => (Some(p), tr!("패키지 등록", "registered package")),
            Some((p, false)) => (Some(p), tr!("기본값", "default")),
            None => (None, ""),
        };
        let fork = self.fork_dir();
        let rows: Vec<(String, Option<PathBuf>, String)> = vec![
            (tr!("WSA 폴더", "WSA folder").into(), wsa.0, wsa.1.into()),
            ("adb".into(), Some(paths::adb()), String::new()),
            (
                tr!("Oww DLL 폴더", "Oww DLL folder").into(),
                Some(fork),
                if self.settings.fork_dll_folder.is_some() { tr!("설정", "set").into() } else { tr!("기본값", "default").into() },
            ),
            (tr!("백업 libGLESv2", "Backup libGLESv2").into(), Some(paths::orig(GLES)), String::new()),
            (tr!("백업 libEGL", "Backup libEGL").into(), Some(paths::orig(EGL)), String::new()),
            (tr!("백업 gfxstream", "Backup gfxstream").into(), Some(paths::orig(GFX)), String::new()),
            ("WSA-Next.exe".into(), Some(paths::wsa_next_exe()), String::new()),
            (tr!("데이터 폴더", "Data folder").into(), Some(paths::data_dir()), String::new()),
            ("launcher.json".into(), Some(paths::launcher_json()), String::new()),
            ("mugimido.ini".into(), Some(paths::ini()), String::new()),
        ];
        egui::Grid::new("paths").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
            for (label, p, note) in rows {
                let exists = p.as_ref().is_none_or(|p| p.exists()) || self.preview();
                let label = if note.is_empty() { label } else { format!("{label} ({note})") };
                ui.label(RichText::new(label).font(t::body(13.5)).color(t::TEXT_DIM));
                let mut s = match &p {
                    Some(p) => paths::wsa_dir_text(p),
                    None => tr!("확인 중…", "checking…").into(),
                };
                if !exists {
                    s.push_str(tr!("  (없음)", "  (missing)"));
                }
                ui.add(egui::Label::new(RichText::new(s).font(t::body(13.5)).color(if exists { t::TEXT } else { t::WARNING })).wrap());
                ui.end_row();
            }
        });
        t::heading(ui, tr!("처음 설정", "Setup"));
        ui.horizontal(|ui| {
            if t::button(ui, tr!("설정 다시 확인", "Check setup again"), Kind::Secondary, !self.busy).clicked() {
                self.setup_open = true;
                self.advanced = None;
                self.check_setup();
            }
            ui.add(
                egui::Label::new(
                    RichText::new(tr!(
                        "WSA-Next, adb, Play 등록, 게임, Oww 설치 상태를 다시 점검합니다.",
                        "Checks WSA-Next, adb, Play registration, the game and Oww again."
                    ))
                    .font(t::body(13.5))
                    .color(t::TEXT_DIM),
                )
                .wrap(),
            );
        });

        t::heading(ui, tr!("정보", "About"));
        ui.label(RichText::new(format!("Overflow Warning v{}", update::VERSION)).font(t::body(13.5)).color(t::TEXT_DIM));
        for line in disclaimer() {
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
        let mut cache_choice: Option<Option<bool>> = None; // Some(None) = cancel, Some(Some(delete))
        let resp = modal.show(ctx, |ui| {
            ui.set_width(if matches!(d, Dialog::CacheMove(_)) { 470.0 } else { 340.0 });
            match &d {
                Dialog::CacheMove(m) => {
                    ui.label(RichText::new(tr!("캐시 위치 바꾸기", "Change the cache location")).font(t::bold(15.0)).color(t::TEXT));
                    ui.add_space(6.0);
                    let to = if m.new.is_none() {
                        trf!("기본 ({})", "default ({})", short_default_root())
                    } else {
                        m.new_root.display().to_string()
                    };
                    ui.add(egui::Label::new(RichText::new(trf!("새 위치: {to}", "New location: {to}")).color(t::TEXT)).wrap());
                    ui.add_space(6.0);
                    if m.old_exists {
                        ui.add(
                            egui::Label::new(
                                RichText::new(trf!(
                                    "이전 위치의 캐시 폴더:\n{}\\angle-blob-cache\n{}\\angle-texture-cache\n합계 {} (파일 {}개)",
                                    "Cache folders in the old location:\n{}\\angle-blob-cache\n{}\\angle-texture-cache\nTotal {} ({} files)",
                                    m.old_root.display(),
                                    m.old_root.display(),
                                    wsa::human(m.old_bytes),
                                    wsa::thousands(m.old_files)
                                ))
                                .color(t::TEXT_DIM),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr!(
                                    "파일은 옮기지 않습니다. 새 위치에서는 캐시가 처음부터 다시 쌓입니다. 이 두 폴더 말고는 지우지 않습니다.",
                                    "Files are not moved; the caches build up again in the new location. Nothing but these two folders is deleted."
                                ))
                                    .font(t::body(13.0))
                                    .color(t::TEXT_DIM),
                            )
                            .wrap(),
                        );
                    } else {
                        ui.label(RichText::new(tr!("이전 위치에는 캐시 파일이 없습니다.", "There are no cache files in the old location.")).color(t::TEXT_DIM));
                    }
                    ui.add_space(14.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if t::button(ui, tr!("취소", "Cancel"), Kind::Secondary, true).clicked() {
                            keep = false;
                            cache_choice = Some(None);
                        }
                        let keep_label = if m.old_exists { tr!("그대로 두고 바꾸기", "Keep old caches and change") } else { tr!("바꾸기", "Change") };
                        if t::button(ui, keep_label, Kind::Secondary, true).clicked() {
                            keep = false;
                            cache_choice = Some(Some(false));
                        }
                        if m.old_exists && t::button(ui, tr!("지우고 바꾸기", "Delete old caches and change"), Kind::Primary, true).clicked() {
                            keep = false;
                            cache_choice = Some(Some(true));
                        }
                    });
                }
                Dialog::Confirm(text, action) => {
                    ui.add(egui::Label::new(RichText::new(text).color(t::TEXT)).wrap());
                    ui.add_space(14.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // "아니요" is the default (Enter/Escape = no)
                        if t::button(ui, tr!("아니요", "No"), Kind::Secondary, true).clicked() {
                            keep = false;
                        }
                        if t::button(ui, tr!("예", "Yes"), Kind::Primary, true).clicked() {
                            keep = false;
                            run = Some(action.clone());
                        }
                    });
                }
                Dialog::Info(text) => {
                    ui.add(egui::Label::new(RichText::new(text).color(t::TEXT)).wrap());
                    ui.add_space(14.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if t::button(ui, tr!("확인", "OK"), Kind::Primary, true).clicked() {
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
                    ui.label(RichText::new(tr!("WSA가 완전히 꺼지지 않았습니다", "WSA did not stop completely")).font(t::bold(15.0)).color(t::TEXT));
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(tr!(
                                "WsaService 가 StopPending 상태입니다.\n관리자 명령 프롬프트에서 아래 명령을 실행하세요:",
                                "WsaService is stuck in StopPending.\nRun this command in an administrator command prompt:"
                            ))
                            .color(t::TEXT_DIM),
                        )
                        .wrap(),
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
                        if t::button(ui, tr!("복사", "Copy"), Kind::Secondary, true).clicked() {
                            ui.ctx().copy_text(cmd.clone());
                        }
                    });
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if t::button(ui, tr!("닫기", "Close"), Kind::Primary, true).clicked() {
                            keep = false;
                        }
                    });
                }
                Dialog::Update(r) => {
                    ui.label(RichText::new(tr!("업데이트 확인", "Update check")).font(t::bold(15.0)).color(t::TEXT));
                    ui.add_space(8.0);
                    ui.label(RichText::new(tr!("런처", "Launcher")).font(t::bold(13.0)).color(t::TEXT_DIM));
                    let (line, color, url) = match &r.launcher {
                        LauncherUpdate::Newer { tag, url } => (
                            trf!("새 버전 {tag} 이(가) 있습니다 (현재 v{}).", "A new version {tag} is out (this is v{}).", update::VERSION),
                            t::ACCENT_TEXT,
                            Some(url.clone()),
                        ),
                        LauncherUpdate::UpToDate { tag } => (
                            trf!("최신입니다 (v{}, 최신 릴리스 {tag}).", "Up to date (v{}, latest release {tag}).", update::VERSION),
                            t::TEXT,
                            None,
                        ),
                        LauncherUpdate::Unknown(why) => (why.clone(), t::WARNING, None),
                    };
                    ui.add(egui::Label::new(RichText::new(line).color(color)).wrap());
                    ui.add_space(8.0);
                    ui.label(RichText::new("WSA-Next / Android").font(t::bold(13.0)).color(t::TEXT_DIM));
                    for l in &r.wsa_lines {
                        ui.add(egui::Label::new(RichText::new(l).font(t::body(13.0)).color(t::TEXT)).wrap());
                    }
                    ui.add_space(14.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if t::button(ui, tr!("닫기", "Close"), Kind::Secondary, true).clicked() {
                            keep = false;
                        }
                        if let Some(u) = &url {
                            if t::button(ui, tr!("릴리스 페이지 열기", "Open release page"), Kind::Primary, true).clicked() {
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
        } else if let Dialog::CacheMove(m) = d {
            match cache_choice {
                Some(Some(delete)) => self.apply_cache_move(*m, delete),
                _ => self.cancel_cache_move(&m),
            }
        } else if let Some(a) = run {
            self.do_action(a, ctx);
        }
    }
}

/// Measures the cache folders (at the configured location), the trace folder and the free space.
fn send_folders(bus: &Bus) {
    bus.send(Msg::Folders(
        wsa::measure(&paths::blob_cache()),
        wsa::measure(&paths::texture_cache()),
        wsa::measure(&paths::trace()),
    ));
    let root = paths::cache_root();
    bus.send(Msg::CacheDisk(CacheDisk {
        free: paths::free_space(&root),
        root_exists: root.is_dir(),
        leftover: paths::default_leftover(&root),
    }));
}

/// "…\AppData\Local\WSA-Next": the default cache root without the user name.
fn short_default_root() -> String {
    let d = paths::data_dir();
    let parts: Vec<String> = d.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    if parts.len() > 3 { format!("…\\{}", parts[parts.len() - 3..].join("\\")) } else { d.display().to_string() }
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

/// Steps shown under "설치 방법" in the WSA-Next row.
fn wsa_next_steps() -> [&'static str; 6] {
    [
        tr!(
            "① 「WSA-Next 받기」로 릴리스 페이지를 열고 WSA-Next.msi 를 받습니다.",
            "1. \"Get WSA-Next\" opens the release page. Download WSA-Next.msi."
        ),
        tr!(
            "② 받은 WSA-Next.msi 를 실행해 WSA-Next를 설치합니다 (C:\\Program Files\\WSA-Next).",
            "2. Run WSA-Next.msi to install WSA-Next (C:\\Program Files\\WSA-Next)."
        ),
        tr!(
            "③ WSA-Next를 열고 Install 을 누릅니다. 관리자 확인 창이 뜨면 「예」. Android 15 이미지를 내려받아 설치합니다.",
            "3. Open WSA-Next and press Install. Answer \"Yes\" to the administrator prompt. It downloads and installs the Android 15 image."
        ),
        tr!(
            "④ 개발자 모드·가상 머신 플랫폼을 켜라고 하면 허용하세요. 이때 Windows가 한 번 다시 시작합니다.",
            "4. If asked to turn on developer mode or Virtual Machine Platform, allow it. Windows restarts once then."
        ),
        tr!(
            "⑤ 첫 Android 시작은 몇 분 걸립니다. 끝날 때까지 기다리세요.",
            "5. The first Android start takes a few minutes. Wait until it is done."
        ),
        tr!("⑥ 다 끝나면 이 화면에서 「다시 확인」을 누르세요.", "6. When everything is done, press \"Check again\" here."),
    ]
}

fn wsa_next_note() -> &'static str {
    tr!(
        "Windows 11 필요. 자세한 내용은 README-사용법.txt 의 2. 설치 순서 (1).",
        "Needs Windows 11. Details: README-English.txt (installing WSA-Next)."
    )
}

/// One checklist row: status mark, title, one-line explanation, optional button, and optionally a
/// small "설치 방법" toggle (`help` = open state) with the WSA-Next steps. Returns true on click.
fn setup_row(
    ui: &mut Ui,
    n: usize,
    state: RowState,
    title: &str,
    desc: &str,
    btn: Option<(&str, bool)>,
    help: Option<&mut bool>,
) -> bool {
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
                    if let Some(open) = help {
                        let label = if *open { tr!("설치 방법 접기", "Hide install steps") } else { tr!("설치 방법 보기", "Show install steps") };
                        let r = ui.add(
                            egui::Label::new(RichText::new(label).font(t::body(13.0)).color(t::ACCENT_TEXT).underline())
                                .sense(Sense::click()),
                        );
                        if r.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if r.clicked() {
                            *open = !*open;
                        }
                        if *open {
                            ui.add_space(2.0);
                            for step in wsa_next_steps() {
                                ui.add(egui::Label::new(RichText::new(step).font(t::body(13.0)).color(t::TEXT)).wrap());
                            }
                            ui.add(egui::Label::new(RichText::new(wsa_next_note()).font(t::body(12.5)).color(t::TEXT_DIM)).wrap());
                        }
                    }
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

/// `id` keeps the field's state independent of the label's language.
fn num_row(ui: &mut Ui, id: &str, label: &str, v: &mut i64, range: std::ops::RangeInclusive<i64>, width: f32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(t::TEXT_DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            t::number(ui, id, v, range, width);
        });
    });
}

/// Rows of (label, value, shown as a warning).
fn grid(ui: &mut Ui, id: &str, rows: &[(&str, String, bool)]) {
    egui::Grid::new(id).num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
        for (k, v, warn) in rows {
            ui.label(RichText::new(*k).color(t::TEXT_DIM));
            ui.add(egui::Label::new(RichText::new(v).color(if *warn { t::WARNING } else { t::TEXT })).wrap());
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
                self.dialog = Some(Dialog::Confirm(
                    tr!("작업이 진행 중입니다. 중단하고 닫을까요?", "A task is running. Stop it and close?").into(),
                    Action::CloseWhileBusy,
                ));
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
