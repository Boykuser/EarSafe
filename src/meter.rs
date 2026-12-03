//! Индикатор уровня (VU-шкала): две вертикальные полосы (L/R) с зонами, метками
//! dB и маркерами пиков.

use eframe::egui;
use eframe::egui::{Align2, Color32, FontId, Rect, Stroke, StrokeKind};

use crate::consts::BOTTOM_DB;
use crate::params::db_to_y;
use crate::theme::{B_GRN, B_RED, B_YEL, C_BAR_BORDER, C_DIM, C_TICK, Z_GRN, Z_RED, Z_YEL};

fn peak_color(db: f64) -> Color32 {
    if db >= -6.0 {
        B_RED
    } else if db >= -18.0 {
        B_YEL
    } else {
        B_GRN
    }
}

/// Геометрия полос шкалы: (x левой полосы, x правой полосы, ширина полосы).
fn meter_bars(rect: Rect) -> (f32, f32, f32) {
    let bar_w = 7.0;
    let gap = 4.0;
    let bar_xr = rect.right() - 6.0 - bar_w;
    let bar_xl = bar_xr - gap - bar_w;
    (bar_xl, bar_xr, bar_w)
}

/// Горизонтальный центр полос шкалы (сама шкала) — по нему центрируются подписи.
pub fn meter_bars_center(rect: Rect) -> f32 {
    let (bar_xl, bar_xr, bar_w) = meter_bars(rect);
    (bar_xl + bar_xr + bar_w) / 2.0
}

pub fn draw_meter(p: &egui::Painter, rect: Rect, dl: f64, dr: f64, peak_l: f64, peak_r: f64) {
    let pad_top = 12.0;
    let pad_bottom = 12.0;
    let h = rect.height() - pad_top - pad_bottom;
    if h <= 0.0 {
        return;
    }
    let top = rect.top() + pad_top;

    let (bar_xl, bar_xr, bar_w) = meter_bars(rect);

    let red_bot = db_to_y(-6.0, top, h);
    let yel_bot = db_to_y(-18.0, top, h);
    let green_bot = top + h;

    for db in [0, -6, -12, -18, -24, -36, -48, -60] {
        let y = db_to_y(db as f64, top, h);
        p.line_segment(
            [egui::pos2(bar_xl - 4.0, y), egui::pos2(bar_xl, y)],
            Stroke::new(1.0, C_TICK),
        );
        p.text(
            egui::pos2(bar_xl - 6.0, y),
            Align2::RIGHT_CENTER,
            db.to_string(),
            FontId::proportional(10.5),
            C_DIM,
        );
    }

    draw_channel(
        p, bar_xl, bar_w, top, h, red_bot, yel_bot, green_bot, dl, peak_l,
    );
    draw_channel(
        p, bar_xr, bar_w, top, h, red_bot, yel_bot, green_bot, dr, peak_r,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_channel(
    p: &egui::Painter,
    bar_x: f32,
    bar_w: f32,
    top: f32,
    h: f32,
    red_bot: f32,
    yel_bot: f32,
    green_bot: f32,
    db: f64,
    peak: f64,
) {
    let rect =
        |y0: f32, y1: f32| Rect::from_min_max(egui::pos2(bar_x, y0), egui::pos2(bar_x + bar_w, y1));

    p.rect_filled(rect(top, red_bot), 0.0, Z_RED);
    p.rect_filled(rect(red_bot, yel_bot), 0.0, Z_YEL);
    p.rect_filled(rect(yel_bot, green_bot), 0.0, Z_GRN);

    let y_mark = db_to_y(db, top, h);
    if y_mark < green_bot {
        fill_clipped(p, bar_x, bar_w, top, red_bot, yel_bot, green_bot, y_mark);
    }

    if peak > BOTTOM_DB + 0.5 {
        let py = db_to_y(peak, top, h);
        let ph = 4.0;
        let mut y0 = py - ph / 2.0;
        if y0 < top {
            y0 = top;
        }
        if y0 + ph > green_bot {
            y0 = green_bot - ph;
        }
        p.rect_filled(rect(y0, y0 + ph), 0.0, peak_color(peak));
    }

    p.rect_stroke(
        Rect::from_min_max(egui::pos2(bar_x, top), egui::pos2(bar_x + bar_w, green_bot)),
        0.0,
        Stroke::new(1.0, C_BAR_BORDER),
        StrokeKind::Inside,
    );
}

#[allow(clippy::too_many_arguments)]
fn fill_clipped(
    p: &egui::Painter,
    bar_x: f32,
    bar_w: f32,
    top: f32,
    red_bot: f32,
    yel_bot: f32,
    green_bot: f32,
    y_mark: f32,
) {
    let seg = |y0: f32, y1: f32, color: Color32| {
        let y0 = y0.max(y_mark);
        if y1 > y0 {
            p.rect_filled(
                Rect::from_min_max(egui::pos2(bar_x, y0), egui::pos2(bar_x + bar_w, y1)),
                0.0,
                color,
            );
        }
    };
    seg(top, red_bot, B_RED);
    seg(red_bot, yel_bot, B_YEL);
    seg(yel_bot, green_bot, B_GRN);
}
