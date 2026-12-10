use crate::win32::{get_cursor_monitor, MonitorInfo};
use anyhow::{anyhow, Context, Result};
use image::{imageops, ImageFormat, RgbaImage};
use std::io::Cursor;
use xcap::Monitor;

pub struct CapturedScreen {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub monitor: MonitorInfo,
}

pub fn capture_monitor_at_cursor() -> Result<CapturedScreen> {
    let monitor_info = get_cursor_monitor()?;
    let monitors = Monitor::all().context("Không liệt kê được màn hình")?;
    if monitors.is_empty() {
        return Err(anyhow!("Không tìm thấy màn hình nào"));
    }

    let mut chosen = None;
    for mon in &monitors {
        let x = mon.x().unwrap_or(0);
        let y = mon.y().unwrap_or(0);
        let w = mon.width().unwrap_or(0) as i32;
        let h = mon.height().unwrap_or(0) as i32;
        if monitor_info.cursor_x >= x
            && monitor_info.cursor_x < x + w
            && monitor_info.cursor_y >= y
            && monitor_info.cursor_y < y + h
        {
            chosen = Some(mon);
            break;
        }
    }

    let target = chosen.unwrap_or(&monitors[0]);
    let img = target
        .capture_image()
        .context("Không chụp được ảnh màn hình")?;
    let width = img.width();
    let height = img.height();
    let rgba = img.into_raw();

    Ok(CapturedScreen {
        rgba,
        width,
        height,
        monitor: monitor_info,
    })
}

pub fn crop_to_png_bytes(
    rgba: &[u8],
    img_w: u32,
    img_h: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) -> Result<Vec<u8>> {
    if img_w == 0 || img_h == 0 {
        return Err(anyhow!("Ảnh màn hình gốc rỗng"));
    }

    let min_x = x0.min(x1).clamp(0, img_w as i32) as u32;
    let max_x = x0.max(x1).clamp(0, img_w as i32) as u32;
    let min_y = y0.min(y1).clamp(0, img_h as i32) as u32;
    let max_y = y0.max(y1).clamp(0, img_h as i32) as u32;

    let crop_w = max_x.saturating_sub(min_x);
    let crop_h = max_y.saturating_sub(min_y);
    if crop_w < 2 || crop_h < 2 {
        return Err(anyhow!("Vùng chọn quá nhỏ"));
    }

    let full = RgbaImage::from_raw(img_w, img_h, rgba.to_vec())
        .ok_or_else(|| anyhow!("Kích thước buffer RGBA không khớp"))?;
    let sub = imageops::crop_imm(&full, min_x, min_y, crop_w, crop_h).to_image();

    let mut out = Vec::new();
    sub.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .context("Lỗi nén ảnh PNG")?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_handles_reversed_and_out_of_bounds_coords() {
        let w = 10;
        let h = 10;
        let rgba = vec![255u8; (w * h * 4) as usize];
        let png = crop_to_png_bytes(&rgba, w, h, 15, 12, -3, 2).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn crop_rejects_tiny_area() {
        let rgba = vec![255u8; 10 * 10 * 4];
        assert!(crop_to_png_bytes(&rgba, 10, 10, 4, 4, 5, 5).is_err());
    }
}
