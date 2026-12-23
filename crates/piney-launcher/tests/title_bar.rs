//! The launcher's title bar on Windows, worked with the mouse: dragged,
//! double clicked, and each button pressed, on the real window. Which part
//! of the bar a press lands on is settled between Windows and GPUI there
//! (`frame.rs`), so nothing short of a press on the window shows it.
//! It moves the machine's own pointer: CI runs it (launcher.yml).
#![cfg(windows)]
#![allow(unsafe_code)]

use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, mouse_event};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetClientRect, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed,
    SW_RESTORE, SetCursorPos, ShowWindow,
};

/// `frame.rs`'s sizes: the bar's height and a button's width.
const BAR: f32 = 32.;
const BUTTON: f32 = 46.;

/// The launcher, started from a folder of its own, and its window.
struct Launcher {
    process: Child,
    folder: PathBuf,
    window: HWND,
}

impl Drop for Launcher {
    fn drop(&mut self) {
        // Already gone when the test passed; the folder is a scratch one.
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// `f`'s first answer, asked for up to `secs` seconds.
fn wait<T>(secs: u64, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        match f() {
            None if Instant::now() < end => sleep(Duration::from_millis(50)),
            answer => return answer,
        }
    }
}

impl Launcher {
    fn start() -> Launcher {
        // It keeps its files beside itself, so it runs from a copy.
        let folder = std::env::temp_dir().join(format!("piney-title-bar-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("piney-apples.exe");
        std::fs::copy(env!("CARGO_BIN_EXE_piney-apples"), &program).unwrap();
        let process = Command::new(&program).spawn().unwrap();
        let mut launcher = Launcher { process, folder, window: std::ptr::null_mut() };
        let title: Vec<u16> = "piney apples\0".encode_utf16().collect();
        let id = launcher.process.id();
        launcher.window = wait(60, || {
            // SAFETY: `title` ends in a NUL and outlives the call.
            let w = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
            let mut owner = 0;
            // SAFETY: a stale or null window answers 0 and leaves `owner`.
            unsafe { GetWindowThreadProcessId(w, &mut owner) };
            // SAFETY: takes any handle.
            (owner == id && unsafe { IsWindowVisible(w) } != 0).then_some(w)
        })
        .expect("the launcher opened no window");
        sleep(Duration::from_secs(2));
        launcher
    }

    fn rect(&self) -> (i32, i32) {
        let mut r = RECT::default();
        // SAFETY: `r` is a RECT of ours.
        assert_ne!(unsafe { GetWindowRect(self.window, &mut r) }, 0);
        (r.left, r.top)
    }

    fn maximised(&self) -> bool {
        // SAFETY: takes any handle.
        unsafe { IsZoomed(self.window) != 0 }
    }

    fn minimised(&self) -> bool {
        // SAFETY: takes any handle.
        unsafe { IsIconic(self.window) != 0 }
    }

    /// The screen's point in the middle of the bar's height, `x` logical
    /// pixels from the window's left, or from its right when negative.
    fn on_bar(&self, x: f32) -> (i32, i32) {
        let (mut r, mut corner) = (RECT::default(), POINT::default());
        // SAFETY: `r` and `corner` are ours.
        unsafe {
            assert_ne!(GetClientRect(self.window, &mut r), 0);
            assert_ne!(ClientToScreen(self.window, &mut corner), 0);
        }
        // SAFETY: takes any handle.
        let scale = unsafe { GetDpiForWindow(self.window) } as f32 / 96.;
        let from = if x < 0. { r.right as f32 } else { 0. };
        (corner.x + (from + x * scale) as i32, corner.y + (BAR / 2. * scale) as i32)
    }

    /// The middle of the `n`th button from the right.
    fn button(&self, n: u8) -> (i32, i32) {
        self.on_bar(-BUTTON * (f32::from(n) + 0.5))
    }

    /// Waits for `done`, or fails naming what was tried.
    fn expect(&self, what: &str, done: impl Fn(&Launcher) -> bool) {
        assert!(wait(10, || done(self).then_some(())).is_some(), "{what}");
        // Past Windows' double click time, and its animations.
        sleep(Duration::from_millis(800));
    }

    fn ended(&mut self) -> Option<ExitStatus> {
        wait(20, || self.process.try_wait().unwrap())
    }
}

/// Moves the pointer there, and once more a pixel off: Windows asks what is
/// under it before GPUI has seen the first move.
fn point_at((x, y): (i32, i32)) {
    for at in [x - 1, x] {
        // SAFETY: takes any numbers.
        unsafe { SetCursorPos(at, y) };
        sleep(Duration::from_millis(60));
    }
}

fn left(button: u32) {
    // SAFETY: a button's change where the pointer is; no pointer is passed.
    unsafe { mouse_event(button, 0, 0, 0, 0) };
    sleep(Duration::from_millis(60));
}

fn click(at: (i32, i32)) {
    point_at(at);
    left(MOUSEEVENTF_LEFTDOWN);
    left(MOUSEEVENTF_LEFTUP);
}

fn double_click(at: (i32, i32)) {
    click(at);
    left(MOUSEEVENTF_LEFTDOWN);
    left(MOUSEEVENTF_LEFTUP);
}

/// One test, not five: there is one pointer.
#[test]
fn the_title_bar_is_worked_with_the_left_button() {
    // SAFETY: takes a constant; the window's sizes are then real pixels.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let mut launcher = Launcher::start();

    let (before, from) = (launcher.rect(), launcher.on_bar(200.));
    point_at(from);
    left(MOUSEEVENTF_LEFTDOWN);
    for step in 1..=6 {
        point_at((from.0 + 5 * step, from.1 + 4 * step));
    }
    left(MOUSEEVENTF_LEFTUP);
    launcher.expect("a drag on the bar did not move the window", |l| l.rect() != before);

    double_click(launcher.on_bar(200.));
    launcher.expect("a double click on the bar did not maximise", Launcher::maximised);
    double_click(launcher.on_bar(200.));
    launcher.expect("a second double click did not restore", |l| !l.maximised());

    click(launcher.button(1));
    launcher.expect("the maximise button did not maximise", Launcher::maximised);
    click(launcher.button(1));
    launcher.expect("the restore button did not restore", |l| !l.maximised());

    click(launcher.button(2));
    launcher.expect("the minimise button did not minimise", Launcher::minimised);
    // SAFETY: takes any handle.
    unsafe { ShowWindow(launcher.window, SW_RESTORE) };
    launcher.expect("the window did not come back", |l| !l.minimised());

    click(launcher.button(0));
    let end = launcher.ended().expect("the close button did not close the launcher");
    assert!(end.success(), "the launcher closed with {end}");
}
