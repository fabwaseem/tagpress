// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Windows 11 offers its snap layouts only over something that answers "maximise button".
//! A child window, all but invisible, lies over the drawn one and does so. It follows the
//! window's own size messages, and passes hover on to the page.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// The drawn button in CSS pixels: width, height, and its left edge counted from the right.
const SIZE: (i32, i32) = (44, 38);
const FROM_RIGHT: i32 = 88;

type Hover = Box<dyn Fn(bool) + Send + Sync>;
static HOVER: OnceLock<Hover> = OnceLock::new();
static HOT: AtomicBool = AtomicBool::new(false);
static PRESSED: AtomicBool = AtomicBool::new(false);

fn hot(on: bool) {
    if HOT.swap(on, Ordering::Relaxed) != on
        && let Some(f) = HOVER.get()
    {
        f(on);
    }
}

/// Call on the thread that owns the window.
pub fn attach(parent: isize, hover: impl Fn(bool) + Send + Sync + 'static) {
    if HOVER.set(Box::new(hover)).is_err() {
        return;
    }
    let parent = HWND(parent as _);
    // SAFETY: ordinary calls on a window this process owns; both procedures live as long as the program.
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW { lpfnWndProc: Some(button), hInstance: module.into(), lpszClassName: w!("TagpressMaximise"), ..Default::default() };
        RegisterClassW(&class);
        match CreateWindowExW(WS_EX_LAYERED | WS_EX_NOPARENTNOTIFY, w!("TagpressMaximise"), w!(""), WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS, 0, 0, 1, 1, Some(parent), None, Some(module.into()), None) {
            Ok(child) => {
                let _ = SetLayeredWindowAttributes(child, COLORREF(0), 1, LWA_ALPHA);
                place(parent, child);
                let _ = SetWindowSubclass(parent, Some(follow), 0x5447, child.0 as usize);
            }
            Err(e) => tracing::warn!("no snap layouts: {e}"),
        }
    }
}

/// # Safety
/// Both windows must be alive.
unsafe fn place(parent: HWND, child: HWND) {
    let mut r = RECT::default();
    unsafe {
        if GetClientRect(parent, &mut r).is_ok() {
            let px = |v: i32| v * GetDpiForWindow(parent) as i32 / 96;
            let _ = SetWindowPos(child, Some(HWND_TOP), r.right - px(FROM_RIGHT), 0, px(SIZE.0), px(SIZE.1), SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}

unsafe extern "system" fn follow(parent: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, child: usize) -> LRESULT {
    unsafe {
        let r = DefSubclassProc(parent, msg, wp, lp);
        if matches!(msg, WM_SIZE | WM_DPICHANGED) {
            place(parent, HWND(child as _));
        }
        r
    }
}

unsafe extern "system" fn button(me: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => return LRESULT(HTMAXBUTTON as isize),
            WM_NCMOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: me, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                hot(true);
            }
            WM_NCMOUSELEAVE => {
                hot(false);
                PRESSED.store(false, Ordering::Relaxed);
            }
            // Kept from Windows, which would draw its own old button here.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                PRESSED.store(true, Ordering::Relaxed);
                return LRESULT(0);
            }
            WM_NCLBUTTONUP => {
                if PRESSED.swap(false, Ordering::Relaxed)
                    && let Ok(p) = GetParent(me)
                {
                    let _ = ShowWindowAsync(p, if IsZoomed(p).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
                }
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(me, msg, wp, lp)
    }
}
