use std::sync::Arc;

use frankenrace_sim::LightMode;
use masonry::parley::FontContext;
use masonry::peniko::{Blob, ImageAlphaType, ImageData, ImageFormat};

use crate::car_sprites::CarSpriteCache;
use crate::map_tiles::MapTileCache;
use crate::wet_surface::WetSurface;

pub const VENUE_DAY_WEBP: &[u8] = include_bytes!("../../../assets/venue-day.webp");
pub const VENUE_DUSK_WEBP: &[u8] = include_bytes!("../../../assets/venue-dusk.webp");
pub const VENUE_NIGHT_WEBP: &[u8] = include_bytes!("../../../assets/venue-night.webp");
pub const SURFACE_MAP_PNG: &[u8] = include_bytes!("../../../assets/surface-map.png");
pub const BARLOW_CONDENSED_TTF: &[u8] =
    include_bytes!("../../../assets/BarlowCondensed-BoldItalic.ttf");

/// Target resolution for decoded venue plates. Fits cleanly alongside the
/// 1400x1134 wet-surface texture inside a 4096x4096 Vello image atlas on both
/// native GPUs and WebGPU while staying crisp across all 7 cameras.
const PLATE_TARGET_W: u32 = 2560;
const PLATE_TARGET_H: u32 = 2072;

pub struct RenderResources {
    plate_day: Option<ImageData>,
    plate_dusk: Option<ImageData>,
    plate_night: Option<ImageData>,
    pub headlamp_beam: ImageData,
    pub wet_surface: WetSurface,
    pub car_sprites: CarSpriteCache,
    pub map_tiles: MapTileCache,
    font_registered: bool,
}

impl Default for RenderResources {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderResources {
    pub fn new() -> Self {
        Self {
            plate_day: None,
            plate_dusk: None,
            plate_night: None,
            headlamp_beam: make_headlamp_beam(),
            wet_surface: WetSurface::new(),
            car_sprites: CarSpriteCache::new(),
            map_tiles: MapTileCache::new(),
            font_registered: false,
        }
    }

    pub fn ensure_fonts(&mut self, font_cx: &mut FontContext) {
        if !self.font_registered {
            font_cx
                .collection
                .register_fonts(Blob::new(Arc::new(BARLOW_CONDENSED_TTF.to_vec())), None);
            self.font_registered = true;
        }
    }

    pub fn venue_plate(&mut self, light: LightMode) -> &ImageData {
        match light {
            LightMode::Day => self
                .plate_day
                .get_or_insert_with(|| decode_venue_plate(VENUE_DAY_WEBP)),
            LightMode::Dusk => self
                .plate_dusk
                .get_or_insert_with(|| decode_venue_plate(VENUE_DUSK_WEBP)),
            LightMode::Night => self
                .plate_night
                .get_or_insert_with(|| decode_venue_plate(VENUE_NIGHT_WEBP)),
        }
    }
}

fn decode_venue_plate(bytes: &[u8]) -> ImageData {
    let img = image::load_from_memory(bytes)
        .expect("embedded venue WebP must decode cleanly")
        .resize_exact(
            PLATE_TARGET_W,
            PLATE_TARGET_H,
            image::imageops::FilterType::Triangle,
        )
        .to_rgba8();
    let (width, height) = img.dimensions();
    ImageData {
        data: Blob::new(Arc::new(img.into_raw())),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width,
        height,
    }
}

fn make_headlamp_beam() -> ImageData {
    let width = 256u32;
    let height = 120u32;
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let d = x as f64 / 255.0;
            let blur = 2.6 + 24.0 * d;
            let dy = y as f64 - 60.0;
            let power = (1.0 - (-(x as f64) / 3.6).exp())
                * (-d * 3.3).exp()
                * ((-0.5 * dy * dy) / (blur * blur)).exp()
                * (1.0 - d * d);
            let k = ((y * width + x) * 4) as usize;
            rgba[k] = 245;
            rgba[k + 1] = 244;
            rgba[k + 2] = 219;
            rgba[k + 3] = (power * 186.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    ImageData {
        data: Blob::new(Arc::new(rgba)),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width,
        height,
    }
}
