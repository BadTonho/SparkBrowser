use crate::isolate::PlatformAccess as _;
#[cfg(target_os = "linux")]
use std::cell::{Cell, RefCell};
#[cfg(target_os = "linux")]
use std::collections::HashMap;
#[cfg(target_os = "linux")]
use std::rc::Rc;
#[cfg(target_os = "linux")]
use tauri::{AppHandle, Manager, WebviewWindow};

#[cfg(target_os = "linux")]
struct LinuxLayoutState {
    /// The GTK window that owns this layout; a child belongs to the layout of its toplevel.
    window: gtk::Widget,
    overlay: gtk::Overlay,
    vbox: gtk::Box,
    veil: Option<LinuxVeil>,
}

/// The night light layer of a window and the colour it paints (red, green, blue, opacity).
#[cfg(target_os = "linux")]
#[derive(Clone)]
struct LinuxVeil {
    area: gtk::DrawingArea,
    color: Rc<Cell<(f64, f64, f64, f64)>>,
}

/// The overlay and box of the window a widget sits in.
#[cfg(target_os = "linux")]
fn layout_of(widget: &gtk::Widget) -> Option<(gtk::Box, gtk::Overlay)> {
    use gtk::prelude::*;
    let toplevel = widget.toplevel()?;
    LAYOUT_CONTAINERS.with(|c| {
        c.borrow()
            .values()
            .find(|state| state.window == toplevel)
            .map(|state| (state.vbox.clone(), state.overlay.clone()))
    })
}

#[cfg(target_os = "linux")]
thread_local! {
    /// One layout per browser window, by window id.
    static LAYOUT_CONTAINERS: RefCell<HashMap<String, LinuxLayoutState>> = RefCell::new(HashMap::new());
    static LAYOUT_BOUNDS: RefCell<HashMap<String, gtk::gdk::Rectangle>> = RefCell::new(HashMap::new());
}

#[cfg(target_os = "linux")]
pub fn setup(window: &WebviewWindow) -> Result<(), String> {
    use gtk::prelude::*;
    use gtk::OverlaySignals;

    let gtk_window = window.gtk_window().map_err(|e| e.to_string())?;
    let vbox = window.default_vbox().map_err(|e| e.to_string())?;

    if let Some(parent) = vbox.parent() {
        if parent == gtk_window.clone().upcast::<gtk::Widget>() {
            gtk_window.remove(&vbox);
        }
    }

    let overlay = gtk::Overlay::new();
    gtk_window.add(&overlay);
    overlay.add(&vbox);

    overlay.connect_get_child_position(|_overlay, widget| {
        crate::isolate::run(|| {
            use gtk::prelude::WidgetExt;
            let name = widget.widget_name();
            LAYOUT_BOUNDS.with(|cell| cell.try_borrow().ok()?.get(name.as_str()).copied())
        })
        .flatten()
    });

    overlay.show_all();

    let window_widget = gtk_window.upcast::<gtk::Widget>();
    LAYOUT_CONTAINERS.with(|cell| {
        cell.borrow_mut().insert(
            window.label().to_string(),
            LinuxLayoutState {
                window: window_widget,
                overlay,
                vbox,
                veil: None,
            },
        );
    });

    Ok(())
}

#[cfg(target_os = "linux")]
pub fn update_bounds(
    app: &AppHandle,
    label: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    visible: bool,
) -> Result<(), String> {
    let label_str = label.to_string();
    let Some(webview) = app.get_webview(label) else {
        return Ok(());
    };

    webview
        .with_webview_isolated(move |platform| {
            use gtk::prelude::*;
            let widget = platform.inner().upcast::<gtk::Widget>();
            widget.set_widget_name(&label_str);

            // 1. Update bounds map first (short-lived borrow)
            LAYOUT_BOUNDS.with(|cell| {
                if let Ok(mut bounds) = cell.try_borrow_mut() {
                    bounds.insert(
                        label_str.clone(),
                        gtk::gdk::Rectangle::new(x, y, width, height),
                    );
                }
            });

            // 2. Retrieve containers (short-lived borrow)
            let containers = layout_of(&widget);

            // 3. Perform GTK widget tree modifications without holding any RefCell borrow
            if let Some((vbox, overlay)) = containers {
                if let Some(parent) = widget.parent() {
                    if parent == vbox.clone().upcast::<gtk::Widget>() {
                        vbox.remove(&widget);
                        overlay.add_overlay(&widget);
                        overlay.set_overlay_pass_through(&widget, false);
                        raise_veil(&overlay);
                    }
                }

                if visible {
                    widget.show();
                } else {
                    widget.hide();
                }

                overlay.queue_resize();
            }
        })
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "linux")]
pub fn set_visible(app: &AppHandle, label: &str, visible: bool) -> Result<(), String> {
    let Some(webview) = app.get_webview(label) else {
        return Ok(());
    };

    webview
        .with_webview_isolated(move |platform| {
            use gtk::prelude::*;
            let widget = platform.inner().upcast::<gtk::Widget>();

            if visible {
                widget.show();
            } else {
                widget.hide();
            }

            if let Some((_, overlay)) = layout_of(&widget) {
                overlay.queue_resize();
            }
        })
        .map_err(|e| e.to_string())
}

/// Puts a child above the other web views of its window and lets the pointer through it.
#[cfg(target_os = "linux")]
pub fn raise_passive(app: &AppHandle, label: &str) -> Result<(), String> {
    let Some(webview) = app.get_webview(label) else {
        return Ok(());
    };

    webview
        .with_webview_isolated(|platform| {
            use gtk::prelude::*;
            let widget = platform.inner().upcast::<gtk::Widget>();
            if let Some((_, overlay)) = layout_of(&widget) {
                if widget.parent().as_ref() == Some(overlay.upcast_ref()) {
                    overlay.reorder_overlay(&widget, -1);
                    overlay.set_overlay_pass_through(&widget, true);
                    // The web view has its own surface: give it no area that takes the pointer.
                    widget.input_shape_combine_region(Some(&gtk::cairo::Region::create()));
                    raise_veil(&overlay);
                }
            }
        })
        .map_err(|e| e.to_string())
}

/// Puts the night light above a web view that has just been added to the window.
#[cfg(target_os = "linux")]
fn raise_veil(overlay: &gtk::Overlay) {
    use gtk::prelude::*;
    let area = LAYOUT_CONTAINERS.with(|c| {
        c.borrow()
            .values()
            .find(|state| &state.overlay == overlay)
            .and_then(|state| state.veil.as_ref().map(|veil| veil.area.clone()))
    });
    if let Some(area) = area {
        overlay.reorder_overlay(&area, -1);
    }
}

/// Paints the night light over a whole window, letting the pointer through. Interface thread only.
#[cfg(target_os = "linux")]
pub fn set_veil(window_id: &str, value: super::night_light::Veil) {
    use gtk::prelude::*;
    let found = LAYOUT_CONTAINERS.with(|c| {
        c.borrow()
            .get(window_id)
            .map(|state| (state.overlay.clone(), state.veil.clone()))
    });
    let Some((overlay, veil)) = found else {
        return;
    };
    let veil = match veil {
        Some(veil) => veil,
        None if value.intensity == 0 => return,
        None => {
            let area = gtk::DrawingArea::new();
            let color = Rc::new(Cell::new((0.0, 0.0, 0.0, 0.0)));
            let painted = color.clone();
            area.connect_draw(move |_, context| {
                crate::isolate::run(|| {
                    let (red, green, blue, opacity) = painted.get();
                    context.set_source_rgba(red, green, blue, opacity);
                    crate::error_log::ignored(context.paint());
                    gtk::glib::Propagation::Proceed
                })
                .unwrap_or(gtk::glib::Propagation::Proceed)
            });
            overlay.add_overlay(&area);
            overlay.set_overlay_pass_through(&area, true);
            let veil = LinuxVeil { area, color };
            LAYOUT_CONTAINERS.with(|c| {
                if let Some(state) = c.borrow_mut().get_mut(window_id) {
                    state.veil = Some(veil.clone());
                }
            });
            veil
        }
    };
    veil.color.set((
        f64::from(value.red) / 255.0,
        f64::from(value.green) / 255.0,
        f64::from(value.blue) / 255.0,
        f64::from(value.intensity) / 100.0,
    ));
    if value.intensity == 0 {
        veil.area.hide();
    } else {
        veil.area.show();
        overlay.reorder_overlay(&veil.area, -1);
        veil.area.queue_draw();
    }
}

/// Drops the layout of a closed window.
#[cfg(target_os = "linux")]
pub fn forget_window(window_id: &str) {
    LAYOUT_CONTAINERS.with(|c| c.borrow_mut().remove(window_id));
}

#[cfg(target_os = "linux")]
pub fn remove_child(_app: &AppHandle, label: &str) {
    let label = label.to_string();
    LAYOUT_BOUNDS.with(|cell| {
        if let Ok(mut bounds) = cell.try_borrow_mut() {
            bounds.remove(&label);
        }
    });
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use gtk::prelude::*;

    #[test]
    fn test_overlay_reparenting_logic() {
        if gtk::init().is_err() {
            return;
        }

        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        let vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);
        window.add(&vbox);

        let main_label = gtk::Label::new(Some("main-ui"));
        vbox.pack_start(&main_label, true, true, 0);

        window.remove(&vbox);
        let overlay = gtk::Overlay::new();
        window.add(&overlay);
        overlay.add(&vbox);

        let child_label = gtk::Label::new(Some("child-webview"));
        vbox.pack_start(&child_label, true, true, 0);
        assert_eq!(vbox.children().len(), 2);

        vbox.remove(&child_label);
        overlay.add_overlay(&child_label);
        overlay.set_overlay_pass_through(&child_label, false);

        assert_eq!(vbox.children().len(), 1);
        assert_eq!(vbox.children()[0], main_label.upcast::<gtk::Widget>());
    }
}
