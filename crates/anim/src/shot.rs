//! Pictures of windows, taken while they are on screen, since a closed one can no longer be asked.
use crate::effects::{Area, Image};
use std::sync::Arc;
use windows::core::BOOL;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::*;

/// How many windows are remembered; the oldest goes first.
const KEPT: usize = 12;

pub struct Shot {
    pub image: Image,
    /// Where it stood, in screen pixels.
    pub at: Area,
    /// The screen it stood on.
    pub screen: RECT,
}

#[derive(Default)]
pub struct Shots(Vec<(isize, Arc<Shot>)>);

impl Shots {
    pub fn take(&mut self, window: HWND) -> Option<Arc<Shot>> {
        let shot = Arc::new(take(window)?);
        self.remove(window.0 as isize);
        self.0.push((window.0 as isize, shot.clone()));
        if self.0.len() > KEPT {
            self.0.remove(0);
        }
        Some(shot)
    }
    pub fn get(&self, id: isize) -> Option<Arc<Shot>> {
        self.0.iter().find(|s| s.0 == id).map(|s| s.1.clone())
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn remove(&mut self, id: isize) -> Option<Arc<Shot>> {
        let i = self.0.iter().position(|s| s.0 == id)?;
        Some(self.0.remove(i).1)
    }
}

/// Ordinary windows of programs only: no menus, no parts of the shell, and no games over the whole screen.
fn ordinary(window: HWND) -> bool {
    unsafe {
        if window.is_invalid() || !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() || IsHungAppWindow(window).as_bool() {
            return false;
        }
        // Our own panels are drawn by us, and asking one for its picture would wait on the thread that asks.
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        let style = GetWindowLongPtrW(window, GWL_STYLE) as u32;
        let ex = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW.0 != 0 || style & WS_CHILD.0 != 0 || style & (WS_CAPTION.0 | WS_THICKFRAME.0 | WS_MINIMIZEBOX.0) == 0 {
            return false;
        }
        let mut cloaked = BOOL(0);
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<BOOL>() as u32);
        let mut name = [0u16; 64];
        let n = GetClassNameW(window, &mut name) as usize;
        let name = String::from_utf16_lossy(&name[..n]);
        !cloaked.as_bool() && !matches!(name.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}

fn take(window: HWND) -> Option<Shot> {
    if !ordinary(window) {
        return None;
    }
    unsafe {
        let (mut whole, mut seen) = (RECT::default(), RECT::default());
        GetWindowRect(window, &mut whole).ok()?;
        DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut seen).cast(), size_of::<RECT>() as u32).ok()?;
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            return None;
        }
        let screen = info.rcMonitor;
        let full = seen.left <= screen.left && seen.top <= screen.top && seen.right >= screen.right && seen.bottom >= screen.bottom;
        let (ww, wh) = (whole.right - whole.left, whole.bottom - whole.top);
        let (w, h) = (seen.right - seen.left, seen.bottom - seen.top);
        if full || w < 120 || h < 80 || ww > 8192 || wh > 8192 {
            return None;
        }
        let all = picture(window, ww, wh)?;
        // The window is larger than what is seen of it: the rest is the invisible resizing edge.
        let (dx, dy) = (seen.left - whole.left, seen.top - whole.top);
        let mut image = Image::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let (u, v) = (x + dx, y + dy);
                if u >= 0 && v >= 0 && u < ww && v < wh {
                    image.px[(y * w + x) as usize] = all.px[(v * ww + u) as usize] | 0xff00_0000;
                }
            }
        }
        if !IsZoomed(window).as_bool() {
            image.round(8);
        }
        Some(Shot { image, at: Area { x: seen.left as f32, y: seen.top as f32, w: w as f32, h: h as f32 }, screen })
    }
}

fn picture(window: HWND, w: i32, h: i32) -> Option<Image> {
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        ReleaseDC(None, screen);
        let done = bitmap.ok().and_then(|bitmap| {
            let old = SelectObject(dc, bitmap.into());
            // 2: draw what the screen shows, also for windows drawn by the graphics card.
            let ok = PrintWindow(window, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
            let image = ok.then(|| Image { w, h, px: std::slice::from_raw_parts(bits.cast::<u32>(), (w * h) as usize).to_vec() });
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
            image
        });
        let _ = DeleteDC(dc);
        done
    }
}
