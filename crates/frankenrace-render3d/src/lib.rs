//! Frankenrace Native Metal 3D PBR-Remastered HDR Renderer (`wgpu 30`).
//!
//! Shares Masonry 0.5 / Vello 0.12.1's exact `wgpu::Device`/`Queue` via `FrankenraceRenderer`
//! (zero CPU readback, zero atlas copy) and also runs completely headless & muted for automated
//! visual screenshot/video verification.

pub mod asset_format;
pub mod camera;
pub mod lab_capture;
pub mod masonry_bridge;
pub mod procedural_car;
pub mod procedural_track;
pub mod renderer;
pub mod sky;
pub mod snapshot;
pub mod wet_gpu;

pub use asset_format::{BakedCar3d, BakedWorld3d, find_assets3d_dir};
pub use camera::{Camera3dState, CameraRig3d};
pub use lab_capture::{CaptureFrameMsg, LabVideoEncoder};
pub use masonry_bridge::FrankenraceRenderer;
pub use renderer::Renderer3d;
pub use sky::{AtmosphereParams, evaluate_atmosphere};
pub use snapshot::{
    Camera3dMode, CarSnapshot3d, RenderSnapshot3d, SharedStage3d, Stage3dBridge, Visual3dTracker,
    shared_stage_3d,
};
