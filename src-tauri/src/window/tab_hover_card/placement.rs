//! Size of the hover card and where it goes next to its tab.
use super::{Anchor, Placement};
use tauri::LogicalSize;

/// Card size in CSS pixels; `public/overlays/tab-hover-card.css` uses the same values.
pub(super) const CARD_WIDTH: f64 = 280.0;
pub(super) const CARD_HEIGHT: f64 = 216.0;
/// Room around the card for its shadow.
pub(super) const MARGIN: f64 = 12.0;
const GAP: f64 = 6.0;
const EDGE: f64 = 8.0;

/// Where the card goes, in the browser window's CSS pixels: below the tab (horizontal tabs) or to
/// its right (vertical tabs), flipped and clamped to stay inside the window.
pub(super) fn place(
    anchor: Anchor,
    placement: Placement,
    view_width: f64,
    view_height: f64,
) -> (f64, f64) {
    let (mut left, mut top);
    match placement {
        Placement::Right => {
            left = anchor.x + anchor.width + GAP;
            top = anchor.y;
            if left + CARD_WIDTH > view_width - EDGE {
                left = anchor.x - CARD_WIDTH - GAP;
            }
        }
        Placement::Below => {
            left = anchor.x;
            top = anchor.y + anchor.height + GAP;
            if top + CARD_HEIGHT > view_height - EDGE {
                top = anchor.y - CARD_HEIGHT - GAP;
            }
        }
    }
    let clamp = |value: f64, size: f64, room: f64| value.min(room - size - EDGE).max(EDGE);
    (
        clamp(left, CARD_WIDTH, view_width),
        clamp(top, CARD_HEIGHT, view_height),
    )
}

pub(super) fn window_size() -> LogicalSize<f64> {
    LogicalSize::new(CARD_WIDTH + 2.0 * MARGIN, CARD_HEIGHT + 2.0 * MARGIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn anchor(x: f64, y: f64, width: f64, height: f64) -> Anchor {
        Anchor {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn opens_below_horizontal_tabs_and_beside_vertical_ones() {
        assert_eq!(
            place(
                anchor(100.0, 40.0, 240.0, 28.0),
                Placement::Below,
                1200.0,
                800.0
            ),
            (100.0, 74.0)
        );
        assert_eq!(
            place(
                anchor(0.0, 200.0, 260.0, 36.0),
                Placement::Right,
                1200.0,
                800.0
            ),
            (266.0, 200.0)
        );
    }

    #[test]
    fn stays_inside_the_window() {
        let (left, _) = place(
            anchor(700.0, 40.0, 120.0, 28.0),
            Placement::Below,
            800.0,
            600.0,
        );
        assert_eq!(left, 800.0 - CARD_WIDTH - EDGE);
        let (_, top) = place(
            anchor(0.0, 560.0, 260.0, 36.0),
            Placement::Right,
            1200.0,
            600.0,
        );
        assert_eq!(top, 600.0 - CARD_HEIGHT - EDGE);
        let (_, top) = place(
            anchor(0.0, 700.0, 200.0, 28.0),
            Placement::Below,
            1200.0,
            760.0,
        );
        assert_eq!(
            top,
            700.0 - CARD_HEIGHT - GAP,
            "flips above a tab near the bottom"
        );
    }
}
