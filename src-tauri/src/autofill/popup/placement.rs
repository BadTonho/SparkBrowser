//! Where the autofill list and the "save this?" question go in the window. Pure geometry, so it is
//! tested without a window.

/// Width of the suggestion list, in logical pixels of the window.
pub const LIST_WIDTH: f64 = 300.0;
/// Width of the "save this?" question.
pub const PROMPT_WIDTH: f64 = 380.0;
const GAP: f64 = 4.0;
const MARGIN: f64 = 12.0;

/// A rectangle in logical pixels of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The focused field as the page measured it: CSS pixels of the page and its device pixel ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub ratio: f64,
}

impl Field {
    /// A field with finite, sane numbers, or None. The page reports them, so nothing is trusted.
    pub fn new(x: f64, y: f64, width: f64, height: f64, ratio: f64) -> Option<Self> {
        let finite = [x, y, width, height, ratio].iter().all(|v| v.is_finite());
        let sane = width > 0.0
            && height > 0.0
            && (0.1..=16.0).contains(&ratio)
            && [x, y, width, height].iter().all(|v| v.abs() <= 1.0e6);
        (finite && sane).then_some(Self {
            x,
            y,
            width,
            height,
            ratio,
        })
    }
}

/// Where the list goes: under the field, or above it when there is more room there, always inside
/// the pane that shows the page. None when the field is outside the pane (scrolled away).
pub fn list(pane: Rect, field: Field, window_scale: f64, content_height: f64) -> Option<Rect> {
    if !(window_scale.is_finite() && window_scale > 0.0) {
        return None;
    }
    // CSS pixels of the page to logical pixels of the window (page zoom included).
    let zoom = field.ratio / window_scale;
    let left = pane.x + field.x * zoom;
    let top = pane.y + field.y * zoom;
    let bottom = top + field.height * zoom;
    let right = left + field.width * zoom;
    if right <= pane.x
        || left >= pane.x + pane.width
        || bottom <= pane.y
        || top >= pane.y + pane.height
    {
        return None;
    }
    let width = LIST_WIDTH.min(pane.width - 2.0 * GAP).max(1.0);
    let x = left
        .min(pane.x + pane.width - width - GAP)
        .max(pane.x + GAP);
    let below = (pane.y + pane.height) - (bottom + GAP) - GAP;
    let above = (top - GAP) - (pane.y + GAP);
    let (y, room) = if below >= content_height || below >= above {
        (bottom + GAP, below)
    } else {
        let height = content_height.min(above);
        (top - GAP - height, above)
    };
    let height = content_height.min(room).max(1.0);
    Some(Rect {
        x,
        y: y.max(pane.y),
        width,
        height,
    })
}

/// Where the question goes: the top-right corner of the pane that shows the page.
pub fn prompt(pane: Rect, content_height: f64) -> Rect {
    let width = PROMPT_WIDTH.min(pane.width - 2.0 * MARGIN).max(1.0);
    let height = content_height.min(pane.height - 2.0 * MARGIN).max(1.0);
    Rect {
        x: (pane.x + pane.width - width - MARGIN).max(pane.x),
        y: pane.y + MARGIN,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANE: Rect = Rect {
        x: 100.0,
        y: 80.0,
        width: 1000.0,
        height: 600.0,
    };

    fn field(x: f64, y: f64) -> Field {
        Field::new(x, y, 200.0, 30.0, 1.0).unwrap()
    }

    #[test]
    fn the_list_sits_under_the_field_inside_the_pane() {
        let rect = list(PANE, field(50.0, 40.0), 1.0, 120.0).unwrap();
        assert_eq!(
            rect,
            Rect {
                x: 150.0,
                y: 154.0,
                width: LIST_WIDTH,
                height: 120.0
            }
        );
    }

    #[test]
    fn page_zoom_and_window_scale_are_applied() {
        // A page zoomed to 200% on a 100% screen: CSS pixels are twice as large.
        let rect = list(
            PANE,
            Field::new(50.0, 40.0, 100.0, 15.0, 2.0).unwrap(),
            1.0,
            50.0,
        )
        .unwrap();
        assert_eq!((rect.x, rect.y), (200.0, 194.0));
        // The same page on a 200% screen: the ratio only reflects the screen.
        let rect = list(
            PANE,
            Field::new(50.0, 40.0, 200.0, 30.0, 2.0).unwrap(),
            2.0,
            50.0,
        )
        .unwrap();
        assert_eq!((rect.x, rect.y), (150.0, 154.0));
    }

    #[test]
    fn the_list_opens_above_a_field_near_the_bottom_and_stays_in_the_pane() {
        let rect = list(PANE, field(950.0, 560.0), 1.0, 200.0).unwrap();
        assert_eq!(rect.y + rect.height, PANE.y + 560.0 - 4.0);
        assert!(rect.x + rect.width <= PANE.x + PANE.width);
    }

    #[test]
    fn a_field_scrolled_out_of_the_pane_gets_no_list() {
        assert!(list(PANE, field(50.0, -100.0), 1.0, 120.0).is_none());
        assert!(list(PANE, field(50.0, 900.0), 1.0, 120.0).is_none());
        assert!(list(PANE, field(50.0, 40.0), 0.0, 120.0).is_none());
    }

    #[test]
    fn numbers_from_the_page_are_checked() {
        assert!(Field::new(f64::NAN, 0.0, 10.0, 10.0, 1.0).is_none());
        assert!(Field::new(0.0, 0.0, 0.0, 10.0, 1.0).is_none());
        assert!(Field::new(0.0, 0.0, 10.0, 10.0, 0.0).is_none());
        assert!(Field::new(0.0, 1.0e9, 10.0, 10.0, 1.0).is_none());
    }

    #[test]
    fn the_question_sits_in_the_top_right_corner() {
        assert_eq!(
            prompt(PANE, 90.0),
            Rect {
                x: 708.0,
                y: 92.0,
                width: PROMPT_WIDTH,
                height: 90.0
            }
        );
        let narrow = Rect {
            width: 200.0,
            ..PANE
        };
        assert_eq!(prompt(narrow, 90.0).width, 176.0);
    }
}
