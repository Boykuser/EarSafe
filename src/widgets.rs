//! Переиспользуемые виджеты и их отрисовка: слайдер параметра, кнопка питания,
//! кнопки заголовка (свернуть/закрыть/шестерёнка) и векторные значки.

use std::cell::RefCell;
use std::sync::Arc;

use eframe::egui;
use eframe::egui::{Align2, Color32, CornerRadius, FontId, Rect, Stroke, StrokeKind};

use crate::params::{Param, drag_value, parse_edit, snap_magnet, snap_value};
use crate::theme::{
    C_ACCENT, C_ACCENT_FG, C_CHK_BORDER, C_CONTROL, C_DIM, C_HOVER, C_TEXT, C_TITLE,
};

/// Параметр «линия + число в шапке» (вариант A): подпись слева, значение
/// крупно справа (с единицей измерения), под ними — тонкая дорожка с ровной
/// заливкой акцентом и круглым ползунком. Значение меняется перетаскиванием и
/// кликом по дорожке, колесом мыши, а по двойному клику по числу — вводом с
/// клавиатуры.
#[allow(clippy::too_many_arguments)]
pub fn param_slider(
    ui: &mut egui::Ui,
    value: &mut f64,
    min: f64,
    max: f64,
    decimals: usize,
    scroll_step: f64,
    round_step: f64,
    label: &str,
    unit: &str,
    which: Param,
    edit: &mut Option<Param>,
    edit_buf: &mut String,
    edit_select: &mut bool,
) {
    let width = ui.available_width();
    let track_h = 6.0;
    let head_h = 17.0;
    let editing = *edit == Some(which);
    let edit_id = ui.make_persistent_id(("param_edit", which as u8));

    // Шапка фиксированной высоты: подпись слева, значение с единицей справа.
    // Жёсткая высота держит плотность строк такой же, как в макете, поэтому
    // дорожка слайдера встаёт на то же место по вертикали.
    let shown = format!("{:.*}", decimals, *value);
    let (head, _) = ui.allocate_exact_size(egui::vec2(width, head_h), egui::Sense::hover());
    let p = ui.painter().clone();
    p.text(
        egui::pos2(head.left(), head.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        C_DIM,
    );

    if editing {
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(head)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut *edit_buf)
                        .id(edit_id)
                        .desired_width(56.0)
                        .font(FontId::proportional(13.5))
                        .align(egui::Align2::RIGHT_CENTER)
                        .clip_text(true),
                );
                // При открытии выделяем значение целиком, чтобы ввод замещал его.
                if *edit_select && resp.has_focus() {
                    if let Some(mut st) =
                        egui::widgets::text_edit::TextEditState::load(ui.ctx(), edit_id)
                    {
                        st.cursor
                            .set_char_range(Some(egui::text::CCursorRange::select_all_str(
                                edit_buf,
                            )));
                        st.store(ui.ctx(), edit_id);
                    }
                    *edit_select = false;
                }
                // Enter или потеря фокуса — фиксируем значение.
                if resp.lost_focus() {
                    if let Some(v) = parse_edit(edit_buf, min, max, decimals) {
                        *value = v;
                    }
                    *edit = None;
                }
            },
        );
    } else {
        // Значение — у правого края шапки, единица измерения — ещё правее.
        // Число рисуем сами и навешиваем кликабельную область: двойной клик
        // открывает ручной ввод, при наведении число подсвечивается.
        let unit_galley = p.layout_no_wrap(
            unit.to_string(),
            FontId::proportional(11.5),
            Color32::PLACEHOLDER,
        );
        let unit_w = if unit.is_empty() {
            0.0
        } else {
            unit_galley.size().x + 4.0
        };
        let val_galley = p.layout_no_wrap(
            shown.clone(),
            FontId::proportional(13.5),
            Color32::PLACEHOLDER,
        );
        let vw = val_galley.size().x;
        let vrect = Rect::from_min_size(
            egui::pos2(
                head.right() - unit_w - vw,
                head.center().y - val_galley.size().y / 2.0,
            ),
            val_galley.size(),
        );
        let resp = ui.interact(vrect, edit_id.with("num"), egui::Sense::click());
        let color = if resp.hovered() { C_ACCENT } else { C_TEXT };
        p.galley(vrect.min, val_galley, color);
        if !unit.is_empty() {
            p.galley(
                egui::pos2(
                    head.right() - unit_galley.size().x,
                    head.center().y - unit_galley.size().y / 2.0,
                ),
                unit_galley,
                C_DIM,
            );
        }
        if resp.double_clicked() {
            *edit = Some(which);
            *edit_buf = format!("{:.*}", decimals, *value);
            *edit_select = true;
            ui.memory_mut(|m| m.request_focus(edit_id));
        }
    }
    ui.add_space(7.0);

    let (track, resp) =
        ui.allocate_exact_size(egui::vec2(width, track_h), egui::Sense::click_and_drag());

    // --- взаимодействие ---
    let mut changed = false;
    if resp.hovered() {
        // Один щелчок колеса = один шаг scroll_step (учёт события в «строках»).
        let lines = ui.input(|i| {
            i.events.iter().fold(0.0f32, |acc, e| {
                if let egui::Event::MouseWheel { unit, delta, .. } = e {
                    acc + match unit {
                        egui::MouseWheelUnit::Line => delta.y,
                        egui::MouseWheelUnit::Point => delta.y / 40.0,
                        egui::MouseWheelUnit::Page => delta.y * 10.0,
                    }
                } else {
                    acc
                }
            })
        });
        if lines != 0.0 {
            *value = (*value + lines as f64 * scroll_step).clamp(min, max);
            changed = true;
        }
    }

    // Перетаскивание: значение меняется ТОЛЬКО при протягивании, отсчитываясь
    // от точки нажатия, — поэтому клик по дорожке ничего не сдвигает (нет
    // «прыжков»). Один физический пиксель = один мелкий шаг (0,1 dB / 1 мс),
    // движение плавное; затем результат «прилипает» к круглым числам
    // (для «Порога» — 0,5 dB: 7,0 / 7,5 / 8,0 …).
    let ppp = ui.ctx().pixels_per_point() as f64;
    let drag_id = egui::Id::unique(("param_drag", which as u8));
    let mut drag: Option<(f32, f64)> = ui.ctx().data(|d| d.get_temp(drag_id));
    let down = ui.input(|i| i.pointer.primary_down());
    if down {
        if drag.is_none()
            && resp.is_pointer_button_down_on()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            drag = Some((origin.x, *value));
        }
        if let Some((ax, v0)) = drag
            && let Some(cur) = ui.input(|i| i.pointer.latest_pos())
        {
            *value = drag_value(
                v0,
                (cur.x - ax) as f64 * ppp,
                scroll_step,
                min,
                max,
                decimals,
            );
            *value = snap_magnet(*value, round_step, min, max);
            changed = true;
        }
    } else {
        ui.ctx().data_mut(|d| d.remove_temp::<(f32, f64)>(drag_id));
        drag = None;
    }
    if let Some(st) = drag {
        ui.ctx().data_mut(|d| d.insert_temp(drag_id, st));
    }

    if changed {
        *value = snap_value(*value, min, max, decimals);
    }

    // --- отрисовка ---
    let p = ui.painter();
    let radius = CornerRadius::same((track_h as u8) / 2);
    p.rect_filled(track, radius, C_CONTROL);
    p.rect_stroke(
        track,
        radius,
        Stroke::new(1.0, C_CHK_BORDER.gamma_multiply(0.55)),
        StrokeKind::Inside,
    );

    // Заливка — ровная, от левого края до ползунка.
    let frac = (((*value - min) / (max - min)) as f32).clamp(0.0, 1.0);
    let knob_x = track.left() + track.width() * frac;
    let yc = track.center().y;
    if knob_x - track.left() > 0.5 {
        p.rect_filled(
            Rect::from_min_size(track.min, egui::vec2(knob_x - track.left(), track_h)),
            radius,
            C_ACCENT,
        );
    }

    // Ползунок: светлая шайба с мягким акцентным ободком и лёгким свечением.
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let kc = egui::pos2(knob_x, yc);
    // Едва заметное свечение ~2–3 px наружу (несколько затухающих колец).
    let glow = if hot { 0.20 } else { 0.12 };
    for (rad, k) in [(10.0f32, 0.35f32), (9.0, 0.6), (8.0, 0.85)] {
        p.circle_filled(kc, rad, C_ACCENT.gamma_multiply(glow * k));
    }
    let halo = if hot { 0.34 } else { 0.18 };
    p.circle_filled(kc, 7.5, C_ACCENT.gamma_multiply(halo));
    p.circle_filled(kc, 5.0, Color32::from_rgb(0xea, 0xfc, 0xff));
}

// Кэш меша свечения кнопки питания. Меш зависит только от центра, радиуса и
// цвета, а они постоянны (окно фиксированного размера), поэтому строим его один
// раз и переиспользуем. Раньше меш (~5 тысяч вершин с тригонометрией) собирался
// заново каждый кадр, пока лимитер включён.
/// Запись кэша свечения кнопки питания: (центр, радиус, цвет, меш).
type PowerGlowEntry = (egui::Pos2, f32, Color32, Arc<egui::Mesh>);

thread_local! {
    static POWER_GLOW_CACHE: RefCell<Option<PowerGlowEntry>> = const { RefCell::new(None) };
}

/// Включённая кнопка питания рисуется одним мешем: непрозрачное ядро, мягко
/// «оперённая» кромка (переходящая в свечение) и гауссов ореол наружу.
/// Профиль яркости непрерывный и без ступенек, поэтому граница кнопки не читается —
/// она сливается со свечением в одно целое.
fn paint_power_on(p: &egui::Painter, center: egui::Pos2, r: f32, color: Color32) {
    // Для неизменных (центр, радиус, цвет) меш берём из кэша; иначе собираем и
    // запоминаем. На кадр остаётся лишь дешёвое клонирование `Arc`.
    let mesh = POWER_GLOW_CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some((c_center, c_r, c_color, mesh)) = slot.as_ref()
            && *c_center == center
            && *c_r == r
            && *c_color == color
        {
            return mesh.clone();
        }
        let mesh: Arc<egui::Mesh> = Arc::new(build_power_glow_mesh(center, r, color));
        *slot = Some((center, r, color, mesh.clone()));
        mesh
    });
    p.add(egui::Shape::Mesh(mesh));
}

/// Собирает меш свечения кнопки питания (см. [`paint_power_on`]).
fn build_power_glow_mesh(center: egui::Pos2, r: f32, color: Color32) -> egui::Mesh {
    let core = 255.0f32; // непрозрачность ядра (сама кнопка)
    let glow = 40.5f32; // пик свечения у кромки (было 54 → ещё на 25% тусклее)
    let feather = 2.0f32; // ширина оперения кромки кнопки (совсем немного)
    let outer = r + 13.0; // докуда достаёт ореол (диаметр свечения ещё на 2 px меньше)
    let n = 72usize; // сегментов по окружности
    let rings = 72usize; // колец по радиусу (плотно, чтобы оперение было плавным)
    let gauss_end = (-3.8f32).exp();
    let gauss_norm = 1.0 - gauss_end;

    let col = |a: f32| {
        Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            a.round().clamp(0.0, 255.0) as u8,
        )
    };

    // Непрерывный профиль непрозрачности от радиуса.
    let alpha = |radius: f32| -> f32 {
        if radius <= r - feather {
            core
        } else if radius <= r {
            // Кромка кнопки: smootherstep от ядра к пику свечения.
            let u = ((radius - (r - feather)) / feather).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);
            core + (glow - core) * s
        } else {
            // Ореол: нормированная гауссиана, точно обнуляется на `outer`.
            let u = ((radius - r) / (outer - r)).clamp(0.0, 1.0);
            glow * ((-3.8 * u * u).exp() - gauss_end) / gauss_norm
        }
    };

    // Меш строится один раз — заранее резервируем память, чтобы не перевыделять
    // её при заполнении.
    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve(1 + n * rings);
    mesh.indices.reserve(n * 3 + (rings - 1) * n * 6);
    mesh.colored_vertex(center, col(alpha(0.0)));
    for j in 1..=rings {
        let radius = outer * j as f32 / rings as f32;
        let ac = col(alpha(radius));
        for i in 0..n {
            let ang = std::f32::consts::TAU * i as f32 / n as f32;
            mesh.colored_vertex(center + egui::vec2(ang.cos(), ang.sin()) * radius, ac);
        }
    }

    let ring = |j: usize, i: usize| (1 + (j - 1) * n + (i % n)) as u32;
    for i in 0..n {
        mesh.add_triangle(0, ring(1, i), ring(1, i + 1));
    }
    for j in 2..=rings {
        for i in 0..n {
            let a = ring(j - 1, i);
            let b = ring(j - 1, i + 1);
            let c = ring(j, i);
            let d = ring(j, i + 1);
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
    mesh
}

/// Круглая кнопка-питание (вкл/выкл лимитера), без подписи — как в макете B.
pub fn power_button(ui: &mut egui::Ui, on: &mut bool) {
    let d = 30.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(d, d), egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let c = rect.center();
    let r = d / 2.0;

    // Во включённом состоянии кнопка рисуется единым телом с мягкой кромкой,
    // которая переходит в свечение — отдельной жёсткой границы нет.
    let fg = if *on {
        paint_power_on(ui.painter(), c, r, C_ACCENT);
        C_ACCENT_FG
    } else {
        let (fill, border, f) = if resp.hovered() {
            (C_HOVER, C_ACCENT, C_TEXT)
        } else {
            (C_CONTROL, C_CHK_BORDER, C_DIM)
        };
        ui.painter()
            .circle(c, r - 0.75, fill, Stroke::new(1.5, border));
        f
    };
    paint_power_glyph(ui.painter(), c, fg);
}

/// Глиф питания: разомкнутое сверху кольцо + вертикальная черта.
fn paint_power_glyph(p: &egui::Painter, c: egui::Pos2, col: Color32) {
    let r = 6.0;
    let stroke = Stroke::new(2.0, col);
    let gap = 0.7f32;
    let start = -std::f32::consts::FRAC_PI_2 + gap;
    let end = -std::f32::consts::FRAC_PI_2 - gap + std::f32::consts::TAU;
    p.add(egui::Shape::line(arc(c, r, start, end, 24), stroke));
    p.line_segment(
        [egui::pos2(c.x, c.y - r - 2.0), egui::pos2(c.x, c.y - 0.5)],
        stroke,
    );
}

/// Простой векторный значок динамика (запасной, если иконка не загрузилась).
pub fn paint_speaker(p: &egui::Painter, rect: Rect, color: Color32) {
    let o = rect.min;
    let pt = |x: f32, y: f32| egui::pos2(o.x + x, o.y + y);

    let body = vec![
        pt(2.0, 6.0),
        pt(6.0, 6.0),
        pt(10.5, 1.5),
        pt(10.5, 14.5),
        pt(6.0, 10.0),
        pt(2.0, 10.0),
    ];
    p.add(egui::Shape::convex_polygon(body, color, Stroke::NONE));

    let center = pt(10.5, 8.0);
    p.add(egui::Shape::line(
        arc(center, 4.0, -0.86, 0.86, 10),
        Stroke::new(1.3, color),
    ));
    p.add(egui::Shape::line(
        arc(center, 6.4, -0.86, 0.86, 12),
        Stroke::new(1.3, color),
    ));
}

fn arc(c: egui::Pos2, r: f32, a0: f32, a1: f32, n: usize) -> Vec<egui::Pos2> {
    (0..=n)
        .map(|i| {
            let tt = a0 + (a1 - a0) * i as f32 / n as f32;
            egui::pos2(c.x + r * tt.cos(), c.y + r * tt.sin())
        })
        .collect()
}

/// Кнопка-иконка в заголовке (свернуть / закрыть).
pub fn tbtn(ui: &mut egui::Ui, rect: Rect, label: &str) -> bool {
    let resp = ui.interact(
        rect,
        egui::Id::unique(("tbtn", label)),
        egui::Sense::click(),
    );
    paint_tbtn(ui, rect, resp.hovered(), label);
    resp.clicked()
}

fn paint_tbtn(ui: &egui::Ui, rect: Rect, hovered: bool, label: &str) {
    if hovered {
        ui.painter()
            .rect_filled(rect.shrink(3.0), CornerRadius::same(5), C_HOVER);
    }
    let fg = if hovered { C_TEXT } else { C_DIM };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.5),
        fg,
    );
}

/// Кнопка закрытия в заголовке. Крестик рисуем вектором ровно по центру кнопки:
/// текстовый глиф «✕» имел вертикальный перекос и садился выше центра (в отличие
/// от шестерёнки и «—»), из-за чего казался смещённым. Векторные штрихи дают
/// точное центрирование, независимое от метрик шрифта.
pub fn tbtn_close(ui: &mut egui::Ui, rect: Rect) -> bool {
    let resp = ui.interact(rect, egui::Id::unique("tbtn_close"), egui::Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect.shrink(3.0), CornerRadius::same(5), C_HOVER);
    }
    let fg = if hovered { C_TEXT } else { C_DIM };
    let c = rect.center();
    let s = 4.5;
    let stroke = Stroke::new(1.6, fg);
    ui.painter()
        .line_segment([c + egui::vec2(-s, -s), c + egui::vec2(s, s)], stroke);
    ui.painter()
        .line_segment([c + egui::vec2(-s, s), c + egui::vec2(s, -s)], stroke);
    resp.clicked()
}

/// Кнопка-шестерёнка (векторная, как в макете «Полночь»).
pub fn paint_gear_button(ui: &egui::Ui, rect: Rect, hovered: bool) {
    if hovered {
        ui.painter()
            .rect_filled(rect.shrink(3.0), CornerRadius::same(5), C_HOVER);
    }
    let fg = if hovered { C_TEXT } else { C_DIM };
    let hole = if hovered { C_HOVER } else { C_TITLE };
    let gear_rect = Rect::from_center_size(rect.center(), egui::vec2(16.0, 16.0));
    paint_gear(ui.painter(), gear_rect, fg, hole);
}

/// Векторная шестерёнка: тело с зубцами и отверстием по центру.
fn paint_gear(p: &egui::Painter, rect: Rect, color: Color32, hole: Color32) {
    let c = rect.center();
    let r = rect.width() * 0.30;
    let out = rect.width() * 0.47;
    let half = rect.width() * 0.115;
    let n = 8;
    for k in 0..n {
        let a = std::f32::consts::TAU * k as f32 / n as f32;
        let (s, co) = a.sin_cos();
        let dir = egui::vec2(co, s);
        let perp = egui::vec2(-s, co);
        let base = c + dir * (r * 0.6);
        let tip = c + dir * out;
        let pts = vec![
            base + perp * half,
            base - perp * half,
            tip - perp * (half * 0.7),
            tip + perp * (half * 0.7),
        ];
        p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    }
    p.circle_filled(c, r, color);
    p.circle_filled(c, r * 0.44, hole);
}
