//! Native desktop entrypoint for Frankenrace (Xilem 0.5 + Masonry 0.5 + Vello).

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), winit::error::EventLoopError> {
    frankenrace_app::run_desktop()
}

#[cfg(target_arch = "wasm32")]
fn main() {}
