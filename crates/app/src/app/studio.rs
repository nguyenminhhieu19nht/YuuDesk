//! Layout Studio: one geometry-only contract for Settings, Auto-Organizer and Pocket.
//! Imported data is always compared to a fresh local projection, never deserialized as config.
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use pecofence_core::{
    auto_organize::{FenceBox, OrganizeOptions, WorkDip, plan_measured},
    geometry,
};
use qrcodegen::{QrCode, QrCodeEcc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

const LIMIT: u64 = 1024 * 1024;
const FORMAT: &str = "yuudesk.layout/1";
const POCKET: &str = "https://nguyenminhhieu19nht.github.io/YuuDesk/#layout=";
type Checked<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Layout {
    format: String,
    revision: String,
    screens: Vec<Screen>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Screen {
    id: String,
    width: i32,
    height: i32,
    fences: Vec<Tile>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Tile {
    id: String,
    title: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    locked: bool,
    count: usize,
}

impl Tile {
    fn rect(&self, work: &WorkArea) -> RECT {
        // Round shared edges together at fractional DPI.
        let px = |dip: i32| (dip as f32 * work.scale()).round() as i32;
        RECT {
            left: work.left + px(self.x),
            top: work.top + px(self.y),
            right: work.left + px(self.x + self.width),
            bottom: work.top + px(self.y + self.height),
        }
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }
}

impl Screen {
    fn validate(&self, plan: &Self) -> Checked<()> {
        if (self.id.as_str(), self.width, self.height, self.fences.len())
            != (plan.id.as_str(), plan.width, plan.height, plan.fences.len())
        {
            return Err("invalid");
        }
        for (old, new) in self.fences.iter().zip(&plan.fences) {
            if old.id != new.id
                || old.locked != new.locked
                || old.count != new.count
                || old.title != new.title
                || (old.locked && old != new)
            {
                return Err("invalid");
            }
            if !(geometry::MIN_W_DIP as i32..=geometry::MAX_DIP as i32).contains(&new.width)
                || !(geometry::MIN_H_DIP as i32..=geometry::MAX_DIP as i32).contains(&new.height)
                || !(0..=self.width - new.width).contains(&new.x)
                || !(0..=self.height - new.height).contains(&new.y)
            {
                return Err("bounds");
            }
        }
        // Existing overlaps between untouched fences on another monitor do not block a repair.
        for (i, tile) in plan.fences.iter().enumerate() {
            if tile != &self.fences[i]
                && plan
                    .fences
                    .iter()
                    .enumerate()
                    .any(|(j, other)| i != j && tile.overlaps(other))
            {
                return Err("overlap");
            }
        }
        Ok(())
    }
}

impl Layout {
    fn validate(&self, plan: &Self) -> Checked<()> {
        if plan.format != FORMAT {
            return Err("invalid");
        }
        if self.revision != plan.revision || self.screens.len() != plan.screens.len() {
            return Err("stale");
        }
        for (old, new) in self.screens.iter().zip(&plan.screens) {
            old.validate(new)?;
        }
        Ok(())
    }

    fn link(&self) -> Checked<String> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder
            .write_all(&serde_json::to_vec(self).map_err(|_| "invalid")?)
            .map_err(|_| "io")?;
        let data = encoder.finish().map_err(|_| "io")?;
        Ok(format!("{POCKET}{}", URL_SAFE_NO_PAD.encode(data)))
    }
}

fn read_layout(input: impl Read) -> Checked<Layout> {
    let mut buf = Vec::new();
    input
        .take(LIMIT + 1)
        .read_to_end(&mut buf)
        .map_err(|_| "invalid")?;
    if buf.len() as u64 > LIMIT {
        return Err("invalid");
    }
    serde_json::from_slice(&buf).map_err(|_| "invalid")
}

fn read_code(code: &str) -> Checked<Layout> {
    let raw = code
        .trim()
        .strip_prefix("YD1:")
        .filter(|s| s.len() <= LIMIT as usize * 2)
        .ok_or("invalid")?;
    let gzip = URL_SAFE_NO_PAD.decode(raw).map_err(|_| "invalid")?;
    read_layout(GzDecoder::new(&gzip[..]))
}

fn qr_rows(link: &str) -> Checked<Vec<String>> {
    let qr = QrCode::encode_text(link, QrCodeEcc::Medium).map_err(|_| "large")?;
    Ok((0..qr.size())
        .map(|y| {
            (0..qr.size())
                .map(|x| if qr.get_module(x, y) { '1' } else { '0' })
                .collect()
        })
        .collect())
}

impl App {
    fn studio_layout(&self) -> Layout {
        let mut fingerprint = Sha256::new();
        let mut screens = Vec::new();
        for (n, work) in self.state.work_areas.iter().enumerate() {
            fingerprint.update(work.device_path.as_bytes());
            fingerprint.update(work.dpi.to_le_bytes());
            let width = work.width_dip().floor() as i32;
            let height = work.height_dip().floor() as i32;
            let mut fences = Vec::new();
            for (index, f) in self.state.fences().iter().enumerate() {
                if f.tab_host.is_some()
                    || f.is_loose_area()
                    || self
                        .fences
                        .get(&f.id)
                        .is_none_or(|w| w.is_desktop_arranged())
                {
                    continue;
                }
                if !geometry::resolve_work_area(&f.geometry, &self.state.work_areas)
                    .is_some_and(|w| std::ptr::eq(w, work))
                {
                    continue;
                }
                let px = self.state.fence_px_rect(f);
                let dip = |v: i32| (v as f32 / work.scale()).round() as i32;
                let w = dip(px.width()).min(width);
                let h = dip(px.height()).min(height);
                let private = f.private_box.is_some();
                fingerprint.update(f.id.as_bytes());
                for edge in [px.left, px.top, px.right, px.bottom] {
                    fingerprint.update(edge.to_le_bytes());
                }
                fences.push(Tile {
                    id: format!("f{index}"),
                    title: if private {
                        "Vault".into()
                    } else {
                        f.title.clone()
                    },
                    x: dip(px.left - work.left).clamp(0, width - w),
                    y: dip(px.top - work.top).clamp(0, height - h),
                    width: w,
                    height: h,
                    locked: f.locked
                        || private
                        || f.view.auto_height
                        || !self.state.on_current_desktop(f.id),
                    count: if private {
                        0
                    } else {
                        self.state.own_item_count(f)
                    },
                });
            }
            screens.push(Screen {
                id: format!("s{n}"),
                width,
                height,
                fences,
            });
        }
        fingerprint.update(serde_json::to_vec(&screens).unwrap_or_default());
        Layout {
            format: FORMAT.into(),
            revision: URL_SAFE_NO_PAD.encode(&fingerprint.finalize()[..16]),
            screens,
        }
    }

    fn studio_plan(
        &self,
        base: &Layout,
        opts: &OrganizeOptions,
        preset: &str,
        screen: Option<&str>,
        gap: f32,
        pins: &HashSet<&str>,
    ) -> Layout {
        let mut plan = base.clone();
        let widgets = self.organize_widget_ids();
        for (original, target) in base.screens.iter().zip(&mut plan.screens) {
            if screen.is_some_and(|id| id != original.id) {
                continue;
            }
            let mut boxes = Vec::new();
            let mut obstacles = Vec::new();
            let mut movable = Vec::new();
            for (i, t) in original.fences.iter().enumerate() {
                let f = &self.state.fences()[t.id[1..].parse::<usize>().unwrap()];
                let b = FenceBox {
                    id: f.id,
                    x: t.x as f32,
                    y: t.y as f32,
                    w: t.width as f32,
                    h: t.height as f32,
                };
                if t.locked || pins.contains(t.id.as_str()) {
                    obstacles.push(b);
                } else {
                    boxes.push(b);
                    movable.push(i);
                }
            }
            if boxes.is_empty() {
                continue;
            }
            let work = WorkDip::new(original.width as f32, original.height as f32);
            let placed =
                plan_measured(&boxes, &obstacles, &widgets, opts, work, gap, preset, |b| {
                    let window = self.fences.get(&b.id)?;
                    let active = self.state.fence(window.active_fence())?;
                    if !active.holds_items()
                        || active.private_box.is_some()
                        || self.state.portal_path(active.id).is_some()
                    {
                        return None;
                    }
                    window.organizer_height_dip()
                });
            for (i, b) in movable.into_iter().zip(placed) {
                let t = &mut target.fences[i];
                t.x = b.x.round() as i32;
                t.y = b.y.round() as i32;
                t.width = (b.x + b.w).round() as i32 - t.x;
                t.height = (b.y + b.h).round() as i32 - t.y;
            }
            if original.validate(target).is_err() {
                target.clone_from(original);
            }
        }
        plan
    }

    fn studio_commit(&mut self, base: &Layout, plan: &Layout, snapshot: bool) -> Checked<usize> {
        base.validate(plan)?;
        let mut changes = Vec::new();
        for ((old, new), work) in base
            .screens
            .iter()
            .zip(&plan.screens)
            .zip(&self.state.work_areas)
        {
            for (a, b) in old.fences.iter().zip(&new.fences) {
                if a == b {
                    continue;
                }
                // Only the local projection supplies indices; no external id is resolved by title.
                let f = &self.state.fences()[a.id[1..].parse::<usize>().unwrap()];
                let p = self.state.fence_px_rect(f);
                changes.push((
                    f.id,
                    RECT {
                        left: p.left,
                        right: p.right,
                        top: p.top,
                        bottom: p.bottom,
                    },
                    b.rect(work),
                ));
            }
        }
        if changes.is_empty() {
            return Ok(0);
        }
        if snapshot && self.auto_snapshot_named("before-layout-studio").is_none() {
            return Err("full");
        }
        for (i, &(id, _, rect)) in changes.iter().enumerate() {
            if !self.put_fence_at(id, rect) {
                for &(done, before, _) in &changes[..i] {
                    self.put_fence_at(done, before);
                }
                return Err("stale");
            }
        }
        if snapshot {
            self.note_studio_for_undo(changes.iter().map(|&(id, old, _)| (id, old)).collect());
        }
        self.schedule_save();
        Ok(changes.len())
    }

    pub(super) fn organize_layout(&mut self, opts: &OrganizeOptions) -> usize {
        let base = self.studio_layout();
        let gap = self.state.config.settings.snapping.gap_px as f32;
        let plan = self.studio_plan(&base, opts, "balanced", None, gap, &HashSet::new());
        self.studio_commit(&base, &plan, false).unwrap_or(0)
    }

    pub(super) fn studio_message(&mut self, v: &Value) {
        let message = self
            .studio_request(v)
            .unwrap_or_else(|error| json!({"error":error}));
        if let Some(host) = &self.settings {
            host.post_json(&json!({"type":"studio", "result":message}).to_string());
        }
    }

    fn studio_request(&mut self, v: &Value) -> Checked<Value> {
        let base = self.studio_layout();
        let owner = self.settings.as_ref().map(|h| h.hwnd());
        let op = v["op"].as_str().ok_or("invalid")?;
        let gap = self.state.config.settings.snapping.gap_px.clamp(0, 64);
        let plan = match op {
            "load" => return Ok(json!({"base":base,"gap":gap})),
            "preview" => {
                if v["revision"] != base.revision {
                    return Err("stale");
                }
                let preset = v["preset"].as_str().ok_or("invalid")?;
                let pins = v["pins"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                let opts = OrganizeOptions {
                    fit_dimensions: v["fit"] == true,
                    align_grid: true,
                    arrange_widgets: v["widgets"] == true,
                    ..Default::default()
                };
                self.studio_plan(
                    &base,
                    &opts,
                    preset,
                    v["screen"].as_str(),
                    v["gap"].as_u64().unwrap_or(gap as u64).min(64) as f32,
                    &pins,
                )
            }
            "import" => {
                let Some(path) =
                    pecofence_platform::filedialog::open_json(owner, "YuuDesk Pocket · JSON")
                        .map_err(|_| "io")?
                else {
                    return Ok(json!({}));
                };
                read_layout(std::fs::File::open(path).map_err(|_| "io")?)?
            }
            "paste" => read_code(v["code"].as_str().ok_or("invalid")?)?,
            "apply" | "export" | "qr" => {
                serde_json::from_value(v["plan"].clone()).map_err(|_| "invalid")?
            }
            _ => return Err("invalid"),
        };
        base.validate(&plan)?;
        match op {
            "apply" => {
                if self.state.locked_config.is_some() {
                    return Err("io");
                }
                let count = self.studio_commit(&base, &plan, true)?;
                self.push_settings_state();
                Ok(json!({"applied":count, "base":self.studio_layout()}))
            }
            "export" => {
                let Some(path) = pecofence_platform::filedialog::save_json(
                    owner,
                    "YuuDesk Pocket · JSON",
                    "YuuDesk.layout.json",
                )
                .map_err(|_| "io")?
                else {
                    return Ok(json!({}));
                };
                let bytes = serde_json::to_vec_pretty(&plan).map_err(|_| "invalid")?;
                std::fs::write(path, bytes).map_err(|_| "io")?;
                Ok(json!({"exported":true}))
            }
            "qr" => Ok(json!({"qr":qr_rows(&plan.link()?)?})),
            _ => Ok(json!({"base":base, "plan":plan})),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Layout {
        serde_json::from_value(json!({
            "format": FORMAT, "revision":"desk-a",
            "screens":[{"id":"s0", "width":800, "height":600,"fences":[
                {"id":"f0","title":"Ảnh 旅行","x":0,"y":0,"width":150,"height":120,"locked":false,"count":2},
                {"id":"f1","title":"Vault","x":300,"y":0,"width":200,"height":120,"locked":true,"count":0}
            ]}]
        })).unwrap()
    }

    #[test]
    fn pocket_roundtrip_keeps_unicode_and_qr_is_square() {
        let mut edit = fixture();
        edit.screens[0].fences[0].x = 150;
        let link = edit.link().unwrap();
        let code = link.replace(POCKET, "YD1:");
        let got = read_code(&code).unwrap();
        assert_eq!(got, edit);
        assert!(fixture().validate(&got).is_ok());
        let rows = qr_rows(&link).unwrap();
        assert!(rows.len() >= 21 && rows.iter().all(|row| row.len() == rows.len()));
    }

    #[test]
    fn stale_and_modified_layouts_are_refused_before_any_move() {
        let base = fixture();
        let mut plan = base.clone();
        plan.revision.push('!');
        assert_eq!(base.validate(&plan), Err("stale"));
        for (field, value) in [
            ("id", json!("f1")),
            ("title", json!("rename")),
            ("width", json!(63)),
            ("y", json!(-1)),
            ("height", json!(601)),
            ("x", json!(i32::MAX)),
            ("x", json!(151)),
        ] {
            let mut doc = serde_json::to_value(&base).unwrap();
            doc["screens"][0]["fences"][0][field] = value;
            assert!(
                base.validate(&serde_json::from_value(doc).unwrap())
                    .is_err()
            );
        }
        let mut plan = base.clone();
        plan.screens[0].fences[1].x += 1;
        assert_eq!(base.validate(&plan), Err("invalid"));
        let mut doc = serde_json::to_value(&base).unwrap();
        doc["settings"] = json!({});
        assert!(serde_json::from_value::<Layout>(doc).is_err());
    }

    #[test]
    fn compressed_input_cannot_exceed_file_limit() {
        let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
        gzip.write_all(&serde_json::to_vec(&fixture()).unwrap())
            .unwrap();
        gzip.write_all(&vec![b' '; LIMIT as usize]).unwrap();
        assert!(
            read_code(&format!(
                "YD1:{}",
                URL_SAFE_NO_PAD.encode(gzip.finish().unwrap())
            ))
            .is_err()
        );
    }
}
