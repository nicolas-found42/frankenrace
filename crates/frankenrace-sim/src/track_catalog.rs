use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use frankenrace_runtimes::Runtimes;
use frankenrace_runtimes::ffi::{KerbSegment, MAX_KERBS, TrackData};
use serde::Deserialize;

use crate::car_catalog::WORLD_UNITS_PER_METER;
use crate::physics::{Barriers, norm_angle};
use crate::types::{LightMode, TRACK_N};

pub const MAP_CATALOG_JSON: &str = include_str!("../../../assets/maps/catalog.json");
pub const GT4_ROUTES_JSON: &str = include_str!("../../../assets/maps/gt4_routes.json");
pub const DIJON_ROUTE_ID: &str = "dijon-prenois";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CityFilter {
    All,
    SanDiego,
    Atlanta,
    Detroit,
    Tokyo,
    Gt4,
    Dijon,
    ProvingGround,
}

impl CityFilter {
    pub const ALL: [Self; 8] = [
        Self::All,
        Self::SanDiego,
        Self::Atlanta,
        Self::Detroit,
        Self::Tokyo,
        Self::Gt4,
        Self::Dijon,
        Self::ProvingGround,
    ];

    pub fn slug(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::SanDiego => Some("san-diego"),
            Self::Atlanta => Some("atlanta"),
            Self::Detroit => Some("detroit"),
            Self::Tokyo => Some("tokyo"),
            Self::Gt4 => Some("gt4"),
            Self::Dijon => Some(DIJON_ROUTE_ID),
            Self::ProvingGround => Some("proving-ground"),
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::SanDiego => "SD",
            Self::Atlanta => "ATL",
            Self::Detroit => "DET",
            Self::Tokyo => "TKY",
            Self::Gt4 => "GT4",
            Self::Dijon => "DIJ",
            Self::ProvingGround => "PG",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All circuits",
            Self::SanDiego => "San Diego (MC3)",
            Self::Atlanta => "Atlanta (MC3)",
            Self::Detroit => "Detroit (MC3)",
            Self::Tokyo => "Tokyo (MC3)",
            Self::Gt4 => "Gran Turismo 4 Circuits",
            Self::Dijon => "Dijon-Prenois",
            Self::ProvingGround => "Proving Ground (Lab)",
        }
    }

    pub fn matches(self, city_id: &str) -> bool {
        self.slug().is_none_or(|slug| slug == city_id)
    }

    pub fn from_slug(s: &str) -> Self {
        match s {
            "san-diego" | "sd" => Self::SanDiego,
            "atlanta" | "atl" => Self::Atlanta,
            "detroit" | "det" => Self::Detroit,
            "tokyo" | "tky" => Self::Tokyo,
            "gt4" => Self::Gt4,
            "dijon-prenois" | "dijon" | "dij" => Self::Dijon,
            "proving-ground" | "pg" => Self::ProvingGround,
            _ => Self::All,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct RawCityMapSpec {
    id: String,
    iso_code: String,
    name: String,
    short: String,
    subtitle: String,
    default_light: String,
    origin_x_m: f64,
    origin_z_m: f64,
    span_m: f64,
    tile_m: f64,
    tile_px: u32,
    overview_px: u32,
    grid_w: i32,
    grid_h: i32,
    tiles: Vec<[i32; 2]>,
    streetlamps_m: Vec<[f64; 2]>,
}

#[derive(Debug, Clone)]
pub struct CityMapSpec {
    pub id: String,
    pub iso_code: String,
    pub name: String,
    pub short: String,
    pub subtitle: String,
    pub default_light: LightMode,
    pub origin_x_m: f64,
    pub origin_z_m: f64,
    pub span_m: f64,
    pub tile_m: f64,
    pub tile_px: u32,
    pub overview_px: u32,
    pub grid_w: i32,
    pub grid_h: i32,
    pub tiles: Vec<[i32; 2]>,
    tile_set: HashSet<(i32, i32)>,
    pub streetlamps_world: Vec<[f64; 2]>,
}

impl CityMapSpec {
    pub fn world_origin(&self) -> (f64, f64) {
        (
            self.origin_x_m * WORLD_UNITS_PER_METER,
            self.origin_z_m * WORLD_UNITS_PER_METER,
        )
    }

    pub fn world_span(&self) -> f64 {
        self.span_m * WORLD_UNITS_PER_METER
    }

    pub fn tile_world_size(&self) -> f64 {
        self.tile_m * WORLD_UNITS_PER_METER
    }

    pub fn world_bounds(&self) -> [f64; 4] {
        let (ox, oy) = self.world_origin();
        let span = self.world_span();
        [ox, oy, span, span]
    }

    pub fn has_tile(&self, gx: i32, gz: i32) -> bool {
        self.tile_set.contains(&(gx, gz))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RouteSpec {
    pub id: String,
    pub city_id: String,
    pub name: String,
    pub source: String,
    pub difficulty: String,
    pub laps: i32,
    pub length_m: f64,
    pub sky_clear: f64,
    pub min_cos: f64,
    pub pts_x_m: Vec<f64>,
    pub pts_z_m: Vec<f64>,
    /// Smoothed source-game AIB centerline heights at the same stations as X/Z.
    #[serde(default)]
    pub elevation_m: Vec<f64>,
    pub half_w_m: Vec<f64>,
}

impl RouteSpec {
    pub fn is_dijon(&self) -> bool {
        self.id == DIJON_ROUTE_ID
    }

    /// Signed rise per horizontal meter in the direction of increasing station.
    pub(crate) fn grade_at(&self, station: f64) -> f64 {
        self.elevation_and_grade_at(station).map_or(0.0, |(_, grade)| grade)
    }

    pub(crate) fn gradient_at(&self, station: f64) -> [f64; 2] {
        let grade = self.grade_at(station);
        if grade == 0.0 {
            return [0.0; 2];
        }
        let i = station.rem_euclid(TRACK_N as f64) as usize % TRACK_N;
        let next = (i + 1) % TRACK_N;
        let dx = self.pts_x_m[next] - self.pts_x_m[i];
        let dz = self.pts_z_m[next] - self.pts_z_m[i];
        let length = dx.hypot(dz);
        // TrackQuery.s projects onto this chord. Its smoothed steering tangent
        // can differ and would do work along a constant-height cross-section.
        [grade * dx / length, grade * dz / length]
    }

    /// Source-game elevation and signed grade at a fractional track station.
    pub fn elevation_and_grade_at(&self, station: f64) -> Option<(f64, f64)> {
        if self.elevation_m.len() != TRACK_N
            || self.pts_x_m.len() != TRACK_N || self.pts_z_m.len() != TRACK_N
            || !station.is_finite()
        {
            return None;
        }
        let station = station.rem_euclid(TRACK_N as f64);
        let i = station as usize % TRACK_N;
        let t = station.fract();
        let prev = (i + TRACK_N - 1) % TRACK_N;
        let next = (i + 1) % TRACK_N;
        let after = (i + 2) % TRACK_N;
        let distance = |a: usize, b: usize| {
            (self.pts_x_m[b] - self.pts_x_m[a]).hypot(self.pts_z_m[b] - self.pts_z_m[a])
        };
        let secant = |a: usize, b: usize, distance: f64| {
            if distance > 0.0 {
                (self.elevation_m[b] - self.elevation_m[a]) / distance
            } else {
                0.0
            }
        };
        let length = distance(i, next);
        let current = secant(i, next, length);
        let start = monotone_grade(secant(prev, i, distance(prev, i)), current);
        let end = monotone_grade(current, secant(next, after, distance(next, after)));
        let t2 = t * t;
        let shape = t2 * (3.0 - 2.0 * t);
        let elevation = self.elevation_m[i] * (1.0 - shape) + self.elevation_m[next] * shape
            + length * (t * (1.0 - t).powi(2) * start + t2 * (t - 1.0) * end);
        // Derivative of cubic Hermite height interpolation. Neighboring segments
        // share station derivatives and reach zero grade at height extrema.
        let grade = 6.0 * t * (1.0 - t) * current
            + (1.0 - t) * (1.0 - 3.0 * t) * start
            + t * (3.0 * t - 2.0) * end;
        Some((elevation, grade))
    }

    pub fn source_badge(&self) -> &'static str {
        if self.source == "aib-grid" || self.source == "grid" {
            "AIB GRID"
        } else if self.source == "gt4-iso" {
            "GT4 ISO"
        } else if self.source.ends_with(".rac") || self.source == "iso" {
            "MC3 ISO"
        } else {
            "CLASSIC"
        }
    }

    pub fn short_display(&self) -> String {
        let city_tag = match self.city_id.as_str() {
            "san-diego" => "SD",
            "atlanta" => "ATL",
            "detroit" => "DET",
            "tokyo" => "TKY",
            "gt4" => "GT4",
            _ => "DIJ",
        };
        let km = self.length_m / 1000.0;
        format!("[{city_tag}] {} ({km:.2} km · {})", self.name, self.source_badge())
    }

    /// Builds a 320-station `TrackData` (using Fortran `corner_` speed profile) and matching
    /// curb `Barriers` for this route.
    pub fn build_track_and_barriers(&self, rt: &mut Runtimes) -> (TrackData, Barriers) {
        if self.is_dijon() {
            return (rt.build_track(), Barriers::load());
        }
        assert_eq!(self.pts_x_m.len(), TRACK_N, "route {} must have 320 stations", self.id);
        assert_eq!(self.pts_z_m.len(), TRACK_N);
        assert_eq!(self.half_w_m.len(), TRACK_N);

        let mut out = TrackData::default();
        for i in 0..TRACK_N {
            out.pts_x[i] = self.pts_x_m[i] * WORLD_UNITS_PER_METER;
            out.pts_y[i] = self.pts_z_m[i] * WORLD_UNITS_PER_METER;
        }

        let mut total_len = 0.0;
        for i in 0..TRACK_N {
            let next = (i + 1) % TRACK_N;
            total_len += (out.pts_x[next] - out.pts_x[i]).hypot(out.pts_y[next] - out.pts_y[i]);
        }
        out.total_len = total_len.max(1.0);
        out.seg_len = out.total_len / TRACK_N as f64;

        for i in 0..TRACK_N {
            let prev = (i + TRACK_N - 1) % TRACK_N;
            let next = (i + 1) % TRACK_N;
            let dx = out.pts_x[next] - out.pts_x[prev];
            let dy = out.pts_y[next] - out.pts_y[prev];
            let len = dx.hypot(dy).max(1e-9);
            let tx = dx / len;
            let ty = dy / len;
            out.tan_x[i] = tx;
            out.tan_y[i] = ty;
            out.norm_x[i] = -ty;
            out.norm_y[i] = tx;
        }

        for i in 0..TRACK_N {
            let p = (i + TRACK_N - 2) % TRACK_N;
            let n = (i + 2) % TRACK_N;
            let a1 = out.tan_y[p].atan2(out.tan_x[p]);
            let a2 = out.tan_y[n].atan2(out.tan_x[n]);
            out.curv[i] = norm_angle(a2 - a1) / (4.0 * out.seg_len);
        }

        // Physical lookahead scaled to station length so Fortran corner speed matches street curvature
        let ahead = ((140.0 / out.seg_len).round() as isize).clamp(2, 6);
        for i in 0..TRACK_N {
            let mut max_abs_c = 0.0f64;
            for k in -2..=ahead {
                let idx = (i as isize + k).rem_euclid(TRACK_N as isize) as usize;
                max_abs_c = max_abs_c.max(out.curv[idx].abs());
            }
            out.target_speed[i] = rt.corner_speed(max_abs_c);
        }

        // Two backward braking envelope passes (identical to languages/c/track.c)
        for _pass in 0..2 {
            for i in (0..TRACK_N).rev() {
                let next_idx = (i + 1) % TRACK_N;
                let v = out.target_speed[next_idx];
                let allowed = (v * v + 2.0 * 520.0 * out.seg_len).sqrt();
                if allowed < out.target_speed[i] {
                    out.target_speed[i] = allowed;
                }
            }
        }

        out.min_x = 1e9;
        out.max_x = -1e9;
        out.min_y = 1e9;
        out.max_y = -1e9;
        out.kerb_count = 0;
        for i in 0..TRACK_N {
            let px = out.pts_x[i];
            let py = out.pts_y[i];
            out.min_x = out.min_x.min(px);
            out.max_x = out.max_x.max(px);
            out.min_y = out.min_y.min(py);
            out.max_y = out.max_y.max(py);

            let c = out.curv[i];
            if c.abs() > 0.0017 && (out.kerb_count as usize) < MAX_KERBS {
                out.kerbs[out.kerb_count as usize] = KerbSegment {
                    idx: i as i32,
                    side: if c > 0.0 { 1 } else { -1 },
                };
                out.kerb_count += 1;
            }
            let c_behind = out.curv[(i + TRACK_N - 5) % TRACK_N];
            if c_behind.abs() > 0.0023 && (out.kerb_count as usize) < MAX_KERBS {
                out.kerbs[out.kerb_count as usize] = KerbSegment {
                    idx: i as i32,
                    side: if c_behind > 0.0 { -1 } else { 1 },
                };
                out.kerb_count += 1;
            }
        }

        let barriers = if self.id == crate::proving_ground::PROVING_GROUND_ROUTE_ID {
            crate::proving_ground::build_proving_ground_barriers()
        } else {
            let widths: Vec<f64> = self
                .half_w_m
                .iter()
                .map(|&hw| (hw * WORLD_UNITS_PER_METER).clamp(72.0, 170.0))
                .collect();
            Barriers::from_symmetric(widths, false)
        };
        (out, barriers)
    }
}

fn monotone_grade(left: f64, right: f64) -> f64 {
    if left * right > 0.0 {
        2.0 * left * right / (left + right)
    } else {
        0.0
    }
}

#[derive(Debug, Deserialize)]
struct RawMapCatalog {
    default_route_id: String,
    cities: Vec<RawCityMapSpec>,
    routes: Vec<RouteSpec>,
}

pub struct TrackCatalog {
    pub default_route_id: String,
    pub cities: Vec<CityMapSpec>,
    pub routes: Vec<RouteSpec>,
    city_by_id: HashMap<String, usize>,
    route_by_id: HashMap<String, usize>,
}

impl TrackCatalog {
    fn load() -> Self {
        let raw: RawMapCatalog =
            serde_json::from_str(MAP_CATALOG_JSON).expect("valid assets/maps/catalog.json");
        let mut cities = Vec::with_capacity(raw.cities.len());
        let mut city_by_id = HashMap::with_capacity(raw.cities.len());
        for (i, c) in raw.cities.into_iter().enumerate() {
            let default_light = match c.default_light.as_str() {
                "dusk" => LightMode::Dusk,
                "night" => LightMode::Night,
                _ => LightMode::Day,
            };
            let tile_set: HashSet<(i32, i32)> = c.tiles.iter().map(|t| (t[0], t[1])).collect();
            let streetlamps_world: Vec<[f64; 2]> = c
                .streetlamps_m
                .into_iter()
                .map(|[x, z]| [x * WORLD_UNITS_PER_METER, z * WORLD_UNITS_PER_METER])
                .collect();
            city_by_id.insert(c.id.clone(), i);
            cities.push(CityMapSpec {
                id: c.id,
                iso_code: c.iso_code,
                name: c.name,
                short: c.short,
                subtitle: c.subtitle,
                default_light,
                origin_x_m: c.origin_x_m,
                origin_z_m: c.origin_z_m,
                span_m: c.span_m,
                tile_m: c.tile_m,
                tile_px: c.tile_px,
                overview_px: c.overview_px,
                grid_w: c.grid_w,
                grid_h: c.grid_h,
                tiles: c.tiles,
                tile_set,
                streetlamps_world,
            });
        }

        let mut routes = raw.routes;
        // Include flagship Gran Turismo 4 3D circuits decoded from `crs/*` RNW4 splines
        #[derive(Deserialize)]
        struct Gt4RoutesFile {
            routes: Vec<RawGt4Route>,
        }
        #[derive(Deserialize)]
        struct RawGt4Route {
            id: String,
            city_id: String,
            name: String,
            source: String,
            length_m: f64,
            sky_clear: f64,
            pts_x_m: Vec<f64>,
            pts_y_m: Vec<f64>,
            pts_z_m: Vec<f64>,
            half_w_m: Vec<f64>,
        }
        if let Ok(gt4_file) = serde_json::from_str::<Gt4RoutesFile>(GT4_ROUTES_JSON) {
            for r in gt4_file.routes {
                if r.pts_x_m.len() == TRACK_N && r.pts_z_m.len() == TRACK_N {
                    routes.push(RouteSpec {
                        id: r.id,
                        city_id: r.city_id,
                        name: r.name,
                        source: r.source,
                        difficulty: "gt4".to_string(),
                        laps: 3,
                        length_m: r.length_m,
                        sky_clear: r.sky_clear,
                        min_cos: 0.72,
                        pts_x_m: r.pts_x_m,
                        pts_z_m: r.pts_z_m,
                        elevation_m: r.pts_y_m,
                        half_w_m: r.half_w_m,
                    });
                }
            }
        }
        // Include classic Dijon-Prenois circuit so players can switch seamlessly between MC3 cities, GT4 circuits & Dijon
        routes.push(RouteSpec {
            id: DIJON_ROUTE_ID.to_string(),
            city_id: DIJON_ROUTE_ID.to_string(),
            name: "Dijon-Prenois GP".to_string(),
            source: "circuit".to_string(),
            difficulty: "classic".to_string(),
            laps: 3,
            length_m: 636.8,
            sky_clear: 1.0,
            min_cos: 0.72,
            pts_x_m: Vec::new(),
            pts_z_m: Vec::new(),
            elevation_m: Vec::new(),
            half_w_m: Vec::new(),
        });
        // Include 22-zone procedural Proving Ground for Physics Lab testing
        routes.push(crate::proving_ground::build_proving_ground_route());

        let mut route_by_id = HashMap::with_capacity(routes.len());
        for (i, r) in routes.iter().enumerate() {
            route_by_id.insert(r.id.clone(), i);
        }

        let default_route_id = if route_by_id.contains_key(&raw.default_route_id) {
            raw.default_route_id
        } else {
            routes
                .first()
                .map_or_else(|| DIJON_ROUTE_ID.to_string(), |r| r.id.clone())
        };

        Self {
            default_route_id,
            cities,
            routes,
            city_by_id,
            route_by_id,
        }
    }

    pub fn city_by_id(&self, id: &str) -> Option<&CityMapSpec> {
        self.city_by_id.get(id).map(|&i| &self.cities[i])
    }

    pub fn route_by_id(&self, id: &str) -> Option<&RouteSpec> {
        self.route_by_id.get(id).map(|&i| &self.routes[i])
    }

    pub fn filter_routes(&self, filter: CityFilter) -> Vec<usize> {
        self.routes
            .iter()
            .enumerate()
            .filter(|(_, r)| filter.matches(&r.city_id))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn count_by_city(&self, filter: CityFilter) -> usize {
        self.routes
            .iter()
            .filter(|r| filter.matches(&r.city_id))
            .count()
    }
}

pub fn track_catalog() -> &'static TrackCatalog {
    static CATALOG: OnceLock<TrackCatalog> = OnceLock::new();
    CATALOG.get_or_init(TrackCatalog::load)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InputState, SessionKind, WeekendSim};

    #[test]
    fn track_catalog_loads_all_four_mc3_cities_and_dijon_with_valid_routes() {
        let cat = track_catalog();
        assert_eq!(cat.cities.len(), 4, "expected all 4 MC3 open-world cities");
        for cid in ["san-diego", "atlanta", "detroit", "tokyo"] {
            let city = cat
                .city_by_id(cid)
                .unwrap_or_else(|| panic!("missing MC3 city {cid}"));
            assert!(!city.tiles.is_empty(), "city {cid} has no tiles");
            assert!(!city.streetlamps_world.is_empty(), "city {cid} has no streetlamps");
            assert_eq!(city.tile_px, 1024);
            assert!(city.span_m >= 2000.0);
        }
        assert!(cat.route_by_id(DIJON_ROUTE_ID).is_some());
        assert!(cat.route_by_id(crate::proving_ground::PROVING_GROUND_ROUTE_ID).is_some());
        assert!(cat.route_by_id(&cat.default_route_id).is_some());

        let mc3_routes: Vec<_> = cat
            .routes
            .iter()
            .filter(|r| !r.is_dijon() && r.city_id != "gt4" && r.city_id != "proving-ground")
            .collect();
        assert!(
            mc3_routes.len() >= 16,
            "expected >= 16 MC3 street circuits, got {}",
            mc3_routes.len()
        );
        for rt in mc3_routes {
            assert_eq!(rt.pts_x_m.len(), TRACK_N);
            assert_eq!(rt.pts_z_m.len(), TRACK_N);
            assert_eq!(rt.elevation_m.len(), TRACK_N);
            assert_eq!(rt.half_w_m.len(), TRACK_N);
            assert!(rt.length_m >= 1000.0 && rt.length_m <= 7500.0, "bad length on {}", rt.id);
            assert!(rt.sky_clear >= 0.70, "too obscured: {} ({})", rt.id, rt.sky_clear);
        }

        let gt4_routes: Vec<_> = cat.routes.iter().filter(|r| r.city_id == "gt4").collect();
        assert_eq!(gt4_routes.len(), 6, "expected 6 flagship GT4 3D circuits");
        for rt in gt4_routes {
            assert_eq!(rt.pts_x_m.len(), TRACK_N);
            assert_eq!(rt.pts_z_m.len(), TRACK_N);
            assert_eq!(rt.elevation_m.len(), TRACK_N);
            assert_eq!(rt.half_w_m.len(), TRACK_N);
            assert!(
                rt.length_m >= 1500.0 && rt.length_m <= 25000.0,
                "bad GT4 circuit length on {} ({:.1} m)",
                rt.id,
                rt.length_m
            );
        }
    }

    #[test]
    fn road_grade_is_periodic_and_recovers_each_segment_rise() {
        let route = track_catalog().route_by_id("san-diego/sd_circuit_med_bay_race01").unwrap();
        let elevations = &route.elevation_m;
        let crest = (0..TRACK_N)
            .filter(|&i| {
                elevations[i] > elevations[(i + TRACK_N - 1) % TRACK_N]
                    && elevations[i] > elevations[(i + 1) % TRACK_N]
            })
            .max_by(|&a, &b| elevations[a].total_cmp(&elevations[b]))
            .unwrap() as f64;
        assert_eq!(route.grade_at(crest), 0.0);
        assert!(route.grade_at(crest - 0.5) > 0.0);
        assert!(route.grade_at(crest + 0.5) < 0.0);
        assert_eq!(route.grade_at(-0.5), route.grade_at(TRACK_N as f64 - 0.5));
        assert!((route.grade_at(-1e-6) - route.grade_at(1e-6)).abs() < 1e-6);
        for i in 0..TRACK_N {
            let next = (i + 1) % TRACK_N;
            let length_m = (route.pts_x_m[next] - route.pts_x_m[i])
                .hypot(route.pts_z_m[next] - route.pts_z_m[i]);
            let start = i as f64;
            let accumulated_rise = length_m * (route.grade_at(start)
                + 4.0 * route.grade_at(start + 0.5) + route.grade_at(start + 1.0)) / 6.0;
            assert!((accumulated_rise - (elevations[next] - elevations[i])).abs() < 1e-10);
        }
        let dijon = track_catalog().route_by_id(DIJON_ROUTE_ID).unwrap();
        assert_eq!(dijon.grade_at(90.5), 0.0);
        let mut legacy = route.clone();
        legacy.elevation_m.clear();
        assert_eq!(legacy.grade_at(crest - 1.0), 0.0);
    }

    #[test]
    fn road_grade_has_no_gradient_across_the_segment_chord() {
        let route = track_catalog().route_by_id("tokyo/circuit_easy02_towercircuit_race01").unwrap();
        let station = 98.975;
        let i = station as usize;
        let dx = route.pts_x_m[i + 1] - route.pts_x_m[i];
        let dz = route.pts_z_m[i + 1] - route.pts_z_m[i];
        let length = dx.hypot(dz);
        let [gradient_x, gradient_z] = route.gradient_at(station);
        assert!(dx.abs() > 0.0 && dz.abs() > 0.0);
        assert!(route.grade_at(station).abs() > 0.01);
        assert!((-gradient_x * dz + gradient_z * dx).abs() < 1e-12);
        assert!(((gradient_x * dx + gradient_z * dz) / length - route.grade_at(station)).abs() < 1e-12);
    }

    fn assert_mc3_city_completes_full_ai_lap_cleanly(cf: CityFilter) {
        let _guard = crate::weekend::tests::REPLAY_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let cat = track_catalog();
        let mut sim = WeekendSim::new(true).expect("WeekendSim");
        let input = InputState::default();

        let matches = cat.filter_routes(cf);
        assert!(!matches.is_empty(), "no routes for {cf:?}");
        let route_id = cat.routes[matches[0]].id.clone();
        assert!(sim.set_track(&route_id), "failed to switch to {route_id}");
        sim.start_session(SessionKind::Practice, true, false);
        let mut done = false;
        for _ in 0..14000 {
            sim.step(1.0 / 60.0, input, 1024.0, 680.0);
            if sim.completed.iter().any(|c| c.session == SessionKind::Practice) {
                done = true;
                break;
            }
        }
        assert!(
            done,
            "AI pack failed to finish Practice lap on MC3 route {route_id} (player s={:.1}, lap={}, cp={})",
            sim.player().s,
            sim.player().lap,
            sim.player().next_cp
        );
        let splits = sim
            .completed
            .iter()
            .find(|c| c.session == SessionKind::Practice)
            .unwrap()
            .splits;
        assert_eq!(splits, 24, "expected 24 splits on {route_id}, got {splits}");
    }

    #[test]
    fn mc3_san_diego_completes_full_ai_lap_cleanly() {
        assert_mc3_city_completes_full_ai_lap_cleanly(CityFilter::SanDiego);
    }

    #[test]
    fn mc3_atlanta_completes_full_ai_lap_cleanly() {
        assert_mc3_city_completes_full_ai_lap_cleanly(CityFilter::Atlanta);
    }

    #[test]
    fn mc3_detroit_completes_full_ai_lap_cleanly() {
        assert_mc3_city_completes_full_ai_lap_cleanly(CityFilter::Detroit);
    }

    #[test]
    fn mc3_tokyo_completes_full_ai_lap_cleanly() {
        assert_mc3_city_completes_full_ai_lap_cleanly(CityFilter::Tokyo);
    }
}
