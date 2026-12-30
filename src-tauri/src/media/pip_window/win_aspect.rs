use super::constrain_sizing_rect;
use crate::sync::Mutex;
use std::collections::HashMap;
use std::sync::OnceLock;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, GetClientRect, GetWindowRect, SetWindowLongPtrW, GWLP_WNDPROC, WM_NCDESTROY,
    WM_SIZING, WNDPROC,
};

struct Hook {
    prev_proc: isize,
    ratio: f64,
    min_logical_w: f64,
    min_logical_h: f64,
    min_w: i32,
    min_h: i32,
}

fn hooks() -> &'static Mutex<HashMap<isize, Hook>> {
    static HOOKS: OnceLock<Mutex<HashMap<isize, Hook>>> = OnceLock::new();
    HOOKS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn install(window: &tauri::WebviewWindow, ratio: f64, min_w: f64, min_h: f64) {
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let hwnd = HWND(raw_hwnd.0);
    let key = hwnd.0 as isize;
    let min_phys_w = (min_w * scale).round().max(1.0) as i32;
    let min_phys_h = (min_h * scale).round().max(1.0) as i32;
    let prev = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, wnd_proc as *const () as isize) };
    if prev == 0 {
        return;
    }
    if let Ok(mut map) = hooks().lock() {
        map.insert(
            key,
            Hook {
                prev_proc: prev,
                ratio,
                min_logical_w: min_w,
                min_logical_h: min_h,
                min_w: min_phys_w,
                min_h: min_phys_h,
            },
        );
    }
}

pub(super) fn update(
    window: &tauri::WebviewWindow,
    ratio: Option<f64>,
    min_logical: Option<(f64, f64)>,
) {
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let key = raw_hwnd.0 as isize;
    if let Ok(mut map) = hooks().lock() {
        if let Some(hook) = map.get_mut(&key) {
            if let Some(ratio) = ratio {
                hook.ratio = ratio;
            }
            if let Some((min_w, min_h)) = min_logical {
                hook.min_logical_w = min_w;
                hook.min_logical_h = min_h;
            }
            hook.min_w = (hook.min_logical_w * scale).round().max(1.0) as i32;
            hook.min_h = (hook.min_logical_h * scale).round().max(1.0) as i32;
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_DPICHANGED: u32 = 0x02E0;
    crate::isolate::run(|| {
        let key = hwnd.0 as isize;
        if msg == WM_DPICHANGED {
            let dpi = (wparam.0 & 0xFFFF) as f64;
            if dpi > 0.0 {
                let scale = dpi / 96.0;
                if let Ok(mut map) = hooks().lock() {
                    if let Some(hook) = map.get_mut(&key) {
                        hook.min_w = (hook.min_logical_w * scale).round().max(1.0) as i32;
                        hook.min_h = (hook.min_logical_h * scale).round().max(1.0) as i32;
                    }
                }
            }
        }
        let entry = hooks().lock().ok().and_then(|map| {
            map.get(&key)
                .map(|h| (h.prev_proc, h.ratio, h.min_w, h.min_h))
        });
        let Some((prev_proc, ratio, min_w, min_h)) = entry else {
            return LRESULT(0);
        };

        if msg == WM_SIZING && lparam.0 != 0 {
            let rect = &mut *(lparam.0 as *mut RECT);
            let mut win_rect = RECT::default();
            let mut client_rect = RECT::default();
            let (extra_w, extra_h) = if GetWindowRect(hwnd, &mut win_rect).is_ok()
                && GetClientRect(hwnd, &mut client_rect).is_ok()
            {
                (
                    ((win_rect.right - win_rect.left) - (client_rect.right - client_rect.left))
                        .max(0),
                    ((win_rect.bottom - win_rect.top) - (client_rect.bottom - client_rect.top))
                        .max(0),
                )
            } else {
                (0, 0)
            };
            let (l, t, r, b) = constrain_sizing_rect(
                (rect.left, rect.top, rect.right, rect.bottom),
                wparam.0 as u32,
                ratio,
                extra_w,
                extra_h,
                min_w,
                min_h,
            );
            rect.left = l;
            rect.top = t;
            rect.right = r;
            rect.bottom = b;
            return LRESULT(1);
        }

        if msg == WM_NCDESTROY {
            if let Ok(mut map) = hooks().lock() {
                map.remove(&key);
            }
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, prev_proc);
        }

        let prev: WNDPROC = std::mem::transmute(prev_proc);
        CallWindowProcW(prev, hwnd, msg, wparam, lparam)
    })
    .unwrap_or(LRESULT(0))
}
