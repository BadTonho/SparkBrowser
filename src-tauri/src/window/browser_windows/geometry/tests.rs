use super::*;

const NORMAL: Size = Size::new(1000, 700);

fn screen(name: &'static str, x: i32, y: i32) -> Screen<'static> {
    Screen {
        name: Some(name),
        origin: Point::new(x, y),
        size: Size::new(1920, 1048),
    }
}

fn record(name: &str, x: i32, y: i32) -> WindowRecord {
    WindowRecord {
        monitor: Some(name.into()),
        x: Some(x),
        y: Some(y),
        ..Default::default()
    }
}

#[test]
fn maximized_windows_with_the_same_normal_bounds_reopen_on_individual_monitors() {
    let screens = [screen("main", 0, 0), screen("above", 0, -1080)];
    let mut saved = record("main", 100, 60);
    saved.maximized = true;
    assert_eq!(
        placement(&saved, NORMAL, &screens),
        Some((Point::new(100, 60), NORMAL))
    );
    saved.monitor = Some("above".into());
    assert_eq!(
        placement(&saved, NORMAL, &screens),
        Some((Point::new(460, -906), NORMAL))
    );
    saved.x = None;
    saved.y = None;
    assert_eq!(
        placement(&saved, NORMAL, &screens),
        Some((Point::new(460, -906), NORMAL))
    );
}

#[test]
fn keeps_visible_positions_including_negative_and_straddling_bounds() {
    let screens = [screen("main", 0, 0), screen("left", -1920, 0)];
    for (name, x) in [("left", -1700), ("main", -150), ("left", -850)] {
        let saved = record(name, x, 80);
        assert_eq!(
            placement(&saved, NORMAL, &screens),
            Some((Point::new(x, 80), NORMAL))
        );
    }
    for x in [-150, -500] {
        let saved = record("left", x, 80);
        assert_eq!(
            placement(&saved, NORMAL, &screens),
            Some((Point::new(-1460, 174), NORMAL))
        );
    }
}

#[test]
fn missing_or_ambiguous_monitors_only_restore_reachable_coordinates() {
    let screens = [screen("same", 0, 0), screen("same", 1920, 0)];
    for name in [Some("same"), Some("unplugged"), None] {
        let mut saved = record("", 2020, 80);
        saved.monitor = name.map(str::to_string);
        assert_eq!(
            placement(&saved, NORMAL, &screens),
            Some((Point::new(2020, 80), NORMAL))
        );
        saved.x = Some(-1900);
        assert_eq!(placement(&saved, NORMAL, &screens), None);
    }
}

#[test]
fn resized_display_fits_stale_bounds_inside_its_work_area() {
    let screens = [screen("other", 1920, 32)];
    let saved = record("other", i32::MAX, i32::MIN);
    assert_eq!(
        placement(&saved, Size::new(2560, 1440), &screens),
        Some((screens[0].origin, screens[0].size))
    );
}
