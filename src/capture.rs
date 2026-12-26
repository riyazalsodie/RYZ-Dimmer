//! Live per-monitor thumbnails for Full Mode dashboard cards.
//!
//! - Windows: GDI `StretchBlt` straight into BGRA8 `RenderImage` (overlays set
//!   `WDA_EXCLUDEFROMCAPTURE` so thumbnails stay undimmed).
//! - macOS: CoreGraphics `CGDisplay::image` (overlays set `NSWindowSharingNone`).
//!   Returns `None` gracefully when Screen Recording permission is unavailable.
//! - Linux: X11 `GetImage` ZPixmap downsampled to 320px wide. On Wayland (without
//!   a portal prompt) or headless sessions, returns `None` so cards show the clean
//!   stylized preview fallback.

use std::sync::Arc;

use gpui::RenderImage;

use crate::monitors::MonitorInfo;

const THUMB_WIDTH: i32 = 320;

#[cfg(windows)]
pub fn capture_monitor(monitor: &MonitorInfo) -> Option<Arc<RenderImage>> {
    use std::mem::size_of;
    use std::time::Duration;

    use gpui::ImageFrame;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HALFTONE, ReleaseDC, SRCCOPY,
        SelectObject, SetBrushOrgEx, SetStretchBltMode, StretchBlt,
    };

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

        SelectObject(memory, previous);

        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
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

        for pixel in pixels.chunks_exact_mut(4) {
            pixel[3] = 255;
        }

        let frame =
            ImageFrame::from_bgra(width as u32, height as u32, pixels, Duration::ZERO).ok()?;
        Some(Arc::new(RenderImage::from_frames([frame])))
    }
}

#[cfg(target_os = "macos")]
pub fn capture_monitor(monitor: &MonitorInfo) -> Option<Arc<RenderImage>> {
    use std::time::Duration;

    use core_graphics::display::CGDisplay;
    use gpui::ImageFrame;

    let display_id: u32 = monitor.name.strip_prefix("cg:")?.parse().ok()?;
    let display = CGDisplay::new(display_id);
    let image = display.image()?;

    let src_w = image.width() as usize;
    let src_h = image.height() as usize;
    let bytes_per_row = image.bytes_per_row();
    let bpp = (image.bits_per_pixel() / 8) as usize;
    if src_w == 0 || src_h == 0 || bpp < 4 {
        return None;
    }

    let data = image.data();
    let raw = data.bytes();
    let dst_w = (THUMB_WIDTH as usize).min(src_w);
    let dst_h = ((dst_w as f64 * src_h as f64 / src_w as f64).round() as usize).max(1);
    let mut bgra = vec![0u8; dst_w * dst_h * 4];

    for dy in 0..dst_h {
        let sy = dy * src_h / dst_h;
        for dx in 0..dst_w {
            let sx = dx * src_w / dst_w;
            let src_idx = sy * bytes_per_row + sx * bpp;
            if src_idx + 3 >= raw.len() {
                continue;
            }
            let dst_idx = (dy * dst_w + dx) * 4;
            // CoreGraphics default bitmap byte order on little-endian macOS is BGRA.
            bgra[dst_idx] = raw[src_idx];
            bgra[dst_idx + 1] = raw[src_idx + 1];
            bgra[dst_idx + 2] = raw[src_idx + 2];
            bgra[dst_idx + 3] = 255;
        }
    }

    let frame = ImageFrame::from_bgra(dst_w as u32, dst_h as u32, bgra, Duration::ZERO).ok()?;
    Some(Arc::new(RenderImage::from_frames([frame])))
}

#[cfg(target_os = "linux")]
pub fn capture_monitor(monitor: &MonitorInfo) -> Option<Arc<RenderImage>> {
    use std::time::Duration;

    use gpui::ImageFrame;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, ImageFormat};

    // Only capture directly under X11 (avoids Wayland screencast permission dialogs).
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return None;
    }
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let screen = &conn.setup().roots[screen_num];
    let src_w = monitor.width.max(1) as u16;
    let src_h = monitor.height.max(1) as u16;
    let x = monitor.x.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    let y = monitor.y.clamp(i16::MIN as i32, i16::MAX as i32) as i16;

    let reply = conn
        .get_image(ImageFormat::Z_PIXMAP, screen.root, x, y, src_w, src_h, !0)
        .ok()?
        .reply()
        .ok()?;
    if reply.depth < 24 || reply.data.len() < usize::from(src_w) * usize::from(src_h) * 4 {
        return None;
    }

    let dst_w = (THUMB_WIDTH as usize).min(usize::from(src_w));
    let dst_h = ((dst_w as f64 * f64::from(src_h) / f64::from(src_w)).round() as usize).max(1);
    let mut bgra = vec![0u8; dst_w * dst_h * 4];
    let sw = usize::from(src_w);
    let sh = usize::from(src_h);

    for dy in 0..dst_h {
        let sy = dy * sh / dst_h;
        for dx in 0..dst_w {
            let sx = dx * sw / dst_w;
            let src_idx = (sy * sw + sx) * 4;
            let dst_idx = (dy * dst_w + dx) * 4;
            bgra[dst_idx] = reply.data[src_idx];
            bgra[dst_idx + 1] = reply.data[src_idx + 1];
            bgra[dst_idx + 2] = reply.data[src_idx + 2];
            bgra[dst_idx + 3] = 255;
        }
    }

    let frame = ImageFrame::from_bgra(dst_w as u32, dst_h as u32, bgra, Duration::ZERO).ok()?;
    Some(Arc::new(RenderImage::from_frames([frame])))
}
