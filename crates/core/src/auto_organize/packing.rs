//! Maximal free rectangles, in work-area DIP. No pixel grid or dependency on screen resolution.

use super::{FenceBox, HashMap, HashSet, OrganizeOptions, Uuid, WorkDip, fitting_height};
use crate::geometry::{MAX_DIP, MIN_H_DIP, MIN_W_DIP};

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Balanced,
    Compact,
    Left,
    Right,
    Grid,
}

#[derive(Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    right: f32,
    bottom: f32,
}

impl Rect {
    fn around(b: &FenceBox, gap: f32) -> Self {
        Self {
            x: b.x - gap,
            y: b.y - gap,
            right: b.x + b.w + gap,
            bottom: b.y + b.h + gap,
        }
    }

    fn contains(self, r: Self) -> bool {
        self.x <= r.x && self.y <= r.y && r.right <= self.right && r.bottom <= self.bottom
    }

    fn intersects(self, r: Self) -> bool {
        self.x < r.right && r.x < self.right && self.y < r.bottom && r.y < self.bottom
    }
}

#[derive(Clone)]
struct Space {
    free: Vec<Rect>,
    fragments: Vec<Rect>,
    work: WorkDip,
    gap: f32,
}

impl Space {
    fn new(work: WorkDip, gap: f32) -> Self {
        Self {
            free: vec![Rect {
                x: gap,
                y: gap,
                right: work.w - gap,
                bottom: work.h - gap,
            }],
            fragments: Vec::new(),
            work,
            gap,
        }
    }

    // Free rectangles can overlap. Cut *every* intersecting one, retaining both the
    // full-width and full-height strips, so a later tall/wide fence can span a seam.
    fn reserve(&mut self, used: Rect) -> Option<()> {
        self.free.retain(|&r| {
            if !r.intersects(used) {
                return true;
            }
            for part in [
                Rect { right: used.x, ..r },
                Rect { x: used.right, ..r },
                Rect {
                    bottom: used.y,
                    ..r
                },
                Rect {
                    y: used.bottom,
                    ..r
                },
            ] {
                if part.right - part.x >= MIN_W_DIP && part.bottom - part.y >= MIN_H_DIP {
                    self.fragments.push(part);
                }
            }
            false
        });
        // Unchanged rectangles were already maximal. Compare only new fragments.
        for part in self.fragments.drain(..) {
            if !self.free.iter().any(|r| r.contains(part)) {
                self.free.retain(|r| !part.contains(*r));
                self.free.push(part);
            }
        }
        // Bound pathological fragmentation in interactive previews. Never drop a blocker.
        (self.free.len() <= 2048).then_some(())
    }

    fn place(
        &mut self,
        b: &mut FenceBox,
        style: Style,
        cell: Option<(f32, f32)>,
        tight: bool,
    ) -> Option<()> {
        let mut best = None;
        for &r in &self.free {
            let (x, y) = if let Some((dx, dy)) = cell {
                let snap = |p: f32, step: f32| self.gap + ((p - self.gap) / step).ceil() * step;
                (snap(r.x, dx), snap(r.y, dy))
            } else if style == Style::Right {
                // At fractional DPI subtracting then adding the width can overshoot
                // the edge by one ULP. Move inward instead of losing the whole slot.
                let x = r.right - b.w;
                (if x + b.w > r.right { x.next_down() } else { x }, r.y)
            } else {
                (r.x, r.y)
            };
            let right = x + b.w;
            let bottom = y + b.h;
            if !r.contains(Rect {
                x,
                y,
                right,
                bottom,
            }) {
                continue;
            }
            let slack = (r.right - r.x - b.w).min(r.bottom - r.y - b.h);
            let (primary, secondary) = match style {
                Style::Left => (x, y),
                Style::Right => (-right, y),
                Style::Grid => (y, x),
                Style::Balanced => ((right / self.work.w).max(bottom / self.work.h), y),
                Style::Compact => (right * bottom, slack),
            };
            let score = (if tight { slack } else { 0.0 }, primary, secondary, y, x);
            if best.is_none_or(|(prev, _, _)| score < prev) {
                best = Some((score, x, y));
            }
        }
        let (_, x, y) = best?;
        b.x = x;
        b.y = y;
        self.reserve(Rect::around(b, self.gap))
    }
}

// Sort indices only. The caller's order breaks ties and is independent of the last run's
// positions. Retrying in different orders avoids a first small fence consuming the only
// opening for a tall or wide one. A failed attempt never mutates the starting free space.
fn pack(space: &Space, boxes: &mut [FenceBox], indices: &[usize], style: Style) -> Option<Space> {
    if indices.is_empty() {
        return Some(space.clone());
    }
    let mut order = indices.to_vec();
    if style == Style::Grid {
        let w = order.iter().map(|&i| boxes[i].w).fold(0.0, f32::max);
        let h = order.iter().map(|&i| boxes[i].h).fold(0.0, f32::max);
        let cell = Some((w + space.gap, h + space.gap));
        let mut trial = space.clone();
        if order
            .iter()
            .all(|&i| trial.place(&mut boxes[i], style, cell, false).is_some())
        {
            return Some(trial);
        }
    }
    for pass in 0..4 {
        let priority = |b: &FenceBox| match pass {
            0 => b.w * b.h,
            1 => b.w.max(b.h),
            2 => b.h,
            _ => b.w,
        };
        order.sort_by(|&a, &b| priority(&boxes[b]).total_cmp(&priority(&boxes[a])));
        let mut trial = space.clone();
        if order
            .iter()
            .all(|&i| trial.place(&mut boxes[i], style, None, pass == 1).is_some())
        {
            return Some(trial);
        }
    }
    None
}

/// Plan one monitor atomically, preserving `boxes` order and never returning `obstacles`.
/// `balanced` (also the default) grows in proportion to the screen; `compact` favours
/// short gaps and a small footprint; `left`/`right` stack from that edge; `grid` tries
/// equal cell pitches before falling back to row-first packing. Widgets prefer the right.
/// If no safe plan fits, return the original monitor geometry, including any pre-existing
/// conflicts. No partial trial is exposed to preview or apply.
pub fn plan_geometry(
    boxes: &[FenceBox],
    obstacles: &[FenceBox],
    counts: &[(Uuid, usize)],
    widgets: &HashSet<Uuid>,
    icon_size: f32,
    opts: &OrganizeOptions,
    work: WorkDip,
    gap_px: f32,
    preset: &str,
) -> Vec<FenceBox> {
    if opts.fit_dimensions && !icon_size.is_finite() {
        return boxes.to_vec();
    }
    let counts: HashMap<_, _> = counts.iter().rev().copied().collect();
    plan_measured(boxes, obstacles, widgets, opts, work, gap_px, preset, |b| {
        counts
            .get(&b.id)
            .map(|&n| fitting_height(n, icon_size, b.w))
    })
}

/// Native previews and apply supply heights measured from each fence's own rows,
/// spacing, labels, tabs and zoom. None leaves a portal or widget at its chosen height.
pub fn plan_measured(
    boxes: &[FenceBox],
    obstacles: &[FenceBox],
    widgets: &HashSet<Uuid>,
    opts: &OrganizeOptions,
    work: WorkDip,
    gap_px: f32,
    preset: &str,
    measure: impl Fn(&FenceBox) -> Option<f32>,
) -> Vec<FenceBox> {
    let valid = |b: &FenceBox| {
        b.x.is_finite()
            && b.y.is_finite()
            && b.w.is_finite()
            && b.h.is_finite()
            && b.w > 0.0
            && b.h > 0.0
    };
    if boxes.is_empty()
        || !(opts.fit_dimensions || opts.align_grid || opts.arrange_widgets)
        || !work.w.is_finite()
        || !work.h.is_finite()
        || work.w < MIN_W_DIP
        || work.h < MIN_H_DIP
        || !boxes.iter().chain(obstacles).all(valid)
    {
        return boxes.to_vec();
    }
    let style = match preset {
        "compact" => Style::Compact,
        "left" => Style::Left,
        "right" => Style::Right,
        "grid" => Style::Grid,
        _ => Style::Balanced,
    };
    let mut gap = if gap_px.is_finite() {
        gap_px.clamp(0.0, 64.0)
    } else {
        8.0
    };
    if style == Style::Compact {
        gap = gap.min(4.0);
    }

    let mut apps = Vec::new();
    let mut tools = Vec::new();
    let mut stationary = Vec::new();
    let mut target = boxes.to_vec();
    for (i, b) in target.iter_mut().enumerate() {
        let widget = widgets.contains(&b.id);
        let moving = if widget {
            opts.arrange_widgets
        } else {
            opts.align_grid
        };
        if moving {
            if widget {
                tools.push(i);
            } else {
                apps.push(i);
            }
            // Only cut a size that cannot fit even on an empty monitor.
            b.w = b.w.clamp(MIN_W_DIP, work.w.min(MAX_DIP));
            b.h = b.h.clamp(MIN_H_DIP, work.h.min(MAX_DIP));
        } else {
            stationary.push(i);
        }
        if opts.fit_dimensions
            && let Some(height) = measure(b)
        {
            if !height.is_finite() || height <= 0.0 {
                return boxes.to_vec();
            }
            let room = if moving { work.h } else { work.h - b.y };
            b.h = height.clamp(MIN_H_DIP, MAX_DIP).min(room);
        }
    }
    // Fit-only changes must not grow over a pinned fence or another stationary box.
    for &i in &stationary {
        let b = &target[i];
        if b.h == boxes[i].h {
            continue;
        }
        let r = Rect::around(b, 0.0);
        if b.h < MIN_H_DIP
            || b.x < 0.0
            || b.y < 0.0
            || r.right > work.w
            || r.bottom > work.h
            || obstacles
                .iter()
                .chain(stationary.iter().filter(|&&j| i != j).map(|&j| &target[j]))
                .any(|other| r.intersects(Rect::around(other, 0.0)))
        {
            return boxes.to_vec();
        }
    }
    if apps.is_empty() && tools.is_empty() {
        return target;
    }

    let area: f64 = apps
        .iter()
        .chain(&tools)
        .map(|&i| f64::from(target[i].w) * f64::from(target[i].h))
        .sum();
    let uniform = tools.iter().map(|&i| target[i].w).fold(0.0, f32::max);
    let mixed = tools.iter().any(|&i| target[i].w != uniform);
    // Widening a counted widget may reduce its row count and total area.
    if area > f64::from(work.w) * f64::from(work.h) && !(mixed && opts.fit_dimensions) {
        return boxes.to_vec();
    }
    // Relax spacing before giving up. Prefer original widget widths to sacrificing gaps.
    let mut gaps = vec![gap, gap.min(2.0), 0.0];
    gaps.dedup();
    for gap in gaps {
        let mut space = Space::new(work, gap);
        for fixed in obstacles
            .iter()
            .chain(stationary.iter().map(|&i| &target[i]))
        {
            if space.reserve(Rect::around(fixed, gap)).is_none() {
                return boxes.to_vec();
            }
        }
        for unify in [true, false] {
            if !unify && !mixed {
                break;
            }
            let mut trial = target.clone();
            if unify {
                for &i in &tools {
                    let b = &mut trial[i];
                    b.w = uniform;
                    if opts.fit_dimensions
                        && let Some(height) = measure(b)
                    {
                        if !height.is_finite() || height <= 0.0 {
                            return boxes.to_vec();
                        }
                        b.h = height.clamp(MIN_H_DIP, MAX_DIP).min(work.h);
                    }
                }
            }
            if let Some(remaining) = pack(&space, &mut trial, &tools, Style::Right)
                && pack(&remaining, &mut trial, &apps, style).is_some()
            {
                return trial;
            }
            // A widget can take the only tall opening beside a pin. Let the apps
            // claim it first before reducing the gap. Each pass overwrites all x/y.
            if !apps.is_empty()
                && !tools.is_empty()
                && let Some(remaining) = pack(&space, &mut trial, &apps, style)
                && pack(&remaining, &mut trial, &tools, Style::Right).is_some()
            {
                return trial;
            }
        }
    }
    boxes.to_vec()
}
