//! Pure Vello HUD, telemetry lap plot, and GLSL ES wet-surface module for Frankenrace 3D.

pub mod assets;
pub mod hud;
pub mod lap_plot;
pub mod text;
pub mod wet_surface;

pub use assets::RenderResources;
pub use hud::render_hud_overlay;
pub use lap_plot::render_lap_plot;
