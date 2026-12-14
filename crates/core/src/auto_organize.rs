//! Deterministic Auto-Organizer.
//!
//! Nothing here uses AI: every step is a fixed computation over the fences' geometry (in DIP,
//! relative to a monitor's work area) and the item counts. The app calls these steps in the
//! order the user ticked, after saving a `before-auto-organize` snapshot for recovery.
//!
//! The steps are independent switches:
//!   1. `route_items` files desktop items into existing fences.
//!   2. `sort_contents` orders each fence's items.
//!   3. `fit_dimensions` fits the displayed rows.
//!   4. `align_grid` packs fences with a gap and no overlap.
//!   5. `arrange_widgets` gathers widgets on the right.
//!   6. `compact_secondary` rolls up secondary fences.
//!
//! This module owns the geometry (3–5). The app owns membership and persistence.

use std::collections::{HashMap, HashSet};
use uuid::Uuid;

mod packing;
pub use packing::{plan_geometry, plan_measured};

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
    pub apps_only: bool,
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
            apps_only: false,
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
            apps_only: true,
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

const TITLE_ROW: f32 = 32.0;
const PAD: f32 = 16.0;

impl WorkDip {
    pub fn new(w: f32, h: f32) -> Self {
        // Never invent room on a small monitor. The planner rejects unusable work areas.
        Self { w, h }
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
    // A partial last column cannot hold another icon.
    let columns = (usable / cell_w).floor() as usize;
    let rows = count.max(1).div_ceil(columns.max(1));
    TITLE_ROW + rows as f32 * cell_h + PAD
}

/// Step 3: give each fence the height its items need. Widths are kept (the user chose them).
pub fn fit_dimensions(boxes: &mut [FenceBox], counts: &[(Uuid, usize)], icon_size: f32) {
    let counts: HashMap<_, _> = counts.iter().rev().copied().collect();
    for b in boxes {
        b.h = fitting_height(counts.get(&b.id).copied().unwrap_or(0), icon_size, b.w);
    }
}

/// Step 5: gather widgets on the right, wrapping if needed. Returns the width reserved
/// from that edge, including spacing (zero if absent).
pub fn arrange_widgets(
    boxes: &mut [FenceBox],
    widgets: &HashSet<Uuid>,
    gap_px: f32,
    work: WorkDip,
) -> f32 {
    let opts = OrganizeOptions {
        arrange_widgets: true,
        ..Default::default()
    };
    arrange_geometry(boxes, &[], widgets, 48.0, &opts, work, gap_px);
    boxes
        .iter()
        .filter(|b| widgets.contains(&b.id))
        .map(|b| work.w - b.x)
        .fold(0.0, f32::max)
}

/// Step 4: pack the app fences, treating widgets as fixed obstacles.
pub fn align_grid(boxes: &mut [FenceBox], widgets: &HashSet<Uuid>, gap_px: f32, work: WorkDip) {
    let opts = OrganizeOptions {
        align_grid: true,
        ..Default::default()
    };
    arrange_geometry(boxes, &[], widgets, 48.0, &opts, work, gap_px);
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
    let planned = plan_geometry(
        boxes,
        &[],
        counts,
        widgets,
        icon_size,
        opts,
        work,
        gap_px,
        "balanced",
    );
    boxes.clone_from_slice(&planned);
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

    fn check_layout(boxes: &[FenceBox], fixed: &[FenceBox], work: WorkDip) {
        for (i, b) in boxes.iter().enumerate() {
            assert!(b.w > 0.0 && b.h > 0.0 && b.x >= 0.0 && b.y >= 0.0);
            assert!(
                b.x + b.w <= work.w && b.y + b.h <= work.h,
                "off screen: {b:?}"
            );
            for other in fixed.iter().chain(&boxes[..i]) {
                assert!(!overlap(b, other), "overlap: {b:?} {other:?}");
            }
        }
    }

    fn pack(boxes: &[FenceBox], fixed: &[FenceBox], work: WorkDip, preset: &str) -> Vec<FenceBox> {
        plan_geometry(
            boxes,
            fixed,
            &[],
            &HashSet::new(),
            48.0,
            &OrganizeOptions {
                align_grid: true,
                ..Default::default()
            },
            work,
            8.0,
            preset,
        )
    }

    #[test]
    fn fills_both_sides_and_below_a_pin_without_resizing() {
        let work = WorkDip::new(560.0, 300.0);
        let pin = [boxx(9, 180.0, 0.0, 180.0, 160.0)];
        let boxes = [
            boxx(1, 200.0, 0.0, 180.0, 160.0),
            boxx(2, 200.0, 0.0, 560.0, 140.0),
            boxx(3, 200.0, 0.0, 200.0, 160.0),
        ];
        for preset in ["balanced", "compact", "left", "right", "grid"] {
            let plan = pack(&boxes, &pin, work, preset);
            check_layout(&plan, &pin, work);
            assert_eq!(plan.len(), boxes.len());
            for (b, orig) in plan.iter().zip(&boxes) {
                assert_eq!((b.id, b.w, b.h), (orig.id, orig.w, orig.h));
            }
            assert_eq!(pack(&plan, &pin, work, preset), plan);
        }
    }

    #[test]
    fn presets_use_opposite_edges_regular_cells_and_tighter_spacing() {
        let work = WorkDip::new(900.0, 500.0);
        let boxes = [
            boxx(1, 0.0, 0.0, 130.0, 100.0),
            boxx(2, 0.0, 0.0, 180.0, 120.0),
        ];
        let layout = |style| pack(&boxes, &[], work, style);
        for b in layout("left") {
            assert_eq!(b.x, 8.0);
        }
        for b in layout("right") {
            assert_eq!(b.x + b.w, work.w - 8.0);
        }
        let grid = layout("grid");
        assert_eq!(grid[0].y, grid[1].y);
        assert_eq!(grid[1].x - grid[0].x, 188.0);
        assert_eq!(layout("balanced"), layout("unknown"));
        assert!(layout("compact")[1].x < layout("balanced")[1].x);
    }

    #[test]
    fn overload_rolls_back_fitting_and_widget_moves_together() {
        let work = WorkDip::new(600.0, 300.0);
        let boxes = [
            boxx(1, 15.0, 25.0, 220.0, 80.0),
            boxx(2, 400.0, 20.0, 180.0, 100.0),
        ];
        let fixed = [boxx(3, 0.0, 150.0, 600.0, 150.0)];
        let plan = plan_geometry(
            &boxes,
            &fixed,
            &[(boxes[0].id, usize::MAX)],
            &HashSet::from([boxes[1].id]),
            48.0,
            &OrganizeOptions::everything(),
            work,
            8.0,
            "grid",
        );
        assert_eq!(plan, boxes);
        check_layout(&plan, &fixed, work);
    }

    #[test]
    fn very_small_work_area_relaxes_gap_before_failing_safely() {
        let boxes = [boxx(1, 30.0, 10.0, 300.0, 140.0)];
        let work = WorkDip::new(88.0, 50.0);
        check_layout(&pack(&boxes, &[], work, "right"), &[], work);
        for work in [WorkDip::new(60.0, 30.0), WorkDip::new(f32::NAN, 80.0)] {
            assert_eq!(pack(&boxes, &[], work, "balanced"), boxes);
        }
    }

    #[test]
    fn each_switch_respects_stationary_boxes() {
        let work = WorkDip::new(800.0, 500.0);
        let boxes = [
            boxx(1, 30.0, 20.0, 210.0, 90.0),
            boxx(2, 580.0, 5.0, 200.0, 160.0),
        ];
        let fixed = [boxx(3, 20.0, 130.0, 250.0, 100.0)];
        let widgets = HashSet::from([boxes[1].id]);
        let run = |opts| {
            plan_geometry(
                &boxes,
                &fixed,
                &[(boxes[0].id, 8)],
                &widgets,
                48.0,
                &opts,
                work,
                8.0,
                "right",
            )
        };
        assert_eq!(run(OrganizeOptions::sort_apps()), boxes);
        assert_eq!(
            run(OrganizeOptions {
                fit_dimensions: true,
                ..Default::default()
            }),
            boxes
        );
        for arrange_widgets in [true, false] {
            let plan = run(OrganizeOptions {
                arrange_widgets,
                align_grid: !arrange_widgets,
                ..Default::default()
            });
            let moving = usize::from(arrange_widgets);
            assert_eq!(plan[1 - moving], boxes[1 - moving]);
            assert_ne!(plan[moving], boxes[moving]);
            check_layout(&plan, &fixed, work);
        }
    }

    #[test]
    fn app_can_claim_the_only_tall_slot_before_a_widget() {
        let work = WorkDip::new(500.0, 300.0);
        let boxes = [
            boxx(1, 0.0, 0.0, 190.0, 270.0),
            boxx(2, 0.0, 0.0, 180.0, 110.0),
        ];
        let fixed = [boxx(3, 0.0, 140.0, 280.0, 160.0)];
        let plan = plan_geometry(
            &boxes,
            &fixed,
            &[],
            &HashSet::from([boxes[1].id]),
            48.0,
            &OrganizeOptions::everything(),
            work,
            8.0,
            "balanced",
        );
        check_layout(&plan, &fixed, work);
        assert!(plan[0].x >= 288.0);
        assert!(plan[1].x + plan[1].w + 8.0 <= plan[0].x);
    }

    #[test]
    fn legacy_and_preview_match_after_widget_width_changes() {
        let work = WorkDip::new(920.0, 720.0);
        let mut boxes = [
            boxx(1, 0.0, 0.0, 144.0, 110.0),
            boxx(2, 0.0, 0.0, 320.0, 140.0),
        ];
        let widgets = HashSet::from([boxes[0].id, boxes[1].id]);
        let counts = [(boxes[0].id, 8)];
        let opts = OrganizeOptions::everything();
        let plan = plan_geometry(
            &boxes,
            &[],
            &counts,
            &widgets,
            48.0,
            &opts,
            work,
            8.0,
            "balanced",
        );
        check_layout(&plan, &[], work);
        assert_eq!(plan[0].h, fitting_height(8, 48.0, 320.0));
        for _ in 0..2 {
            arrange_geometry(&mut boxes, &counts, &widgets, 48.0, &opts, work, 8.0);
            assert_eq!(plan, boxes);
        }
    }

    #[test]
    fn widgets_wrap_around_obstacles_and_keep_unreported_heights() {
        let work = WorkDip::new(800.0, 320.0);
        let boxes = [
            boxx(1, 0.0, 0.0, 160.0, 195.0),
            boxx(2, 0.0, 0.0, 180.0, 140.0),
            boxx(3, 0.0, 0.0, 210.0, 170.0),
        ];
        let fixed = [boxx(4, 600.0, 0.0, 200.0, 100.0)];
        let widgets = HashSet::from([boxes[0].id, boxes[1].id]);
        let plan = plan_geometry(
            &boxes,
            &fixed,
            &[],
            &widgets,
            48.0,
            &OrganizeOptions::everything(),
            work,
            8.0,
            "balanced",
        );
        check_layout(&plan, &fixed, work);
        assert_eq!(plan[0].w, plan[1].w);
        assert_ne!(plan[0].x, plan[1].x);
        for (b, orig) in plan.iter().zip(boxes) {
            assert_eq!(b.h, orig.h);
        }
    }

    #[test]
    fn many_fractional_boxes_are_stable_around_overlapping_partial_pins() {
        let work = WorkDip::new(2560.4, 1350.6);
        let fixed = [
            boxx(800, -25.0, 75.3, 315.4, 96.0),
            boxx(801, 142.0, 100.0, 369.2, 185.0),
            boxx(802, 2100.2, 800.0, 720.0, 320.0),
        ];
        let boxes: Vec<_> = (0..130)
            .map(|i| {
                boxx(
                    i,
                    0.0,
                    0.0,
                    92.1 + (i * 13 % 61) as f32,
                    50.6 + (i * 17 % 42) as f32,
                )
            })
            .collect();
        for preset in ["balanced", "compact", "left", "right", "grid"] {
            let plan = pack(&boxes, &fixed, work, preset);
            check_layout(&plan, &fixed, work);
            assert_eq!(pack(&plan, &fixed, work, preset), plan);
        }
    }

    #[test]
    fn measured_heights_preserve_different_row_sizes_and_never_cross_pins() {
        let boxes = [boxx(1, 0., 0., 250., 200.), boxx(2, 0., 200., 250., 200.)];
        let work = WorkDip::new(850., 450.);
        let pin = [boxx(3, 0., 0., 280., 240.)];
        let layout = plan_measured(
            &boxes,
            &pin,
            &HashSet::new(),
            &OrganizeOptions::everything(),
            work,
            8.,
            "balanced",
            |b| Some(if b.id == boxes[0].id { 123. } else { 350. }),
        );
        check_layout(&layout, &pin, work);
        assert_eq!((layout[0].h, layout[1].h), (123., 350.));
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
