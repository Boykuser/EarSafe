//! Числовая логика параметров и шкал: редактируемые параметры, разбор/округление
//! введённых значений, «прилипание» к круглым числам и отображение dB → Y.

use crate::consts::{BOTTOM_DB, THR_MIN_DB, TOP_DB};

/// Какой из параметров сейчас редактируется вручную (двойной клик по числу).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Param {
    Threshold,
    Release,
}

/// Разделяет локализованную подпись вида «Порог, dBFS» на название и единицу
/// измерения. Если запятой нет — единица пустая.
pub fn split_unit(label: &str) -> (String, String) {
    match label.rsplit_once(',') {
        Some((name, unit)) => (name.trim().to_string(), unit.trim().to_string()),
        None => (label.trim().to_string(), String::new()),
    }
}

/// Округляет значение к сетке (шаг — единица последнего показываемого разряда)
/// и зажимает его в диапазон. Так «Порог» ложится на 0,1 dB, а «Возврат» — на 1 мс.
pub fn snap_value(v: f64, min: f64, max: f64, decimals: usize) -> f64 {
    let f = 10f64.powi(decimals as i32);
    (v.clamp(min, max) * f).round() / f
}

/// Значение после протягивания на `dx_px` физических пикселей: один пиксель —
/// один мелкий шаг (`step`: 0,1 dB / 1 мс). Мелкий шаг на пиксель даёт плавное
/// движение без «прыжков», а значение всегда ложится на сетку.
pub fn drag_value(v0: f64, dx_px: f64, step: f64, min: f64, max: f64, decimals: usize) -> f64 {
    snap_value(v0 + dx_px * step, min, max, decimals)
}

/// «Прилипание» к круглым числам: значение всегда идёт мелким шагом (0,1 dB),
/// но если оно оказывается близко к сетке `round_step` (например, 0,5 dB →
/// 7,0 / 7,5 / 8,0 …) — в пределах `round_step/5` — оно притягивается к ней.
/// Так и точность 0,1 сохраняется, и круглые числа «залипают». Если
/// `round_step <= 0`, прилипание выключено.
pub fn snap_magnet(v: f64, round_step: f64, min: f64, max: f64) -> f64 {
    if round_step <= 0.0 {
        return v;
    }
    let nearest = (v / round_step).round() * round_step;
    let tol = round_step * 0.2 + 1e-9;
    if (v - nearest).abs() <= tol {
        nearest.clamp(min, max)
    } else {
        v
    }
}

/// Разбор значения, введённого вручную: запятая как десятичный разделитель,
/// обрезка по диапазону и округление до нужного числа знаков. `None`, если
/// строку не удалось прочитать как число.
pub fn parse_edit(buf: &str, min: f64, max: f64, decimals: usize) -> Option<f64> {
    let cleaned = buf.trim().replace(',', ".");
    cleaned.parse::<f64>().ok().map(|v| {
        let f = 10f64.powi(decimals as i32);
        (v.clamp(min, max) * f).round() / f
    })
}

/// Отображение dB → Y внутри шкалы индикатора (−60…0 dBFS).
pub fn db_to_y(db: f64, top: f32, height: f32) -> f32 {
    let c = db.clamp(BOTTOM_DB, TOP_DB);
    top + (((TOP_DB - c) / (TOP_DB - BOTTOM_DB)) as f32) * height
}

/// Отображение dB → Y внутри полотна «История уровня». Здесь — не шкала
/// индикатора (−60…0 dB), а диапазон порога (−40…0 dB): линия порога,
/// опущенная максимально вниз, встаёт на самый низ полотна (−40 dB), а лучи
/// уровня используют ту же шкалу, поэтому подавление считается согласованно.
pub fn hist_db_to_y(db: f64, top: f32, height: f32) -> f32 {
    let c = db.clamp(THR_MIN_DB, TOP_DB);
    top + (((TOP_DB - c) / (TOP_DB - THR_MIN_DB)) as f32) * height
}

#[cfg(test)]
mod tests {
    use super::{drag_value, hist_db_to_y, parse_edit, snap_magnet, snap_value};

    // Линия порога в истории: верх полотна = 0 dB, низ = -40 dB.
    #[test]
    fn history_line_mapping() {
        let (top, h) = (10.0f32, 102.0f32);
        assert!((hist_db_to_y(0.0, top, h) - top).abs() < 1e-6);
        assert!((hist_db_to_y(-40.0, top, h) - (top + h)).abs() < 1e-6);
        // Чем тише, тем ниже.
        assert!(hist_db_to_y(-20.0, top, h) > hist_db_to_y(-10.0, top, h));
    }

    // Плавный мелкий шаг при протягивании: 1 физический пиксель = 0,1 dB / 1 мс.
    #[test]
    fn drag_is_fine_snapped() {
        assert_eq!(drag_value(-7.0, 1.0, 0.1, -40.0, 0.0, 1), -6.9);
        assert_eq!(drag_value(-7.0, 3.0, 0.1, -40.0, 0.0, 1), -6.7);
        assert_eq!(drag_value(-7.0, -2.0, 0.1, -40.0, 0.0, 1), -7.2);
        // Зажимается по диапазону.
        assert_eq!(drag_value(0.0, 5.0, 0.1, -40.0, 0.0, 1), 0.0);
        assert_eq!(drag_value(-40.0, -5.0, 0.1, -40.0, 0.0, 1), -40.0);
        // «Возврат»: 1 мс на физический пиксель.
        assert_eq!(drag_value(50.0, 20.0, 1.0, 0.0, 1000.0, 0), 70.0);
    }

    // Прилипание к круглым числам: мелкий шаг 0,1 dB, но рядом с 0,5 значение
    // притягивается к круглому (7,0 / 7,5 / 8,0 …).
    #[test]
    fn snaps_to_round_numbers() {
        // Близко к круглому (в пределах 0,1) — притягивается.
        assert_eq!(snap_magnet(-6.9, 0.5, -40.0, 0.0), -7.0);
        assert_eq!(snap_magnet(-7.04, 0.5, -40.0, 0.0), -7.0);
        assert_eq!(snap_magnet(-6.6, 0.5, -40.0, 0.0), -6.5);
        assert_eq!(snap_magnet(-6.41, 0.5, -40.0, 0.0), -6.5);
        // Не рядом (дальше 0,1) — остаётся с мелким шагом.
        assert_eq!(snap_magnet(-6.8, 0.5, -40.0, 0.0), -6.8);
        assert_eq!(snap_magnet(-6.2, 0.5, -40.0, 0.0), -6.2);
        // Выключено (round_step <= 0) — значение не меняется.
        assert_eq!(snap_magnet(-7.3, 0.0, -40.0, 0.0), -7.3);
    }

    #[test]
    fn snap_rounds_to_grid() {
        assert_eq!(snap_value(-7.14159, -40.0, 0.0, 1), -7.1);
        assert_eq!(snap_value(49.6, 0.0, 1000.0, 0), 50.0);
    }
    // Диапазон «Возврат»: 0…1000 мс, без десятичных знаков.
    #[test]
    fn release_parses_and_clamps() {
        assert_eq!(parse_edit("1000", 0.0, 1000.0, 0), Some(1000.0));
        assert_eq!(parse_edit("0", 0.0, 1000.0, 0), Some(0.0));
        assert_eq!(parse_edit("250", 0.0, 1000.0, 0), Some(250.0));
        // Вне диапазона — обрезается.
        assert_eq!(parse_edit("1500", 0.0, 1000.0, 0), Some(1000.0));
        assert_eq!(parse_edit("-5", 0.0, 1000.0, 0), Some(0.0));
    }

    // Диапазон «Порог»: -40…0 dBFS, один знак после запятой.
    #[test]
    fn threshold_parses_rounds_and_clamps() {
        assert_eq!(parse_edit("-12.5", -40.0, 0.0, 1), Some(-12.5));
        // Запятая как десятичный разделитель.
        assert_eq!(parse_edit("-12,5", -40.0, 0.0, 1), Some(-12.5));
        // Округление до одного знака.
        assert_eq!(parse_edit("-3.14159", -40.0, 0.0, 1), Some(-3.1));
        // Вне диапазона — обрезается.
        assert_eq!(parse_edit("5", -40.0, 0.0, 1), Some(0.0));
        assert_eq!(parse_edit("-99", -40.0, 0.0, 1), Some(-40.0));
        // Пробелы по краям игнорируются.
        assert_eq!(parse_edit("  -7 ", -40.0, 0.0, 1), Some(-7.0));
    }

    #[test]
    fn garbage_is_rejected() {
        assert_eq!(parse_edit("", -40.0, 0.0, 1), None);
        assert_eq!(parse_edit("abc", -40.0, 0.0, 1), None);
        assert_eq!(parse_edit("--3", -40.0, 0.0, 1), None);
    }
}
