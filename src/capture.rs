//! Live per-monitor thumbnails for the dashboard cards.
//!
//! Captures the real desktop with GDI and hands the BGRA8 pixels directly to
//! GPUI as a [`RenderImage`]. Because dim overlays set
//! `WDA_EXCLUDEFROMCAPTURE`, captures show the untouched desktop and the card's
//! tinted overlay previews the dim level without double-darkening. No PNG
//! encoding, Base64 encoding, or IPC serialization is needed.

use std::mem::size_of;
use std::sync::Arc;
use std::time::Duration;

use gpui::{ImageFrame, RenderImage};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HALFTONE, ReleaseDC, SRCCOPY,
    SelectObject, SetBrushOrgEx, SetStretchBltMode, StretchBlt,
};

use crate::monitors::MonitorInfo;

const THUMB_WIDTH: i32 = 320;

pub fn capture_monitor(monitor: &MonitorInfo) -> Option<Arc<RenderImage>> {
    let source_width = monitor.width.max(1);
    let source_height = monitor.height.max(1);
    let width = THUMB_WIDTH.min(source_width);
    let height = ((f64::from(width) * f64::from(source_height) / f64::from(source_width)).round()
        as i32)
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

        // GDI returns top-down BGRA8 with undefined alpha; GPUI consumes BGRA8 directly.
        for pixel in pixels.chunks_exact_mut(4) {
            pixel[3] = 255;
        }

        let frame =
            ImageFrame::from_bgra(width as u32, height as u32, pixels, Duration::ZERO).ok()?;
        Some(Arc::new(RenderImage::from_frames([frame])))
    }
}
