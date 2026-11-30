//! One layered popup per browser window. It is owned by that window, so Windows keeps it above the
//! window and its WebView2 children (never above other programs) and destroys it with the window.
//! Mouse input passes through it. Windows itself is asked which veils a window has, so one can never
//! be left on screen out of reach, and a window that needs none has them destroyed.
use super::Veil;
use std::ffi::c_void;
use std::sync::OnceLock;
use tauri::Window;
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_TRANSITIONS_FORCEDISABLED,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DWMWINDOWATTRIBUTE,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, CreateSolidBrush, DeleteObject, FillRect, InvalidateRect, HDC,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EnumThreadWindows, GetClassNameW,
    GetClientRect, GetWindow, GetWindowLongPtrW, IsIconic, IsWindowVisible, IsZoomed,
    RegisterClassW, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, GWLP_USERDATA,
    GW_OWNER, LWA_ALPHA, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SWP_SHOWWINDOW,
    WM_ERASEBKGND, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    WS_POPUP,
};

const CLASS_NAME: &str = "SparkNightLight";
const CLASS: PCWSTR = w!("SparkNightLight");
/// `DWMWA_COLOR_NONE`: no frame line around the veil.
const NO_BORDER: u32 = 0xFFFF_FFFE;

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Windows calls this: nothing may unwind into it.
    crate::isolate::run(|| unsafe { paint(window, message, wparam, lparam) }).unwrap_or(LRESULT(0))
}

unsafe fn paint(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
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

struct Search {
    owner: HWND,
    found: Vec<HWND>,
}

unsafe extern "system" fn collect(window: HWND, search: LPARAM) -> BOOL {
    let search = &mut *(search.0 as *mut Search);
    let mut name = [0u16; 32];
    let length = GetClassNameW(window, &mut name).max(0) as usize;
    if String::from_utf16_lossy(&name[..length]) == CLASS_NAME
        && GetWindow(window, GW_OWNER).is_ok_and(|owner| owner == search.owner)
    {
        search.found.push(window);
    }
    BOOL(1)
}

/// Every veil of this browser window, as Windows knows them. Veils live on the interface thread.
fn veils_of(owner: HWND) -> Vec<HWND> {
    let mut search = Search {
        owner,
        found: Vec::new(),
    };
    unsafe {
        // The answer only says whether the enumeration was stopped early, which `collect` never does.
        let _completed = EnumThreadWindows(
            GetCurrentThreadId(),
            Some(collect),
            LPARAM(std::ptr::from_mut(&mut search) as isize),
        );
    }
    search.found
}

fn destroy(veils: &[HWND]) {
    for veil in veils {
        crate::error_log::ignored(unsafe { DestroyWindow(*veil) });
    }
}

/// The one veil of this window, created when there is none. More than one should never exist; the
/// extra ones are removed and reported, since they would stay on screen whatever is chosen.
fn single_veil(owner: HWND) -> Result<HWND, String> {
    let mut veils = veils_of(owner);
    if veils.is_empty() {
        let created = create(owner)?;
        veils = veils_of(owner);
        if !veils.contains(&created) {
            veils.push(created);
        }
    }
    let kept = veils.remove(0);
    if !veils.is_empty() {
        crate::error_log::warn(&format!(
            "Night light removed {} stray veils from a browser window",
            veils.len()
        ));
        destroy(&veils);
    }
    Ok(kept)
}

/// `latest` is read only after the veil exists: creating a window lets Windows run other pending work,
/// which may include a newer choice.
pub(super) fn apply(window: &Window, latest: impl Fn() -> Veil) -> Result<(), String> {
    let owner = HWND(window.hwnd().map_err(|e| e.to_string())?.0);
    let usable = unsafe { IsWindowVisible(owner).as_bool() && !IsIconic(owner).as_bool() };
    if latest().intensity == 0 || !usable {
        destroy(&veils_of(owner));
        return Ok(());
    }
    let veil = single_veil(owner)?;
    let value = latest();
    if value.intensity == 0 {
        destroy(&veils_of(owner));
        return Ok(());
    }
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
