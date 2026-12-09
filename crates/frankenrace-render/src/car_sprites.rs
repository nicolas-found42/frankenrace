use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use frankenrace_sim::{CarModelSpec, LightMode, WORLD_UNITS_PER_METER};
use masonry::imaging::{Composite, ImageBrushRef, PaintSink, Painter};
use masonry::kurbo::{Affine, Point, Rect, RoundedRect, Size, Stroke};
use masonry::parley::{FontContext, FontWeight, LayoutContext};
use masonry::peniko::{BlendMode, Blob, Color, ColorStop, ColorStops, Extend, Gradient, ImageAlphaType, ImageData, ImageFormat, RadialGradientPosition};

use crate::text::{FontKind, TextAlign, draw_text};

const EMBED_GT4_787B: &[u8] = include_bytes!("../../../assets/cars/gran-turismo-4/gt4_mazd0013.webp");
const EMBED_GT1_RX7: &[u8] = include_bytes!("../../../assets/cars/gran-turismo/gt_simulation_a_a7r.webp");
const EMBED_MCLA_VANTAGE: &[u8] =
    include_bytes!("../../../assets/cars/midnight-club-los-angeles/mcla_vp_am_vantage_07.webp");
const EMBED_MC3_350Z: &[u8] =
    include_bytes!("../../../assets/cars/midnight-club-3-remix/mc3_vp_350z_04.webp");

const MAX_CACHED_CARS: usize = 10;
const MAX_CACHED_THUMB_SHEETS: usize = 2;

pub struct CarSpriteSet {
    pub day: ImageData,
    dusk: Option<ImageData>,
    night: Option<ImageData>,
    pub shadow: ImageData,
    raw_rgba: Arc<Vec<u8>>,
    width: u32,
    height: u32,
}

impl CarSpriteSet {
    fn from_webp_bytes(bytes: &[u8]) -> Option<Self> {
        let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (width, height) = rgba.dimensions();
        let raw = Arc::new(rgba.into_raw());
        let shadow = build_silhouette_shadow(&raw, width, height);
        let day = ImageData {
            data: Blob::new(Arc::clone(&raw) as Arc<dyn AsRef<[u8]> + Send + Sync>),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
            width,
            height,
        };
        Some(Self {
            day,
            dusk: None,
            night: None,
            shadow,
            raw_rgba: raw,
            width,
            height,
        })
    }

    pub fn image_for_light(&mut self, light: LightMode) -> &ImageData {
        match light {
            LightMode::Day => &self.day,
            LightMode::Dusk => self
                .dusk
                .get_or_insert_with(|| grade_sprite(&self.raw_rgba, self.width, self.height, LightMode::Dusk)),
            LightMode::Night => self
                .night
                .get_or_insert_with(|| grade_sprite(&self.raw_rgba, self.width, self.height, LightMode::Night)),
        }
    }
}

pub struct CarSpriteCache {
    cars: HashMap<String, CarSpriteSet>,
    lru: VecDeque<String>,
    pending_car_fetches: Vec<(String, String)>,
    requested_cars: HashSet<String>,
    thumb_sheets: HashMap<usize, ImageData>,
    thumb_lru: VecDeque<usize>,
    pending_thumb_fetches: Vec<usize>,
    requested_thumbs: HashSet<usize>,
    #[cfg(not(target_arch = "wasm32"))]
    cars_root: Option<std::path::PathBuf>,
}

impl Default for CarSpriteCache {
    fn default() -> Self {
        Self::new()
    }
}

impl CarSpriteCache {
    pub fn new() -> Self {
        Self {
            cars: HashMap::new(),
            lru: VecDeque::new(),
            pending_car_fetches: Vec::new(),
            requested_cars: HashSet::new(),
            thumb_sheets: HashMap::new(),
            thumb_lru: VecDeque::new(),
            pending_thumb_fetches: Vec::new(),
            requested_thumbs: HashSet::new(),
            #[cfg(not(target_arch = "wasm32"))]
            cars_root: find_cars_assets_dir(),
        }
    }

    fn touch_car(&mut self, id: &str) {
        if let Some(pos) = self.lru.iter().position(|k| k == id) {
            self.lru.remove(pos);
        }
        self.lru.push_back(id.to_string());
        while self.lru.len() > MAX_CACHED_CARS {
            if let Some(evict) = self.lru.pop_front() {
                self.cars.remove(&evict);
                self.requested_cars.remove(&evict);
            }
        }
    }

    fn touch_thumb(&mut self, sheet: usize) {
        if let Some(pos) = self.thumb_lru.iter().position(|&k| k == sheet) {
            self.thumb_lru.remove(pos);
        }
        self.thumb_lru.push_back(sheet);
        while self.thumb_lru.len() > MAX_CACHED_THUMB_SHEETS {
            if let Some(evict) = self.thumb_lru.pop_front() {
                self.thumb_sheets.remove(&evict);
                self.requested_thumbs.remove(&evict);
            }
        }
    }

    fn embedded_bytes(id: &str) -> Option<&'static [u8]> {
        match id {
            "gran-turismo-4/gt4_mazd0013" => Some(EMBED_GT4_787B),
            "gran-turismo/gt_simulation_a_a7r" => Some(EMBED_GT1_RX7),
            "midnight-club-los-angeles/mcla_vp_am_vantage_07" => Some(EMBED_MCLA_VANTAGE),
            "midnight-club-3-remix/mc3_vp_350z_04" => Some(EMBED_MC3_350Z),
            _ => None,
        }
    }

    pub fn get_car(&mut self, spec: &CarModelSpec) -> Option<&mut CarSpriteSet> {
        if !self.cars.contains_key(&spec.id) {
            if let Some(bytes) = Self::embedded_bytes(&spec.id) {
                if let Some(set) = CarSpriteSet::from_webp_bytes(bytes) {
                    self.cars.insert(spec.id.clone(), set);
                    self.touch_car(&spec.id);
                }
            } else {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    if let Some(root) = &self.cars_root {
                        let path = root.join(&spec.file);
                        if let Ok(bytes) = std::fs::read(&path)
                            && let Some(set) = CarSpriteSet::from_webp_bytes(&bytes)
                        {
                            self.cars.insert(spec.id.clone(), set);
                            self.touch_car(&spec.id);
                        }
                    }
                }
                #[cfg(target_arch = "wasm32")]
                {
                    if self.requested_cars.insert(spec.id.clone()) {
                        self.pending_car_fetches
                            .push((spec.id.clone(), spec.file.clone()));
                    }
                }
            }
        }
        if self.cars.contains_key(&spec.id) {
            self.touch_car(&spec.id);
            self.cars.get_mut(&spec.id)
        } else {
            None
        }
    }

    pub fn get_thumb_sheet(&mut self, sheet: usize) -> Option<&ImageData> {
        if !self.thumb_sheets.contains_key(&sheet) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                if let Some(root) = &self.cars_root {
                    let path = root.join(format!("thumbs-{sheet:02}.webp"));
                    if let Ok(bytes) = std::fs::read(&path)
                        && let Ok(img) = image::load_from_memory(&bytes)
                    {
                        let rgba = img.to_rgba8();
                        let (width, height) = rgba.dimensions();
                        let data = ImageData {
                            data: Blob::new(Arc::new(rgba.into_raw())),
                            format: ImageFormat::Rgba8,
                            alpha_type: ImageAlphaType::Alpha,
                            width,
                            height,
                        };
                        self.thumb_sheets.insert(sheet, data);
                        self.touch_thumb(sheet);
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                if self.requested_thumbs.insert(sheet) {
                    self.pending_thumb_fetches.push(sheet);
                }
            }
        }
        if self.thumb_sheets.contains_key(&sheet) {
            self.touch_thumb(sheet);
            self.thumb_sheets.get(&sheet)
        } else {
            None
        }
    }

    pub fn take_pending_car_fetches(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.pending_car_fetches)
    }

    pub fn insert_car_webp(&mut self, id: &str, bytes: &[u8]) -> bool {
        if let Some(set) = CarSpriteSet::from_webp_bytes(bytes) {
            self.cars.insert(id.to_string(), set);
            self.touch_car(id);
            true
        } else {
            false
        }
    }

    pub fn mark_car_fetch_failed(&mut self, id: &str) {
        self.requested_cars.insert(id.to_string());
    }

    pub fn take_pending_thumb_fetches(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.pending_thumb_fetches)
    }

    pub fn insert_thumb_webp(&mut self, sheet: usize, bytes: &[u8]) -> bool {
        if let Ok(img) = image::load_from_memory(bytes) {
            let rgba = img.to_rgba8();
            let (width, height) = rgba.dimensions();
            self.thumb_sheets.insert(
                sheet,
                ImageData {
                    data: Blob::new(Arc::new(rgba.into_raw())),
                    format: ImageFormat::Rgba8,
                    alpha_type: ImageAlphaType::Alpha,
                    width,
                    height,
                },
            );
            self.touch_thumb(sheet);
            true
        } else {
            false
        }
    }

    pub fn cached_car_count(&self) -> usize {
        self.cars.len()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn find_cars_assets_dir() -> Option<std::path::PathBuf> {
    if let Ok(env_dir) = std::env::var("FRANKENRACE_ASSETS_DIR") {
        let p = std::path::PathBuf::from(env_dir);
        let cars = p.join("cars");
        if cars.join("catalog.json").is_file() {
            return Some(cars);
        }
        if p.join("catalog.json").is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for cand in [
            dir.join("assets/cars"),
            dir.join("../assets/cars"),
            dir.join("../../assets/cars"),
        ] {
            if cand.join("catalog.json").is_file() {
                return Some(cand);
            }
        }
    }
    let cwd = std::path::PathBuf::from("assets/cars");
    if cwd.join("catalog.json").is_file() {
        return Some(cwd);
    }
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/cars");
    if manifest_dir.join("catalog.json").is_file() {
        return Some(manifest_dir);
    }
    None
}

/// Builds a soft 256x128 silhouette contact/cast shadow mask from any resolution car sprite's alpha.
fn build_silhouette_shadow(rgba: &[u8], w: u32, h: u32) -> ImageData {
    let step = (w / 256).max(2) as usize;
    let sw = (w as usize / step).max(1);
    let sh = (h as usize / step).max(1);
    let mut alpha = vec![0.0f32; sw * sh];
    let inv_area = 1.0 / (step * step) as f32;

    for y in 0..sh {
        for x in 0..sw {
            let mut sum = 0.0f32;
            for dy in 0..step {
                let sy = (y * step + dy).min(h as usize - 1);
                for dx in 0..step {
                    let sx = (x * step + dx).min(w as usize - 1);
                    sum += rgba[(sy * w as usize + sx) * 4 + 3] as f32 / 255.0;
                }
            }
            alpha[y * sw + x] = sum * inv_area;
        }
    }

    // Two separable box-blur passes approximate a smooth Gaussian penumbra.
    let mut tmp = vec![0.0f32; sw * sh];
    for radius in [4isize, 3isize] {
        let denom = (2 * radius + 1) as f32;
        for y in 0..sh {
            let row = y * sw;
            for x in 0..sw {
                let mut acc = 0.0f32;
                for k in -radius..=radius {
                    let ix = (x as isize + k).clamp(0, sw as isize - 1) as usize;
                    acc += alpha[row + ix];
                }
                tmp[row + x] = acc / denom;
            }
        }
        for y in 0..sh {
            for x in 0..sw {
                let mut acc = 0.0f32;
                for k in -radius..=radius {
                    let iy = (y as isize + k).clamp(0, sh as isize - 1) as usize;
                    acc += tmp[iy * sw + x];
                }
                alpha[y * sw + x] = acc / denom;
            }
        }
    }

    let mut out = vec![0u8; sw * sh * 4];
    for (i, &av) in alpha.iter().enumerate() {
        let a = (av.clamp(0.0, 1.0) * 255.0).round() as u8;
        let k = i * 4;
        out[k] = 10;
        out[k + 1] = 13;
        out[k + 2] = 17;
        out[k + 3] = a;
    }

    ImageData {
        data: Blob::new(Arc::new(out)),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: sw as u32,
        height: sh as u32,
    }
}

/// Applies a physically-motivated Dusk or Night floodlight grade while preserving glossy specular peaks.
fn grade_sprite(rgba: &[u8], w: u32, h: u32, light: LightMode) -> ImageData {
    let mut out = rgba.to_vec();
    for px in out.as_chunks_mut::<4>().0 {
        if px[3] == 0 {
            continue;
        }
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        // Smooth specular highlight preservation so clearcoat streaks still glint at dusk/night.
        let spec_t = ((lum - 0.52) / 0.44).clamp(0.0, 1.0);
        let spec_keep = spec_t * spec_t * (3.0 - 2.0 * spec_t);

        let (nr, ng, nb) = match light {
            LightMode::Day => (r, g, b),
            LightMode::Dusk => {
                let dr = (r * 0.96 + 0.025).min(1.0);
                let dg = g * 0.85 + 0.008;
                let db = b * 0.72 + 0.015;
                (
                    dr + (r * 1.04 - dr) * spec_keep * 0.45,
                    dg + (g * 0.95 - dg) * spec_keep * 0.45,
                    db + (b * 0.84 - db) * spec_keep * 0.45,
                )
            }
            LightMode::Night => {
                let dr = r * 0.44 + 0.012;
                let dg = g * 0.50 + 0.022;
                let db = b * 0.64 + 0.042;
                (
                    dr + (r * 0.88 - dr) * spec_keep * 0.60,
                    dg + (g * 0.90 - dg) * spec_keep * 0.60,
                    db + (b * 0.96 - db) * spec_keep * 0.60,
                )
            }
        };
        px[0] = (nr.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[1] = (ng.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[2] = (nb.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    ImageData {
        data: Blob::new(Arc::new(out)),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: w,
        height: h,
    }
}

/// Renders a crisp studio top-down garage showroom preview for the selected car model.
pub fn render_garage_preview<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<masonry::core::BrushIndex>,
    cache: &mut CarSpriteCache,
    spec: &CarModelSpec,
    slot_label: &str,
    size: Size,
) {
    let (w, h) = (size.width, size.height);
    let bounds = RoundedRect::new(0.0, 0.0, w, h, 8.0);
    let mut bg_grad = Gradient {
        kind: RadialGradientPosition {
            start_center: Point::new(w * 0.5, h * 0.48),
            start_radius: 4.0,
            end_center: Point::new(w * 0.5, h * 0.5),
            end_radius: (w.max(h) * 0.65) as f32,
        }
        .into(),
        extend: Extend::Pad,
        ..Default::default()
    };
    bg_grad.stops = ColorStops(
        [
            ColorStop::from((0.0, Color::from_rgb8(0x2b, 0x33, 0x42))),
            ColorStop::from((0.65, Color::from_rgb8(0x18, 0x1f, 0x2c))),
            ColorStop::from((1.0, Color::from_rgb8(0x10, 0x15, 0x1f))),
        ]
        .into_iter()
        .collect(),
    );
    painter.fill(bounds, &bg_grad).draw();
    painter
        .stroke(bounds, &Stroke::new(1.0), Color::from_rgba8(0, 212, 255, 70))
        .draw();

    // Subtle pit-box corner guide marks
    let pad = 10.0;
    let mark_c = Color::from_rgba8(255, 209, 102, 70);
    let box_rect = Rect::new(pad + 6.0, 24.0, w - pad - 6.0, h - 22.0);
    painter
        .stroke(box_rect, &Stroke::new(0.8), mark_c)
        .draw();

    if let Some(set) = cache.get_car(spec) {
        let avail_w = (w - 28.0).max(40.0);
        let avail_h = (h - 46.0).max(20.0);
        // Fit the sprite's calibrated canvas inside a 7.0 × 3.5 m pit bay.
        let px_per_m = (avail_w / 7.0).min(avail_h / 3.5);
        let (canvas_w, canvas_h) = spec.draw_dimensions();
        let raw_w = canvas_w / WORLD_UNITS_PER_METER * px_per_m;
        let raw_h = canvas_h / WORLD_UNITS_PER_METER * px_per_m;
        let fit = (avail_w / raw_w).min(avail_h / raw_h).min(1.0);
        let draw_w = raw_w * fit;
        let draw_h = raw_h * fit;
        let ox = (w - draw_w) * 0.5;
        let oy = (h - draw_h) * 0.5 + 1.0;

        // Soft studio contact shadow
        let sh_xf = Affine::translate((ox + 2.0, oy + 4.0))
            * Affine::scale_non_uniform(
                draw_w / set.shadow.width as f64,
                draw_h / set.shadow.height as f64,
            );
        painter
            .fill(
                Rect::new(0.0, 0.0, set.shadow.width as f64, set.shadow.height as f64),
                ImageBrushRef::from(&set.shadow),
            )
            .transform(sh_xf)
            .composite(Composite::new(BlendMode::default(), 0.62))
            .draw();

        // Crisp 1024x512 top-down Cycles car render
        let car_xf = Affine::translate((ox, oy))
            * Affine::scale_non_uniform(
                draw_w / f64::from(set.day.width),
                draw_h / f64::from(set.day.height),
            );
        painter.draw_image(&set.day, car_xf);
    }

    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!("{slot_label} · {}", spec.game_short),
        10.0,
        15.0,
        10.0,
        FontWeight::BOLD,
        Color::from_rgb8(0x00, 0xd4, 0xff),
        TextAlign::Left,
        FontKind::Mono,
    );
    let running_gear = spec.running_gear();
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!(
            "{:.2} m × {:.2} m",
            running_gear.length_m, running_gear.width_m
        ),
        w - 10.0,
        15.0,
        10.0,
        FontWeight::NORMAL,
        Color::from_rgb8(0x94, 0xa3, 0xb8),
        TextAlign::Right,
        FontKind::Mono,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &spec.name,
        w * 0.5,
        h - 7.0,
        11.0,
        FontWeight::BOLD,
        Color::from_rgb8(0xf1, 0xf5, 0xf9),
        TextAlign::Center,
        FontKind::Sans,
    );
}

/// Renders up to 4 visible car thumbnails from the paginated contact sheets inside a strip.
pub fn render_garage_thumb_strip<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    cache: &mut CarSpriteCache,
    specs: &[&CarModelSpec],
    selected_id: &str,
    thumb_grid: [u32; 2],
    thumb_size: [u32; 2],
    size: Size,
) {
    let (w, h) = (size.width, size.height);
    if specs.is_empty() {
        return;
    }
    let cols = specs.len();
    let gap = 6.0;
    let cell_w = ((w - gap * (cols.saturating_sub(1)) as f64) / cols as f64).max(20.0);
    let cell_h = h.max(20.0);
    let grid_cols = thumb_grid[0].max(1) as usize;
    let tw = f64::from(thumb_size[0].max(1));
    let th = f64::from(thumb_size[1].max(1));

    for (i, spec) in specs.iter().enumerate() {
        let x0 = i as f64 * (cell_w + gap);
        let cell = RoundedRect::new(x0, 0.0, x0 + cell_w, cell_h, 5.0);
        let is_sel = spec.id == selected_id;
        painter
            .fill(
                cell,
                if is_sel {
                    Color::from_rgb8(0x1f, 0x2d, 0x42)
                } else {
                    Color::from_rgb8(0x14, 0x1b, 0x28)
                },
            )
            .draw();

        if let Some(sheet) = cache.get_thumb_sheet(spec.thumb_sheet) {
            let sx_col = (spec.thumb_idx % grid_cols) as f64;
            let sy_row = (spec.thumb_idx / grid_cols) as f64;
            let pad = 3.0;
            let (canvas_w, canvas_h) = spec.draw_dimensions();
            let scale = ((cell_w - pad * 2.0) / canvas_w).min((cell_h - pad * 2.0) / canvas_h);
            let dw = canvas_w * scale;
            let dh = canvas_h * scale;
            let dx = x0 + (cell_w - dw) * 0.5;
            let dy = (cell_h - dh) * 0.5;
            let clip_rect = Rect::new(dx, dy, dx + dw, dy + dh);
            let xf = Affine::translate((dx - sx_col * dw, dy - sy_row * dh))
                * Affine::scale_non_uniform(dw / tw, dh / th);
            painter.with_fill_clip(clip_rect, |p| {
                p.draw_image(sheet, xf);
            });
        }

        painter
            .stroke(
                cell,
                &Stroke::new(if is_sel { 1.5 } else { 0.8 }),
                if is_sel {
                    Color::from_rgb8(0x00, 0xd4, 0xff)
                } else {
                    Color::from_rgba8(255, 255, 255, 28)
                },
            )
            .draw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frankenrace_sim::{GameFilter, car_catalog};

    #[test]
    fn sprite_cache_loads_all_five_games_grades_lighting_and_bounds_lru() {
        let cat = car_catalog();
        let mut cache = CarSpriteCache::new();

        for gf in [
            GameFilter::GranTurismo4,
            GameFilter::GranTurismo,
            GameFilter::MidnightClub3,
            GameFilter::MidnightClubLA,
            GameFilter::FordRacing2,
        ] {
            let idxs = cat.filter_indices(gf, "");
            assert!(!idxs.is_empty());
            let spec = &cat.cars[idxs[0]];
            let set = cache
                .get_car(spec)
                .unwrap_or_else(|| panic!("expected baked sprite for {}", spec.id));
            assert_eq!(
                (set.day.width, set.day.height),
                (1024, 512),
                "unexpected sprite size for {}: {}x{}",
                spec.id,
                set.day.width,
                set.day.height
            );
            assert_eq!((set.shadow.width, set.shadow.height), (256, 128));
            let dusk = set.image_for_light(LightMode::Dusk);
            assert_eq!((dusk.width, dusk.height), (set.day.width, set.day.height));
            let night = set.image_for_light(LightMode::Night);
            assert_eq!((night.width, night.height), (set.day.width, set.day.height));
        }

        // Verify LRU eviction prevents unbounded Vello atlas growth
        for spec in cat.cars.iter().take(20) {
            assert!(cache.get_car(spec).is_some(), "missing sprite {}", spec.id);
        }
        assert!(
            cache.cached_car_count() <= MAX_CACHED_CARS,
            "LRU cache exceeded limit: {}",
            cache.cached_car_count()
        );

        let sheet = cache.get_thumb_sheet(0).expect("thumbnail sheet 0");
        assert_eq!((sheet.width, sheet.height), (1024, 512));
    }
}
