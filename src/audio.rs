// Аудио-движок на WASAPI: пиковые уровни по каналам + лимитер (управление громкостью эндпоинта).
#![allow(dead_code)]

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use wasapi::{DeviceEnumerator, Direction, initialize_mta};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::System::Com::CLSCTX_ALL;

const MAX_ATTENUATION_DB: f64 = -40.0;

/// Общее состояние между аудио-потоком и UI.
pub struct Shared {
    pub db_l: f64,
    pub db_r: f64,
    pub gain_db: f64,
    pub enabled: bool,
    pub threshold_db: f64,
    pub release_ms: f64,
    pub device_name: String,
    pub status: String,
    /// Громкость эндпоинта ДО включения лимитера — на неё возвращаемся при
    /// выключении лимитера и при выходе из программы.
    pub base_volume: f64,
    /// Запрос от UI-потока: вернуть исходную громкость и завершить аудио-поток.
    pub stop_audio: bool,
    /// Аудио-поток подтвердил, что громкость возвращена (можно выходить).
    pub restore_done: bool,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            db_l: -120.0,
            db_r: -120.0,
            gain_db: 0.0,
            enabled: false,
            threshold_db: -7.0,
            release_ms: 50.0,
            device_name: String::new(),
            status: String::new(),
            base_volume: 0.0,
            stop_audio: false,
            restore_done: false,
        }
    }
}

/// Блокирует общий мьютекс, игнорируя «отравление»: паника в другом потоке не
/// должна ронять аудио-поток или интерфейс — данные при этом остаются целыми.
pub fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn amp_to_db(a: f32) -> f64 {
    if a > 1e-6 {
        (20.0 * (a as f64).log10()).clamp(-120.0, 0.0)
    } else {
        -120.0
    }
}

/// Запускает аудио-поток. При разрыве устройства поток автоматически пересоздаёт движок.
pub fn spawn(shared: Arc<Mutex<Shared>>, ctx: eframe::egui::Context) {
    thread::Builder::new()
        .name("EarSafe-Audio".to_string())
        .spawn(move || {
            let _ = initialize_mta();
            loop {
                // Выход: UI-поток запросил вернуть громкость и остановить поток.
                if lock(&shared).stop_audio {
                    break;
                }
                if let Err(e) = run_engine(&shared, &ctx) {
                    let mut s = lock(&shared);
                    s.status = format!("{e}");
                    s.db_l = -120.0;
                    s.db_r = -120.0;
                    s.gain_db = 0.0;
                }
                ctx.request_repaint();
                thread::sleep(Duration::from_millis(1000));
            }
        })
        .ok();
}

fn run_engine(shared: &Arc<Mutex<Shared>>, ctx: &eframe::egui::Context) -> anyhow::Result<()> {
    let enumerator = DeviceEnumerator::new()?;
    let device = enumerator.get_default_device(Direction::Render)?;
    let meter = device.get_audiometerinformation()?;

    let name = device
        .get_friendlyname()
        .unwrap_or_else(|_| "Default device".to_string());
    {
        let mut s = lock(shared);
        s.device_name = name;
        s.status.clear();
    }

    let volume: IAudioEndpointVolume = unsafe { device.as_immdevice().Activate(CLSCTX_ALL, None)? };

    let mut base_volume = unsafe { volume.GetMasterVolumeLevelScalar()? } as f64;
    let mut gain = 0.0f64;
    let mut last_applied = -1.0f32;
    let mut was_enabled = false;
    let mut tick: u32 = 0;

    loop {
        // Проверяем запрос на выход в самом начале итерации: возвращаем громкость
        // эндпоинта на уровень до лимитера и подтверждаем это UI-потоку.
        {
            let mut s = lock(shared);
            if s.stop_audio {
                let _ = unsafe {
                    volume.SetMasterVolumeLevelScalar(base_volume as f32, std::ptr::null())
                };
                s.restore_done = true;
                return Ok(());
            }
        }

        let (enabled, threshold, release_ms) = {
            let s = lock(shared);
            (s.enabled, s.threshold_db, s.release_ms)
        };

        let peaks = meter.get_channels_peak_values()?;
        let pl = peaks.first().copied().unwrap_or(0.0);
        let pr = peaks.get(1).copied().unwrap_or(pl);
        let db_l = amp_to_db(pl);
        let db_r = amp_to_db(pr);
        let src = db_l.max(db_r);

        if enabled {
            if !was_enabled {
                base_volume = unsafe { volume.GetMasterVolumeLevelScalar()? } as f64;
                gain = 0.0;
                last_applied = -1.0;
                was_enabled = true;
            }

            let target = if src > threshold {
                (threshold - src).max(MAX_ATTENUATION_DB)
            } else {
                0.0
            };

            if target < gain {
                gain = target;
            } else {
                // timer ~10 мс, экспоненциальный возврат
                let coef = (-(10.0) / release_ms.max(1.0)).exp();
                gain = target + (gain - target) * coef;
                if (gain - target).abs() < 0.05 {
                    gain = target;
                }
            }

            let v = (base_volume * 10f64.powf(gain / 20.0)).clamp(0.0, 1.0) as f32;
            if last_applied < 0.0 || (v - last_applied).abs() > 0.002 {
                unsafe { volume.SetMasterVolumeLevelScalar(v, std::ptr::null())? };
                last_applied = v;
            }
        } else {
            if was_enabled {
                let _ = unsafe {
                    volume.SetMasterVolumeLevelScalar(base_volume as f32, std::ptr::null())
                };
                last_applied = base_volume as f32;
                was_enabled = false;
            }
            gain = 0.0;
            if let Ok(v) = unsafe { volume.GetMasterVolumeLevelScalar() } {
                base_volume = v as f64;
            }
        }

        {
            let mut s = lock(shared);
            s.db_l = db_l;
            s.db_r = db_r;
            s.gain_db = gain;
            s.base_volume = base_volume;
        }

        tick = tick.wrapping_add(1);
        if tick.is_multiple_of(3) {
            ctx.request_repaint();
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// Аварийный синхронный возврат громкости на уровень `v` — используется, если
/// аудио-поток не успел подтвердить выход (например, уже завершился). Открывает
/// текущее устройство вывода заново и выставляет сохранённую громкость.
pub fn restore_volume(v: f64) {
    let _ = initialize_mta();
    let result = (|| -> anyhow::Result<()> {
        let enumerator = DeviceEnumerator::new()?;
        let device = enumerator.get_default_device(Direction::Render)?;
        let volume: IAudioEndpointVolume =
            unsafe { device.as_immdevice().Activate(CLSCTX_ALL, None)? };
        unsafe { volume.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0) as f32, std::ptr::null())? };
        Ok(())
    })();
    let _ = result;
}
