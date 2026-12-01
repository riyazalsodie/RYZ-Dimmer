//! Live per-monitor thumbnails for the dashboard cards.
//!
//! Captures the real desktop with GDI, downscales it to a small PNG and returns
//! a data URL the webview can display. The dim overlays set
//! `WDA_EXCLUDEFROMCAPTURE`, so a capture shows the untouched screen and the
//! card's CSS tint previews the dim level instead of double-darkening it.

use std::mem::size_of;

use base64::Engine;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
    SelectObject, SetBrushOrgEx, SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HALFTONE, SRCCOPY,
};

use crate::monitors::MonitorInfo;

const THUMB_WIDTH: i32 = 320;

pub fn capture_monitor(monitor: &MonitorInfo) -> Option<String> {
    let source_width = monitor.width.max(1);
    let source_height = monitor.height.max(1);
    let width = THUMB_WIDTH.min(source_width);
    let height = ((f64::from(width) * f64::from(source_height) / f64::from(source_width))
        .round() as i32)
        .max(1);

    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }

        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        if memory.is_null() || bitmap.is_null() {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            if !memory.is_null() {
                DeleteDC(memory);
            }
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }

        let previous = SelectObject(memory, bitmap);
        SetStretchBltMode(memory, HALFTONE);
        SetBrushOrgEx(memory, 0, 0, std::ptr::null_mut());

        let copied = StretchBlt(
            memory,
            0,
            0,
            width,
            height,
            screen,
            monitor.x,
            monitor.y,
            source_width,
            source_height,
            SRCCOPY,
        );

        // GetDIBits requires the bitmap to be deselected first.
        SelectObject(memory, previous);

        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height; // top-down
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;

        let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
        let lines = GetDIBits(
            memory,
            bitmap,
            0,
            height as u32,
            pixels.as_mut_ptr() as *mut _,
            &mut info,
            DIB_RGB_COLORS,
        );

        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(std::ptr::null_mut(), screen);

        if copied == 0 || lines == 0 {
            return None;
        }

        // GDI hands back BGRA; PNG wants RGBA.
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }

        let mut png_bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, width as u32, height as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().ok()?;
            writer.write_image_data(&pixels).ok()?;
        }

        Some(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png_bytes)
        ))
    }
}
