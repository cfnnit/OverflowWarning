#![windows_subsystem = "windows"]
//! Overflow Warning: launcher for Path to Nowhere (무기미도) on WSA-Next with the Oww graphics DLLs.
//! See README.md and ..\launcher\SPEC.md.

#[macro_use]
mod i18n;

mod app;
mod ini;
mod paths;
mod proc;
mod settings;
mod setup;
mod theme;
mod update;
mod wsa;

use eframe::egui;

/// Window / taskbar icon (assets/app-256.png, embedded).
fn window_icon() -> egui::IconData {
    match image::load_from_memory(include_bytes!("../assets/app-256.png")) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            egui::IconData { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() }
        }
        Err(_) => egui::IconData::default(),
    }
}

fn main() -> eframe::Result<()> {
    // `--shot <scene> <out.png>`: render one view with fake status values into a PNG and exit
    // (for review; no system calls that change anything, no settings writes).
    let args: Vec<String> = std::env::args().collect();
    // `--lang ko|en|auto` (review renders, elevated helper); the window itself follows the setting.
    let lang_arg = i18n::from_args(&args);
    i18n::apply(lang_arg.unwrap_or_default());
    // Elevated helper modes (--oww-install / --oww-restore): copy + verify, no window.
    if let Some(code) = setup::cli(&args) {
        std::process::exit(code);
    }
    let shot = match args.iter().position(|a| a == "--shot") {
        Some(i) => {
            let scene = args.get(i + 1).and_then(|s| app::Scene::parse(s));
            let out = args.get(i + 2).map(std::path::PathBuf::from);
            match (scene, out) {
                (Some(s), Some(o)) => Some(app::Shot::new(s, o, lang_arg.unwrap_or_default(), args.iter().any(|a| a == "--no-system-fonts"))),
                _ => return Ok(()),
            }
        }
        None => None,
    };

    // Resolve the WSA folder (PowerShell, ~1 s) in the background right away.
    if shot.is_none() {
        std::thread::spawn(|| {
            let _ = paths::wsa_dir();
        });
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(app::TITLE)
            .with_inner_size([app::WIDTH, app::HEIGHT])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(window_icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(app::TITLE, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, shot)))))
}
