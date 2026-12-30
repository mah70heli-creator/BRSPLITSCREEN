#![allow(non_snake_case)]
#![allow(static_mut_refs)]

use core::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::thread;

pub static SPLIT_SCREEN_ENABLED: AtomicBool = AtomicBool::new(true);
pub static SPLIT_SCREEN_LAYOUT: AtomicU8 = AtomicU8::new(0); // 0 = horizontal, 1 = vertical
pub static START_REQUESTED: AtomicBool = AtomicBool::new(false);
static THREAD_STARTED: AtomicBool = AtomicBool::new(false);

type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HMENU = *mut c_void;
type HBRUSH = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type WNDPROC = Option<unsafe extern "system" fn(HWND, u32, usize, isize) -> isize>;

const WS_OVERLAPPED: u32 = 0x00000000;
const WS_CAPTION: u32 = 0x00C00000;
const WS_SYSMENU: u32 = 0x00080000;
const WS_CHILD: u32 = 0x40000000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_TABSTOP: u32 = 0x00010000;
const WS_EX_TOPMOST: u32 = 0x00000008;
const WS_EX_TOOLWINDOW: u32 = 0x00000080;
const BS_PUSHBUTTON: u32 = 0x00000000;
const BS_AUTOCHECKBOX: u32 = 0x00000003;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const WM_CREATE: u32 = 0x0001;
const WM_CLOSE: u32 = 0x0010;
const WM_COMMAND: u32 = 0x0111;
const WM_DESTROY: u32 = 0x0002;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_CHECKED: usize = 1;
const BST_UNCHECKED: usize = 0;
const PM_REMOVE: u32 = 0x0001;
const VK_F8: i32 = 0x77;

const IDC_ENABLE: usize = 1001;
const IDC_LAYOUT: usize = 1002;
const IDC_APPLY: usize = 1003;
const IDC_CLOSE: usize = 1004;

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: HWND,
    message: u32,
    wParam: usize,
    lParam: isize,
    time: u32,
    pt: Point,
    lPrivate: u32,
}

#[repr(C)]
struct WndClassW {
    style: u32,
    lpfnWndProc: WNDPROC,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: *const u16,
    lpszClassName: *const u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    fn Sleep(milliseconds: u32);
    fn OutputDebugStringW(text: *const u16);
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WndClassW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: HWND,
        menu: HMENU,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize;
    fn ShowWindow(hwnd: HWND, command: i32) -> i32;
    fn UpdateWindow(hwnd: HWND) -> i32;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
    fn IsWindowVisible(hwnd: HWND) -> i32;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn PeekMessageW(msg: *mut Msg, hwnd: HWND, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn SendMessageW(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize;
    fn GetDlgItem(hwnd: HWND, id: i32) -> HWND;
    fn SetWindowTextW(hwnd: HWND, text: *const u16) -> i32;
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(core::iter::once(0)).collect()
}

unsafe fn add_control(
    parent: HWND,
    class: &str,
    caption: &str,
    style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    id: usize,
    instance: HINSTANCE,
) -> HWND {
    let class_name = wide(class);
    let text = wide(caption);
    CreateWindowExW(
        0,
        class_name.as_ptr(),
        text.as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        x,
        y,
        width,
        height,
        parent,
        id as HMENU,
        instance,
        core::ptr::null_mut(),
    )
}

unsafe extern "system" fn overlay_proc(
    hwnd: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        WM_CREATE => {
            let instance = GetModuleHandleW(core::ptr::null());
            add_control(hwnd, "STATIC", "LOCAL SPLIT SCREEN", 0, 24, 18, 390, 34, 0, instance);
            add_control(hwnd, "STATIC", "PLAYER 1  |  KEYBOARD + MOUSE", 0, 28, 66, 390, 24, 0, instance);
            add_control(hwnd, "STATIC", "PLAYER 2  |  FIRST CONNECTED GAMEPAD", 0, 28, 94, 390, 24, 0, instance);
            add_control(
                hwnd,
                "BUTTON",
                "Enable split screen in standalone matches",
                BS_AUTOCHECKBOX | WS_TABSTOP,
                28,
                142,
                390,
                30,
                IDC_ENABLE,
                instance,
            );
            let check = if SPLIT_SCREEN_ENABLED.load(Ordering::SeqCst) {
                BST_CHECKED
            } else {
                BST_UNCHECKED
            };
            let checkbox = GetDlgItem(hwnd, IDC_ENABLE as i32);
            SendMessageW(checkbox, BM_SETCHECK, check, 0);

            let layout = if SPLIT_SCREEN_LAYOUT.load(Ordering::SeqCst) == 0 {
                "Layout: Horizontal (top / bottom)"
            } else {
                "Layout: Vertical (left / right)"
            };
            add_control(
                hwnd,
                "BUTTON",
                layout,
                BS_PUSHBUTTON | WS_TABSTOP,
                28,
                188,
                390,
                34,
                IDC_LAYOUT,
                instance,
            );
            add_control(
                hwnd,
                "STATIC",
                "F8 toggles this panel. Apply, then start a standalone Quick Game.",
                0,
                28,
                240,
                390,
                36,
                0,
                instance,
            );
            add_control(hwnd, "BUTTON", "Apply", BS_PUSHBUTTON | WS_TABSTOP, 230, 286, 88, 32, IDC_APPLY, instance);
            add_control(hwnd, "BUTTON", "Close", BS_PUSHBUTTON | WS_TABSTOP, 330, 286, 88, 32, IDC_CLOSE, instance);
            0
        }
        WM_COMMAND => {
            let id = wparam & 0xffff;
            match id {
                IDC_ENABLE => {
                    let checkbox = GetDlgItem(hwnd, IDC_ENABLE as i32);
                    let checked = SendMessageW(checkbox, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                    SPLIT_SCREEN_ENABLED.store(checked, Ordering::SeqCst);
                }
                IDC_LAYOUT => {
                    let next = if SPLIT_SCREEN_LAYOUT.load(Ordering::SeqCst) == 0 { 1 } else { 0 };
                    SPLIT_SCREEN_LAYOUT.store(next, Ordering::SeqCst);
                    let label = if next == 0 {
                        wide("Layout: Horizontal (top / bottom)")
                    } else {
                        wide("Layout: Vertical (left / right)")
                    };
                    let button = GetDlgItem(hwnd, IDC_LAYOUT as i32);
                    SetWindowTextW(button, label.as_ptr());
                }
                IDC_APPLY => {
                    let checkbox = GetDlgItem(hwnd, IDC_ENABLE as i32);
                    let checked = SendMessageW(checkbox, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                    SPLIT_SCREEN_ENABLED.store(checked, Ordering::SeqCst);
                    if checked {
                        START_REQUESTED.store(true, Ordering::SeqCst);
                    } else {
                        START_REQUESTED.store(false, Ordering::SeqCst);
                    }
                    ShowWindow(hwnd, SW_HIDE);
                }
                IDC_CLOSE => {
                    ShowWindow(hwnd, SW_HIDE);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_DESTROY => 0,
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn create_overlay(instance: HINSTANCE) -> HWND {
    let class_name = wide("BrickRigsSplitScreenF8Window");
    let title = wide("Brick Rigs - Split Screen");
    let class = WndClassW {
        style: 0,
        lpfnWndProc: Some(overlay_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: core::ptr::null_mut(),
        hCursor: core::ptr::null_mut(),
        hbrBackground: 6usize as HBRUSH, // COLOR_WINDOW + 1
        lpszMenuName: core::ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };
    RegisterClassW(&class);

    CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
        120,
        120,
        470,
        370,
        core::ptr::null_mut(),
        core::ptr::null_mut(),
        instance,
        core::ptr::null_mut(),
    )
}

unsafe fn menu_thread() {
    let instance = GetModuleHandleW(core::ptr::null());
    let hwnd = create_overlay(instance);
    if hwnd.is_null() {
        let message = wide("Brick Rigs Split Screen: F8 window creation failed.");
        OutputDebugStringW(message.as_ptr());
        return;
    }

    let mut was_down = false;
    loop {
        let down = (GetAsyncKeyState(VK_F8) as u16 & 0x8000) != 0;
        if down && !was_down {
            if IsWindowVisible(hwnd) != 0 {
                ShowWindow(hwnd, SW_HIDE);
            } else {
                ShowWindow(hwnd, SW_SHOW);
                UpdateWindow(hwnd);
                SetForegroundWindow(hwnd);
            }
        }
        was_down = down;

        let mut msg = core::mem::MaybeUninit::<Msg>::zeroed();
        while PeekMessageW(msg.as_mut_ptr(), core::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            let msg = msg.assume_init();
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Sleep(12);
    }
}

pub fn start_f8_menu() {
    if THREAD_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Err(error) = thread::Builder::new()
        .name("brickrigs-splitscreen-f8".to_string())
        .spawn(|| unsafe { menu_thread() })
    {
        THREAD_STARTED.store(false, Ordering::SeqCst);
        let message = wide(&format!("Brick Rigs Split Screen: failed to start F8 menu thread: {error}"));
        unsafe { OutputDebugStringW(message.as_ptr()); }
    }
}
