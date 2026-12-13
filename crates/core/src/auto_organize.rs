//! Deterministic Auto-Organizer.
//!
//! Nothing here uses AI: every step is a fixed computation over the fences' geometry (in DIP,
//! relative to a monitor's work area) and the item counts. The app calls these steps in the
//! order the user ticked, and persists the result â€” always after saving a `before-auto-organize`
//! snapshot so a single Ctrl+Z (or a snapshot restore) puts everything back.
//!
//! The steps are independent switches:
//!   1. `route_items`      â€” file desktop items into the best fence (the app's rule engine).
//!   2. `sort_contents`    â€” order each fence's items (the app's sort modes).
//!   3. `fit_dimensions`   â€” recompute each fence's height to hold its icons (no empty room).
//!   4. `align_grid`       â€” lay every fence on an even grid with `snapping.gap_px` and no overlap.
//!   5. `arrange_widgets`  â€” gather the tool/widget fences into one uniform column.
//!   6. `compact_secondary`â€” roll up the secondary fences (`Downloads & Temp` and the like).
//!
//! This module owns the pure geometry (3â€“5); the app owns the item moves and the persists.

use std::collections::HashSet;
use uuid::Uuid;

/// One fence's box in DIP, relative to its monitor's work area.
#[derive(Clone, Debug, PartialEq)]
pub struct FenceBox {
    pub id: Uuid,
    /// Top-left corner and size, DIP.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Which organizer steps the user asked for (independent checkboxes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OrganizeOptions {
    pub route_items: bool,
    pub sort_contents: bool,
    pub fit_dimensions: bool,
    pub align_grid: bool,
    pub arrange_widgets: bool,
    pub compact_secondary: bool,
}

impl OrganizeOptions {
    /// The full "Auto-Organize Everything" run: every structural step but the optional compact.
    pub fn everything() -> Self {
        Self {
            route_items: true,
            sort_contents: true,
            fit_dimensions: true,
            align_grid: true,
            arrange_widgets: true,
            compact_secondary: false,
        }
    }

    /// Only file the desktop items into the best fences; leaves every fence where it is.
    pub fn sort_apps() -> Self {
        Self {
            route_items: true,
            ..Self::default()
        }
    }
}

/// A work area in DIP (a monitor's usable rectangle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkDip {
    pub w: f32,
    pub h: f32,
}

const MIN_W: f32 = 120.0;
const TITLE_ROW: f32 = 32.0;
const PAD: f32 = 16.0;

impl WorkDip {
    pub fn new(w: f32, h: f32) -> Self {
        Self {
            w: w.max(MIN_W),
            h: h.max(TITLE_ROW),
        }
    }
}

/// `ceil(a / b)` for positive floats.
fn ceil_div(a: f32, b: f32) -> f32 {
    if b <= 0.0 {
        1.0
    } else {
        (a / b).ceil().max(1.0)
    }
}

/// The height a fence of width `w` needs to show `count` icons of edge `icon_size` without
/// scrolling or empty room. Keeps the width; a small grid gap of 8 DIP and a title row.
pub fn fitting_height(count: usize, icon_size: f32, w: f32) -> f32 {
    let icon = icon_size.clamp(16.0, 160.0);
    // A cell is the icon edge plus a name line below and a little gap around.
    let cell_w = icon + 24.0;
    let cell_h = icon + 40.0;
    let usable = (w - 2.0 * PAD).max(cell_w);
    let columns = ceil_div(usable, cell_w) as usize;
    let rows = ceil_div(count.max(1) as f32, columns as f32) as usize;
    (TITLE_ROW + rows as f32 * cell_h + PAD).max(TITLE_ROW + cell_h)
}

/// Step 3: give each fence the height its items need. Widths are kept (the user chose them).
pub fn fit_dimensions(boxes: &mut [FenceBox], counts: &[(Uuid, usize)], icon_size: f32) {
    for b in boxes.iter_mut() {
        let count = counts
            .iter()
            .find(|(id, _)| *id == b.id)
            .map(|(_, n)| *n)
            .unwrap_or(0);
        // A fence with no icons keeps a one-cell height so it is never a bare title bar.
        b.h = fitting_height(
            count.max(if count == 0 { 1 } else { count }),
            icon_size,
            b.w,
        );
    }
}

/// Gap that is at least the snapping gap but never larger than a quarter of the work area.
fn gap_of(gap_px: f32) -> f32 {
    gap_px.clamp(0.0, 64.0)
}

/// Step 5: gather `widget` fences into one uniform column on the right, matching widths, and
/// return the width that column took (0 when there are no widgets). The app fences are moved
/// left of it by [`align_grid`].
pub fn arrange_widgets(
    boxes: &mut [FenceBox],
    widgets: &HashSet<Uuid>,
    gap_px: f32,
    work: WorkDip,
) -> f32 {
    let gap = gap_of(gap_px);
    let present: Vec<usize> = boxes
        .iter()
        .enumerate()
        .filter(|(_, b)| widgets.contains(&b.id))
        .map(|(i, _)| i)
        .collect();
    if present.is_empty() {
        return 0.0;
    }
    let column_w = present
        .iter()
        .map(|&i| boxes[i].w)
        .fold(MIN_W, f32::max)
        .min(work.w - 2.0 * gap);
    let right = (work.w - column_w - gap).max(gap);
    let mut y = gap;
    for &i in &present {
        let b = &mut boxes[i];
        b.w = column_w;
        b.x = right;
        b.y = y;
        y += b.h + gap;
    }
    column_w + gap
}

/// Step 4: lay every fence on an even grid inside `work` with `gap_px` between neighbours and
/// the screen edge, with no overlap. Fences keep their sizes; only positions change. The
/// widget column, when [`arrange_widgets`] ran first, keeps its x (it is already on the right).
pub fn align_grid(boxes: &mut [FenceBox], widgets: &HashSet<Uuid>, gap_px: f32, work: WorkDip) {
    let gap = gap_of(gap_px);
    // Non-widget fences flow column-major from the top-left; widgets stay in their column.
    let mut order: Vec<usize> = boxes
        .iter()
        .enumerate()
        .filter(|(_, b)| !widgets.contains(&b.id))
        .map(|(i, _)| i)
        .collect();
    // A stable order: top-to-bottom, then left-to-right, as the user left them.
    order.sort_by(|&a, &b| {
        boxes[a]
            .y
            .partial_cmp(&boxes[b].y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                boxes[a]
                    .x
                    .partial_cmp(&boxes[b].x)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    // Right edge the app fences may use: before the widget column when there is one.
    let limit_right = boxes
        .iter()
        .filter(|b| widgets.contains(&b.id))
        .map(|b| b.x)
        .fold(work.w, f32::min);
    let mut col_x = gap;
    let mut col_w = 0.0f32;
    let mut y = gap;
    for &i in &order {
        let (w, h) = (boxes[i].w, boxes[i].h);
        // A fence taller than the whole work area still goes in a column of its own.
        if y > gap && y + h > work.h - gap {
            // Next column.
            col_x += col_w + gap;
            col_w = 0.0;
            y = gap;
        }
        // A fence wider than the room left of the widget column is cut to fit.
        let max_w = (limit_right - gap - col_x).max(MIN_W);
        let w = w.min(max_w);
        boxes[i].x = col_x;
        boxes[i].y = y;
        boxes[i].w = w;
        y += h + gap;
        col_w = col_w.max(w);
    }
}

/// Runs the geometry steps the options ask for. Widget fences are those whose id is in
/// `widgets`. Returns nothing: `boxes` is edited in place.
pub fn arrange_geometry(
    boxes: &mut [FenceBox],
    counts: &[(Uuid, usize)],
    widgets: &HashSet<Uuid>,
    icon_size: f32,
    opts: &OrganizeOptions,
    work: WorkDip,
    gap_px: f32,
) {
    if opts.fit_dimensions {
        fit_dimensions(boxes, counts, icon_size);
    }
    if opts.arrange_widgets {
        arrange_widgets(boxes, widgets, gap_px, work);
    }
    if opts.align_grid {
        align_grid(boxes, widgets, gap_px, work);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxx(id: u128, x: f32, y: f32, w: f32, h: f32) -> FenceBox {
        FenceBox {
            id: Uuid::from_u128(id),
            x,
            y,
            w,
            h,
        }
    }

    fn overlap(a: &FenceBox, b: &FenceBox) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    #[test]
    fn fitting_height_grows_with_items_and_shrinks_with_a_wider_fence() {
        let one_row = fitting_height(4, 32.0, 320.0);
        let two_rows = fitting_height(8, 32.0, 320.0);
        assert!(two_rows > one_row);
        let wide = fitting_height(8, 32.0, 640.0);
        assert!(wide <= two_rows, "a wider fence needs no more height");
    }

    #[test]
    fn align_grid_leaves_no_overlap_and_stays_inside_the_work_area() {
        let work = WorkDip::new(900.0, 600.0);
        let widgets = HashSet::new();
        let mut boxes = vec![
            boxx(1, 0.0, 0.0, 300.0, 200.0),
            boxx(2, 5.0, 5.0, 300.0, 200.0), // overlapping on purpose
            boxx(3, 10.0, 10.0, 300.0, 150.0),
            boxx(4, 0.0, 0.0, 280.0, 120.0),
        ];
        align_grid(&mut boxes, &widgets, 8.0, work);
        for w in &boxes {
            assert!(w.x >= 0.0 && w.y >= 0.0, "inside: {w:?}");
            assert!(w.x + w.w <= work.w + 0.5, "not past the right edge: {w:?}");
            assert!(w.y + w.h <= work.h + 0.5, "not past the bottom edge: {w:?}");
        }
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                assert!(
                    !overlap(&boxes[i], &boxes[j]),
                    "overlap: {:?} {:?}",
                    boxes[i],
                    boxes[j]
                );
            }
        }
    }

    #[test]
    fn arrange_widgets_makes_one_uniform_right_hand_column() {
        let work = WorkDip::new(1000.0, 700.0);
        let widgets: HashSet<Uuid> = [Uuid::from_u128(10), Uuid::from_u128(11)]
            .into_iter()
            .collect();
        let mut boxes = vec![
            boxx(1, 0.0, 0.0, 400.0, 200.0),
            boxx(10, 700.0, 0.0, 200.0, 180.0),
            boxx(11, 720.0, 200.0, 240.0, 150.0),
        ];
        let column_w = arrange_widgets(&mut boxes, &widgets, 8.0, work);
        assert!(column_w > 0.0);
        let w10 = boxes.iter().find(|b| b.id.as_u128() == 10).unwrap();
        let w11 = boxes.iter().find(|b| b.id.as_u128() == 11).unwrap();
        // Same width and same right-aligned x.
        assert!((w10.w - w11.w).abs() < 0.01);
        assert!((w10.x - w11.x).abs() < 0.01);
        assert!((w10.x + w10.w - (work.w - 8.0)).abs() < 0.01);
        // Stacked, not overlapping.
        assert!(!overlap(w10, w11));
    }

    #[test]
    fn a_full_run_keeps_the_app_fences_left_of_the_widget_column() {
        let work = WorkDip::new(1200.0, 800.0);
        let widgets: HashSet<Uuid> = [Uuid::from_u128(99)].into_iter().collect();
        let mut boxes = vec![
            boxx(1, 0.0, 0.0, 320.0, 300.0),
            boxx(2, 0.0, 0.0, 320.0, 300.0),
            boxx(99, 0.0, 0.0, 220.0, 160.0),
        ];
        let counts = [
            (Uuid::from_u128(1), 6usize),
            (Uuid::from_u128(2), 2),
            (Uuid::from_u128(99), 0),
        ];
        arrange_geometry(
            &mut boxes,
            &counts,
            &widgets,
            32.0,
            &OrganizeOptions::everything(),
            work,
            8.0,
        );
        let widget = boxes.iter().find(|b| b.id.as_u128() == 99).unwrap().clone();
        for b in boxes.iter().filter(|b| b.id.as_u128() != 99) {
            assert!(
                b.x + b.w <= widget.x + 0.5,
                "app fence crosses the widget column: {b:?}"
            );
        }
    }
}
