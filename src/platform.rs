//! Платформенные (Win32) помощники: тёмная кисть фона класса окна, положение
//! системного курсора и кастомное перетаскивание окна за заголовок.

use eframe::egui;

/// Красит фон окна (обработка WM_ERASEBKGND) в цвет темы.
///
/// winit регистрирует класс окна с нулевой кистью фона, поэтому окно до первой
/// отрисовки (или в кадр, когда буфер ещё пуст) показывается белым — отсюда
/// белые мерцания всплывающих окон. Тёмная кисть класса убирает вспышку: даже
/// мгновенно показанное окно мигает цветом темы, а не белым. Кисть одна на весь
/// класс «Window Class», так что покрывает и главное окно, и все всплывающие.
#[cfg(windows)]
pub fn set_class_background_brush() {
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::Graphics::Gdi::{CreateSolidBrush, HBRUSH};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GCLP_HBRBACKGROUND, SetClassLongPtrW,
    };
    use windows::core::PCWSTR;

    unsafe {
        let title: Vec<u16> = "EarSafe\0".encode_utf16().collect();
        // Любое окно процесса подойдёт: кисть задаётся для всего класса.
        let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) else {
            return;
        };
        if hwnd.0.is_null() {
            return;
        }
        // COLORREF = 0x00BBGGRR для цвета окна C_TITLE (0x13,0x1b,0x2a).
        let brush: HBRUSH = CreateSolidBrush(COLORREF(0x002a_1b13));
        if brush.0.is_null() {
            return;
        }
        SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, brush.0 as isize);
    }
}

#[cfg(not(windows))]
pub fn set_class_background_brush() {}

/// Положение системного курсора в экранных пикселях. Нужно для кастомного
/// перетаскивания окна: жёстко привязано к глобальной позиции курсора, поэтому
/// движение окна не влияет на отсчёт (нет «обратной связи»).
#[cfg(windows)]
fn cursor_pos_px() -> Option<(f64, f64)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p).ok()? };
    Some((p.x as f64, p.y as f64))
}

#[cfg(not(windows))]
fn cursor_pos_px() -> Option<(f64, f64)> {
    None
}

/// Стартовое состояние перетаскивания окна: положение курсора (экранные пиксели)
/// и положение окна (точки) в момент нажатия на заголовок.
type WinDrag = (f64, f64, f64, f64);

/// Кастомное перетаскивание окна за заголовок.
///
/// `ViewportCommand::StartDrag` уводит поток в модальный цикл перемещения Windows:
/// пока окно тащат, приложение не перерисовывается, и анимации замирают. Поэтому
/// двигаем окно сами каждый кадр по глобальному положению курсора — так и
/// перетаскивание идёт с частотой кадров (частотой монитора), и анимации не
/// прерываются. Тянем именно по дельте глобального курсора, а не по локальной
/// дельте указателя: движение окна не влияет на отсчёт, поэтому нет «обратной
/// связи» и дёрганья. Уникальный `id` хранит состояние захвата отдельно для
/// каждого окна (главное / «О программе»).
#[cfg(windows)]
pub fn titlebar_drag(ctx: &egui::Context, resp: &egui::Response, id: egui::Id) {
    let ppp = ctx.pixels_per_point() as f64;
    let mut st: Option<WinDrag> = ctx.data(|d| d.get_temp(id));
    if st.is_none()
        && resp.is_pointer_button_down_on()
        && let (Some(cur), Some(outer)) = (cursor_pos_px(), ctx.input(|i| i.viewport().outer_rect))
    {
        st = Some((cur.0, cur.1, outer.min.x as f64, outer.min.y as f64));
    }
    if let Some((cx, cy, wx, wy)) = st
        && ctx.input(|i| i.pointer.primary_down())
        && let Some(cur) = cursor_pos_px()
    {
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            (wx + (cur.0 - cx) / ppp) as f32,
            (wy + (cur.1 - cy) / ppp) as f32,
        )));
        ctx.data_mut(|d| d.insert_temp(id, (cx, cy, wx, wy)));
        return;
    }
    ctx.data_mut(|d| d.remove_temp::<WinDrag>(id));
}

#[cfg(not(windows))]
pub fn titlebar_drag(ctx: &egui::Context, resp: &egui::Response, _id: egui::Id) {
    if resp.drag_started() {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}
