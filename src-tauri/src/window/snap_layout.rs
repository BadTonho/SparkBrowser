//! Windows 11 Snap Layouts support for custom frameless titlebars.
//!
//! Because WebView2 renders its input surface in an out-of-process `msedgewebview2.exe` child
//! window, Win32 `SetWindowSubclass` cannot intercept `WM_NCHITTEST` on it. Instead, when the user
//! hovers over the maximize button in the foreground Spark window, we trigger Windows 11's native
//! Snap Layouts flyout via `Win+Z` (`SendInput`), which opens the exact system flyout anchored to
//! the window's top-right corner. On non-Windows platforms this is a clean no-op.

#[cfg(not(windows))]
pub fn open_snap_layouts(_webview: &tauri::Webview) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn open_snap_layouts(webview: &tauri::Webview) -> Result<(), String> {
    win::open_snap_layouts(webview)
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::mem::size_of;

    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const VK_LWIN: u16 = 0x5B;
    const VK_Z: u16 = 0x5A;
    const VK_SHIFT: i32 = 0x10;
    const VK_CONTROL: i32 = 0x11;
    const VK_MENU: i32 = 0x12;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeybdInput {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    union InputUnion {
        ki: KeybdInput,
        _pad: [u8; 32],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Input {
        r#type: u32,
        u: InputUnion,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetAsyncKeyState(v_key: i32) -> i16;
        fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
    }

    fn key_input(vk: u16, flags: u32) -> Input {
        Input {
            r#type: INPUT_KEYBOARD,
            u: InputUnion {
                ki: KeybdInput {
                    w_vk: vk,
                    w_scan: 0,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        }
    }

    pub fn open_snap_layouts(webview: &tauri::Webview) -> Result<(), String> {
        let window = webview.window();
        if window.is_fullscreen().unwrap_or(false) {
            return Ok(());
        }
        let main_hwnd = window.hwnd().map_err(|e| e.to_string())?.0;
        unsafe {
            if GetForegroundWindow() != main_hwnd {
                return Ok(());
            }
            // Do not synthesize Win+Z if the user is holding Shift/Ctrl/Alt.
            if (GetAsyncKeyState(VK_SHIFT) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_MENU) as u16 & 0x8000) != 0
            {
                return Ok(());
            }
            let inputs = [
                key_input(VK_LWIN, 0),
                key_input(VK_Z, 0),
                key_input(VK_Z, KEYEVENTF_KEYUP),
                key_input(VK_LWIN, KEYEVENTF_KEYUP),
            ];
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<Input>() as i32,
            );
        }
        Ok(())
    }
}
