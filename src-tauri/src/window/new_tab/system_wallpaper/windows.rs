//! The Windows desktop wallpaper, Steam's folder and whether a process runs.
use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

pub(super) fn steam_path() -> Option<String> {
    crate::default_browser::windows::read_hkcu_string(r"Software\Valve\Steam", "SteamPath")
}

/// Whether a process with one of these executable names (lowercase) runs.
pub(super) fn process_running(names: &[&str]) -> bool {
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
                if names.contains(&name.as_str()) {
                    found = true;
                    break;
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        crate::error_log::ignored(CloseHandle(snapshot));
        found
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

/// The wallpaper of the monitor at `index`, or of the desktop when monitors cannot be told apart.
pub(super) fn wallpaper(index: usize) -> Result<Option<PathBuf>, String> {
    match per_monitor(index) {
        Ok(Some(path)) => return Ok(Some(path)),
        Ok(None) => {}
        Err(error) => crate::error_log::report(
            crate::error_log::Level::Info,
            "wallpaper",
            "The wallpaper of each monitor could not be read; using the desktop's",
            &error,
        ),
    }
    let mut buffer = [0u16; 1024];
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buffer.len() as u32,
            Some(buffer.as_mut_ptr().cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .map_err(|e| format!("SystemParametersInfoW(SPI_GETDESKWALLPAPER): {e}"))?;
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let path = String::from_utf16_lossy(&buffer[..len]);
    Ok((!path.trim().is_empty()).then(|| PathBuf::from(path)))
}

fn per_monitor(index: usize) -> Result<Option<PathBuf>, String> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
        .ok()
        .map_err(|e| format!("CoInitializeEx: {e}"))?;
    let _apartment = Apartment;
    unsafe {
        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)
            .map_err(|e| format!("IDesktopWallpaper: {e}"))?;
        let count = desktop
            .GetMonitorDevicePathCount()
            .map_err(|e| format!("GetMonitorDevicePathCount: {e}"))?;
        if count == 0 {
            return Ok(None);
        }
        let monitor = desktop
            .GetMonitorDevicePathAt((index as u32).min(count - 1))
            .map_err(|e| format!("GetMonitorDevicePathAt: {e}"))?;
        let result = desktop.GetWallpaper(PCWSTR(monitor.0));
        CoTaskMemFree(Some(monitor.0 as *const _));
        let path = result.map_err(|e| format!("GetWallpaper: {e}"))?;
        let text = path.to_string().unwrap_or_default();
        CoTaskMemFree(Some(path.0 as *const _));
        Ok((!text.trim().is_empty()).then(|| PathBuf::from(text)))
    }
}
