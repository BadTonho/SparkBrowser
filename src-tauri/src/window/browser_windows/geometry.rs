//! Resolve saved normal bounds against the displays connected at restore time.
use crate::database::session_windows_repo::WindowRecord;
use crate::error_log::{ignored, warn};
use crate::isolate::MainThread as _;
use tauri::{PhysicalPosition, PhysicalSize, Window};

#[cfg(test)]
mod tests;

type Point = PhysicalPosition<i32>;
type Size = PhysicalSize<u32>;

struct Screen<'a> {
    name: Option<&'a str>,
    origin: Point,
    size: Size,
}

impl Screen<'_> {
    fn overlap(&self, position: Point, size: Size) -> u64 {
        fn length(a: i32, w: u32, b: i32, v: u32) -> u64 {
            let (a, b) = (i64::from(a), i64::from(b));
            ((a + i64::from(w)).min(b + i64::from(v)) - a.max(b)).max(0) as u64
        }
        length(self.origin.x, self.size.width, position.x, size.width)
            * length(self.origin.y, self.size.height, position.y, size.height)
    }

    fn centered(&self, size: Size) -> Point {
        Point::new(
            self.origin
                .x
                .saturating_add((self.size.width.saturating_sub(size.width) / 2) as i32),
            self.origin
                .y
                .saturating_add((self.size.height.saturating_sub(size.height) / 2) as i32),
        )
    }
}

fn placement(record: &WindowRecord, size: Size, screens: &[Screen<'_>]) -> Option<(Point, Size)> {
    let saved = record.x.zip(record.y).map(|(x, y)| Point::new(x, y));
    let target = record
        .monitor
        .as_deref()
        .filter(|name| !name.is_empty())
        .and_then(|name| {
            let mut matching = screens.iter().filter(|screen| screen.name == Some(name));
            let first = matching.next()?;
            // Several outputs may report the same model name. Coordinates disambiguate them.
            matching.next().is_none().then_some(first)
        });
    if let Some(position) = saved {
        let visible = screens.iter().any(|screen| {
            let x = i64::from(position.x) - i64::from(screen.origin.x);
            let y = i64::from(position.y) - i64::from(screen.origin.y);
            x >= -50
                && y >= -50
                && x < i64::from(screen.size.width) - 100
                && y < i64::from(screen.size.height) - 100
        });
        // A window can straddle two displays. The largest intersection determines
        // where the OS will maximize it, even if its top-left corner is elsewhere.
        if visible
            && target.is_none_or(|screen| {
                let area = screen.overlap(position, size);
                area > 0
                    && screens.iter().all(|other| {
                        other.name == screen.name || other.overlap(position, size) < area
                    })
            })
        {
            return Some((position, size));
        }
    }
    // Normal bounds can be missing or belong to the previous monitor after moving
    // a maximized window. Give it a reachable normal rectangle on its saved display.
    let target = target?;
    let size = Size::new(
        size.width.min(target.size.width),
        size.height.min(target.size.height),
    );
    Some((target.centered(size), size))
}

fn resolve(
    window: &Window,
    record: &WindowRecord,
    size: Option<Size>,
) -> tauri::Result<Option<(Point, Size)>> {
    if !super::can_place_windows() || (record.monitor.is_none() && record.x.zip(record.y).is_none())
    {
        return Ok(None);
    }
    let monitors = window.available_monitors()?;
    let screens: Vec<_> = monitors
        .iter()
        .map(|monitor| {
            let area = monitor.work_area();
            Screen {
                name: monitor.name().map(String::as_str),
                origin: area.position,
                size: area.size,
            }
        })
        .collect();
    let size = match size {
        Some(size) => size,
        None => window.inner_size()?,
    };
    Ok(placement(record, size, &screens))
}

pub fn apply_geometry(window: &Window, record: &WindowRecord) {
    let size = record
        .width
        .zip(record.height)
        .filter(|&(w, h)| w >= 400 && h >= 300)
        .map(|(w, h)| Size::new(w, h));
    // A fresh session has a tab selection but no saved window state to apply.
    if size.is_none()
        && record.x.zip(record.y).is_none()
        && record.monitor.is_none()
        && !record.maximized
    {
        return;
    }
    // Query and move on the UI thread so the caller never waits for monitor getters.
    let native = window.clone();
    let record = record.clone();
    ignored(window.run_on_main_thread_isolated(move || {
        // The main window may already be maximized when taking over another window.
        match native.is_maximized() {
            Ok(true) => ignored(native.unmaximize()),
            Ok(false) => {}
            Err(error) => warn(&format!(
                "Cannot read maximize state for {}: {error}",
                native.label()
            )),
        }
        let bounds = resolve(&native, &record, size).unwrap_or_else(|error| {
            warn(&format!(
                "Cannot resolve display for {}: {error}",
                native.label()
            ));
            None
        });
        if let Some((position, _)) = bounds {
            ignored(native.set_position(position));
        }
        // Set the physical size after moving, since crossing a DPI boundary can resize a window.
        if let Some(size) = bounds.map(|(_, size)| size).or(size) {
            ignored(native.set_size(size));
        }
        if record.maximized {
            ignored(native.maximize());
        }
    }));
}
