//! The few calls into Windows that gpui has no word for. Declared by hand: another version or other features of
//! the `windows` crate would make cargo compile gpui anew.
#![allow(non_snake_case, clippy::upper_case_acronyms)]
use gpui::Window;
use orbit_core::history::day_number;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{cell::Cell, ffi::c_void, os::windows::ffi::OsStringExt, path::PathBuf, ptr::null_mut};

pub type Hwnd = isize;

#[repr(C)]
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn at(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { left: x, top: y, right: x + w, bottom: y + h }
    }
}

#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}

/// How a window stands, for the way back from "maximised".
#[repr(C)]
#[derive(Default)]
struct Placement {
    length: u32,
    flags: u32,
    show: u32,
    least: Point,
    most: Point,
    normal: Rect,
}

#[repr(C)]
#[derive(Default)]
struct Monitor {
    size: u32,
    whole: Rect,
    work: Rect,
    flags: u32,
}

#[repr(C)]
#[derive(Default)]
struct BitmapInfo {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image: u32,
    rest: [u32; 4],
    colours: u32,
}

#[repr(C)]
#[derive(Default)]
struct Memory {
    size: u32,
    faults: u32,
    peak_working_set: usize,
    working_set: usize,
    pools: [usize; 4],
    pagefile: usize,
    peak_pagefile: usize,
    private: usize,
}

/// The name of something in Windows.
#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

#[repr(C)]
#[derive(Default)]
struct Time {
    year: u16,
    month: u16,
    weekday: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    millisecond: u16,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetClientRect(window: Hwnd, rect: *mut Rect) -> i32;
    fn GetWindowRect(window: Hwnd, rect: *mut Rect) -> i32;
    fn ClientToScreen(window: Hwnd, point: *mut Point) -> i32;
    fn SetWindowPos(window: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn ShowWindow(window: Hwnd, how: i32) -> i32;
    fn SetForegroundWindow(window: Hwnd) -> i32;
    fn PrintWindow(window: Hwnd, target: isize, flags: u32) -> i32;
    fn RedrawWindow(window: Hwnd, rect: *const Rect, region: isize, flags: u32) -> i32;
    fn SystemParametersInfoW(action: u32, param: u32, value: *mut c_void, flags: u32) -> i32;
    fn GetCaretBlinkTime() -> u32;
    fn GetDpiForSystem() -> u32;
    fn SendMessageW(window: Hwnd, message: u32, w: usize, l: isize) -> isize;
    fn PostMessageW(window: Hwnd, message: u32, w: usize, l: isize) -> i32;
    fn GetWindowLongPtrW(window: Hwnd, index: i32) -> isize;
    fn SetWindowLongPtrW(window: Hwnd, index: i32, value: isize) -> isize;
    fn GetDC(window: Hwnd) -> isize;
    fn ReleaseDC(window: Hwnd, dc: isize) -> i32;
    fn SetCursor(cursor: isize) -> isize;
    fn IsIconic(window: Hwnd) -> i32;
    fn IsZoomed(window: Hwnd) -> i32;
    fn GetWindowPlacement(window: Hwnd, placement: *mut Placement) -> i32;
    fn SetWindowPlacement(window: Hwnd, placement: *const Placement) -> i32;
    fn MonitorFromRect(rect: *const Rect, otherwise: u32) -> isize;
    fn GetMonitorInfoW(monitor: isize, info: *mut Monitor) -> i32;
    fn EnableWindow(window: Hwnd, on: i32) -> i32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: isize, path: *mut *mut u16) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemFree(memory: *mut c_void);
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: isize) -> isize;
    fn CreateDIBSection(dc: isize, info: *const BitmapInfo, usage: u32, bits: *mut *mut u8, section: isize, offset: u32) -> isize;
    fn SelectObject(dc: isize, object: isize) -> isize;
    fn DeleteObject(object: isize) -> i32;
    fn DeleteDC(dc: isize) -> i32;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(window: Hwnd, attribute: u32, value: *const c_void, size: u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> isize;
    fn AttachConsole(process: u32) -> i32;
    fn GetLocalTime(time: *mut Time);
    fn GetSystemTime(time: *mut Time);
    fn GetCurrentProcess() -> isize;
    fn SetThreadExecutionState(state: u32) -> u32;
    fn GetProcessTimes(process: isize, created: *mut u64, exited: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    fn K32GetProcessMemoryInfo(process: isize, memory: *mut Memory, size: u32) -> i32;
    fn GetUserPreferredUILanguages(flags: u32, count: *mut u32, names: *mut u16, long: *mut u32) -> i32;
}

/// A program with a window gets no console from Windows, and no empty one stands behind it. Started from one, it speaks there.
pub fn console() {
    const OUTPUT: u32 = -11_i32 as u32;
    const OF_THE_PARENT: u32 = u32::MAX;
    // SAFETY: plain calls; without a console the second one only fails. A pipe or a file is left as it is.
    unsafe {
        if matches!(GetStdHandle(OUTPUT), 0 | -1) {
            AttachConsole(OF_THE_PARENT);
        }
    }
}

thread_local! {
    static ARROW_HIDDEN: Cell<bool> = const { Cell::new(false) };
}

/// Hides the arrow of the mouse until it moves: then Windows asks for the arrow again. Only for a window that has it above
/// itself; gpui does the same for somebody who types.
pub fn hide_arrow() {
    ARROW_HIDDEN.set(true);
    // SAFETY: a plain call, 0 is "no arrow".
    unsafe { SetCursor(0) };
}

/// Whether it is hidden; `moved` says that it moves now. For a film, which draws the arrow itself.
pub fn arrow_hidden(moved: bool) -> bool {
    if moved {
        ARROW_HIDDEN.set(false);
    }
    ARROW_HIDDEN.get()
}

/// The window of Windows behind a window of gpui.
pub fn hwnd(window: &Window) -> Option<Hwnd> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

/// Index of the style bits of a window.
const STYLE: i32 = -16;
const NO_SIZE: u32 = 0x1;
const NO_MOVE: u32 = 0x2;
const NO_ORDER: u32 = 0x4;
const NO_ACTIVATE: u32 = 0x10;
const FRAME_CHANGED: u32 = 0x20;
const SHOW: u32 = 0x40;
const TO_BOTTOM: Hwnd = 1;

/// Shows a window that was made hidden. In the background: behind all others and without the keyboard.
pub fn show(window: Hwnd, background: bool) {
    // SAFETY: plain calls with a window of this thread; a window that is gone is only an error code.
    unsafe {
        if background {
            SetWindowPos(window, TO_BOTTOM, 0, 0, 0, 0, NO_SIZE | NO_MOVE | NO_ACTIVATE | SHOW);
        } else {
            const NORMAL: i32 = 1;
            ShowWindow(window, NORMAL);
            SetForegroundWindow(window);
        }
    }
}

/// Shows a hidden window maximised; `normal` is where it goes from there.
pub fn show_maximised(window: Hwnd, normal: Rect) {
    const MAXIMISED: u32 = 3;
    // Windows counts this one place from the corner of what the task bar leaves free.
    let (dx, dy) = monitor(normal).map_or((0, 0), |of| (of.work.left - of.whole.left, of.work.top - of.whole.top));
    let normal = Rect { left: normal.left - dx, top: normal.top - dy, right: normal.right - dx, bottom: normal.bottom - dy };
    let mut placement = Placement { length: size_of::<Placement>() as u32, ..Default::default() };
    // SAFETY: a valid pointer to a WINDOWPLACEMENT that says its size.
    unsafe {
        GetWindowPlacement(window, &mut placement);
        SetWindowPlacement(window, &Placement { show: MAXIMISED, normal, ..placement });
        SetForegroundWindow(window);
    }
}

/// Brings a window of another program to the front, also a minimised one. Windows allows it to whoever was just started.
pub fn fetch(window: Hwnd) {
    const RESTORE: i32 = 9;
    // SAFETY: plain calls; a number that is no window is only an error code.
    unsafe {
        if IsIconic(window) != 0 {
            ShowWindow(window, RESTORE);
        }
        SetForegroundWindow(window);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Normal,
    Maximised,
    /// Minimised, or larger than any window: it fills the whole screen.
    Hidden,
}

pub fn state(window: Hwnd) -> State {
    const CAPTION: isize = 0x00C0_0000;
    // SAFETY: plain calls. On the whole screen gpui takes the caption away.
    unsafe {
        if IsIconic(window) != 0 || GetWindowLongPtrW(window, STYLE) & CAPTION == 0 {
            State::Hidden
        } else if IsZoomed(window) != 0 {
            State::Maximised
        } else {
            State::Normal
        }
    }
}

/// Ignore the hidden startup window, which may already have the maximised bounds.
pub fn ordinary(window: Hwnd) -> bool {
    const VISIBLE: isize = 0x1000_0000;
    // SAFETY: reads the style of the application's own window.
    unsafe { GetWindowLongPtrW(window, STYLE) & VISIBLE != 0 && state(window) == State::Normal }
}

/// The screen this place touches; none when it lies beside all of them.
fn monitor(place: Rect) -> Option<Monitor> {
    let mut info = Monitor { size: size_of::<Monitor>() as u32, ..Default::default() };
    // SAFETY: valid pointers to a RECT and to a MONITORINFO that says its size.
    unsafe {
        let monitor = MonitorFromRect(&place, 0);
        (monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0).then_some(info)
    }
}

/// What the task bar leaves free of the screen that this place touches.
pub fn free_area(place: Rect) -> Option<Rect> {
    monitor(place).map(|monitor| monitor.work)
}

/// The folder "Documents" of this person, wherever it was moved; also when its disk is not there just now. Then the library does not open,
/// and that is the truth: beginning an empty one somewhere else would look as if everything was lost.
pub fn documents() -> PathBuf {
    /// Otherwise there is no answer when the folder cannot be seen.
    const AS_IT_IS_CALLED: u32 = 0x4000;
    const DOCUMENTS: Guid = Guid(0xFDD3_9AD0, 0x238F, 0x46AF, [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7]);
    let mut path: *mut u16 = null_mut();
    // SAFETY: the call gives a text that ends with 0 and belongs to us then; it is freed after it was copied, also when there is none.
    let found = unsafe {
        let answer = SHGetKnownFolderPath(&DOCUMENTS, AS_IT_IS_CALLED, 0, &mut path);
        let found = (answer == 0 && !path.is_null()).then(|| {
            let long = (0..).take_while(|&i| *path.add(i) != 0).count();
            std::ffi::OsString::from_wide(std::slice::from_raw_parts(path, long))
        });
        CoTaskMemFree(path.cast());
        found
    };
    let home = || std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Documents");
    found.filter(|path| !path.is_empty()).map_or_else(home, PathBuf::from)
}

/// The languages in which Windows speaks to this person, the first one first: "ru-RU", "en-US". Empty when it does not say.
pub fn languages() -> Vec<String> {
    const BY_NAME: u32 = 0x8;
    let (mut count, mut long) = (0, 0);
    // SAFETY: without a place for them the call only says how long the names are together.
    if unsafe { GetUserPreferredUILanguages(BY_NAME, &mut count, null_mut(), &mut long) } == 0 {
        return Vec::new();
    }
    let mut names = vec![0_u16; long as usize];
    // SAFETY: the place is as long as the call has asked for, and is told how long it is.
    if unsafe { GetUserPreferredUILanguages(BY_NAME, &mut count, names.as_mut_ptr(), &mut long) } == 0 {
        return Vec::new();
    }
    // One after the other, each with a 0 behind it, and one more at the end.
    names.split(|&unit| unit == 0).filter(|name| !name.is_empty()).map(String::from_utf16_lossy).collect()
}

/// Whether Windows itself resizes the window, throws it to the edges of the screen and maximises it by a double click.
pub fn is_movable(window: Hwnd) -> bool {
    const FRAME_AND_MAXIMISE: isize = 0x0004_0000 | 0x0001_0000;
    // SAFETY: plain call.
    unsafe { GetWindowLongPtrW(window, STYLE) & FRAME_AND_MAXIMISE == FRAME_AND_MAXIMISE }
}

/// Client size in device pixels.
pub fn client(window: Hwnd) -> (i32, i32) {
    let mut rect = Rect::default();
    // SAFETY: a valid pointer to a RECT.
    unsafe { GetClientRect(window, &mut rect) };
    (rect.right, rect.bottom)
}

pub fn outer(window: Hwnd) -> Rect {
    let mut rect = Rect::default();
    // SAFETY: a valid pointer to a RECT.
    unsafe { GetWindowRect(window, &mut rect) };
    rect
}

/// Gives the client area another size in device pixels. Neither moves the window nor brings it to the front:
/// `Window::resize` of gpui does the latter. It may be larger than the screen.
pub fn resize(window: Hwnd, w: i32, h: i32) {
    /// Windows asks the window first and then holds it to the size of the screen.
    const NOT_ASKED: u32 = 0x400;
    let (own, (cw, ch), screen) = (outer(window), client(window), work_area());
    let ask = if w > screen.right - screen.left || h > screen.bottom - screen.top { NOT_ASKED } else { 0 };
    let (w, h) = (w + own.right - own.left - cw, h + own.bottom - own.top - ch);
    // SAFETY: plain call.
    unsafe { SetWindowPos(window, 0, 0, 0, w, h, NO_MOVE | NO_ORDER | NO_ACTIVATE | ask) };
}

pub fn place(window: Hwnd, x: i32, y: i32) {
    // SAFETY: plain call.
    unsafe { SetWindowPos(window, 0, x, y, 0, 0, NO_SIZE | NO_ORDER | NO_ACTIVATE) };
}

/// The part of the main screen that the task bar leaves free.
pub fn work_area() -> Rect {
    const GET_WORK_AREA: u32 = 0x30;
    let mut rect = Rect::default();
    // SAFETY: this action writes one RECT.
    unsafe { SystemParametersInfoW(GET_WORK_AREA, 0, (&raw mut rect).cast(), 0) };
    rect
}

/// Scale of the main screen: 1 for 100 %, 1.5 for 150 %.
pub fn screen_scale() -> f32 {
    // SAFETY: no arguments.
    unsafe { GetDpiForSystem() }.max(96) as f32 / 96.
}

/// Puts a window into the state "maximised" without the front place and the keyboard that Windows gives with it.
/// Only for tests: the way back is `maximised(window, false)`.
pub fn maximised(window: Hwnd, on: bool, normal: Rect) {
    const MAXIMISED: isize = 0x0100_0000;
    let area = work_area();
    // SAFETY: plain calls with a window of this thread.
    unsafe {
        let style = GetWindowLongPtrW(window, STYLE);
        SetWindowLongPtrW(window, STYLE, if on { style | MAXIMISED } else { style & !MAXIMISED });
        // A maximised window hides its frame behind the edges of the screen.
        let r = if on { Rect { left: area.left - 8, top: area.top - 8, right: area.right + 8, bottom: area.bottom + 8 } } else { normal };
        SetWindowPos(window, 0, r.left, r.top, r.right - r.left, r.bottom - r.top, NO_ORDER | NO_ACTIVATE | FRAME_CHANGED);
    }
}

pub fn send(window: Hwnd, message: u32, w: usize, l: isize) -> isize {
    // SAFETY: used with messages that carry no pointers.
    unsafe { SendMessageW(window, message, w, l) }
}

/// As the button of Windows does it: everybody is asked and told before.
pub fn close(window: Hwnd) {
    const CLOSE: u32 = 0x10;
    post(window, CLOSE, 0, 0);
}

pub fn post(window: Hwnd, message: u32, w: usize, l: isize) {
    // SAFETY: used with messages that carry no pointers.
    unsafe { PostMessageW(window, message, w, l) };
}

/// Screen coordinates of a point of the client area.
pub fn to_screen(window: Hwnd, x: i32, y: i32) -> (i32, i32) {
    let mut point = Point { x, y };
    // SAFETY: a valid pointer to a POINT.
    unsafe { ClientToScreen(window, &mut point) };
    (point.x, point.y)
}

/// The colour of the hairline that Windows 11 draws around a window: a light one hurts in a dark room, a dark one on paper. What Windows
/// itself draws of the window, its menu and its picture in the task bar, is dark or light like it.
pub fn border(window: Hwnd, rgb: u32) {
    const DARK_MODE: u32 = 20;
    const BORDER: u32 = 34;
    let colour = (rgb & 0xff) << 16 | rgb & 0xff00 | rgb >> 16 & 0xff;
    let dark = u32::from((rgb & 0xff) + (rgb >> 8 & 0xff) + (rgb >> 16 & 0xff) < 3 * 128);
    // SAFETY: both attributes take four bytes; older versions of Windows answer with an error code.
    unsafe {
        DwmSetWindowAttribute(window, DARK_MODE, (&raw const dark).cast(), 4);
        DwmSetWindowAttribute(window, BORDER, (&raw const colour).cast(), 4);
    }
}

fn setting(action: u32) -> Option<u32> {
    let mut value = 0_u32;
    // SAFETY: called with actions that write one DWORD or BOOL.
    (unsafe { SystemParametersInfoW(action, 0, (&raw mut value).cast(), 0) } != 0).then_some(value)
}

/// "Animation effects" in the settings of Windows.
pub fn animations() -> bool {
    const GET_CLIENT_AREA_ANIMATION: u32 = 0x1042;
    setting(GET_CLIENT_AREA_ANIMATION).is_none_or(|on| on != 0)
}

/// Milliseconds between two states of the caret, none when it shall not blink; its width in pixels.
pub fn caret() -> (Option<u32>, u32) {
    const GET_CARET_WIDTH: u32 = 0x2006;
    // SAFETY: no arguments.
    let blink = unsafe { GetCaretBlinkTime() };
    (Some(blink).filter(|&ms| ms > 0 && ms < 10_000), setting(GET_CARET_WIDTH).unwrap_or(1).clamp(1, 20))
}

/// Lets the window draw a frame now, if there is something new. Windows asks a window that is covered by others only four
/// times a second.
pub fn paint(window: Hwnd) {
    const INVALIDATE: u32 = 0x1;
    const UPDATE_NOW: u32 = 0x100;
    // SAFETY: no pointers are given.
    unsafe { RedrawWindow(window, std::ptr::null(), 0, INVALIDATE | UPDATE_NOW) };
}

/// What the window shows at this moment, BGRA from the top; works also when other windows cover it.
pub fn picture(window: Hwnd) -> Option<(u32, u32, Vec<u8>)> {
    const WITH_CONTENT_OF_GPU: u32 = 2;
    let (rect, (cw, ch)) = (outer(window), client(window));
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if w <= 0 || h <= 0 || cw <= 0 || ch <= 0 {
        return None;
    }
    let (x, y) = to_screen(window, 0, 0);
    let (dx, dy) = ((x - rect.left).max(0), (y - rect.top).max(0));
    let info = BitmapInfo { size: 40, width: w, height: -h, planes: 1, bits: 32, ..Default::default() };
    // SAFETY: the bitmap has w * h * 4 bytes that live until DeleteObject; every handle is given back.
    unsafe {
        let screen = GetDC(0);
        let dc = CreateCompatibleDC(screen);
        let mut bits: *mut u8 = null_mut();
        let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, 0, 0);
        let mut out = None;
        if bitmap != 0 && !bits.is_null() {
            let before = SelectObject(dc, bitmap);
            if PrintWindow(window, dc, WITH_CONTENT_OF_GPU) != 0 {
                let all = std::slice::from_raw_parts(bits, (w * h * 4) as usize);
                let row = |line: i32| {
                    let from = (((line + dy) * w + dx) * 4) as usize;
                    &all[from..from + (cw * 4) as usize]
                };
                out = Some((cw as u32, ch as u32, (0..ch).flat_map(row).copied().collect()));
            }
            SelectObject(dc, before);
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        ReleaseDC(0, screen);
        out
    }
}

/// A window whose pictures go into a film takes no mouse of a person who works on this computer, and the computer does not go to sleep.
pub fn filmed(window: Hwnd, on: bool) {
    const LASTS: u32 = 0x8000_0000;
    const SYSTEM: u32 = 0x1;
    // SAFETY: plain calls. What is asked of the computer ends with the process.
    unsafe {
        EnableWindow(window, i32::from(!on));
        SetThreadExecutionState(if on { LASTS | SYSTEM } else { LASTS });
    }
}

/// The screen stays on while somebody reads without touching anything; what Windows does with it afterwards is its own affair again. From
/// the main thread. A play in the background keeps nobody's screen lit.
pub fn keep_lit(on: bool) {
    const LASTS: u32 = 0x8000_0000;
    const SCREEN: u32 = 0x2;
    thread_local! {
        static LIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if LIT.replace(on) != on && !crate::start::is_alone() {
        // SAFETY: a plain call. What is asked of the computer ends with the process.
        unsafe { SetThreadExecutionState(if on { LASTS | SCREEN } else { LASTS }) };
    }
}

/// Year, month, day, hour, minute and second of the clock on the wall, also in a play that pretends another evening.
pub fn wall_clock() -> [u16; 6] {
    let mut time = Time::default();
    // SAFETY: a valid pointer.
    unsafe { GetLocalTime(&mut time) };
    [time.year, time.month, time.day, time.hour, time.minute, time.second]
}

/// Age of the process and its processor time, both in milliseconds.
pub fn process_times() -> (f32, f32) {
    let (mut created, mut exited, mut kernel, mut user) = (0, 0, 0, 0);
    // SAFETY: four valid pointers to 64-bit values with the layout of FILETIME.
    if unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) } == 0 {
        return (0., 0.);
    }
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64 / 100);
    let now = unix + 116_444_736_000_000_000;
    (now.saturating_sub(created) as f32 / 1e4, (kernel + user) as f32 / 1e4)
}

/// Seconds that the clock on the wall is ahead of UTC.
pub fn ahead_of_utc() -> i64 {
    let (mut local, mut utc) = (Time::default(), Time::default());
    // SAFETY: both calls only fill the structure they are given, which has the layout of SYSTEMTIME.
    unsafe {
        GetLocalTime(&mut local);
        GetSystemTime(&mut utc);
    }
    let minutes = |t: &Time| {
        let date = u32::from(t.year) * 10_000 + u32::from(t.month) * 100 + u32::from(t.day);
        i64::from(day_number(date).unwrap_or(0)) * 1440 + i64::from(t.hour) * 60 + i64::from(t.minute)
    };
    // The minute may turn between the two calls; zones are whole quarters of an hour.
    ((minutes(&local) - minutes(&utc)) as f64 / 15.).round() as i64 * 900
}

/// Memory of the process in megabytes: in RAM now, the most so far, private.
pub fn memory() -> (f32, f32, f32) {
    let mut memory = Memory::default();
    let size = size_of::<Memory>() as u32;
    memory.size = size;
    // SAFETY: a valid pointer to a structure of this size.
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut memory, size) };
    let mb = |bytes: usize| bytes as f32 / 1_048_576.;
    (mb(memory.working_set), mb(memory.peak_working_set), mb(memory.private))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_documents_are_a_folder() {
        assert!(documents().is_dir(), "{}", documents().display());
    }

    #[test]
    fn windows_speaks_some_language() {
        let names = languages();
        assert!(!names.is_empty() && names.iter().all(|name| name.len() >= 2 && name.is_ascii() && !name.contains('\0')), "{names:?}");
    }

    #[test]
    fn the_zone_is_a_real_one() {
        assert!((-12 * 3600..=14 * 3600).contains(&ahead_of_utc()) && ahead_of_utc() % 900 == 0);
    }
}
