//! Состояние приложения и его интеграция с `eframe`: обработка событий трея,
//! передача настроек в аудио-поток, ведение истории уровня и отрисовка окна.

use std::sync::{Arc, Mutex};

use eframe::egui;
use eframe::egui::{Align2, Color32, CornerRadius, FontId, Margin, Rect, Stroke};

use crate::audio;
use crate::consts::*;
use crate::i18n::Lang;
use crate::icon;
use crate::level_history::draw_level_history;
use crate::menu::{
    about_viewport_ui, about_vp, paint_menu_row, popup_builder, sub_viewport_ui, sub_vp,
};
use crate::meter::{draw_meter, meter_bars_center};
use crate::params::{Param, drag_value, hist_db_to_y, snap_magnet, split_unit};
use crate::platform::{set_class_background_brush, titlebar_drag};
use crate::theme::{
    C_ACCENT, C_BG, C_BORDER, C_DIM, C_MENU_BG, C_TEXT, C_TITLE, C_WARN, apply_theme,
    install_fonts, semibold_family,
};
use crate::tray::{self, TrayAction};
use crate::widgets::{
    paint_gear_button, paint_speaker, param_slider, power_button, tbtn, tbtn_close,
};

pub struct App {
    shared: Arc<Mutex<audio::Shared>>,
    tray: Option<tray::Tray>,
    tray_lang: Lang,
    tray_enabled: bool,

    lang: Lang,
    enabled: bool,
    threshold: f64,
    release: f64,
    show_about: bool,
    menu_open: bool,
    lang_submenu: bool,
    about_pos: Option<egui::Pos2>,
    exiting: bool,

    // Всплывающие окна показываем только со второго кадра их жизни: первый кадр
    // окно рисуется скрытым, чтобы Windows не успела показать белый прямоугольник
    // (нулевая кисть фона у winit) до первой отрисовки.
    sub_armed: bool,
    about_armed: bool,
    // Показывается ли соответствующее всплывающее окно прямо сейчас (нужно,
    // чтобы лишний раз не перерисовывать отдельный viewport, когда он скрыт, и
    // один раз отправить команду скрытия при закрытии).
    sub_open: bool,
    about_open: bool,

    // Кисть фона класса окна выставлена (один раз за запуск).
    class_brush_set: bool,

    // Ручной ввод значения (двойной клик по числу): какой параметр и буфер.
    edit_param: Option<Param>,
    edit_buf: String,
    // При открытии поля ввода выделить значение целиком.
    edit_select: bool,

    disp_l: f64,
    disp_r: f64,
    gain_text: f64,

    // История уровня для виджета «История уровня»: значения от старых (слева)
    // к новым (справа), накопитель времени до следующего сэмпла, пик громкости
    // за текущий интервал и очень лёгкое сглаживание источника. Пик берём, чтобы
    // не терять короткие всплески; сглаживание — минимальное, чтобы не размывать
    // резкость.
    hist: Vec<f64>,
    hist_pend: f64,
    hist_smooth: f64,
    // Время (в секундах, монотонные часы) последнего добавленного сэмпла и доля
    // времени (0..1) до следующего — плавный «подпиксельный» сдвиг ленты,
    // привязанный к реальному времени, чтобы движение шло ровно.
    hist_last_t: f64,
    hist_frac: f32,
    // Время последнего учтённого отсчёта (для шага сглаживания ленты).
    hist_dt_t: f64,
    // Монотонные часы процесса: в свёрнутом/скрытом окне eframe вызывает только
    // `logic()`, а egui там намеренно НЕ обновляет `i.time`/`i.stable_dt` — они
    // остаются от последнего показанного кадра. Поэтому и шаг сглаживания, и фазу
    // ленты истории считаем по реальным часам: так история течёт и в трее.
    clock: std::time::Instant,
    last_tick: f64,
    // Тянем ли линию порога прямо в виджете истории.
    hist_drag: bool,

    peak_l: f64,
    peak_r: f64,
    hold_l: f64,
    hold_r: f64,

    device: String,
    status: String,

    icon_tex: Option<egui::TextureHandle>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_theme(&cc.egui_ctx);
        install_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_zoom_factor(UI_ZOOM);

        let shared = Arc::new(Mutex::new(audio::Shared::default()));
        // Общее монотонное начало для UI и аудио-потока: по нему аудио метит
        // отсчёты уровня, а UI раскладывает их по ленте истории.
        let clock = std::time::Instant::now();
        audio::spawn(shared.clone(), cc.egui_ctx.clone(), clock);

        let lang = Lang::Ru;
        let enabled = false;
        let tray = icon::icon_rgba(32, None).and_then(|(idle, w, h)| {
            let active = icon::icon_rgba(32, Some(icon::ACTIVE_RED))?.0;
            tray::Tray::new(&idle, &active, w, h, lang, enabled).ok()
        });

        // Иконка приложения (app.ico) как текстура — используется в заголовке окна.
        let icon_tex = icon::icon_rgba(48, None).map(|(rgba, w, h)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            cc.egui_ctx
                .load_texture("app_icon", img, egui::TextureOptions::LINEAR)
        });

        Self {
            shared,
            tray,
            tray_lang: lang,
            tray_enabled: enabled,
            lang,
            enabled,
            threshold: -7.0,
            release: 50.0,
            show_about: false,
            menu_open: false,
            lang_submenu: false,
            about_pos: None,
            exiting: false,
            sub_armed: false,
            about_armed: false,
            sub_open: false,
            about_open: false,
            class_brush_set: false,
            edit_param: None,
            edit_buf: String::new(),
            edit_select: false,
            disp_l: -120.0,
            disp_r: -120.0,
            gain_text: 0.0,
            hist: vec![BOTTOM_DB; HIST_N],
            hist_pend: BOTTOM_DB,
            hist_smooth: BOTTOM_DB,
            hist_last_t: -1.0,
            hist_frac: 0.0,
            hist_dt_t: -1.0,
            clock,
            last_tick: -1.0,
            hist_drag: false,
            peak_l: -120.0,
            peak_r: -120.0,
            hold_l: 0.0,
            hold_r: 0.0,
            device: String::new(),
            status: String::new(),
            icon_tex,
        }
    }

    fn step(&mut self, db_l: f64, db_r: f64, gain_db: f64, dt_ms: f64) {
        self.disp_l = smooth(self.disp_l, db_l, dt_ms, LEVEL_TAU_UP, LEVEL_TAU_DOWN);
        self.disp_r = smooth(self.disp_r, db_r, dt_ms, LEVEL_TAU_UP, LEVEL_TAU_DOWN);
        self.gain_text = smooth(self.gain_text, gain_db, dt_ms, GAIN_TAU_UP, GAIN_TAU_DOWN);

        advance_peak(&mut self.peak_l, &mut self.hold_l, self.disp_l, dt_ms);
        advance_peak(&mut self.peak_r, &mut self.hold_r, self.disp_r, dt_ms);
    }

    /// Учитывает один отсчёт уровня `mono`, случившийся в момент `t` (монотонные
    /// секунды): слегка сглаживает и продвигает ленту истории на столько шагов по
    /// [`HIST_STEP_MS`], сколько прошло времени. Благодаря этому лента строится по
    /// реальному сигналу, а не «ступеньками» из одного значения за редкий кадр.
    fn hist_ingest(&mut self, mono: f64, t: f64) {
        let dt_ms = if self.hist_dt_t < 0.0 {
            HIST_STEP_MS
        } else {
            ((t - self.hist_dt_t) * 1000.0).clamp(1.0, 250.0)
        };
        self.hist_dt_t = t;
        self.hist_smooth = smooth(self.hist_smooth, mono, dt_ms, HIST_TAU_UP, HIST_TAU_DOWN);
        self.hist_pend = self.hist_pend.max(self.hist_smooth);

        let step_s = HIST_STEP_MS / 1000.0;
        if self.hist_last_t < 0.0 {
            self.hist_last_t = t;
        }
        let due = ((t - self.hist_last_t) / step_s).floor() as i64;
        if due >= HIST_N as i64 {
            // После долгой паузы/сна не «догоняем» ленту одинаковыми сэмплами,
            // а просто перезапускаем её от текущего значения.
            self.hist_last_t = t - step_s;
            self.hist_smooth = self.hist_pend;
            for v in self.hist.iter_mut() {
                *v = self.hist_pend;
            }
        } else if due > 0 {
            self.hist_last_t += due as f64 * step_s;
            let peak = self.hist_pend;
            for _ in 0..due {
                self.hist.remove(0);
                self.hist.push(peak);
            }
            // Новый интервал начинаем с текущего (сглаженного) уровня.
            self.hist_pend = self.hist_smooth;
        }
    }

    /// Возвращает громкость Windows на уровень до лимитера и останавливает
    /// аудио-поток. Ждёт подтверждения от потока, а если поток уже завершился —
    /// возвращает громкость синхронно сам.
    fn request_audio_shutdown(&self) {
        let base = {
            let mut s = audio::lock(&self.shared);
            s.enabled = false;
            s.stop_audio = true;
            s.base_volume
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(250);
        loop {
            if audio::lock(&self.shared).restore_done {
                return;
            }
            if std::time::Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        // Поток не ответил — возвращаем громкость сами. Если исходную громкость
        // узнать не удалось (`base <= 0`), ничего не трогаем: выставлять 0 нельзя,
        // иначе можно случайно выключить звук.
        if base > 0.0 {
            audio::restore_volume(base);
        }
    }
}

fn smooth(cur: f64, target: f64, dt_ms: f64, tau_up: f64, tau_down: f64) -> f64 {
    let tau = if target > cur { tau_up } else { tau_down };
    let k = 1.0 - (-dt_ms / tau).exp();
    let v = cur + (target - cur) * k;
    if (target - v).abs() < 0.1 { target } else { v }
}

fn advance_peak(peak: &mut f64, hold: &mut f64, current: f64, dt_ms: f64) {
    if current >= *peak {
        *peak = current;
        *hold = PEAK_HOLD_SECONDS;
    } else if *hold > 0.0 {
        *hold -= dt_ms / 1000.0;
        if *hold < 0.0 {
            *hold = 0.0;
        }
    } else {
        *peak -= PEAK_FALL_DB_PER_SEC * dt_ms / 1000.0;
        if *peak < current {
            *peak = current;
        }
        if *peak < BOTTOM_DB {
            *peak = BOTTOM_DB;
        }
    }
}

impl eframe::App for App {
    // Полностью непрозрачный фон окна — никакой прозрачности и «стекла».
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        C_BG.to_normalized_gamma_f32()
    }

    // Логика: вызывается и когда окно видимо, и когда скрыто (в трее).
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Закрытие окна (крестиком) скрывает его в трей, а не завершает программу.
        // Если трей не удалось создать — закрытие завершает программу (иначе окно было бы недоступно).
        if !self.exiting && self.tray.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            // Спрятать вместе с главным окном и всплывающие окна, иначе они останутся висеть.
            ctx.send_viewport_cmd_to(sub_vp(), egui::ViewportCommand::Visible(false));
            ctx.send_viewport_cmd_to(about_vp(), egui::ViewportCommand::Visible(false));
            self.menu_open = false;
            self.lang_submenu = false;
            self.show_about = false;
        } else if !self.exiting && ctx.input(|i| i.viewport().close_requested()) {
            // Трея нет — окно действительно закрывается. Перед выходом обязательно
            // вернуть громкость Windows на уровень до лимитера.
            self.exiting = true;
            self.request_audio_shutdown();
        }

        // События трея.
        let actions = self.tray.as_ref().map(|t| t.poll()).unwrap_or_default();
        for action in actions {
            match action {
                TrayAction::Show => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::ToggleLimiter => {
                    self.enabled = !self.enabled;
                }
                TrayAction::Exit => {
                    self.exiting = true;
                    // Перед закрытием вернуть громкость Windows на уровень до
                    // лимитера (даже если лимитер включён) — иначе громкость
                    // останется заниженной после выхода из программы.
                    self.request_audio_shutdown();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        // Передать настройки в аудио-поток.
        {
            let mut s = audio::lock(&self.shared);
            s.enabled = self.enabled;
            s.threshold_db = self.threshold;
            s.release_ms = self.release;
        }

        let (db_l, db_r, gain_db, levels) = {
            let mut s = audio::lock(&self.shared);
            let levels = s.take_levels();
            (s.db_l, s.db_r, s.gain_db, levels)
        };
        {
            let s = audio::lock(&self.shared);
            self.device = s.device_name.clone();
            self.status = s.status.clone();
        }

        // Время берём из монотонных часов процесса, а не из `i.time`/`i.stable_dt`:
        // в свёрнутом/скрытом окне egui эти значения заморожены на последнем
        // показанном кадре, из-за чего история «застывала» в плоскую линию.
        let now = self.clock.elapsed().as_secs_f64();
        let dt_ms = if self.last_tick < 0.0 {
            // Первый вызов: длительности кадра ещё нет — берём номинальные 16 мс.
            16.0
        } else {
            ((now - self.last_tick) * 1000.0).clamp(1.0, 250.0)
        };
        self.last_tick = now;
        self.step(db_l, db_r, gain_db, dt_ms);

        // Лента истории уровня. Пока окно развёрнуто, логика вызывается каждый
        // кадр, и достаточно было бы текущего значения. Но свёрнутое окно eframe
        // перерисовывает редко (~раз в 100 мс), и тогда лента строилась бы
        // «ступеньками». Поэтому аудио-поток копит отсчёты уровня (~каждые 10 мс),
        // а мы проигрываем их по порядку с их реальными временами, затем —
        // текущее значение. Так история выглядит одинаково и развёрнутой, и в трее.
        let mono_live = db_l.max(db_r);
        for s in levels {
            self.hist_ingest(s.db as f64, s.t);
        }
        self.hist_ingest(mono_live, now);
        // Фаза внутри шага (0..1) — по ней лента непрерывно сдвигается по кадрам.
        let step_s = HIST_STEP_MS / 1000.0;
        self.hist_frac = (((now - self.hist_last_t) / step_s).clamp(0.0, 1.0)) as f32;

        // Обновить меню трея при изменениях и иконку подавления.
        if let Some(tray) = self.tray.as_ref() {
            if self.lang != self.tray_lang || self.enabled != self.tray_enabled {
                tray.apply(self.lang, self.enabled);
                self.tray_lang = self.lang;
                self.tray_enabled = self.enabled;
            }
            tray.set_suppressing(gain_db < 0.0);
        }

        // Окно полностью непрозрачное, углы прямые, тень рисует сама система
        // (Windows DWM). Никакой прозрачности — значит никаких «стеклянных»
        // углов и кайм.
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Пока окно видимо, перерисовываемся непрерывно, а темп задаёт вертикальная
        // синхронизация (`vsync`), привязанная к частоте монитора. Поэтому анимации
        // идут ровно с частотой экрана (60, 144, 200 Гц…), а не «по событию» или с
        // фиксированными 60 fps — искусственного ограничения кадрами нет.
        ui.ctx().request_repaint();
        // Один раз выставляем тёмную кисть фона класса окна, чтобы всплывающие
        // окна не мигали белым до первой отрисовки.
        if !self.class_brush_set {
            self.class_brush_set = true;
            set_class_background_brush();
        }

        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        let app = Rect::from_min_size(full.min, egui::vec2(APP_W, APP_H));
        let lang = self.lang;
        let t = move |key: &str| lang.t(key);

        // Локальные копии состояния, которые меняются во время отрисовки.
        let mut menu_open = self.menu_open;
        let mut show_about = self.show_about;
        let mut lang_submenu = self.lang_submenu;
        let mut new_lang = self.lang;
        let mut about_pos = self.about_pos;
        let mut about_center = false;
        let menu_was_open = self.menu_open;

        // ----- Фон окна (внешняя обводка не нужна) -----
        ui.painter()
            .rect_filled(app, CornerRadius::same(WIN_RADIUS), C_BG);

        // ----- Заголовок -----
        let tb_rect = Rect::from_min_size(app.min, egui::vec2(app.width(), TITLE_H));
        // Зона перетаскивания — без области кнопок справа (шестерёнка, свернуть,
        // закрыть: 3 × 34 px), иначе нажатие на кнопку начинало бы двигать окно.
        let tb_drag_rect = Rect::from_min_size(
            app.min,
            egui::vec2((app.width() - 3.0 * 34.0).max(0.0), TITLE_H),
        );
        let tb = ui.interact(
            tb_drag_rect,
            egui::Id::unique("titlebar"),
            egui::Sense::click_and_drag(),
        );

        // Кастомное перетаскивание окна за заголовок — см. `titlebar_drag`.
        titlebar_drag(&ctx, &tb, egui::Id::unique("titlebar_drag"));
        ui.painter().rect_filled(
            tb_rect,
            CornerRadius {
                nw: WIN_RADIUS,
                ne: WIN_RADIUS,
                sw: 0,
                se: 0,
            },
            C_TITLE,
        );

        // Логотип — иконка app.ico.
        let logo_rect = Rect::from_center_size(
            egui::pos2(tb_rect.left() + 19.0, tb_rect.center().y),
            egui::vec2(18.0, 18.0),
        );
        if let Some(tex) = &self.icon_tex {
            ui.painter().image(
                tex.id(),
                logo_rect,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            paint_speaker(ui.painter(), logo_rect, C_ACCENT);
        }

        ui.painter().text(
            egui::pos2(tb_rect.left() + 34.0, tb_rect.center().y),
            Align2::LEFT_CENTER,
            t("Title"),
            FontId::new(13.5, semibold_family()),
            C_TEXT,
        );

        // Кнопки справа: шестерёнка, свернуть, закрыть
        let bw = 34.0;
        let mut bx = app.right() - bw;
        if tbtn_close(
            ui,
            Rect::from_min_size(egui::pos2(bx, tb_rect.top()), egui::vec2(bw, TITLE_H)),
        ) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        bx -= bw;
        if tbtn(
            ui,
            Rect::from_min_size(egui::pos2(bx, tb_rect.top()), egui::vec2(bw, TITLE_H)),
            "—",
        ) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        bx -= bw;
        let gear_rect = Rect::from_min_size(egui::pos2(bx, tb_rect.top()), egui::vec2(bw, TITLE_H));
        let gear = ui.interact(gear_rect, egui::Id::unique("gear"), egui::Sense::click());
        paint_gear_button(ui, gear_rect, gear.hovered());
        if gear.clicked() {
            menu_open = !menu_open;
            if !menu_open {
                lang_submenu = false;
            }
        }

        // ----- Контент -----
        let content = Rect::from_min_max(
            egui::pos2(app.left() + 1.0, app.top() + TITLE_H),
            egui::pos2(app.right() - 1.0, app.bottom() - 1.0),
        );

        // Левая колонка
        let mut enabled = self.enabled;
        let mut threshold = self.threshold;
        let mut release = self.release;
        let mut edit_param = self.edit_param;
        let mut edit_buf = self.edit_buf.clone();
        let mut edit_select = self.edit_select;
        let mut hist_drag = self.hist_drag;
        let hist = self.hist.clone();
        let hist_frac = self.hist_frac;
        // Левая колонка — ровно как в макете: x 14, ширина 184, узкий верхний
        // отступ 13 и нижний 8 (под подпись версии).
        let left_rect = Rect::from_min_max(
            egui::pos2(content.left() + 14.0, content.top() + 13.0),
            egui::pos2(content.left() + 14.0 + 184.0, content.bottom() - 8.0),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
            |ui| {
                // Плотный вертикальный поток — отступы задаём вручную, как в
                // макете, поэтому межэлементный зазор обнуляем.
                ui.spacing_mut().item_spacing.y = 0.0;
                power_button(ui, &mut enabled);
                ui.add_space(12.0);

                let (th_label, th_unit) = split_unit(&t("Threshold"));
                param_slider(
                    ui,
                    &mut threshold,
                    THR_MIN_DB,
                    0.0,
                    1,
                    0.1,
                    0.5,
                    &th_label,
                    &th_unit,
                    Param::Threshold,
                    &mut edit_param,
                    &mut edit_buf,
                    &mut edit_select,
                );
                ui.add_space(14.0);

                let (re_label, re_unit) = split_unit(&t("Release"));
                param_slider(
                    ui,
                    &mut release,
                    0.0,
                    1000.0,
                    0,
                    1.0,
                    0.0,
                    &re_label,
                    &re_unit,
                    Param::Release,
                    &mut edit_param,
                    &mut edit_buf,
                    &mut edit_select,
                );

                // История уровня: неоновые вертикальные лучи под слайдером
                // «Возврат». Волна бежит справа налево, линию порога можно
                // тянуть прямо здесь, подавленные пики (выше порога) — красные.
                ui.add_space(12.0);

                // Полотно «История уровня» на всю ширину левой колонки. Высоту
                // берём такой, чтобы низ совпал с низом правой шкалы — колонки
                // смотрятся ровнее, а порог настраивается точнее.
                let w = ui.available_width();
                let (hist_rect, hist_resp) =
                    ui.allocate_exact_size(egui::vec2(w, 102.0), egui::Sense::click_and_drag());
                let hist_resp = hist_resp.on_hover_cursor(egui::CursorIcon::ResizeVertical);

                // Перетаскивание линии порога. Захватываем по нажатию рядом с
                // линией (±18 pt); значение меняется ТОЛЬКО при протягивании,
                // отсчитываясь от точки нажатия, — клик по полотну линию НЕ
                // двигает (нет прыжков). Шаг — 0,1 dB на физический пиксель,
                // плюс «прилипание» к круглым числам (0,5 dB). Пишем в тот же
                // `threshold`, что и слайдер, — они всегда синхронны.
                let hdrag_id = egui::Id::unique("hist_thr_drag");
                let mut hdrag: Option<(f32, f64)> = ui.ctx().data(|d| d.get_temp(hdrag_id));
                let down = ui.input(|i| i.pointer.primary_down());
                let line_y = |v: f64| hist_db_to_y(v, hist_rect.top(), hist_rect.height());
                if down {
                    if hdrag.is_none()
                        && hist_resp.is_pointer_button_down_on()
                        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
                        && (origin.y - line_y(threshold)).abs() <= 18.0
                    {
                        hdrag = Some((origin.y, threshold));
                        hist_drag = true;
                    }
                    if let Some((gy, v0)) = hdrag {
                        let ppp = ui.ctx().pixels_per_point() as f64;
                        if let Some(cur) = ui.input(|i| i.pointer.latest_pos()) {
                            // 0,1 dB на физический пиксель (вверх = громче),
                            // затем прилипание к 0,5 dB.
                            let v = drag_value(
                                v0,
                                -(cur.y - gy) as f64 * ppp,
                                0.1,
                                THR_MIN_DB,
                                TOP_DB,
                                1,
                            );
                            threshold = snap_magnet(v, 0.5, THR_MIN_DB, TOP_DB);
                        }
                    }
                } else {
                    // Отпустили кнопку — стираем состояние, иначе следующее
                    // нажатие подхватит старый захват и линия прыгнет.
                    ui.ctx().data_mut(|d| d.remove_temp::<(f32, f64)>(hdrag_id));
                    hdrag = None;
                    hist_drag = false;
                }
                if let Some(st) = hdrag {
                    ui.ctx().data_mut(|d| d.insert_temp(hdrag_id, st));
                }

                draw_level_history(
                    ui.painter(),
                    hist_rect,
                    &hist,
                    threshold,
                    hist_drag,
                    hist_frac,
                );
            },
        );
        self.enabled = enabled;
        self.threshold = threshold;
        self.release = release;
        self.edit_param = edit_param;
        self.edit_buf = edit_buf;
        self.edit_select = edit_select;
        self.hist_drag = hist_drag;

        // Шкала
        let meter_rect = Rect::from_min_size(
            egui::pos2(content.right() - 118.0, content.top() + 18.0),
            egui::vec2(78.0, content.height() - 46.0),
        );
        let meter_cx = meter_bars_center(meter_rect);

        // Гейн (текст) — по центру шкалы, ближе к ней снизу.
        ui.painter().text(
            egui::pos2(meter_cx, content.bottom() - 19.0),
            Align2::CENTER_CENTER,
            format!("{:.1} dB", self.gain_text),
            FontId::proportional(12.5),
            C_DIM,
        );

        draw_meter(
            ui.painter(),
            meter_rect,
            self.disp_l,
            self.disp_r,
            self.peak_l,
            self.peak_r,
        );

        // Версия / статус
        ui.painter().text(
            egui::pos2(content.left() + 14.0, content.bottom() - 12.0),
            Align2::LEFT_CENTER,
            t("Version"),
            FontId::proportional(12.0),
            C_DIM,
        );
        if !self.status.is_empty() {
            ui.painter().text(
                egui::pos2(content.left() + 58.0, content.bottom() - 12.0),
                Align2::LEFT_CENTER,
                format!("{} — {}", self.device, self.status),
                FontId::proportional(9.5),
                C_WARN,
            );
        }

        // ----- Меню настроек (внутри окна) -----
        let menu_pos = egui::pos2(
            (gear_rect.right() - MENU_W).max(app.left() + 4.0),
            app.top() + TITLE_H + 3.0,
        );
        let mut lang_hovered = false;
        if menu_open {
            // Слой для закрытия меню по клику вне него (только если меню уже было открыто —
            // чтобы клик по шестерёнке, открывающий меню, не «съедался» этим слоем).
            if menu_was_open {
                egui::Area::new(egui::Id::unique("menu_bg"))
                    .order(egui::Order::Middle)
                    .fixed_pos(full.min)
                    .show(&ctx, |ui| {
                        let r = ui.allocate_rect(full, egui::Sense::click());
                        if r.clicked() {
                            menu_open = false;
                            lang_submenu = false;
                        }
                    });
            }

            let mut about_clicked = false;
            egui::Area::new(egui::Id::unique("gear_menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(menu_pos)
                .constrain(false)
                .show(&ctx, |ui| {
                    egui::Frame::new()
                        .fill(C_MENU_BG)
                        .stroke(Stroke::new(1.0, C_BORDER))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(4))
                        .show(ui, |ui| {
                            // Плотные строки, как в макете (без лишнего item_spacing).
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let w = MENU_W - 2.0 * MENU_MARGIN;
                            ui.set_min_width(w);

                            let (r, resp) = ui.allocate_exact_size(
                                egui::vec2(w, MENU_ROW_H),
                                egui::Sense::click(),
                            );
                            paint_menu_row(ui, r, resp.hovered(), &t("Language"), Some("▸"), false);
                            if resp.hovered() {
                                lang_hovered = true;
                            }

                            ui.add_space(MENU_GAP);
                            let (sep, _) =
                                ui.allocate_exact_size(egui::vec2(w, 1.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                Rect::from_min_max(
                                    egui::pos2(sep.left() + 4.0, sep.top()),
                                    egui::pos2(sep.right() - 4.0, sep.bottom()),
                                ),
                                0.0,
                                C_BORDER,
                            );
                            ui.add_space(MENU_GAP);

                            let (r2, resp2) = ui.allocate_exact_size(
                                egui::vec2(w, MENU_ROW_H),
                                egui::Sense::click(),
                            );
                            paint_menu_row(ui, r2, resp2.hovered(), &t("About"), None, false);
                            if resp2.clicked() {
                                about_clicked = true;
                            }
                        });
                });

            if about_clicked {
                show_about = true;
                about_center = true;
                menu_open = false;
                lang_submenu = false;
            }
        } else {
            lang_submenu = false;
        }

        // Положение дочерних окон в экранных координатах (точки).
        let root_origin = ctx
            .input(|i| i.viewport().outer_rect)
            .map(|r| r.min)
            .unwrap_or(egui::Pos2::ZERO);

        // ----- Подменю языков (отдельное окно, вправо) -----
        let sub_want = menu_open && (lang_hovered || lang_submenu);
        // Первый кадр держим окно скрытым (оно всё равно отрисуется), показываем
        // со второго — так белый прямоугольник окна не мелькает.
        let sub_visible = sub_want && self.sub_armed;
        self.sub_armed = sub_want;
        let sub_screen = egui::pos2(
            root_origin.x + menu_pos.x + MENU_W - 6.0,
            root_origin.y + menu_pos.y + 2.0,
        );
        // Отдельное окно подменю перерисовываем, только пока оно показано: вызов
        // `show_viewport_immediate` стоит несколько миллисекунд (полный проход
        // отрисовки отдельного окна), и держать его каждый кадр впустую — значит
        // занижать частоту кадров всего приложения. Когда подменю нужно — рисуем;
        // в кадр закрытия один раз отправляем скрытие, затем пропускаем.
        let mut sub_hovered = false;
        let mut sub_picked: Option<Lang> = None;
        if sub_want || self.sub_open {
            let (h, p) = ctx.show_viewport_immediate(
                sub_vp(),
                popup_builder(egui::vec2(SUB_W, SUB_H), sub_screen, true, sub_visible),
                |ui, _class| sub_viewport_ui(ui, lang),
            );
            sub_hovered = h;
            sub_picked = p;
            self.sub_open = sub_want;
        }

        if let Some(l) = sub_picked {
            new_lang = l;
            menu_open = false;
            lang_submenu = false;
        } else {
            lang_submenu = sub_visible && (lang_hovered || sub_hovered);
        }

        // ----- О программе (отдельное перемещаемое окно) -----
        // Позиция окна известна только во время ui(); при каждом открытии центрируем
        // окно по главному (иначе при первом показе центр считался от ещё не размещённого окна).
        let centered = egui::pos2(
            root_origin.x + (APP_W - ABOUT_W) / 2.0,
            root_origin.y + (APP_H - ABOUT_H) / 2.0,
        );
        let about_screen = match about_pos {
            Some(p) if !about_center => p,
            _ => {
                about_pos = Some(centered);
                centered
            }
        };

        // Как и подменю — показываем окно «О программе» со второго кадра, чтобы
        // не мелькал белый прямоугольник до первой отрисовки.
        let about_visible = show_about && self.about_armed;
        self.about_armed = show_about;
        // Отдельное окно рисуем только пока оно показано (см. комментарий у
        // подменю): держать дорогой `show_viewport_immediate` каждый кадр впустую
        // означает занижать частоту кадров всего приложения.
        let mut about_close = false;
        if show_about || self.about_open {
            about_close = ctx.show_viewport_immediate(
                about_vp(),
                popup_builder(
                    egui::vec2(ABOUT_W, ABOUT_H),
                    about_screen,
                    true,
                    about_visible,
                ),
                |ui, _class| about_viewport_ui(ui, lang),
            );
            self.about_open = show_about;
        }

        if about_close {
            show_about = false;
        }
        // При первом показе поднять окно «О программе» на передний план.
        if show_about && !self.show_about {
            ctx.send_viewport_cmd_to(about_vp(), egui::ViewportCommand::Focus);
        }

        // Сохранить изменённое состояние.
        self.menu_open = menu_open;
        self.show_about = show_about;
        self.lang_submenu = lang_submenu;
        self.about_pos = about_pos;
        self.lang = new_lang;
    }
}
