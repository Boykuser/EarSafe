//! Тема оформления «Полночь» (navy + cyan): палитра цветов, применение глобальных
//! стилей и подключение системных шрифтов Windows.

use std::sync::Arc;

use eframe::egui;
use eframe::egui::{Color32, CornerRadius, Stroke, Visuals};

// ==================== Тема «Полночь» (navy + cyan) ====================
pub const C_BG: Color32 = Color32::from_rgb(0x0e, 0x14, 0x20);
pub const C_TITLE: Color32 = Color32::from_rgb(0x13, 0x1b, 0x2a);
pub const C_BORDER: Color32 = Color32::from_rgb(0x22, 0x30, 0x4a);
pub const C_TEXT: Color32 = Color32::from_rgb(0xe6, 0xee, 0xfc);
pub const C_DIM: Color32 = Color32::from_rgb(0x8b, 0x99, 0xb5);
pub const C_ACCENT: Color32 = Color32::from_rgb(0x22, 0xd3, 0xee);
pub const C_ACCENT_FG: Color32 = Color32::from_rgb(0x04, 0x12, 0x1a);
pub const C_CONTROL: Color32 = Color32::from_rgb(0x0a, 0x10, 0x19);
pub const C_CHK_BORDER: Color32 = Color32::from_rgb(0x3a, 0x4a, 0x68);
pub const C_HOVER: Color32 = Color32::from_rgb(0x1d, 0x2c, 0x3f);
pub const C_WARN: Color32 = Color32::from_rgb(0xff, 0x8a, 0x8a);
pub const C_MENU_BG: Color32 = C_TITLE;

// Зоны шкалы
pub const Z_RED: Color32 = Color32::from_rgb(0x5d, 0x1a, 0x26);
pub const Z_YEL: Color32 = Color32::from_rgb(0x5c, 0x52, 0x20);
pub const Z_GRN: Color32 = Color32::from_rgb(0x11, 0x4a, 0x44);
pub const B_RED: Color32 = Color32::from_rgb(0xff, 0x5f, 0x6d);
pub const B_YEL: Color32 = Color32::from_rgb(0xff, 0xd1, 0x66);
pub const B_GRN: Color32 = Color32::from_rgb(0x35, 0xe0, 0xc0);
pub const C_TICK: Color32 = Color32::from_rgb(0x88, 0x96, 0xb3);
pub const C_BAR_BORDER: Color32 = Color32::from_rgb(0x2c, 0x3c, 0x58);
// Полотно «История уровня»: почти чёрный «экран».
pub const C_LVLHIST_BG: Color32 = Color32::from_rgb(0x05, 0x07, 0x0d);

/// Полупрозрачная подсветка строки меню (как --hover в макете).
pub fn row_hover() -> Color32 {
    Color32::from_rgba_unmultiplied(120, 200, 255, 30)
}

/// Глобальные стили приложения под тему «Полночь».
pub fn apply_theme(ctx: &egui::Context) {
    let mut v = Visuals::dark();
    v.dark_mode = true;
    v.override_text_color = Some(C_TEXT);
    v.panel_fill = C_BG;
    v.window_fill = C_TITLE;
    v.window_stroke = Stroke::new(1.0, C_BORDER);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(10);
    v.extreme_bg_color = C_CONTROL;
    v.faint_bg_color = C_CONTROL;
    v.hyperlink_color = C_ACCENT;
    v.selection.bg_fill = C_ACCENT;
    v.selection.stroke = Stroke::new(1.0, C_ACCENT_FG);
    // Субпиксельная раскладка глифов по умолчанию включена и, по описанию
    // epaint, «делает текст более размытым». На экранах со 100% масштабом
    // выключаем её — мелкий текст становится заметно чётче.
    v.text_options.subpixel_binning = false;

    let r = CornerRadius::same(8);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, C_BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, C_TEXT);

    v.widgets.inactive.bg_fill = C_CONTROL;
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, C_BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, C_TEXT);

    v.widgets.hovered.bg_fill = C_HOVER;
    v.widgets.hovered.weak_bg_fill = C_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, C_ACCENT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, C_TEXT);

    v.widgets.active.bg_fill = C_ACCENT;
    v.widgets.active.weak_bg_fill = C_ACCENT;
    v.widgets.active.bg_stroke = Stroke::new(1.0, C_ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0, C_ACCENT_FG);

    v.widgets.open.bg_fill = C_TITLE;
    v.widgets.open.weak_bg_fill = C_TITLE;
    v.widgets.open.bg_stroke = Stroke::new(1.0, C_BORDER);
    v.widgets.open.fg_stroke = Stroke::new(1.0, C_TEXT);

    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.interact_size = egui::vec2(150.0, 26.0);
    });
}

/// Подключает системный шрифт Segoe UI (тот же, что в макетах): он заметно
/// чётче и читабельнее встроенного egui-шрифта Ubuntu Light, у которого на
/// мелких размерах тонкие штрихи сливаются. Если файл недоступен — остаются
/// штатные шрифты egui.
///
/// Дополнительно настраиваем растрирование: включаем полную подгонку штрихов
/// под пиксельную сетку (`symmetric_rendering`/`preserve_linear_metrics` в
/// `false`) и отключаем субпиксельное позиционирование глифов. По умолчанию
/// egui оставляет штрихи полупрозрачными и «мягкими», из-за чего мелкий текст
/// выглядит размытым и буквы словно слипаются.
pub fn install_fonts(ctx: &egui::Context) {
    use egui::epaint::text::{HintingTarget, SmoothHinting};

    let tweak = egui::FontTweak {
        hinting: Some(true),
        hinting_target: HintingTarget::Smooth(SmoothHinting {
            light: false,
            symmetric_rendering: false,
            preserve_linear_metrics: false,
        }),
        subpixel_binning: Some(false),
        ..Default::default()
    };

    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_owned());
    let path = format!("{windir}\\Fonts\\segoeui.ttf");
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };

    let mut fonts = egui::FontDefinitions::default();

    // Тот же твик применяем и ко встроенным запасным шрифтам (CJK, хинди,
    // эмодзи), чтобы список языков был одинаково чётким во всех строках.
    let existing: Vec<String> = fonts.font_data.keys().cloned().collect();
    for key in existing {
        if let Some(font_data) = fonts.font_data.get(&key) {
            let mut crisp = (**font_data).clone();
            crisp.tweak = tweak.clone();
            fonts.font_data.insert(key, Arc::new(crisp));
        }
    }

    let segoe = egui::FontData::from_owned(bytes).tweak(tweak.clone());
    fonts.font_data.insert("segoe".to_owned(), Arc::new(segoe));
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "segoe".to_owned());

    // Segoe UI Semibold — для заголовка и слова «EarSafe» в «О программе»:
    // на мелком размере полужирные штрихи заметно чётче тонких.
    if let Ok(sb_bytes) = std::fs::read(format!("{windir}\\Fonts\\seguisb.ttf")) {
        let sb = egui::FontData::from_owned(sb_bytes).tweak(tweak);
        fonts.font_data.insert("segoe-sb".to_owned(), Arc::new(sb));
        let proportional = fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        let mut semibold = vec!["segoe-sb".to_owned()];
        semibold.extend(proportional);
        fonts
            .families
            .insert(egui::FontFamily::Name(SEMIBOLD.into()), semibold);
    }

    ctx.set_fonts(fonts);
}

/// Имя семейства полужирного шрифта (Segoe UI Semibold), см. [`install_fonts`].
pub const SEMIBOLD: &str = "semibold";

/// Семейство текста для заголовков: полужирный Segoe UI.
pub fn semibold_family() -> egui::FontFamily {
    egui::FontFamily::Name(SEMIBOLD.into())
}
