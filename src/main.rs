#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! EarSafe — бесплатная программа для ограничения громкости (Windows).
//!
//! Точка входа. Логика разнесена по модулям:
//! - [`app`] — состояние приложения и интеграция с `eframe`;
//! - [`audio`] — аудио-движок (WASAPI) и лимитер;
//! - [`tray`] — иконка и меню в системном трее;
//! - [`menu`] — всплывающие окна (языки, «О программе»);
//! - [`level_history`] / [`meter`] — виджет истории уровня и шкала уровня;
//! - [`widgets`] — переиспользуемые виджеты и их отрисовка;
//! - [`params`] — числовая логика параметров и шкал;
//! - [`theme`] / [`consts`] — палитра, стили, шрифты и константы.

mod app;
mod audio;
mod consts;
mod i18n;
mod icon;
mod level_history;
mod menu;
mod meter;
mod params;
mod platform;
mod theme;
mod tray;
mod widgets;

use app::App;
use consts::{APP_H, APP_W, UI_ZOOM};
use eframe::egui;

fn viewport_icon() -> Option<egui::IconData> {
    let (rgba, width, height) = icon::icon_rgba(32, None)?;
    Some(egui::IconData {
        rgba,
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([APP_W * UI_ZOOM, APP_H * UI_ZOOM])
        .with_resizable(false)
        .with_decorations(false)
        // Окно полностью непрозрачное: никакой прозрачности/«стекла».
        .with_transparent(false)
        .with_title("EarSafe");
    if let Some(ic) = viewport_icon() {
        viewport = viewport.with_icon(ic);
    }

    let options = eframe::NativeOptions {
        viewport,
        // По умолчанию окно открывается по центру экрана.
        centered: true,
        // Рендерер glow (OpenGL): даёт ровный непрозрачный фон без артефактов
        // wgpu/DX12 (у того чёрные углы у окон со скруглением).
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "EarSafe",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
