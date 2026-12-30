use tauri::{AppHandle, Manager};
pub(super) const DEFAULT_ASPECT_RATIO: f64 = 16.0 / 9.0;
pub(super) const MIN_ASPECT_RATIO: f64 = 0.35;
pub(super) const MAX_ASPECT_RATIO: f64 = 3.5;

/// Computes a safe aspect ratio (`width / height`) from the source video dimensions,
/// falling back to 16:9 when metadata is unavailable.
pub fn normalize_aspect_ratio(width: u32, height: u32) -> f64 {
    if width == 0 || height == 0 {
        return DEFAULT_ASPECT_RATIO;
    }
    let ratio = f64::from(width) / f64::from(height);
    if !ratio.is_finite() {
        return DEFAULT_ASPECT_RATIO;
    }
    ratio.clamp(MIN_ASPECT_RATIO, MAX_ASPECT_RATIO)
}

/// Computes initial and minimum logical window sizes that preserve `aspect_ratio`.
pub(super) fn layout_for_ratio(aspect_ratio: f64) -> ((f64, f64), (f64, f64)) {
    let ratio = aspect_ratio.clamp(MIN_ASPECT_RATIO, MAX_ASPECT_RATIO);
    let initial = if ratio >= 1.0 {
        (400.0, (400.0 / ratio).round().max(158.0))
    } else {
        ((400.0 * ratio).round().max(220.0), 400.0)
    };
    let min = if ratio >= 1.0 {
        let min_w = 280.0_f64.max((158.0 * ratio).round());
        (min_w, (min_w / ratio).round().max(158.0))
    } else {
        let min_w = 220.0;
        (min_w, (min_w / ratio).round().max(220.0))
    };
    (initial, min)
}

/// Computes the initial physical `(x, y)` for the floating player: anchored to the bottom-right
/// corner of the source browser window (with `margin` inset) and clamped inside its monitor work
/// area so it always opens on the same monitor and fully on screen.
pub(super) fn initial_position_in_window(
    win_pos: (i32, i32),
    win_size: (u32, u32),
    work_pos: (i32, i32),
    work_size: (u32, u32),
    pip_size: (u32, u32),
    margin: i32,
) -> (i32, i32) {
    let desired_x = win_pos.0 + win_size.0 as i32 - pip_size.0 as i32 - margin;
    let desired_y = win_pos.1 + win_size.1 as i32 - pip_size.1 as i32 - margin;
    let min_x = work_pos.0 + margin;
    let max_x = (work_pos.0 + work_size.0 as i32 - pip_size.0 as i32 - margin).max(min_x);
    let min_y = work_pos.1 + margin;
    let max_y = (work_pos.1 + work_size.1 as i32 - pip_size.1 as i32 - margin).max(min_y);
    (desired_x.clamp(min_x, max_x), desired_y.clamp(min_y, max_y))
}

/// Places the floating player in the bottom-right corner of the browser window that owns `tab_id`,
/// keeping it within that window's monitor work area.
pub(super) fn place_near_source_window(app: &AppHandle, pip: &tauri::WebviewWindow, tab_id: &str) {
    let source_window_id = app
        .try_state::<crate::state::browser_state::BrowserState>()
        .and_then(|state| state.window_of_tab(tab_id).ok())
        .unwrap_or_else(|| crate::state::tab_model::MAIN_WINDOW_ID.to_string());
    let Some(source) = app.get_window(&source_window_id) else {
        return;
    };
    let (Ok(win_pos), Ok(win_size), Ok(pip_size)) = (
        source.outer_position(),
        source.outer_size(),
        pip.outer_size(),
    ) else {
        return;
    };
    let scale = source.scale_factor().unwrap_or(1.0);
    let margin = (24.0 * scale).round().max(8.0) as i32;
    let (work_pos, work_size) = source
        .current_monitor()
        .ok()
        .flatten()
        .map(|monitor| {
            let area = monitor.work_area();
            (
                (area.position.x, area.position.y),
                (area.size.width, area.size.height),
            )
        })
        .unwrap_or(((win_pos.x, win_pos.y), (win_size.width, win_size.height)));
    let (x, y) = initial_position_in_window(
        (win_pos.x, win_pos.y),
        (win_size.width, win_size.height),
        work_pos,
        work_size,
        (pip_size.width, pip_size.height),
        margin,
    );
    crate::error_log::ignored(pip.set_position(tauri::PhysicalPosition::new(x, y)));
}

/// Snaps a physical window size to `aspect_ratio` while respecting minimum dimensions.
pub(super) fn snap_size_to_ratio(
    size: tauri::PhysicalSize<u32>,
    aspect_ratio: f64,
    min_w: u32,
    min_h: u32,
) -> tauri::PhysicalSize<u32> {
    let ratio = aspect_ratio.clamp(MIN_ASPECT_RATIO, MAX_ASPECT_RATIO);
    let mut width = size.width.max(min_w);
    let mut height = (f64::from(width) / ratio).round().max(1.0) as u32;
    if height < min_h {
        height = min_h;
        width = (f64::from(height) * ratio).round().max(f64::from(min_w)) as u32;
    }
    tauri::PhysicalSize::new(width, height)
}

/// Adjusts a Win32 `WM_SIZING` rectangle `(left, top, right, bottom)` to keep client `aspect_ratio`.
#[cfg(any(windows, test))]
pub(super) fn constrain_sizing_rect(
    rect: (i32, i32, i32, i32),
    edge: u32,
    aspect_ratio: f64,
    extra_w: i32,
    extra_h: i32,
    min_w: i32,
    min_h: i32,
) -> (i32, i32, i32, i32) {
    const LEFT: u32 = 1;
    const RIGHT: u32 = 2;
    const TOP: u32 = 3;
    const TOPLEFT: u32 = 4;
    const TOPRIGHT: u32 = 5;
    const BOTTOM: u32 = 6;
    const BOTTOMLEFT: u32 = 7;
    const BOTTOMRIGHT: u32 = 8;

    let ratio = aspect_ratio.clamp(MIN_ASPECT_RATIO, MAX_ASPECT_RATIO);
    let (mut left, mut top, mut right, mut bottom) = rect;
    let raw_w = (right - left - extra_w).max(min_w);
    let raw_h = (bottom - top - extra_h).max(min_h);

    let (client_w, client_h) = if edge == TOP || edge == BOTTOM {
        let mut h = raw_h;
        let mut w = (f64::from(h) * ratio).round() as i32;
        if w < min_w {
            w = min_w;
            h = (f64::from(w) / ratio).round().max(f64::from(min_h)) as i32;
        }
        (w, h)
    } else {
        let mut w = raw_w;
        let mut h = (f64::from(w) / ratio).round() as i32;
        if h < min_h {
            h = min_h;
            w = (f64::from(h) * ratio).round().max(f64::from(min_w)) as i32;
        }
        (w, h)
    };

    let target_w = client_w + extra_w;
    let target_h = client_h + extra_h;

    match edge {
        LEFT => {
            left = right - target_w;
            bottom = top + target_h;
        }
        RIGHT => {
            right = left + target_w;
            bottom = top + target_h;
        }
        TOP => {
            top = bottom - target_h;
            right = left + target_w;
        }
        BOTTOM => {
            bottom = top + target_h;
            right = left + target_w;
        }
        TOPLEFT => {
            left = right - target_w;
            top = bottom - target_h;
        }
        TOPRIGHT => {
            right = left + target_w;
            top = bottom - target_h;
        }
        BOTTOMLEFT => {
            left = right - target_w;
            bottom = top + target_h;
        }
        BOTTOMRIGHT => {
            right = left + target_w;
            bottom = top + target_h;
        }
        _ => {
            right = left + target_w;
            bottom = top + target_h;
        }
    }
    (left, top, right, bottom)
}
