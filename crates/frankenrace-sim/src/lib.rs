mod barrier_impact;
pub mod car_catalog;
pub mod chassis_suspension;
pub mod driveline;
pub mod dynamics;
pub mod hybrid;
pub mod mc3_handling;
mod motorcycle;
pub mod physics;
#[cfg(not(target_arch = "wasm32"))]
pub mod telemetry;
pub mod tire;
pub mod track_catalog;
pub mod types;
pub mod vehicle;
pub mod weekend;

pub use car_catalog::{CarCatalog, CarModelSpec, GameFilter, WORLD_UNITS_PER_METER, car_catalog, roster_slot};
pub use mc3_handling::{
    Mc3HandlingCatalog, Mc3PhysicsParams, Mc3VehicleHandling, mc3_handling_catalog,
};
pub use track_catalog::{
    CityFilter, CityMapSpec, DIJON_ROUTE_ID, RouteSpec, TrackCatalog, track_catalog,
};
pub use types::*;
pub use vehicle::{AbsMode, DriverAssists, GarageSetup};
pub use weekend::WeekendSim;
