mod barrier_impact;
pub mod car_catalog;
pub mod chassis_suspension;
pub mod driveline;
pub mod dynamics;
pub mod forza;
pub mod hybrid;
pub mod lab;
pub mod lab_recorder;
pub mod lab_scenarios;
pub mod lab_trace;
pub mod mc3_handling;
mod motorcycle;
pub mod physics;
pub mod proving_ground;
pub mod race_feedback;
pub mod telemetry;
pub mod tire;
pub mod track_catalog;
pub mod types;
pub mod vehicle;
pub mod weekend;
pub mod world_collider;

pub use car_catalog::{CarCatalog, CarModelSpec, GameFilter, WORLD_UNITS_PER_METER, car_catalog, roster_slot};
pub use lab::{LAB_FIXED_DT, LAB_MAX_TICKS_PER_FRAME, LAB_TIME_SCALES, LabRuntimeState, LabTrafficMode, SimMode};
pub use lab_recorder::{LabRecorder, LabSessionMeta, RECORDINGS_CAP_BYTES, RecordedInputTick, enforce_storage_cap, recordings_root_dir};
pub use lab_scenarios::{LabScenarioRunner, LabScenarioSpec, LabSpotSpec, ScenarioKind, ScenarioMetrics, all_scenarios, load_spots, save_spots};
pub use lab_trace::{LabEvent, RenderTimingRecord, SubstepTrace};
pub use proving_ground::PROVING_GROUND_ROUTE_ID;
pub use mc3_handling::{
    Mc3HandlingCatalog, Mc3PhysicsParams, Mc3VehicleHandling, mc3_handling_catalog,
};
pub use track_catalog::{
    CityFilter, CityMapSpec, DIJON_ROUTE_ID, RouteSpec, TrackCatalog, track_catalog,
};
pub use types::*;
pub use vehicle::{AbsMode, DriverAssists, GarageSetup};
pub use weekend::WeekendSim;
pub use world_collider::{
    GroundQueryDiag, GroundSample, SURFACE_MATERIALS, SurfaceMaterial, WallHit3d, WorldCollider,
    surface_material,
};
