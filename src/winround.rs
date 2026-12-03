//! Скругление нативных окон.
//!
//! DWM-скругление углов есть только в Windows 11, а на Windows 10 окна
//! остаются прямоугольными. Поэтому обрезаем каждое окно процесса по
//! скруглённому региону (`SetWindowRgn`) — окно остаётся полностью
//! непрозрачным, просто углы «срезаются» по дуге.
//!
//! Две тонкости Windows 10:
//! 1. Как только у окна появляется регион, DWM перестаёт сглаживать
//!    1-пиксельную рамку сверху и рисует её непрозрачной (светлая полоса).
//!    Поэтому верхнюю строку окна тоже обрезаем регионом (`CLIP_TOP`).
//! 2. Когда окно прячут и показывают заново (подменю языков, «О программе»),
//!    DWM снова рисует светлую рамку поверх, хотя регион формально на месте.
//!    Убирается только сбросом региона в NULL и назначением заново. Поэтому
//!    при каждом появлении окна регион переустанавливается принудительно.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, TRUE};
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, GetWindowRgnBox, SetWindowRgn};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
};

/// Сколько строк сверху срезать дополнительно (гасит светлую рамку DWM).
const CLIP_TOP: i32 = 1;

fn last_run() -> &'static Mutex<Instant> {
    static L: OnceLock<Mutex<Instant>> = OnceLock::new();
    L.get_or_init(|| Mutex::new(Instant::now() - Duration::from_secs(5)))
}

/// Окна, видимые в текущем и предыдущем проходе — чтобы ловить показ окна
/// заново и переустанавливать регион.
#[derive(Default)]
struct Seen {
    prev: HashSet<isize>,
    cur: HashSet<isize>,
}

fn seen() -> &'static Mutex<Seen> {
    static S: OnceLock<Mutex<Seen>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Seen::default()))
}

/// Скругляет все видимые окна процесса регионом с заданным радиусом.
/// Вызывается каждый кадр, но перечисление окон ограничено по частоте.
pub fn round_windows(radius: i32) {
    let radius = radius.max(0);
    if radius <= 0 {
        return;
    }
    {
        let mut t = last_run().lock().unwrap_or_else(|e| e.into_inner());
        if t.elapsed() < Duration::from_millis(16) {
            return;
        }
        *t = Instant::now();
    }
    {
        let mut guard = seen().lock().unwrap_or_else(|e| e.into_inner());
        let s = &mut *guard;
        std::mem::swap(&mut s.prev, &mut s.cur);
        s.cur.clear();
    }
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(radius as isize));
    }
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    round_one(hwnd, lparam.0 as i32)
}

/// Возвращает TRUE, чтобы перечисление окон продолжалось.
fn round_one(hwnd: HWND, radius: i32) -> BOOL {
    let (pid, class, visible, rect) = unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));

        let mut buf = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut buf);
        let class = if n > 0 {
            String::from_utf16_lossy(&buf[..n as usize])
        } else {
            String::new()
        };

        let visible = IsWindowVisible(hwnd).as_bool();

        let mut rect = RECT::default();
        let has_rect = GetWindowRect(hwnd, &mut rect).is_ok();
        (pid, class, visible, if has_rect { Some(rect) } else { None })
    };

    if pid != std::process::id() {
        return TRUE;
    }
    // Нас интересуют только окна winit/egui (класс "Window Class"),
    // а не окно трея, device-окна wgpu и т.п.
    if class != "Window Class" || !visible {
        return TRUE;
    }
    let Some(rect) = rect else {
        return TRUE;
    };
    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    if w <= 1 || h <= 1 {
        return TRUE;
    }

    // Окно только что появилось (например, открыли подменю заново)?
    let key = hwnd.0 as isize;
    let reappeared = {
        let mut s = seen().lock().unwrap_or_else(|e| e.into_inner());
        let fresh = !s.prev.contains(&key);
        s.cur.insert(key);
        fresh
    };

    // Если окно уже было видимым и регион на месте — ничего не делаем.
    if !reappeared && region_ok(hwnd, w, h) {
        return TRUE;
    }

    // CreateRoundRectRgn: размер эллипса скругления = 2*radius на 2*radius.
    let rgn = unsafe { CreateRoundRectRgn(0, CLIP_TOP, w + 1, h + 1, radius * 2, radius * 2) };
    if rgn.0.is_null() {
        return TRUE;
    }
    unsafe {
        // Сброс в NULL заставляет DWM пересобрать рамку — иначе после
        // повторного показа остаётся светлая линия сверху.
        let _ = SetWindowRgn(hwnd, None, false);
        // Система забирает регион себе — удалять вручную не нужно.
        SetWindowRgn(hwnd, Some(rgn), true);
    }
    TRUE
}

/// Совпадает ли фактический регион окна с требуемым. Windows зажимает
/// регион по размеру окна, поэтому ожидаемая рамка — (0, CLIP_TOP)..(w, h).
/// Если региона нет — вернёт false.
fn region_ok(hwnd: HWND, w: i32, h: i32) -> bool {
    let mut r = RECT::default();
    let kind = unsafe { GetWindowRgnBox(hwnd, &mut r) };
    kind.0 != 0 && r.left == 0 && r.top == CLIP_TOP && r.right == w && r.bottom == h
}
