//! One layered popup per browser window. It is owned by that window, so Windows keeps it above the
//! window and its WebView2 children (never above other programs), hides it when the window is
//! minimized and destroys it with the window. Mouse input passes through it.
use super::Veil;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::OnceLock;
use tauri::Window;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_TRANSITIONS_FORCEDISABLED,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DWMWINDOWATTRIBUTE,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, CreateSolidBrush, DeleteObject, FillRect, InvalidateRect, HDC,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetWindow, GetWindowLongPtrW, IsIconic,
    IsWindow, IsWindowVisible, IsZoomed, RegisterClassW, SetLayeredWindowAttributes,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_USERDATA, GW_OWNER, LWA_ALPHA,
    SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, WM_ERASEBKGND,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
};

const CLASS: PCWSTR = w!("SparkNightLight");
/// `DWMWA_COLOR_NONE`: no frame line around the veil.
const NO_BORDER: u32 = 0xFFFF_FFFE;

thread_local! {
    /// The veil of each browser window, by window id. Only the interface thread touches it.
    static VEILS: RefCell<HashMap<String, isize>> = RefCell::new(HashMap::new());
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_ERASEBKGND {
        // The colour travels in the window's user data, as a COLORREF.
        let color = COLORREF(GetWindowLongPtrW(window, GWLP_USERDATA) as u32);
        let mut area = RECT::default();
        if GetClientRect(window, &mut area).is_ok() {
            let brush = CreateSolidBrush(color);
            FillRect(HDC(wparam.0 as *mut c_void), &area, brush);
            crate::error_log::ignored(DeleteObject(brush.into()).ok());
        }
        return LRESULT(1);
    }
    DefWindowProcW(window, message, wparam, lparam)
}

fn register_class() -> Result<(), String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| unsafe {
            let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(windows::core::Error::from_thread().to_string());
            }
            Ok(())
        })
        .clone()
}

fn create(owner: HWND) -> Result<HWND, String> {
    register_class()?;
    unsafe {
        let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let veil = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            CLASS,
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            Some(owner),
            None,
            Some(instance.into()),
            None,
        )
        .map_err(|e| e.to_string())?;
        // Showing and resizing the veil must not animate.
        attribute(veil, DWMWA_TRANSITIONS_FORCEDISABLED, 1u32);
        attribute(veil, DWMWA_BORDER_COLOR, NO_BORDER);
        Ok(veil)
    }
}

/// Sets a cosmetic window attribute. Windows 10 does not know some of them, which changes nothing, so
/// the answer is dropped: logging it would repeat on every move of the window.
fn attribute<T: Copy>(window: HWND, name: DWMWINDOWATTRIBUTE, value: T) {
    unsafe {
        drop(DwmSetWindowAttribute(
            window,
            name,
            std::ptr::from_ref(&value).cast(),
            std::mem::size_of::<T>() as u32,
        ));
    }
}

/// The veil already made for this window. A handle with another owner belongs to a closed window.
fn existing(label: &str, owner: HWND) -> Option<HWND> {
    let handle = VEILS.with(|veils| veils.borrow().get(label).copied())?;
    let veil = HWND(handle as *mut c_void);
    let alive = unsafe {
        IsWindow(Some(veil)).as_bool()
            && GetWindow(veil, GW_OWNER).is_ok_and(|found| found == owner)
    };
    alive.then_some(veil)
}

pub(super) fn apply(window: &Window, value: Veil) -> Result<(), String> {
    let owner = HWND(window.hwnd().map_err(|e| e.to_string())?.0);
    let found = existing(window.label(), owner);
    let shown = value.intensity > 0
        && unsafe { IsWindowVisible(owner).as_bool() && !IsIconic(owner).as_bool() };
    if !shown {
        if let Some(veil) = found {
            // The answer only says whether it was visible before.
            let _was_visible = unsafe { ShowWindow(veil, SW_HIDE) };
        }
        return Ok(());
    }
    let veil = match found {
        Some(veil) => veil,
        None => {
            let veil = create(owner)?;
            VEILS.with(|veils| {
                veils
                    .borrow_mut()
                    .insert(window.label().to_string(), veil.0 as isize)
            });
            veil
        }
    };
    let color = u32::from(value.red) | u32::from(value.green) << 8 | u32::from(value.blue) << 16;
    let alpha = (u32::from(value.intensity) * 255 / 100) as u8;
    let fullscreen = window.is_fullscreen().map_err(|e| e.to_string())?;
    unsafe {
        if GetWindowLongPtrW(veil, GWLP_USERDATA) as u32 != color {
            SetWindowLongPtrW(veil, GWLP_USERDATA, color as isize);
            crate::error_log::ignored(InvalidateRect(Some(veil), None, true).ok());
        }
        SetLayeredWindowAttributes(veil, COLORREF(0), alpha, LWA_ALPHA)
            .map_err(|e| e.to_string())?;
        // Follow the rounded corners Windows 11 gives a restored window.
        let corners = if IsZoomed(owner).as_bool() || fullscreen {
            DWMWCP_DONOTROUND
        } else {
            DWMWCP_ROUND
        };
        attribute(veil, DWMWA_WINDOW_CORNER_PREFERENCE, corners);
        let mut area = RECT::default();
        GetClientRect(owner, &mut area).map_err(|e| e.to_string())?;
        let mut origin = POINT::default();
        ClientToScreen(owner, &mut origin)
            .ok()
            .map_err(|e| e.to_string())?;
        SetWindowPos(
            veil,
            None,
            origin.x,
            origin.y,
            area.right - area.left,
            area.bottom - area.top,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER | SWP_SHOWWINDOW,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}
