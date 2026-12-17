//! Colors, fonts, egui visuals and the flat custom widgets.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2, pos2,
};

pub const BG: Color32 = Color32::from_rgb(0x0E, 0x0E, 0x12);
pub const SURFACE: Color32 = Color32::from_rgb(0x17, 0x17, 0x1C);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0x20, 0x20, 0x27);
pub const SURFACE_PRESS: Color32 = Color32::from_rgb(0x12, 0x12, 0x16);
pub const LINE: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x33);
pub const ACCENT: Color32 = Color32::from_rgb(0xC8, 0x10, 0x2E);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xE0, 0x21, 0x3F);
pub const ACCENT_PRESS: Color32 = Color32::from_rgb(0x9E, 0x0C, 0x24);
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(0xEA, 0x3A, 0x55);
pub const TEXT: Color32 = Color32::from_rgb(0xED, 0xED, 0xED);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA5);
pub const WARNING: Color32 = Color32::from_rgb(0xE0, 0xA4, 0x3A);
/// Status dot for "WSA 실행 중".
pub const OK: Color32 = Color32::from_rgb(0x4C, 0xC3, 0x8A);

pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, bold_family())
}

/// Fonts from the Windows font folder (not embedded): Malgun Gothic, and for the English UI Segoe
/// UI in front of it (Malgun Gothic draws the backslash as a won sign, which garbles paths in
/// English). egui's own fonts stay as the last fallback, so every widget still renders when the
/// files are missing. `system = false` skips the lookup (review renders of that case). Called again
/// when the language changes.
/// Set when a Windows font was loaded (egui's own fonts have no arrow glyphs).
static SYSTEM_FONT: AtomicBool = AtomicBool::new(false);

/// "←" for the back links, "<" when only egui's own fonts are available.
pub fn back_arrow() -> &'static str {
    if SYSTEM_FONT.load(Ordering::Relaxed) { "\u{2190}" } else { "<" }
}

pub fn install_fonts(ctx: &egui::Context, system: bool, english: bool) {
    let mut defs = FontDefinitions::default();
    let windir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
    let read = |name: &str| if system { std::fs::read(windir.join("Fonts").join(name)).ok() } else { None };
    let defaults_prop = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    // (key, file, regular list?, bold list?) in priority order
    let mut files = Vec::new();
    if english {
        files.push(("segoeuib", "segoeuib.ttf", false, true));
        files.push(("segoeui", "segoeui.ttf", true, false));
    }
    files.push(("malgunbd", "malgunbd.ttf", false, true));
    files.push(("malgun", "malgun.ttf", true, true));
    let (mut regular, mut bold_list) = (Vec::new(), Vec::new());
    for (key, file, reg, bold) in files {
        let Some(bytes) = read(file) else { continue };
        defs.font_data.insert(key.into(), Arc::new(FontData::from_owned(bytes)));
        if reg {
            regular.push(key.to_string());
        }
        if bold {
            bold_list.push(key.to_string());
        }
    }
    SYSTEM_FONT.store(!regular.is_empty(), Ordering::Relaxed);
    if regular.iter().any(|k| k == "malgun") {
        defs.families.entry(FontFamily::Monospace).or_default().push("malgun".into());
    }
    let prop = defs.families.entry(FontFamily::Proportional).or_default();
    for (i, k) in regular.into_iter().enumerate() {
        prop.insert(i, k);
    }
    bold_list.extend(defaults_prop);
    defs.families.insert(bold_family(), bold_list);
    ctx.set_fonts(defs);
}

pub fn apply_visuals(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.window_corner_radius = CornerRadius::same(4);
    v.window_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(140) };
    v.popup_shadow = egui::epaint::Shadow::NONE;
    v.extreme_bg_color = Color32::from_rgb(0x0A, 0x0A, 0x0D);
    v.faint_bg_color = SURFACE;
    v.override_text_color = None;
    v.hyperlink_color = ACCENT_TEXT;
    v.warn_fg_color = WARNING;
    v.error_fg_color = ACCENT_TEXT;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, TEXT);
    let r = CornerRadius::same(3);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = BG;
    w.noninteractive.weak_bg_fill = BG;
    w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.noninteractive.corner_radius = r;
    for (wv, fill, stroke) in [
        (&mut w.inactive, SURFACE, LINE),
        (&mut w.hovered, SURFACE_HOVER, Color32::from_rgb(0x3A, 0x3A, 0x46)),
        (&mut w.active, SURFACE_PRESS, ACCENT),
        (&mut w.open, SURFACE, LINE),
    ] {
        wv.bg_fill = fill;
        wv.weak_bg_fill = fill;
        wv.bg_stroke = Stroke::new(1.0, stroke);
        wv.fg_stroke = Stroke::new(1.5, TEXT);
        wv.corner_radius = r;
        wv.expansion = 0.0;
    }
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 8.0);
        s.spacing.button_padding = Vec2::new(12.0, 6.0);
        s.spacing.interact_size = Vec2::new(48.0, 30.0);
        s.spacing.icon_width = 16.0;
        s.spacing.icon_width_inner = 9.0;
        s.text_styles.insert(egui::TextStyle::Body, body(15.0));
        s.text_styles.insert(egui::TextStyle::Button, body(15.0));
        s.text_styles.insert(egui::TextStyle::Small, body(12.0));
        s.text_styles.insert(egui::TextStyle::Heading, bold(18.0));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(12.0));
    });
}

/// Dark title bar (DWMWA_USE_IMMERSIVE_DARK_MODE = 20, older builds 19).
pub fn dark_title_bar(hwnd: isize) {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    let on: i32 = 1;
    unsafe {
        let h = hwnd as *mut core::ffi::c_void;
        let p = &on as *const i32 as *const core::ffi::c_void;
        if DwmSetWindowAttribute(h, 20, p, 4) != 0 {
            DwmSetWindowAttribute(h, 19, p, 4);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Secondary,
}

/// A flat button drawn into `rect`.
pub fn button_at(ui: &mut Ui, rect: Rect, text: &str, font: FontId, kind: Kind, enabled: bool) -> Response {
    let resp = ui.allocate_rect(rect, if enabled { Sense::click() } else { Sense::hover() });
    let (hover, press) = (enabled && resp.hovered(), enabled && resp.is_pointer_button_down_on());
    let (fill, stroke, fg) = match kind {
        Kind::Primary => {
            let f = if !enabled {
                Color32::from_rgb(0x4A, 0x16, 0x20)
            } else if press {
                ACCENT_PRESS
            } else if hover {
                ACCENT_HOVER
            } else {
                ACCENT
            };
            (f, Stroke::NONE, if enabled { Color32::WHITE } else { Color32::from_gray(150) })
        }
        Kind::Secondary => {
            let f = if press { SURFACE_PRESS } else if hover { SURFACE_HOVER } else { SURFACE };
            let s = if hover { Color32::from_rgb(0x3A, 0x3A, 0x46) } else { LINE };
            (
                f.gamma_multiply(if enabled { 1.0 } else { 0.85 }),
                Stroke::new(1.0, s),
                if enabled { TEXT } else { Color32::from_gray(95) },
            )
        }
    };
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(3), fill, stroke, StrokeKind::Inside);
    p.text(rect.center(), egui::Align2::CENTER_CENTER, text, font, fg);
    if enabled && hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// A button in the normal layout flow.
pub fn button(ui: &mut Ui, text: &str, kind: Kind, enabled: bool) -> Response {
    let font = if kind == Kind::Primary { bold(15.0) } else { body(15.0) };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), TEXT);
    let size = Vec2::new((galley.size().x + 32.0).max(80.0), 34.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    button_at(ui, rect, text, font, kind, enabled)
}

/// Text-only link button (e.g. "⚙ 고급 설정", "← 뒤로").
pub fn link_at(ui: &mut Ui, pos: egui::Pos2, align: egui::Align2, text: &str, size: f32, enabled: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), body(size), TEXT);
    let rect = align.anchor_size(pos, galley.size()).expand2(Vec2::new(6.0, 4.0));
    let resp = ui.allocate_rect(rect, if enabled { Sense::click() } else { Sense::hover() });
    let color = if !enabled {
        Color32::from_gray(90)
    } else if resp.hovered() {
        TEXT
    } else {
        TEXT_DIM
    };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, body(size), color);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Small section heading with a thin line after it.
pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::hover());
    let g = ui.painter().layout_no_wrap(text.to_string(), bold(13.5), TEXT_DIM);
    let tw = g.size().x;
    ui.painter().galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, TEXT_DIM);
    ui.painter().hline((rect.left() + tw + 10.0)..=rect.right(), rect.center().y, Stroke::new(1.0, LINE));
}

/// Wrapped dim explanation text.
pub fn desc(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(body(13.5)).color(TEXT_DIM));
}

/// Two-way segmented choice; returns true when changed.
pub fn segmented(ui: &mut Ui, value: &mut bool, left: &str, right: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, label) in [left, right].into_iter().enumerate() {
            let selected = (i == 1) == *value;
            let g = ui.painter().layout_no_wrap(label.to_string(), body(13.5), TEXT);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 26.0, 28.0), Sense::click());
            let fill = if selected {
                ACCENT
            } else if resp.hovered() {
                SURFACE_HOVER
            } else {
                SURFACE
            };
            let cr = if i == 0 {
                CornerRadius { nw: 3, sw: 3, ne: 0, se: 0 }
            } else {
                CornerRadius { nw: 0, sw: 0, ne: 3, se: 3 }
            };
            ui.painter().rect(rect, cr, fill, Stroke::new(1.0, if selected { ACCENT } else { LINE }), StrokeKind::Inside);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, body(13.5), if selected {
                Color32::WHITE
            } else {
                TEXT_DIM
            });
            if resp.clicked() && !selected {
                *value = i == 1;
                changed = true;
            }
        }
    });
    changed
}

/// Discord logo (simplified outline of the public brand glyph, 24x24 units) drawn into `rect`.
pub fn discord_logo(p: &egui::Painter, rect: Rect, color: Color32, eye: Color32) {
    const OUTLINE: [(f32, f32); 24] = [
        (3.68, 4.37), (8.55, 2.85), (9.24, 4.14), (12.0, 3.95), (14.76, 4.14), (15.43, 2.85),
        (20.32, 4.37), (22.6, 8.6), (23.85, 13.4), (23.9, 18.06), (20.6, 20.3), (17.89, 21.12),
        (16.66, 19.12), (18.53, 18.23), (18.16, 17.94), (12.0, 19.25), (5.84, 17.94), (5.47, 18.23),
        (7.34, 19.12), (6.11, 21.14), (3.4, 20.3), (0.1, 18.06), (0.15, 13.4), (1.4, 8.6),
    ];
    let k = rect.width().min(rect.height()) / 24.0;
    let at = |x: f32, y: f32| rect.left_top() + Vec2::new(x * k, (y + 0.0) * k);
    // star-shaped around the center: fan triangulation
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(at(12.0, 12.5), color);
    for (x, y) in OUTLINE {
        mesh.colored_vertex(at(x, y), color);
    }
    let n = OUTLINE.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(egui::Shape::mesh(mesh));
    for cx in [8.02, 15.99] {
        p.add(egui::Shape::ellipse_filled(at(cx, 12.91), Vec2::new(2.16 * k, 2.42 * k), eye));
    }
}

/// Small gear icon (the "⚙" glyph is missing from Malgun Gothic and egui's fonts).
pub fn gear(p: &egui::Painter, c: egui::Pos2, r: f32, color: Color32, hole: Color32) {
    let teeth = 8;
    for i in 0..teeth {
        let a = i as f32 * std::f32::consts::TAU / teeth as f32;
        let d = Vec2::new(a.cos(), a.sin());
        p.line_segment([c + d * (r * 0.55), c + d * r], Stroke::new(r * 0.42, color));
    }
    p.circle_filled(c, r * 0.72, color);
    p.circle_filled(c, r * 0.32, hole);
}

/// Flat check box (egui's default check box keeps its own gray look).
pub fn check(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.to_string(), body(15.0), TEXT);
    let size = Vec2::new(18.0 + 10.0 + g.size().x, 28.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    let b = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), Vec2::splat(18.0));
    let hover = resp.hovered();
    let (fill, stroke) = if *value {
        (if hover { ACCENT_HOVER } else { ACCENT }, if hover { ACCENT_HOVER } else { ACCENT })
    } else {
        (if hover { SURFACE_HOVER } else { SURFACE }, if hover { Color32::from_rgb(0x4A, 0x4A, 0x56) } else { Color32::from_rgb(0x3A, 0x3A, 0x46) })
    };
    let p = ui.painter();
    p.rect(b, CornerRadius::same(3), fill, Stroke::new(1.0, stroke), StrokeKind::Inside);
    if *value {
        let c = b.center();
        let s = Stroke::new(2.0, Color32::WHITE);
        p.line_segment([c + Vec2::new(-4.5, 0.0), c + Vec2::new(-1.5, 3.5)], s);
        p.line_segment([c + Vec2::new(-1.5, 3.5), c + Vec2::new(4.5, -3.5)], s);
    }
    p.galley(pos2(b.right() + 10.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    if hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Flat integer box: digits only, clamped to `range` when it loses focus.
pub fn number(ui: &mut Ui, id: &str, value: &mut i64, range: std::ops::RangeInclusive<i64>, width: f32) -> Response {
    let id = ui.make_persistent_id(id);
    let mut text: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| value.to_string());
    let resp = ui.add(
        egui::TextEdit::singleline(&mut text)
            .id(id)
            .desired_width(width)
            .background_color(SURFACE)
            .text_color(TEXT)
            .font(body(15.0)),
    );
    if resp.changed() {
        text.retain(|c| c.is_ascii_digit());
        if let Ok(n) = text.parse::<i64>() {
            *value = n.min(*range.end());
        }
    }
    if resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
        *value = (*value).clamp(*range.start(), *range.end());
    }
    resp
}

/// Single-choice row of chips (same look as `segmented`); returns the clicked index.
pub fn choice_row(ui: &mut Ui, labels: &[String], selected: Option<usize>) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let n = labels.len();
        for (i, label) in labels.iter().enumerate() {
            let sel = selected == Some(i);
            let g = ui.painter().layout_no_wrap(label.clone(), body(14.0), TEXT);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new((g.size().x + 28.0).max(64.0), 32.0), Sense::click());
            let fill = if sel {
                ACCENT
            } else if resp.hovered() {
                SURFACE_HOVER
            } else {
                SURFACE
            };
            let cr = CornerRadius {
                nw: if i == 0 { 3 } else { 0 },
                sw: if i == 0 { 3 } else { 0 },
                ne: if i + 1 == n { 3 } else { 0 },
                se: if i + 1 == n { 3 } else { 0 },
            };
            ui.painter().rect(rect, cr, fill, Stroke::new(1.0, if sel { ACCENT } else { LINE }), StrokeKind::Inside);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, body(14.0), if sel {
                Color32::WHITE
            } else {
                TEXT_DIM
            });
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() && !sel {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// Thin usage bar (crimson on #2A2A33) + "used / limit" text + a 비우기 button; returns true on 비우기.
pub fn usage_row(ui: &mut Ui, frac: f32, text: &str, can_clear: bool) -> bool {
    let mut clear = false;
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 100.0).max(120.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::hover());
        let bar = Rect::from_min_size(pos2(rect.left(), rect.top() + 4.0), Vec2::new(w, 6.0));
        let p = ui.painter();
        p.rect_filled(bar, CornerRadius::same(3), LINE);
        let f = frac.clamp(0.0, 1.0);
        if f > 0.0 {
            let filled = Rect::from_min_size(bar.min, Vec2::new((w * f).max(3.0), bar.height()));
            p.rect_filled(filled, CornerRadius::same(3), if frac > 1.0 { WARNING } else { ACCENT });
        }
        p.text(pos2(rect.left(), bar.bottom() + 5.0), egui::Align2::LEFT_TOP, text, body(13.5), TEXT);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if button(ui, tr!("비우기", "Clear"), Kind::Secondary, can_clear).clicked() {
                clear = true;
            }
        });
    });
    clear
}

/// Thin progress bar across the available width (download progress).
pub fn usage_bar_only(ui: &mut Ui, frac: f32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), LINE);
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        ui.painter().rect_filled(Rect::from_min_size(rect.min, Vec2::new(w * f, 6.0)), CornerRadius::same(3), ACCENT);
    }
}
