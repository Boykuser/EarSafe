//! Отдельные окна-«всплывашки» (подменю языков и «О программе») и общие элементы
//! меню: сборка параметров окна, отрисовка строк меню, строка автора.

use eframe::egui;
use eframe::egui::{Align2, Color32, CornerRadius, FontId, Rect, Stroke, StrokeKind, Vec2};

use crate::consts::{SUB_MARGIN, SUB_ROW_H, WIN_RADIUS};
use crate::i18n::Lang;
use crate::platform::titlebar_drag;
use crate::theme::{C_ACCENT, C_BORDER, C_DIM, C_MENU_BG, C_TEXT, row_hover, semibold_family};

/// Идентификаторы отдельных окон (viewport'ов).
pub fn sub_vp() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("earsafe_submenu")
}
pub fn about_vp() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("earsafe_about")
}

/// Сборка параметров отдельного окна без рамки, ровно по содержимому.
pub fn popup_builder(
    size: Vec2,
    pos: egui::Pos2,
    on_top: bool,
    visible: bool,
) -> egui::ViewportBuilder {
    let b = egui::ViewportBuilder::default()
        .with_title("EarSafe")
        .with_decorations(false)
        .with_resizable(false)
        .with_inner_size(size)
        .with_position(pos)
        .with_taskbar(false)
        .with_transparent(false)
        .with_visible(visible);
    if on_top { b.with_always_on_top() } else { b }
}

/// Содержимое отдельного окна подменю языков. Возвращает (курсор над окном,
/// выбранный язык). Вынесено из `App::ui`, чтобы окно можно было отрисовывать
/// только когда оно реально нужно.
pub fn sub_viewport_ui(ui: &mut egui::Ui, lang: Lang) -> (bool, Option<Lang>) {
    let m = ui.max_rect();
    ui.painter()
        .rect_filled(m, CornerRadius::same(WIN_RADIUS), C_MENU_BG);
    ui.painter().rect_stroke(
        m,
        CornerRadius::same(WIN_RADIUS),
        Stroke::new(1.0, C_BORDER),
        StrokeKind::Inside,
    );

    let mut hovered = false;
    let mut picked: Option<Lang> = None;
    let row_w = m.width() - 2.0 * SUB_MARGIN;
    for (i, l) in Lang::ALL.iter().enumerate() {
        let y = m.top() + SUB_MARGIN + SUB_ROW_H * i as f32;
        let r = Rect::from_min_size(
            egui::pos2(m.left() + SUB_MARGIN, y),
            egui::vec2(row_w, SUB_ROW_H),
        );
        let resp = ui.allocate_rect(r, egui::Sense::click());
        if resp.hovered() {
            hovered = true;
        }
        paint_menu_row(ui, r, resp.hovered(), l.native(), None, *l == lang);
        if resp.clicked() {
            picked = Some(*l);
        }
    }
    (hovered, picked)
}

/// Содержимое отдельного окна «О программе». Возвращает true, если нажат крестик.
pub fn about_viewport_ui(ui: &mut egui::Ui, lang: Lang) -> bool {
    let t = move |key: &str| lang.t(key);
    let mut close = false;
    let m = ui.max_rect();
    ui.painter()
        .rect_filled(m, CornerRadius::same(WIN_RADIUS), C_MENU_BG);

    let inner = Rect::from_min_max(
        m.min + egui::vec2(16.0, 12.0),
        m.max - egui::vec2(16.0, 12.0),
    );
    // Перетаскивание окна «О программе» — по всей верхней области (фактически по
    // всему окну). Зону захвата регистрируем ДО крестика и гиперссылок: они
    // регистрируются позже и потому «выигрывают» нажатие, так что клики по ним
    // работают, а нажатие-протяжка в любом месте окна двигает его. См.
    // `titlebar_drag`.
    titlebar_drag(
        ui.ctx(),
        &ui.interact(
            m,
            egui::Id::unique("about_drag"),
            egui::Sense::click_and_drag(),
        ),
        egui::Id::unique("about_titlebar_drag"),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            // Все надписи в окне — выделяемые и копируемые (у `Label` это
            // поведение по умолчанию). Перетаскивание окна при этом работает по
            // свободным от текста участкам (шапка, отступы, пустая область) —
            // протяжка по тексту выделяет его, как и положено.
            // Строка заголовка (перетаскивание — по свободным участкам).
            let (tr, _dresp) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::hover());
            // Заголовок — выделяемая надпись (ширину ограничиваем, чтобы не
            // перекрывать крестик справа).
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(Rect::from_min_max(
                        tr.left_top(),
                        egui::pos2(tr.right() - 26.0, tr.bottom()),
                    ))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(t("AboutTitle"))
                                .size(14.0)
                                .family(semibold_family())
                                .color(C_TEXT),
                        )
                        .selectable(true),
                    );
                },
            );
            let xr = Rect::from_center_size(
                egui::pos2(tr.right() - 8.0, tr.center().y),
                egui::vec2(18.0, 18.0),
            );
            let xresp = ui.allocate_rect(xr, egui::Sense::click());
            // При наведении крестик просто становится светлее (без красной подложки).
            let xcol = if xresp.hovered() {
                Color32::WHITE
            } else {
                C_DIM
            };
            let c = xr.center();
            let sx = Stroke::new(1.6, xcol);
            ui.painter()
                .line_segment([c + egui::vec2(-4.0, -4.0), c + egui::vec2(4.0, 4.0)], sx);
            ui.painter()
                .line_segment([c + egui::vec2(-4.0, 4.0), c + egui::vec2(4.0, -4.0)], sx);
            if xresp.clicked() {
                close = true;
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("EarSafe")
                        .size(15.0)
                        .family(semibold_family())
                        .color(C_ACCENT),
                );
                ui.label(
                    egui::RichText::new(t("Version"))
                        .size(11.5)
                        .color(C_DIM)
                        .extra_letter_spacing(-0.5),
                );
            });
            ui.add_space(6.0);
            // Описание — чуть мельче прочего текста (по просьбе).
            ui.label(
                egui::RichText::new(t("AboutIntro"))
                    .size(12.5)
                    .color(C_TEXT),
            );
            ui.add_space(4.0);
            // Строка автора: ники — и кликабельные ссылки, и выделяемые для
            // копирования. Отдельные строки «Telegram» / «VK» убраны.
            about_author_line(ui, &t("AboutAuthor"), 13.0);
        },
    );
    close
}

/// Строка автора в окне «О программе». Текст можно выделять и копировать как
/// обычную надпись, а ники `@Boykovid` / `@Boykuser` дополнительно оформлены
/// ссылками (акцент + подчёркивание) и кликабельны: поверх их глифов
/// накладываются прозрачные зоны-ссылки. Работает и то, и другое одновременно —
/// короткий клик по нику открывает ссылку, протяжка выделяет текст.
fn about_author_line(ui: &mut egui::Ui, text: &str, size: f32) {
    let font = FontId::new(size, egui::FontFamily::Proportional);
    let dim = egui::TextFormat {
        font_id: font.clone(),
        color: C_DIM,
        ..Default::default()
    };
    let link_fmt = egui::TextFormat {
        font_id: font,
        color: C_ACCENT,
        underline: Stroke::new(1.0, C_ACCENT),
        ..Default::default()
    };

    let links: [(&str, &str); 2] = [
        ("@Boykovid", "https://t.me/Boykovid"),
        ("@Boykuser", "https://vk.com/Boykuser"),
    ];

    // Собираем LayoutJob: обычный текст — тусклый, ники — акцентные и
    // подчёркнутые. Запоминаем диапазоны символов каждого ника.
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = f32::INFINITY; // вся строка — в одну строку
    let mut spans: Vec<(usize, usize, &str)> = Vec::new();
    let mut char_at = 0usize; // сколько символов уже добавлено
    let mut byte_at = 0usize; // текущая позиция в байтах
    while byte_at < text.len() {
        // Ищем ближайший ник в остатке строки.
        let mut next: Option<(usize, usize, &str)> = None;
        for (needle, url) in links.iter() {
            if let Some(p) = text[byte_at..].find(needle) {
                let bs = byte_at + p;
                match next {
                    Some((s, _, _)) if bs >= s => {}
                    _ => next = Some((bs, bs + needle.len(), url)),
                }
            }
        }
        match next {
            Some((bs, be, url)) => {
                if bs > byte_at {
                    let seg = &text[byte_at..bs];
                    job.append(seg, 0.0, dim.clone());
                    char_at += seg.chars().count();
                }
                let seg = &text[bs..be];
                job.append(seg, 0.0, link_fmt.clone());
                let n = seg.chars().count();
                spans.push((char_at, char_at + n, url));
                char_at += n;
                byte_at = be;
            }
            None => {
                let seg = &text[byte_at..];
                job.append(seg, 0.0, dim.clone());
                char_at += seg.chars().count();
                byte_at = text.len();
            }
        }
    }

    let galley = ui.fonts_mut(|f| f.layout_job(job));
    // Сама надпись — выделяемая (можно скопировать ник).
    let resp = ui.add(egui::Label::new(galley.clone()).selectable(true));
    // Прозрачные зоны-ссылки ровно над глифами ников.
    for (i, (s, e, url)) in spans.iter().enumerate() {
        let a = galley.pos_from_cursor(egui::text::CCursor::new(*s));
        let b = galley.pos_from_cursor(egui::text::CCursor::new(*e));
        let local = Rect::from_min_max(egui::pos2(a.min.x, a.min.y), egui::pos2(b.min.x, a.max.y));
        let rect = local.translate(resp.rect.min.to_vec2());
        let lr = ui
            .interact(
                rect,
                egui::Id::unique(("about_author_link", i)),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if lr.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(*url));
        }
    }
}

/// Строка всплывающего меню (при наведении подсвечивается).
pub fn paint_menu_row(
    ui: &egui::Ui,
    rect: Rect,
    hovered: bool,
    label: &str,
    arrow: Option<&str>,
    selected: bool,
) {
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(5), row_hover());
    }
    let color = if selected { C_ACCENT } else { C_TEXT };
    ui.painter().text(
        rect.left_center() + egui::vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        color,
    );
    if let Some(a) = arrow {
        ui.painter().text(
            rect.right_center() - egui::vec2(12.0, 0.0),
            Align2::RIGHT_CENTER,
            a,
            FontId::proportional(11.0),
            C_DIM,
        );
    }
}
