//! The window the effects play in: on top of everything, and clicks go through it.
use crate::effects::{frame, Area, Effect, Image};
use crate::shot::Shot;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Job {
    /// A window to keep unseen until its picture has arrived, or 0.
    pub real: isize,
    pub shot: Arc<Shot>,
    pub effect: Effect,
    pub arriving: bool,
    pub ms: u32,
}

/// Effects are played one after another on a thread of their own, so events are never kept waiting.
pub fn start() -> Sender<Job> {
    let (tx, rx) = channel::<Job>();
    std::thread::spawn(move || {
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        while let Ok(mut job) = rx.recv() {
            // Many windows minimised at once: only the last is played, not a queue of ghosts.
            while let Ok(newer) = rx.try_recv() {
                job = newer;
            }
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| play(&job)));
        }
    });
    tx
}

/// Keeps a window unseen for as long as it lives, and gives it back even if the effect fails.
struct Unseen(HWND, isize);
impl Unseen {
    fn new(id: isize) -> Option<Unseen> {
        if id == 0 {
            return None;
        }
        unsafe {
            let w = HWND(id as *mut _);
            let ex = GetWindowLongPtrW(w, GWL_EXSTYLE);
            // One that is see-through already has settings of its own that could not be given back.
            if ex as u32 & WS_EX_LAYERED.0 != 0 {
                return None;
            }
            SetWindowLongPtrW(w, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize);
            // Refused for a program with more rights than ours: then it simply shows.
            SetLayeredWindowAttributes(w, COLORREF(0), 0, LWA_ALPHA).ok()?;
            Some(Unseen(w, ex))
        }
    }
}
impl Drop for Unseen {
    fn drop(&mut self) {
        unsafe {
            let _ = SetLayeredWindowAttributes(self.0, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(self.0, GWL_EXSTYLE, self.1);
        }
    }
}

fn play(job: &Job) {
    let shot = &job.shot;
    let s = shot.screen;
    // The bar: the middle of the bottom edge of the screen the window is on.
    let target = ((s.left + s.right) as f32 / 2.0, s.bottom as f32 - 28.0);
    let (w, h) = (s.right - s.left, s.bottom - s.top);
    let at = Area { x: shot.at.x - s.left as f32, y: shot.at.y - s.top as f32, ..shot.at };
    let to = (target.0 - s.left as f32, target.1 - s.top as f32);
    let _unseen = Unseen::new(job.real);
    let Some(mut canvas) = Canvas::new(s.left, s.top, w, h) else { return };
    let began = Instant::now();
    let mut out = Image::new(w, h);
    loop {
        let t = (began.elapsed().as_secs_f32() * 1000.0 / job.ms.max(1) as f32).min(1.0);
        frame(&mut out, &shot.image, job.effect, if job.arriving { 1.0 - t } else { t }, at, to);
        canvas.show(&out);
        if t >= 1.0 {
            break;
        }
        unsafe {
            let _ = DwmFlush();
        }
    }
}

struct Canvas {
    window: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    bits: *mut u32,
    place: POINT,
    size: SIZE,
}

impl Canvas {
    fn new(x: i32, y: i32, w: i32, h: i32) -> Option<Canvas> {
        unsafe {
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let window = CreateWindowExW(ex, w!("Static"), w!(""), WS_POPUP, x, y, w, h, None, None, None, None).ok()?;
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
            ReleaseDC(None, screen);
            let Ok(bitmap) = bitmap else {
                let _ = DeleteDC(dc);
                let _ = DestroyWindow(window);
                return None;
            };
            SelectObject(dc, bitmap.into());
            Some(Canvas { window, dc, bitmap, bits: bits.cast(), place: POINT { x, y }, size: SIZE { cx: w, cy: h } })
        }
    }
    fn show(&mut self, image: &Image) {
        unsafe {
            std::ptr::copy_nonoverlapping(image.px.as_ptr(), self.bits, image.px.len());
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, BlendFlags: 0 };
            let _ = UpdateLayeredWindow(self.window, None, Some(&self.place), Some(&self.size), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

/// Windows' own minimize animation would play under ours. Not written to the profile, so signing
/// in again brings it back even if we did not get the chance.
pub fn native_off() {
    set_native(0);
}
/// Back to what the profile says, which we never write.
pub fn native_back() {
    let mut text = [0u16; 8];
    let mut size = size_of_val(&text) as u32;
    let off = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Control Panel\Desktop\WindowMetrics"), w!("MinAnimate"), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size)) }.is_ok() && text[0] == u16::from(b'0');
    set_native(i32::from(!off));
}
fn set_native(on: i32) {
    let mut info = ANIMATIONINFO { cbSize: size_of::<ANIMATIONINFO>() as u32, iMinAnimate: on };
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETANIMATION, info.cbSize, Some((&raw mut info).cast()), SPIF_SENDCHANGE);
    }
}
