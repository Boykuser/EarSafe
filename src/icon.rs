// Иконки: app.ico встроена в exe, из неё делаем idle/active (перекрашенную) версии.
#![allow(dead_code)]

pub const APP_ICO: &[u8] = include_bytes!("../app.ico");

/// Цвет активной иконки (совпадает с C#-версией, ActiveRed).
pub const ACTIVE_RED: (u8, u8, u8) = (0xc6, 0x28, 0x28);

/// Декодирует ico и уменьшает до size×size усреднением по площади.
/// Если задан tint — «насыщенные» (цветные) пиксели заменяются на него.
pub fn icon_rgba(size: u32, tint: Option<(u8, u8, u8)>) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory_with_format(APP_ICO, image::ImageFormat::Ico).ok()?;
    let img = img.to_rgba8();
    let (sw, sh) = (img.width(), img.height());
    let src = img.into_raw();
    let out = downscale(&src, sw, sh, size, tint);
    Some((out, size, size))
}

/// Уменьшение с усреднением по площади и premultiplied alpha (как в C# Downscale).
fn downscale(src: &[u8], sw: u32, sh: u32, size: u32, tint: Option<(u8, u8, u8)>) -> Vec<u8> {
    let (swf, shf, sz) = (sw as f64, sh as f64, size as usize);
    let mut dst = vec![0u8; sz * sz * 4];

    for dy in 0..sz {
        let y0 = dy as f64 * shf / sz as f64;
        let y1 = (dy + 1) as f64 * shf / sz as f64;
        let sy0 = y0.floor() as i64;
        let sy1 = y1.ceil() as i64;

        for dx in 0..sz {
            let x0 = dx as f64 * swf / sz as f64;
            let x1 = (dx + 1) as f64 * swf / sz as f64;
            let sx0 = x0.floor() as i64;
            let sx1 = x1.ceil() as i64;

            let (mut sa, mut sr, mut sg, mut sb, mut swt) =
                (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);

            for sy in sy0..sy1 {
                let wy = (y1.min(sy as f64 + 1.0) - y0.max(sy as f64)).max(0.0);
                if wy <= 0.0 || sy < 0 || sy >= sh as i64 {
                    continue;
                }
                for sx in sx0..sx1 {
                    let wx = (x1.min(sx as f64 + 1.0) - x0.max(sx as f64)).max(0.0);
                    if wx <= 0.0 || sx < 0 || sx >= sw as i64 {
                        continue;
                    }
                    let w = wx * wy;
                    let i = ((sy * sw as i64 + sx) * 4) as usize;
                    let a = src[i + 3] as f64 / 255.0;
                    let mut r = src[i] as f64;
                    let mut g = src[i + 1] as f64;
                    let mut b = src[i + 2] as f64;

                    if let Some((tr, tg, tb)) = tint {
                        let mx = r.max(g).max(b);
                        let mn = r.min(g).min(b);
                        if a > 0.0 && mx - mn > 25.0 {
                            r = tr as f64;
                            g = tg as f64;
                            b = tb as f64;
                        }
                    }

                    sa += a * w;
                    sr += r / 255.0 * a * w;
                    sg += g / 255.0 * a * w;
                    sb += b / 255.0 * a * w;
                    swt += w;
                }
            }

            let di = (dy * sz + dx) * 4;
            let alpha = if swt > 0.0 { (sa / swt).min(1.0) } else { 0.0 };
            dst[di + 3] = (alpha * 255.0).round() as u8;
            if sa > 0.0 {
                dst[di] = ((sr / sa).min(1.0) * 255.0).round() as u8;
                dst[di + 1] = ((sg / sa).min(1.0) * 255.0).round() as u8;
                dst[di + 2] = ((sb / sa).min(1.0) * 255.0).round() as u8;
            }
        }
    }

    dst
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_app_ico() {
        let (idle, w, h) = icon_rgba(32, None).expect("idle icon");
        assert_eq!((w, h), (32, 32));
        assert_eq!(idle.len(), 32 * 32 * 4);
        let (active, _, _) = icon_rgba(32, Some(ACTIVE_RED)).expect("active icon");
        assert_eq!(active.len(), idle.len());
        // Активная версия должна отличаться (значит перекраска сработала).
        assert!(idle != active, "tint produced identical pixels");
    }
}
