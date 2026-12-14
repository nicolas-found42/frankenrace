use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::types::Rng;

pub const CAR_CATALOG_JSON: &str = include_str!("../../../assets/cars/catalog.json");
const SPRITE_FRAMES_JSON: &str = include_str!("../../../assets/sprite_frames.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameFilter {
    All,
    GranTurismo4,
    GranTurismo,
    MidnightClub3,
    MidnightClubLA,
    FordRacing2,
    Forza4,
}

impl GameFilter {
    pub const ALL: [Self; 7] = [
        Self::All,
        Self::GranTurismo4,
        Self::GranTurismo,
        Self::MidnightClub3,
        Self::MidnightClubLA,
        Self::FordRacing2,
        Self::Forza4,
    ];

    pub fn slug(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::GranTurismo4 => Some("gran-turismo-4"),
            Self::GranTurismo => Some("gran-turismo"),
            Self::MidnightClub3 => Some("midnight-club-3-remix"),
            Self::MidnightClubLA => Some("midnight-club-los-angeles"),
            Self::Forza4 => Some("forza-4"),
            Self::FordRacing2 => Some("ford-racing-2"),
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::GranTurismo4 => "GT4",
            Self::GranTurismo => "GT1",
            Self::MidnightClub3 => "MC3",
            Self::MidnightClubLA => "MCLA",
            Self::Forza4 => "FM4",
            Self::FordRacing2 => "FR2",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All games",
            Self::GranTurismo4 => "Gran Turismo 4",
            Self::GranTurismo => "Gran Turismo",
            Self::MidnightClub3 => "Midnight Club 3",
            Self::MidnightClubLA => "Midnight Club LA",
            Self::Forza4 => "Forza Motorsport 4",
            Self::FordRacing2 => "Ford Racing 2",
        }
    }

    pub fn matches(self, game: &str) -> bool {
        self.slug().is_none_or(|slug| slug == game)
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&g| g == self).unwrap_or(0);
        let next = Self::ALL[(i + 1) % Self::ALL.len()];
        if next == Self::Forza4 && crate::forza::pack().is_none() {
            Self::All
        } else {
            next
        }
    }

    pub fn from_slug(s: &str) -> Self {
        match s {
            "gran-turismo-4" | "gt4" => Self::GranTurismo4,
            "gran-turismo" | "gt1" => Self::GranTurismo,
            "midnight-club-3-remix" | "mc3" => Self::MidnightClub3,
            "midnight-club-los-angeles" | "mcla" => Self::MidnightClubLA,
            "forza-4" | "fm4" => Self::Forza4,
            "ford-racing-2" | "fr2" => Self::FordRacing2,
            _ => Self::All,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CarModelSpec {
    #[serde(skip)]
    running_gear: OnceLock<crate::vehicle::RunningGear>,
    #[serde(skip)]
    sprite_frame_rect: Option<[f64; 4]>,
    pub id: String,
    pub code: String,
    pub name: String,
    pub game: String,
    pub game_short: String,
    pub year: String,
    #[serde(rename = "class")]
    pub vehicle_class: String,
    pub file: String,
    pub length_m: f64,
    pub width_m: f64,
    pub canvas_m: f64,
    pub nose_x: f64,
    pub tail_x: f64,
    pub half_w: f64,
    pub headlamps: Vec<[f64; 2]>,
    pub taillamps: Vec<[f64; 2]>,
    pub accent_hex: String,
    pub thumb_sheet: usize,
    pub thumb_idx: usize,
}

/// Exact world-units-per-meter scale on Dijon-Prenois (46 world units ~= 4.55m GT race car).
pub const WORLD_UNITS_PER_METER: f64 = 10.11;

impl CarModelSpec {
    pub fn running_gear(&self) -> crate::vehicle::RunningGear {
        *self
            .running_gear
            .get_or_init(|| crate::vehicle::RunningGear::for_model(self))
    }

    /// Qualified body frame in the baked image, normalized from its upper-left corner.
    pub fn sprite_frame_rect(&self) -> Option<[f64; 4]> {
        self.sprite_frame_rect
    }

    /// Target sprite canvas `(width, height)` in Frankenrace world units at exact real-world
    /// length and width (zero clamping or compaction across bikes, compacts, race cars, and trucks).
    pub fn draw_dimensions(&self) -> (f64, f64) {
        let gear = self.running_gear();
        let canvas = self.canvas_m * WORLD_UNITS_PER_METER;
        (
            canvas * gear.length_m / self.length_m,
            canvas * 0.5 * gear.visible_width_m / self.width_m,
        )
    }

    /// Converts a normalized sprite coordinate `(nx, ny)` into car-local world units.
    pub fn local_point(&self, norm: [f64; 2]) -> (f64, f64) {
        let (canvas_w, canvas_h) = self.draw_dimensions();
        (norm[0] * canvas_w, norm[1] * 2.0 * canvas_h)
    }

    pub fn nose_local_x(&self) -> f64 {
        let (canvas_w, _) = self.draw_dimensions();
        self.nose_x * canvas_w
    }

    pub fn tail_local_x(&self) -> f64 {
        let (canvas_w, _) = self.draw_dimensions();
        self.tail_x * canvas_w
    }

    pub fn half_width_local(&self) -> f64 {
        self.local_point([0.0, self.half_w]).1
    }

    pub fn is_bike(&self) -> bool {
        matches!(self.vehicle_class.as_str(), "bike" | "chopper" | "copbike")
    }

    pub fn short_display(&self) -> String {
        if self.year.is_empty() || self.name.contains(&self.year) {
            format!("[{}] {}", self.game_short, self.name)
        } else {
            format!("[{}] {} ({})", self.game_short, self.name, self.year)
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawCarCatalog {
    thumb_size: [u32; 2],
    thumb_grid: [u32; 2],
    thumb_sheets: usize,
    default_grid: Vec<String>,
    cars: Vec<CarModelSpec>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SpriteFrame {
    id: String,
    rect: [f64; 4],
}

fn sprite_frames(json: &str, catalog_ids: &HashMap<String, usize>) -> Result<Vec<SpriteFrame>, String> {
    let frames: Vec<SpriteFrame> = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let mut seen = HashSet::new();
    for frame in &frames {
        if !catalog_ids.contains_key(&frame.id) {
            return Err(format!("unknown sprite frame ID {}", frame.id));
        }
        if !seen.insert(&frame.id) {
            return Err(format!("duplicate sprite frame ID {}", frame.id));
        }
        let [left, top, right, bottom] = frame.rect;
        if !frame.rect.iter().all(|bound| (0.0..=1.0).contains(bound))
            || right <= left
            || bottom <= top
        {
            return Err(format!("invalid sprite frame rectangle for {}", frame.id));
        }
    }
    Ok(frames)
}

pub struct CarCatalog {
    pub cars: Vec<CarModelSpec>,
    pub default_grid: [String; 4],
    pub thumb_size: [u32; 2],
    pub thumb_grid: [u32; 2],
    pub thumb_sheets: usize,
    index_by_id: HashMap<String, usize>,
    search_index: Vec<String>,
}

impl CarCatalog {
    fn load() -> Self {
        let mut raw: RawCarCatalog =
            serde_json::from_str(CAR_CATALOG_JSON).expect("valid assets/cars/catalog.json");
        assert!(!raw.cars.is_empty(), "car catalog must not be empty");
        if let Some(pack) = crate::forza::pack() {
            raw.cars.extend_from_slice(&pack.cars);
        }
        let mut index_by_id = HashMap::with_capacity(raw.cars.len());
        let mut search_index = Vec::with_capacity(raw.cars.len());
        for (i, c) in raw.cars.iter().enumerate() {
            index_by_id.insert(c.id.clone(), i);
            search_index.push(format!(
                "{} {} {} {} {} {}",
                c.name.to_lowercase(),
                c.code.to_lowercase(),
                c.game_short.to_lowercase(),
                c.game.to_lowercase(),
                c.year.to_lowercase(),
                c.vehicle_class.to_lowercase(),
            ));
        }

        for frame in sprite_frames(SPRITE_FRAMES_JSON, &index_by_id)
            .expect("valid asset sprite frame metadata")
        {
            raw.cars[index_by_id[&frame.id]].sprite_frame_rect = Some(frame.rect);
        }

        let fallback = raw.cars[0].id.clone();
        let default_grid = [
            raw.default_grid.first().cloned().unwrap_or_else(|| fallback.clone()),
            raw.default_grid.get(1).cloned().unwrap_or_else(|| fallback.clone()),
            raw.default_grid.get(2).cloned().unwrap_or_else(|| fallback.clone()),
            raw.default_grid.get(3).cloned().unwrap_or(fallback),
        ];

        Self {
            cars: raw.cars,
            default_grid,
            thumb_size: raw.thumb_size,
            thumb_grid: raw.thumb_grid,
            thumb_sheets: raw.thumb_sheets,
            index_by_id,
            search_index,
        }
    }

    pub fn by_id(&self, id: &str) -> Option<&CarModelSpec> {
        self.index_by_id.get(id).map(|&i| &self.cars[i])
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.index_by_id.get(id).copied()
    }

    pub fn count_by_game(&self, filter: GameFilter) -> usize {
        match filter.slug() {
            None => self.cars.len(),
            Some(slug) => self.cars.iter().filter(|c| c.game == slug).count(),
        }
    }

    pub fn filter_indices(&self, filter: GameFilter, query: &str) -> Vec<usize> {
        let terms: Vec<String> = query
            .split_whitespace()
            .map(|t| t.to_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        self.cars
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                filter.matches(&c.game)
                    && terms.iter().all(|term| self.search_index[*i].contains(term))
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn pick_four_distinct(&self, filter: GameFilter, rng: &mut Rng) -> [String; 4] {
        let mut pool = self.filter_indices(filter, "");
        if pool.len() < 4 {
            pool = (0..self.cars.len()).collect();
        }
        let mut chosen = Vec::with_capacity(4);
        for _ in 0..4 {
            if pool.is_empty() {
                break;
            }
            let pick = ((rng.next_f64() * pool.len() as f64) as usize).min(pool.len() - 1);
            let idx = pool.swap_remove(pick);
            chosen.push(self.cars[idx].id.clone());
        }
        let fallback = self.cars[0].id.clone();
        [
            chosen.first().cloned().unwrap_or_else(|| fallback.clone()),
            chosen.get(1).cloned().unwrap_or_else(|| fallback.clone()),
            chosen.get(2).cloned().unwrap_or_else(|| fallback.clone()),
            chosen.get(3).cloned().unwrap_or(fallback),
        ]
    }
}

pub fn car_catalog() -> &'static CarCatalog {
    static CATALOG: OnceLock<CarCatalog> = OnceLock::new();
    CATALOG.get_or_init(CarCatalog::load)
}

pub fn roster_slot(driver: &str) -> usize {
    match driver {
        "YOU" => 0,
        "NOVA" => 1,
        "APEX" => 2,
        _ => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_frame_metadata_rejects_unknown_duplicates_and_degenerate_rectangles() {
        let ids = HashMap::from([("known".to_owned(), 0)]);
        let valid = r#"{"id":"known","rect":[0.1,0.2,0.9,0.8]}"#;
        assert_eq!(sprite_frames(&format!("[{valid}]"), &ids).unwrap().len(), 1);
        assert!(
            sprite_frames(&format!("[{valid},{valid}]"), &ids)
                .unwrap_err()
                .contains("duplicate")
        );
        let unknown = valid.replace("known", "alias");
        assert!(
            sprite_frames(&format!("[{unknown}]"), &ids)
                .unwrap_err()
                .contains("unknown")
        );
        let degenerate = valid.replace("0.9", "0.1");
        assert!(
            sprite_frames(&format!("[{degenerate}]"), &ids)
                .unwrap_err()
                .contains("invalid")
        );
        assert!(sprite_frames("[]", &ids).unwrap().is_empty());
    }

    #[test]
    fn sprite_frames_are_exact_catalog_id_only() {
        let catalog = car_catalog();
        let coupe = catalog.by_id("ford-racing-2/49_coupe").unwrap();
        let movie_coupe = catalog.by_id("ford-racing-2/49_coupe_movie").unwrap();
        assert!(coupe.sprite_frame_rect().is_some());
        assert!(movie_coupe.sprite_frame_rect().is_none());
    }


    #[test]
    fn catalog_contains_all_1262_non_traffic_vehicles_with_valid_geometry() {
        let cat = car_catalog();
        assert_eq!(cat.cars.len() - cat.count_by_game(GameFilter::Forza4), 1262);
        assert_eq!(cat.count_by_game(GameFilter::GranTurismo4), 730);
        assert_eq!(cat.count_by_game(GameFilter::GranTurismo), 339);
        assert_eq!(cat.count_by_game(GameFilter::MidnightClub3), 94);
        assert_eq!(cat.count_by_game(GameFilter::MidnightClubLA), 64);
        assert_eq!(cat.count_by_game(GameFilter::FordRacing2), 35);

        for id in &cat.default_grid {
            assert!(cat.by_id(id).is_some(), "missing default grid model {id}");
        }

        for car in &cat.cars {
            assert!(
                !car.code.starts_with("MCLA_VA_")
                    && car.code != "MCLA_VP_CITYBUS_07"
                    && !car.code.starts_with("MC3_VA_"),
                "traffic model leaked into catalog: {}",
                car.code
            );
            assert!(car.length_m > 1.0 && car.width_m > 0.4 && car.canvas_m >= car.length_m);
            let (dw, dh) = car.draw_dimensions();
            assert!(dw > 0. && dh > 0. && dw.is_finite() && dh.is_finite());
            assert!(
                !car.headlamps.is_empty(),
                "missing headlamps on {}",
                car.code
            );
            assert!(
                !car.taillamps.is_empty(),
                "missing taillamps on {}",
                car.code
            );
            assert!(car.thumb_sheet < cat.thumb_sheets);
        }

        let hits = cat.filter_indices(GameFilter::GranTurismo4, "787b");
        assert!(!hits.is_empty(), "expected Mazda 787B match");
    }
}
