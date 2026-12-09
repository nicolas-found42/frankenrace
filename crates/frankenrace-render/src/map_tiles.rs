use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use frankenrace_sim::LightMode;
use masonry::peniko::{Blob, ImageAlphaType, ImageData, ImageFormat};

const MAX_CACHED_OVERVIEWS: usize = 2;
const MAX_CACHED_TILES: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MapFetchRequest {
    Overview { city_id: String },
    Tile { city_id: String, gx: i32, gz: i32 },
    SurfaceMap { city_id: String },
}

impl MapFetchRequest {
    pub fn relative_url(&self) -> String {
        match self {
            Self::Overview { city_id } => format!("./maps/{city_id}/overview.webp"),
            Self::Tile { city_id, gx, gz } => {
                format!("./maps/{city_id}/tiles/t_{gx:02}_{gz:02}.webp")
            }
            Self::SurfaceMap { city_id } => format!("./maps/{city_id}/surface-map.png"),
        }
    }
}

pub struct MapImageSet {
    pub day: ImageData,
    dusk: Option<ImageData>,
    night: Option<ImageData>,
    raw_rgba: Arc<Vec<u8>>,
    width: u32,
    height: u32,
}

impl MapImageSet {
    fn from_webp_bytes(bytes: &[u8]) -> Option<Self> {
        let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (width, height) = rgba.dimensions();
        let raw = Arc::new(rgba.into_raw());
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
                .get_or_insert_with(|| grade_city_image(&self.raw_rgba, self.width, self.height, LightMode::Dusk)),
            LightMode::Night => self
                .night
                .get_or_insert_with(|| grade_city_image(&self.raw_rgba, self.width, self.height, LightMode::Night)),
        }
    }
}

pub struct MapTileCache {
    overviews: HashMap<String, MapImageSet>,
    overview_lru: VecDeque<String>,
    tiles: HashMap<(String, i32, i32), MapImageSet>,
    tile_lru: VecDeque<(String, i32, i32)>,
    surface_maps: HashMap<String, Arc<Vec<u8>>>,
    pending_fetches: Vec<MapFetchRequest>,
    requested: HashSet<MapFetchRequest>,
    #[cfg(not(target_arch = "wasm32"))]
    maps_root: Option<std::path::PathBuf>,
}

impl Default for MapTileCache {
    fn default() -> Self {
        Self::new()
    }
}

impl MapTileCache {
    pub fn new() -> Self {
        Self {
            overviews: HashMap::new(),
            overview_lru: VecDeque::new(),
            tiles: HashMap::new(),
            tile_lru: VecDeque::new(),
            surface_maps: HashMap::new(),
            pending_fetches: Vec::new(),
            requested: HashSet::new(),
            #[cfg(not(target_arch = "wasm32"))]
            maps_root: find_maps_assets_dir(),
        }
    }

    fn touch_overview(&mut self, city_id: &str) {
        if let Some(pos) = self.overview_lru.iter().position(|k| k == city_id) {
            self.overview_lru.remove(pos);
        }
        self.overview_lru.push_back(city_id.to_string());
        while self.overview_lru.len() > MAX_CACHED_OVERVIEWS {
            if let Some(evict) = self.overview_lru.pop_front() {
                self.overviews.remove(&evict);
                self.requested.remove(&MapFetchRequest::Overview { city_id: evict });
            }
        }
    }

    fn touch_tile(&mut self, key: &(String, i32, i32)) {
        if let Some(pos) = self.tile_lru.iter().position(|k| k == key) {
            self.tile_lru.remove(pos);
        }
        self.tile_lru.push_back(key.clone());
        while self.tile_lru.len() > MAX_CACHED_TILES {
            if let Some(evict) = self.tile_lru.pop_front() {
                self.tiles.remove(&evict);
                self.requested.remove(&MapFetchRequest::Tile {
                    city_id: evict.0,
                    gx: evict.1,
                    gz: evict.2,
                });
            }
        }
    }

    pub fn get_overview(&mut self, city_id: &str, light: LightMode) -> Option<&ImageData> {
        if !self.overviews.contains_key(city_id) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                if let Some(root) = &self.maps_root {
                    let path = root.join(city_id).join("overview.webp");
                    if let Ok(bytes) = std::fs::read(&path)
                        && let Some(set) = MapImageSet::from_webp_bytes(&bytes)
                    {
                        self.overviews.insert(city_id.to_string(), set);
                        self.touch_overview(city_id);
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                let req = MapFetchRequest::Overview {
                    city_id: city_id.to_string(),
                };
                if self.requested.insert(req.clone()) {
                    self.pending_fetches.push(req);
                }
            }
        }
        if self.overviews.contains_key(city_id) {
            self.touch_overview(city_id);
            self.overviews
                .get_mut(city_id)
                .map(|set| set.image_for_light(light))
        } else {
            None
        }
    }

    pub fn get_tile(&mut self, city_id: &str, gx: i32, gz: i32, light: LightMode) -> Option<&ImageData> {
        let key = (city_id.to_string(), gx, gz);
        if !self.tiles.contains_key(&key) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                if let Some(root) = &self.maps_root {
                    let path = root
                        .join(city_id)
                        .join("tiles")
                        .join(format!("t_{gx:02}_{gz:02}.webp"));
                    if let Ok(bytes) = std::fs::read(&path)
                        && let Some(set) = MapImageSet::from_webp_bytes(&bytes)
                    {
                        self.tiles.insert(key.clone(), set);
                        self.touch_tile(&key);
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                let req = MapFetchRequest::Tile {
                    city_id: city_id.to_string(),
                    gx,
                    gz,
                };
                if self.requested.insert(req.clone()) {
                    self.pending_fetches.push(req);
                }
            }
        }
        if self.tiles.contains_key(&key) {
            self.touch_tile(&key);
            self.tiles
                .get_mut(&key)
                .map(|set| set.image_for_light(light))
        } else {
            None
        }
    }

    pub fn get_surface_map_png(&mut self, city_id: &str) -> Option<Arc<Vec<u8>>> {
        if !self.surface_maps.contains_key(city_id) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                if let Some(root) = &self.maps_root {
                    let path = root.join(city_id).join("surface-map.png");
                    if let Ok(bytes) = std::fs::read(&path) {
                        self.surface_maps.insert(city_id.to_string(), Arc::new(bytes));
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                let req = MapFetchRequest::SurfaceMap {
                    city_id: city_id.to_string(),
                };
                if self.requested.insert(req.clone()) {
                    self.pending_fetches.push(req);
                }
            }
        }
        self.surface_maps.get(city_id).cloned()
    }

    pub fn take_pending_fetches(&mut self) -> Vec<MapFetchRequest> {
        std::mem::take(&mut self.pending_fetches)
    }

    pub fn insert_fetched_bytes(&mut self, req: &MapFetchRequest, bytes: &[u8]) -> bool {
        match req {
            MapFetchRequest::Overview { city_id } => {
                if let Some(set) = MapImageSet::from_webp_bytes(bytes) {
                    self.overviews.insert(city_id.clone(), set);
                    self.touch_overview(city_id);
                    true
                } else {
                    false
                }
            }
            MapFetchRequest::Tile { city_id, gx, gz } => {
                if let Some(set) = MapImageSet::from_webp_bytes(bytes) {
                    let key = (city_id.clone(), *gx, *gz);
                    self.tiles.insert(key.clone(), set);
                    self.touch_tile(&key);
                    true
                } else {
                    false
                }
            }
            MapFetchRequest::SurfaceMap { city_id } => {
                if !bytes.is_empty() {
                    self.surface_maps
                        .insert(city_id.clone(), Arc::new(bytes.to_vec()));
                    true
                } else {
                    false
                }
            }
        }
    }

    pub fn mark_fetch_failed(&mut self, req: MapFetchRequest) {
        self.requested.insert(req);
    }

    pub fn cached_tile_count(&self) -> usize {
        self.tiles.len()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn find_maps_assets_dir() -> Option<std::path::PathBuf> {
    if let Ok(env_dir) = std::env::var("FRANKENRACE_ASSETS_DIR") {
        let p = std::path::PathBuf::from(env_dir);
        let maps = p.join("maps");
        if maps.join("catalog.json").is_file() {
            return Some(maps);
        }
        if p.join("catalog.json").is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for cand in [
            dir.join("assets/maps"),
            dir.join("../assets/maps"),
            dir.join("../../assets/maps"),
        ] {
            if cand.join("catalog.json").is_file() {
                return Some(cand);
            }
        }
    }
    let cwd = std::path::PathBuf::from("assets/maps");
    if cwd.join("catalog.json").is_file() {
        return Some(cwd);
    }
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/maps");
    if manifest_dir.join("catalog.json").is_file() {
        return Some(manifest_dir);
    }
    None
}

/// Applies Midnight Club 3 Dusk sunset or Night indigo floodlight grading to baked daylight city tiles,
/// matched to `grade_sprite` so vehicles and open-world city architecture share one unified lighting mood.
fn grade_city_image(rgba: &[u8], w: u32, h: u32, light: LightMode) -> ImageData {
    let mut out = rgba.to_vec();
    match light {
        LightMode::Day => {}
        LightMode::Dusk => {
            for px in out.as_chunks_mut::<4>().0 {
                let r = px[0] as f32 / 255.0;
                let g = px[1] as f32 / 255.0;
                let b = px[2] as f32 / 255.0;
                let nr = (r * 0.94 + 0.032).min(1.0);
                let ng = (g * 0.80 + 0.012).min(1.0);
                let nb = (b * 0.68 + 0.016).min(1.0);
                px[0] = (nr * 255.0).round() as u8;
                px[1] = (ng * 255.0).round() as u8;
                px[2] = (nb * 255.0).round() as u8;
            }
        }
        LightMode::Night => {
            for px in out.as_chunks_mut::<4>().0 {
                let r = px[0] as f32 / 255.0;
                let g = px[1] as f32 / 255.0;
                let b = px[2] as f32 / 255.0;
                let nr = (r * 0.30 + 0.010).min(1.0);
                let ng = (g * 0.35 + 0.018).min(1.0);
                let nb = (b * 0.50 + 0.036).min(1.0);
                px[0] = (nr * 255.0).round() as u8;
                px[1] = (ng * 255.0).round() as u8;
                px[2] = (nb * 255.0).round() as u8;
            }
        }
    }
    ImageData {
        data: Blob::new(Arc::new(out)),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: w,
        height: h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frankenrace_sim::track_catalog;

    #[test]
    fn map_tile_cache_loads_all_four_cities_grades_lighting_and_bounds_lru() {
        let cat = track_catalog();
        let mut cache = MapTileCache::new();

        for city in &cat.cities {
            let ov = cache
                .get_overview(&city.id, LightMode::Day)
                .unwrap_or_else(|| panic!("missing overview.webp for {}", city.id));
            assert_eq!((ov.width, ov.height), (2048, 2048));
            let ov_night = cache
                .get_overview(&city.id, LightMode::Night)
                .expect("night overview grade");
            assert_eq!((ov_night.width, ov_night.height), (2048, 2048));

            let [gx, gz] = city.tiles[city.tiles.len() / 2];
            let tile = cache
                .get_tile(&city.id, gx, gz, LightMode::Day)
                .unwrap_or_else(|| panic!("missing tile ({gx},{gz}) for {}", city.id));
            assert_eq!((tile.width, tile.height), (1024, 1024));
            let dusk_tile = cache
                .get_tile(&city.id, gx, gz, LightMode::Dusk)
                .expect("dusk tile grade");
            assert_eq!((dusk_tile.width, dusk_tile.height), (1024, 1024));

            let surf = cache
                .get_surface_map_png(&city.id)
                .unwrap_or_else(|| panic!("missing surface-map.png for {}", city.id));
            assert!(surf.len() > 2000);
        }

        // Verify LRU eviction prevents unbounded tile memory / Vello atlas growth
        let sd = cat.city_by_id("san-diego").expect("san-diego");
        for &[gx, gz] in sd.tiles.iter().take(24) {
            assert!(cache.get_tile(&sd.id, gx, gz, LightMode::Day).is_some());
        }
        assert!(
            cache.cached_tile_count() <= MAX_CACHED_TILES,
            "tile LRU exceeded limit: {}",
            cache.cached_tile_count()
        );
    }
}
