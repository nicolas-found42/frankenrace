//! Pure Vello HUD, telemetry lap plot, and GLSL ES wet-surface module for Frankenrace 3D.

pub mod assets;
pub mod format;
pub mod hud;
pub mod lap_plot;
pub mod lettering;
pub mod text;
pub mod wet_surface;

pub use assets::RenderResources;
pub use format::{
    clean_car_title, clean_catalog_columns, clean_catalog_parts, display_driver_name,
    homologation_colors, sanitize_scenario_title,
};
pub use hud::{HudMode, HudRenderOptions, render_hud_overlay, render_hud_overlay_with_options};
pub use lap_plot::render_lap_plot;
