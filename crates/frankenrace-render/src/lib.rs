//! Pure Vello + `wgpu`/`naga` GLSL ES renderer for Frankenrace.

pub mod assets;
pub mod hud;
pub mod lap_plot;
pub mod replay_render;
pub mod sprites;
pub mod text;
pub mod wet_surface;
pub mod world;

pub use assets::RenderResources;
pub use lap_plot::render_lap_plot;
pub use world::render_race_canvas;
