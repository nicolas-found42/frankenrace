//! Pure Vello + `wgpu`/`naga` GLSL ES renderer for Frankenrace.

pub mod assets;
pub mod car_sprites;
pub mod hud;
pub mod lap_plot;
pub mod map_tiles;
pub mod replay_render;
pub mod sprites;
pub mod text;
pub mod wet_surface;
pub mod world;

pub use assets::RenderResources;
pub use car_sprites::{CarSpriteCache, render_garage_preview, render_garage_thumb_strip};
pub use lap_plot::render_lap_plot;
pub use map_tiles::MapTileCache;
pub use world::{render_hud_overlay, render_race_canvas};
