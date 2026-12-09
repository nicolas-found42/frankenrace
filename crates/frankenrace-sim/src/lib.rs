pub mod car_catalog;
pub mod mc3_handling;
pub mod physics;
pub mod track_catalog;
pub mod types;
pub mod weekend;

pub use car_catalog::{CarCatalog, CarModelSpec, GameFilter, WORLD_UNITS_PER_METER, car_catalog, roster_slot};
pub use mc3_handling::{
    Mc3HandlingCatalog, Mc3PhysicsParams, Mc3VehicleHandling, mc3_handling_catalog,
};
pub use track_catalog::{
    CityFilter, CityMapSpec, DIJON_ROUTE_ID, RouteSpec, TrackCatalog, track_catalog,
};
pub use types::*;
pub use weekend::WeekendSim;
