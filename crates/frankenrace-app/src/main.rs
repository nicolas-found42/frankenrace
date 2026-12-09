//! Native desktop entrypoint for Frankenrace (Xilem 0.5 + Masonry 0.5 + Vello).

fn main() -> Result<(), winit::error::EventLoopError> {
    frankenrace_app::run_desktop()
}
