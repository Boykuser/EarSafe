// Иконка в трее + контекстное меню (совпадает по составу с C#-версией):
//   [Включить/Отключить] [---] [Показать] [Выход]
// Двойной клик по иконке — показать окно.
//
// ВАЖНО: трей создаётся и обслуживается в ОТДЕЛЬНОМ потоке со своим циклом
// сообщений Windows. Причина: показ контекстного меню (TrackPopupMenu) — это
// вложенный модальный цикл, который блокирует поток, где создано меню. Если
// держать трей на главном потоке eframe, открытие меню останавливает цикл
// winit → перерисовка окна (шкала) замирает.
#![allow(dead_code)]

use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder, TrayIconEvent};

use crate::i18n::Lang;

pub enum TrayAction {
    Show,
    ToggleLimiter,
    Exit,
}

/// Команды из UI-потока в поток трея.
enum TrayCmd {
    State { lang: Lang, enabled: bool },
    Suppressing(bool),
}

/// Хэндл трея для UI-потока (сам трей живёт в отдельном потоке).
pub struct Tray {
    tx: Sender<TrayCmd>,
    rx: Receiver<TrayAction>,
}

fn toggle_text(lang: Lang, enabled: bool) -> String {
    lang.t(if enabled { "Disable" } else { "Enable" })
}

impl Tray {
    pub fn new(
        rgba: &[u8],
        active_rgba: &[u8],
        w: u32,
        h: u32,
        lang: Lang,
        enabled: bool,
    ) -> anyhow::Result<Self> {
        let (cmd_tx, cmd_rx) = mpsc::channel::<TrayCmd>();
        let (act_tx, act_rx) = mpsc::channel::<TrayAction>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();

        let idle = rgba.to_vec();
        let active = active_rgba.to_vec();

        thread::Builder::new()
            .name("EarSafe-Tray".to_string())
            .spawn(move || {
                tray_main(
                    &idle, &active, w, h, lang, enabled, cmd_rx, act_tx, ready_tx,
                );
            })
            .map_err(|e| anyhow::anyhow!("не удалось запустить поток трея: {e}"))?;

        // Дождаться фактического создания иконки, чтобы синхронно сообщить об ошибке
        // (иначе при неудаче трея закрытие окна завершало бы программу недоступно).
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                tx: cmd_tx,
                rx: act_rx,
            }),
            Ok(Err(e)) => Err(anyhow::anyhow!(e)),
            Err(e) => Err(anyhow::anyhow!("поток трея не ответил: {e}")),
        }
    }

    /// Обновить тексты меню при смене языка/состояния.
    pub fn apply(&self, lang: Lang, enabled: bool) {
        let _ = self.tx.send(TrayCmd::State { lang, enabled });
    }

    /// Переключить иконку idle/active (активная — когда лимитер фактически давит громкость).
    pub fn set_suppressing(&self, on: bool) {
        let _ = self.tx.send(TrayCmd::Suppressing(on));
    }

    pub fn poll(&self) -> Vec<TrayAction> {
        let mut out = Vec::new();
        while let Ok(a) = self.rx.try_recv() {
            out.push(a);
        }
        out
    }
}

#[allow(clippy::too_many_arguments)]
fn tray_main(
    rgba: &[u8],
    active_rgba: &[u8],
    w: u32,
    h: u32,
    lang: Lang,
    enabled: bool,
    cmd_rx: Receiver<TrayCmd>,
    act_tx: Sender<TrayAction>,
    ready_tx: Sender<Result<(), String>>,
) {
    let icon_idle = match Icon::from_rgba(rgba.to_vec(), w, h) {
        Ok(i) => i,
        Err(e) => {
            let _ = ready_tx.send(Err(e.to_string()));
            return;
        }
    };
    let icon_active = match Icon::from_rgba(active_rgba.to_vec(), w, h) {
        Ok(i) => i,
        Err(e) => {
            let _ = ready_tx.send(Err(e.to_string()));
            return;
        }
    };

    let menu = Menu::new();
    let mi_toggle = CheckMenuItem::new(toggle_text(lang, enabled), true, enabled, None);
    let mi_show = MenuItem::new(lang.t("Show"), true, None);
    let mi_exit = MenuItem::new(lang.t("Exit"), true, None);

    let built = (|| -> anyhow::Result<()> {
        menu.append(&mi_toggle)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&mi_show)?;
        menu.append(&mi_exit)?;
        Ok(())
    })();
    if let Err(e) = built {
        let _ = ready_tx.send(Err(e.to_string()));
        return;
    }

    let id_toggle = mi_toggle.id().clone();
    let id_show = mi_show.id().clone();
    let id_exit = mi_exit.id().clone();

    let tray = match TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("EarSafe")
        .with_icon(icon_idle.clone())
        // Контекстное меню — только по правой кнопке (по ЛКМ не открываем).
        .with_menu_on_left_click(false)
        .build()
    {
        Ok(t) => t,
        Err(e) => {
            let _ = ready_tx.send(Err(e.to_string()));
            return;
        }
    };
    let _ = ready_tx.send(Ok(()));

    let mut suppressing = false;

    loop {
        // Накачать сообщения этого потока — обязательно для приёма щелчков по иконке.
        pump_messages();

        // Команды из UI-потока.
        let disconnected = loop {
            match cmd_rx.try_recv() {
                Ok(TrayCmd::State { lang, enabled }) => {
                    mi_toggle.set_text(toggle_text(lang, enabled));
                    mi_toggle.set_checked(enabled);
                    mi_show.set_text(lang.t("Show"));
                    mi_exit.set_text(lang.t("Exit"));
                }
                Ok(TrayCmd::Suppressing(on)) => {
                    if on != suppressing {
                        suppressing = on;
                        let icon = if on {
                            icon_active.clone()
                        } else {
                            icon_idle.clone()
                        };
                        let _ = tray.set_icon(Some(icon));
                    }
                }
                Err(TryRecvError::Empty) => break false,
                Err(TryRecvError::Disconnected) => break true,
            }
        };
        if disconnected {
            return; // UI-поток завершился — поток трея больше не нужен.
        }

        // События меню/иконки — обратно в UI-поток.
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            let id = ev.id();
            if *id == id_toggle {
                let _ = act_tx.send(TrayAction::ToggleLimiter);
            } else if *id == id_show {
                let _ = act_tx.send(TrayAction::Show);
            } else if *id == id_exit {
                let _ = act_tx.send(TrayAction::Exit);
            }
        }
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::DoubleClick { .. } = ev {
                let _ = act_tx.send(TrayAction::Show);
            }
        }

        thread::sleep(Duration::from_millis(12));
    }
}

/// Неблокирующая накачка очереди сообщений текущего потока.
fn pump_messages() {
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
    };
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
