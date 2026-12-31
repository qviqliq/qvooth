//! Window animations drawn from outside. Nothing is put into other programs: the picture of the
//! window in front is taken while it is on screen, and the effect plays in a window of our own.
//! The idea and the effects follow the Windhawk mod "Windows Animations" by ReDrag (MIT).

mod effects;
mod shot;
mod stage;

use effects::Effect;
use qvooth_core::config::{Animations, Pace};
use std::cell::RefCell;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::{RegDeleteKeyValueW, HKEY_CURRENT_USER};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How often the window in front is looked at again.
const LOOK_MS: u32 = 500;
const NEWS: u32 = WM_APP + 1;

/// The thread that watches windows and plays their effects.
pub struct Animator {
    tell: Sender<Animations>,
    thread: u32,
    join: Option<JoinHandle<()>>,
}

impl Animator {
    pub fn start() -> Animator {
        let (tell, told) = channel();
        let (ready, is_ready) = channel();
        let join = std::thread::spawn(move || watch(told, ready));
        Animator { tell, thread: is_ready.recv().unwrap_or(0), join: Some(join) }
    }
    pub fn apply(&self, settings: &Animations) {
        let _ = self.tell.send(settings.clone());
        unsafe {
            let _ = PostThreadMessageW(self.thread, NEWS, WPARAM(0), LPARAM(0));
        }
    }
    /// Ends the thread; Windows' own animations are given back before this returns.
    pub fn stop(mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Asks a copy that runs as its own program to leave, under either of its names. True if there was one.
pub fn retire_standalone() -> bool {
    let mut any = false;
    for name in [w!("QvoothMotion"), w!("QvoosthMotion")] {
        unsafe {
            let Ok(window) = FindWindowW(name, None) else { continue };
            let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
            for _ in 0..100 {
                if !IsWindow(Some(window)).as_bool() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Run"), name);
            any = true;
        }
    }
    any
}

struct Watch {
    settings: Animations,
    shots: shot::Shots,
    jobs: Sender<stage::Job>,
    /// Alt+Tab has just ended; the next window in front was chosen there.
    switched: bool,
}

thread_local! {
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Watch) -> R) -> Option<R> {
    WATCH.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

fn watch(told: Receiver<Animations>, ready: Sender<u32>) {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // Makes the message queue, so that nothing posted to us is lost.
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        let _ = ready.send(GetCurrentThreadId());
        WATCH.set(Some(Watch { settings: Animations::default(), shots: Default::default(), jobs: stage::start(), switched: false }));
        let mut hooks: Vec<HWINEVENTHOOK> = Vec::new();
        let mut timer = 0;
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            match m.message {
                NEWS => {
                    let Some(settings) = told.try_iter().last() else { continue };
                    let on = settings.on;
                    with(|w| w.settings = settings);
                    if on && hooks.is_empty() {
                        stage::native_off();
                        for (from, to) in [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_SWITCHEND, EVENT_SYSTEM_SWITCHEND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE)] {
                            hooks.push(SetWinEventHook(from, to, None, Some(event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS));
                        }
                        timer = SetTimer(None, 0, LOOK_MS, None);
                    } else if !on && !hooks.is_empty() {
                        rest(&mut hooks, timer);
                    }
                }
                WM_TIMER => {
                    with(|w| w.shots.take(GetForegroundWindow()));
                }
                _ => {
                    DispatchMessageW(&m);
                }
            }
        }
        if !hooks.is_empty() {
            rest(&mut hooks, timer);
        }
    }
}

fn rest(hooks: &mut Vec<HWINEVENTHOOK>, timer: usize) {
    unsafe {
        for h in hooks.drain(..) {
            let _ = UnhookWinEvent(h);
        }
        let _ = KillTimer(None, timer);
    }
    with(|w| w.shots.clear());
    stage::native_back();
}

unsafe extern "system" fn event(_: HWINEVENTHOOK, event: u32, window: HWND, object: i32, child: i32, _: u32, _: u32) {
    if window.is_invalid() || object != OBJID_WINDOW.0 || child != 0 {
        return;
    }
    let id = window.0 as isize;
    with(|w| match event {
        EVENT_SYSTEM_FOREGROUND => {
            let switched = std::mem::take(&mut w.switched);
            if let Some(s) = w.shots.take(window) {
                if switched && w.settings.switch {
                    play(w, id, s, Effect::Pop, true);
                }
            }
        }
        EVENT_SYSTEM_SWITCHEND => w.switched = true,
        EVENT_SYSTEM_MINIMIZESTART if w.settings.minimize => {
            if let Some(s) = w.shots.get(id) {
                play(w, id, s, Effect::Fold(w.settings.fold), false);
            }
        }
        EVENT_SYSTEM_MINIMIZEEND if w.settings.restore => {
            if let Some(s) = w.shots.get(id) {
                play(w, id, s, Effect::Fold(w.settings.fold), true);
            }
        }
        EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE => {
            // Hidden but alive is a program going to the notification area.
            if event == EVENT_OBJECT_HIDE && !w.settings.tray {
                return;
            }
            if let Some(s) = w.shots.remove(id) {
                if w.settings.close && !unsafe { IsIconic(window) }.as_bool() {
                    play(w, 0, s, Effect::Gone(w.settings.gone), false);
                }
            }
        }
        _ => {}
    });
}

/// The times of the original: 360 ms to the bar, 630 ms to close, 200 ms to switch.
fn duration(effect: Effect, pace: Pace) -> u32 {
    let usual = match effect {
        Effect::Fold(_) => 360,
        Effect::Gone(_) => 630,
        Effect::Pop => 200,
    };
    usual * match pace {
        Pace::Fast => 7,
        Pace::Usual => 10,
        Pace::Slow => 16,
    } / 10
}

/// `real` is the window to hide while its picture arrives, or 0.
fn play(w: &Watch, real: isize, shot: Arc<shot::Shot>, effect: Effect, arriving: bool) {
    let ms = duration(effect, w.settings.pace);
    let _ = w.jobs.send(stage::Job { real: if arriving { real } else { 0 }, shot, effect, arriving, ms });
}
