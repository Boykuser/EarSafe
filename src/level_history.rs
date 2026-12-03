//! Виджет «История уровня» (вариант «сплошная заливка»): неоновая лента уровня,
//! линия порога и кэш статичных мешей фона/полос.

use std::cell::RefCell;
use std::sync::{Arc, OnceLock};

use eframe::egui;
use eframe::egui::{Color32, CornerRadius, FontId, Rect, Stroke, StrokeKind};

use crate::consts::HIST_N;
use crate::params::hist_db_to_y;
use crate::theme::C_LVLHIST_BG;

/// Скругление полотна — как `border-radius: 10px` в макете.
const LVLHIST_R: f32 = 10.0;

/// Линейная интерполяция двух непрозрачных цветов.
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// Контур скруглённого прямоугольника (по часовой стрелке). По нему строится
/// фон-меш, поэтому свечение не вылезает за скруглённые углы.
fn rounded_outline(rect: Rect, r: f32, steps: usize) -> Vec<egui::Pos2> {
    let r = r.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let pi = std::f32::consts::PI;
    let corners = [
        (egui::pos2(rect.left() + r, rect.top() + r), pi),
        (egui::pos2(rect.right() - r, rect.top() + r), 1.5 * pi),
        (egui::pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (egui::pos2(rect.left() + r, rect.bottom() - r), 0.5 * pi),
    ];
    let mut pts = Vec::with_capacity(steps * 4 + 4);
    for (c, a0) in corners {
        for s in 0..=steps {
            let a = a0 + std::f32::consts::FRAC_PI_2 * (s as f32 / steps as f32);
            pts.push(egui::pos2(c.x + r * a.cos(), c.y + r * a.sin()));
        }
    }
    pts
}

/// Пределы по вертикали внутри скруглённого прямоугольника для вертикальной
/// линии на координате `x`: у боковых кромок верх и низ обрезаются скруглением
/// (как `overflow:hidden` в макете), поэтому лучи не «касаются» углов.
fn rounded_slice_y(rect: Rect, r: f32, x: f32) -> (f32, f32) {
    let r = r.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let mut top = rect.top();
    let mut bot = rect.bottom();
    let dl = (rect.left() + r) - x;
    if dl > 0.0 {
        let dy = (r * r - dl * dl).max(0.0).sqrt();
        top = top.max(rect.top() + (r - dy));
        bot = bot.min(rect.bottom() - (r - dy));
    }
    let dr = x - (rect.right() - r);
    if dr > 0.0 {
        let dy = (r * r - dr * dr).max(0.0).sqrt();
        top = top.max(rect.top() + (r - dy));
        bot = bot.min(rect.bottom() - (r - dy));
    }
    (top, bot)
}

/// Горизонтальные пределы внутри скруглённого прямоугольника на высоте `y`:
/// у верхней/нижней кромки слева и справа отсекаются скруглением. Нужно, чтобы
/// линия порога не заходила в скруглённые углы.
fn rounded_slice_x(rect: Rect, r: f32, y: f32) -> (f32, f32) {
    let r = r.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let mut lo = rect.left();
    let mut hi = rect.right();
    let dt = y - rect.top();
    if dt < r {
        let k = (r - dt).max(0.0);
        let dx = r - (r * r - k * k).max(0.0).sqrt();
        lo = lo.max(rect.left() + dx);
        hi = hi.min(rect.right() - dx);
    }
    let db = rect.bottom() - y;
    if db < r {
        let k = (r - db).max(0.0);
        let dx = r - (r * r - k * k).max(0.0).sqrt();
        lo = lo.max(rect.left() + dx);
        hi = hi.min(rect.right() - dx);
    }
    (lo, hi)
}

// Кэш статичных мешей виджета «История уровня». Фон-свечение зависит только от
// геометрии полотна, полосы порога — от геометрии и значения порога. Полотно в
// окне фиксированного размера не двигается, поэтому строим их один раз и
// переиспользуем (раньше оба меша собирались заново каждый кадр).
#[derive(Default)]
struct LvlHistCache {
    rect: Option<Rect>,
    bg: Option<Arc<egui::Mesh>>,
    bands_rect: Option<Rect>,
    bands_thr: Option<u64>,
    bands: Option<Vec<Arc<egui::Mesh>>>,
}

thread_local! {
    static LVLHIST_CACHE: RefCell<LvlHistCache> = RefCell::new(LvlHistCache::default());
}

/// Фон-свечение полотна «История уровня» (не зависит от данных уровня).
fn build_lvlhist_bg(rect_in: Rect, r_in: f32) -> egui::Mesh {
    let inner = Color32::from_rgb(0x0b, 0x0e, 0x18);
    let outline = rounded_outline(rect_in, r_in, 6);
    let bc = egui::pos2(rect_in.center().x, rect_in.bottom() - 0.5);
    let maxd = outline
        .iter()
        .map(|v| (*v - bc).length())
        .fold(1.0f32, f32::max);
    let mut bg = egui::Mesh::default();
    bg.vertices.reserve(outline.len() + 1);
    bg.indices.reserve(outline.len() * 3);
    bg.colored_vertex(bc, inner);
    for v in &outline {
        let d = (*v - bc).length();
        bg.colored_vertex(*v, lerp_color(inner, C_LVLHIST_BG, d / maxd));
    }
    let npts = outline.len() as u32;
    for i in 0..npts {
        bg.add_triangle(0, 1 + i, 1 + (i + 1) % npts);
    }
    bg
}

/// Меши полос порога (рассеянный ореол + тонкая светлая линия). Зависят только
/// от геометрии полотна и значения порога — собираются один раз при его смене.
fn build_lvlhist_bands(rect_in: Rect, r_in: f32, threshold: f64) -> Vec<egui::Mesh> {
    let top = rect_in.top();
    let h = rect_in.height().max(1.0);
    let w = rect_in.width().max(1.0);
    let y_thr = hist_db_to_y(threshold, top, h);
    // Кромки обрезаем по скруглению: у верхней/нижней кромки линия не заходит
    // в скруглённые углы (учитываем полуширину самого широкого ореола).
    let (xl1, xr1) = rounded_slice_x(rect_in, r_in, (y_thr - 7.0).max(rect_in.top()));
    let (xl2, xr2) = rounded_slice_x(rect_in, r_in, (y_thr + 7.0).min(rect_in.bottom()));
    let x_lo = xl1.max(xl2);
    let x_hi = xr1.min(xr2).max(x_lo);
    let span = x_hi - x_lo;
    let fade_len = (w * 0.26).max(1.0);
    let steps = 40usize;
    let make = |half: f32, peak: u8, rgb: (u8, u8, u8), fade: f32| -> egui::Mesh {
        let mut m = egui::Mesh::default();
        m.vertices.reserve((steps + 1) * 2);
        m.indices.reserve(steps * 6);
        for k in 0..=steps {
            let u = k as f32 / steps as f32;
            let x = x_lo + span * u;
            let d = (x - x_lo).min(x_hi - x).max(0.0);
            let t = (d / fade).clamp(0.0, 1.0);
            let s = t * t * (3.0 - 2.0 * t); // smoothstep: мягко на обоих концах
            let a = (s * peak as f32).round() as u8;
            let c = Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, a);
            m.colored_vertex(egui::pos2(x, y_thr - half), c);
            m.colored_vertex(egui::pos2(x, y_thr + half), c);
        }
        for i in 0..steps as u32 {
            let (t0, b0) = (i * 2, i * 2 + 1);
            let (t1, b1) = ((i + 1) * 2, (i + 1) * 2 + 1);
            m.add_triangle(t0, b0, t1);
            m.add_triangle(b0, b1, t1);
        }
        m
    };
    // Рассеянный ореол (широкие затухающие полосы) + тонкая светлая линия.
    // Чем шире и тусклее ореол, тем дальше он «тянется», поэтому свечение
    // растворяется постепенно, а не обрывается на одном расстоянии.
    let mut out = Vec::with_capacity(5);
    for (half, peak, k) in [
        (6.5f32, 6u8, 1.25f32),
        (4.5, 10, 1.12),
        (2.8, 16, 1.0),
        (1.6, 26, 0.9),
    ] {
        out.push(make(half, peak, (0x96, 0xcd, 0xff), fade_len * k));
    }
    out.push(make(0.5, 235, (0xbe, 0xe1, 0xff), fade_len * 0.85));
    out
}

/// Таблица цветов неоновой заливки (сиреневый → голубой) по позиции столбца.
/// Зависит только от числа сэмплов `HIST_N`, поэтому считается один раз, а не
/// по одному HSL-преобразованию на столбец каждый кадр.
fn neon_colors() -> &'static [(Color32, Color32)] {
    static TABLE: OnceLock<Vec<(Color32, Color32)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let n = HIST_N;
        let mut v = Vec::with_capacity(n + 2);
        // Индекс 0 — ведущий столбец (t=0), 1..=n — столбцы, n+1 — замыкающий (t=1).
        for pos in 0..(n + 2) {
            let t = if pos == 0 {
                0.0
            } else if pos == n + 1 {
                1.0
            } else {
                (pos - 1) as f32 / (n as f32 - 1.0)
            };
            let hue = 272.0 - 84.0 * t; // сиреневый (прошлое) → голубой (сейчас)
            v.push((hsla(hue, 0.95, 0.62, 235), hsla(hue, 0.95, 0.42, 70)));
        }
        v
    })
}

/// Перевод HSL в RGB — для неонового градиента лучей. Тон `h` в градусах,
/// насыщенность `s` и светлота `l` — доли 0…1.
fn hsl_deg(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r1, g1, b1) = if hp < 1.0 {
        (c, x, 0.0)
    } else if hp < 2.0 {
        (x, c, 0.0)
    } else if hp < 3.0 {
        (0.0, c, x)
    } else if hp < 4.0 {
        (0.0, x, c)
    } else if hp < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let m = l - c / 2.0;
    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Тот же HSL, но с прозрачностью (для ореола/свечения лучей).
fn hsla(h: f32, s: f32, l: f32, a: u8) -> Color32 {
    let (r, g, b) = hsl_deg(h, s, l);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// Виджет «История уровня» — вариант «сплошная заливка» из мокапа
/// `design/level-history-refresh-options.html`. Область под кривой уровня
/// залита градиентом (сиреневый слева = прошлое → голубой справа = настоящее)
/// и обновляется каждый кадр, поэтому волна течёт справа налево плавно, без
/// «палочек» и ступенек. Горизонтальную линию порога тянут мышью прямо здесь,
/// а красным светится ТОЛЬКО участок выше порога (тело заливки свой цвет не
/// меняет). Скругление полотна — как `border-radius: 10px` в макете.
pub fn draw_level_history(
    p: &egui::Painter,
    rect: Rect,
    hist: &[f64],
    threshold: f64,
    show_chip: bool,
    scroll_frac: f32,
) {
    let r = LVLHIST_R;
    // Содержимое (заливка, свечение, кривая, линия порога) рисуем строго ВНУТРИ
    // обводки: внутреннюю область отступаем на ширину рамки. Иначе сглаженная
    // кромка заливки вылезает за рамку тёмным кантом (заметно сверху и слева,
    // в углах). Рамка рисуется последней и точно закрывает этот отступ.
    // Обводка — 2 px, целиком внутрь (по просьбе: на 1 px толще, сглаженная).
    let stroke = 2.0f32;
    let rect_in = rect.shrink(stroke);
    let r_in = (r - stroke).max(0.0);
    // Заливку уровня строим по чуть БОЛЬШЕЙ области — на `over` pt заходя в
    // полосу самой рамки. Кромка заливки уходит ПОД непрозрачную рамку, поэтому
    // между заливкой и обводкой нигде не остаётся щели (её давало то, что
    // сглаженный край меша попадал на пол-пикселя внутрь `rect_in`). Наружу это
    // не выходит: внешняя кромка рамки по-прежнему = `rect`.
    let over = 1.0f32;
    let area_rect = rect.shrink((stroke - over).max(0.0));
    let area_r = (r - (stroke - over)).max(0.0);
    let rad = CornerRadius::same(r as u8);
    // Точная заливка по скруглённому прямоугольнику: кромка полотна совпадает
    // с обрамлением, поэтому рамка не выглядит «внутренней».
    p.rect_filled(rect_in, CornerRadius::same(r_in as u8), C_LVLHIST_BG);
    // Мягкое свечение снизу (радиальный градиент мокапа) — поверх заливки и не
    // доходя до углов, поэтому не выходит за скругление. Меш зависит только от
    // геометрии полотна (она неизменна), поэтому берём его из кэша.
    let bg = LVLHIST_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if cache.rect != Some(rect_in) || cache.bg.is_none() {
            cache.rect = Some(rect_in);
            cache.bg = Some(Arc::new(build_lvlhist_bg(rect_in, r_in)));
        }
        cache.bg.clone()
    });
    if let Some(bg) = bg {
        p.add(egui::Shape::Mesh(bg));
    }

    let n = hist.len();
    if n < 2 {
        return;
    }

    // Кривая уровня: свежие сэмплы справа, прошлые уезжают влево. Область под
    // кривой заливаем сплошным градиентом (сиреневый слева → голубой справа),
    // который мягко тает книзу. Обновляем каждый кадр, поэтому «текущая»
    // громкость течёт непрерывно — ни палочек, ни ступенек.
    let top = rect_in.top();
    let h = rect_in.height().max(1.0);
    let left = rect_in.left();
    let w = rect_in.width().max(1.0);
    let y_thr = hist_db_to_y(threshold, top, h);
    let dx = w / (n as f32 - 1.0);
    let scroll = scroll_frac.clamp(0.0, 1.0) * dx;

    // Заливка области под кривой (вариант «сплошная заливка» из мокапа): лента
    // из двух вершин на столбец — кривая сверху, низ полотна снизу. Всё тело
    // залито градиентом «сиреневый (прошлое) → голубой (сейчас)» и мягко тает
    // книзу. Рисуем ленту дважды с обрезкой по порогу: ниже порога — неон,
    // выше — красный. Поэтому красным светится РОВНО участок выше линии порога,
    // а тело ленты свой цвет не меняет — как в мокапе.
    // Цвета неоновой заливки (сиреневый → голубой) берём из предпосчитанной
    // таблицы — раньше на каждый столбец считалось два HSL-преобразования.
    let neon = neon_colors();
    let red_col = (
        Color32::from_rgba_unmultiplied(0xff, 0x4d, 0x5f, 235),
        Color32::from_rgba_unmultiplied(0xff, 0x4d, 0x5f, 140),
    );
    let build_area = |red: bool| -> egui::Mesh {
        let mut m = egui::Mesh::default();
        m.vertices.reserve((n + 2) * 2);
        m.indices.reserve((n + 1) * 6);
        let pick = |pos: usize| -> (Color32, Color32) { if red { red_col } else { neon[pos] } };
        let col = |m: &mut egui::Mesh, x: f32, pos: usize, db: f64| {
            let (ctop, cbot) = pick(pos);
            let (yt_lim, yb_lim) = rounded_slice_y(area_rect, area_r, x);
            let y_curve = hist_db_to_y(db, top, h).clamp(yt_lim, yb_lim);
            m.colored_vertex(egui::pos2(x, y_curve), ctop);
            m.colored_vertex(egui::pos2(x, yb_lim), cbot);
        };
        // Ведущий столбец — на левой внешней кромке (шов закрывается рамкой).
        col(&mut m, area_rect.left(), 0, hist[0]);
        for (i, &db) in hist.iter().enumerate() {
            let x = left + i as f32 * dx - scroll;
            col(&mut m, x, i + 1, db);
        }
        // Замыкающий столбец — на правой внешней кромке. Без него анимация
        // прокрутки оставляла у правого края и в правом нижнем углу тёмный шов.
        col(&mut m, area_rect.right(), n + 1, hist[n - 1]);
        let cols = m.vertices.len() as u32 / 2;
        for i in 0..(cols - 1) {
            let a = i * 2;
            let b = a + 2;
            m.add_triangle(a, a + 1, b);
            m.add_triangle(a + 1, b, b + 1);
        }
        m
    };
    // Неон — только ниже линии порога; красный — только выше. Две половины
    // смыкаются ровно на пороге, поэтому граница читается чётко. Клип — по
    // внешнему `rect` (не `rect_in`): заливка доходит до обводки и укрывается ею.
    let below = Rect::from_min_max(egui::pos2(rect.left(), y_thr), rect.max).intersect(rect);
    p.with_clip_rect(below)
        .add(egui::Shape::mesh(build_area(false)));
    let above = Rect::from_min_max(rect.min, egui::pos2(rect.right(), y_thr)).intersect(rect);
    p.with_clip_rect(above)
        .add(egui::Shape::mesh(build_area(true)));

    // Линия порога: без резких кромок — мягко растворяется к обоим концам.
    // Меши полос (рассеянный ореол + тонкая светлая линия) зависят только от
    // геометрии полотна и значения порога, поэтому берём их из кэша и заново
    // собираем лишь при смене порога.
    let ph = p.with_clip_rect(rect_in);
    LVLHIST_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        let thr_bits = threshold.to_bits();
        if cache.bands_rect != Some(rect_in)
            || cache.bands_thr != Some(thr_bits)
            || cache.bands.is_none()
        {
            cache.bands_rect = Some(rect_in);
            cache.bands_thr = Some(thr_bits);
            cache.bands = Some(
                build_lvlhist_bands(rect_in, r_in, threshold)
                    .into_iter()
                    .map(Arc::new)
                    .collect(),
            );
        }
        if let Some(bands) = cache.bands.as_ref() {
            for m in bands {
                ph.add(egui::Shape::Mesh(m.clone()));
            }
        }
    });

    // Значение порога (без слова «Порог») — только пока тянем саму линию.
    if show_chip {
        let galley = p.layout_no_wrap(
            format!("{:.1} dB", threshold),
            FontId::proportional(9.0),
            Color32::from_rgb(0xdb, 0xe6, 0xf2),
        );
        let size = galley.size();
        let cw = size.x + 12.0;
        let ch = size.y + 3.0;
        // Как в макете: чуть ниже линии, а если не влезает — над ней.
        let mut cy = y_thr + 5.0;
        if cy + ch > rect_in.bottom() - 2.0 {
            cy = (y_thr - ch - 5.0).max(rect_in.top() + 2.0);
        }
        let cpos = egui::pos2(rect_in.right() - 26.0 - cw, cy);
        let chip = Rect::from_min_size(cpos, egui::vec2(cw, ch));
        p.rect_filled(
            chip,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(5, 7, 12, 190),
        );
        p.rect_stroke(
            chip,
            CornerRadius::same(6),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 26)),
            StrokeKind::Inside,
        );
        p.galley(
            cpos + egui::vec2(6.0, 1.5),
            galley,
            Color32::from_rgb(0xdb, 0xe6, 0xf2),
        );
    }

    // Обрамление — поверх содержимого, целиком ВНУТРЬ (внешняя кромка совпадает
    // с `rect` и не смещается). Непрозрачный цвет, поэтому заливка, заходящая под
    // рамку, сквозь неё не просвечивает — кромка чистая, а внутренний шов укрыт.
    p.rect_stroke(
        rect,
        rad,
        Stroke::new(stroke, Color32::from_rgb(0x27, 0x36, 0x54)),
        StrokeKind::Inside,
    );
}
