//! Records a fixed-step Practice session on a catalog route without opening a window.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use frankenrace_sim::telemetry::RaceRecorder;
    use frankenrace_sim::{InputState, SessionKind, WeekendSim};
    use std::path::Path;

    let args: Vec<_> = std::env::args().skip(1).collect();
    let [route_id, output_path, frames] = args.as_slice() else {
        return Err("usage: route_telemetry <route-id> <output.jsonl> <frames>".into());
    };
    let frames: u64 = frames.parse()?;
    if frames == 0 {
        return Err("frames must be positive".into());
    }
    let mut sim = WeekendSim::new(true)?;
    if !sim.set_track(route_id) {
        return Err(format!("unknown route {route_id}").into());
    }
    let mut recorder = RaceRecorder::create(Path::new(output_path))?;
    sim.start_session(SessionKind::Practice, true, false);
    for frame in 0..frames {
        sim.step(1.0 / 60.0, InputState::default(), 1024.0, 680.0);
        recorder.frame(frame, &sim)?;
        if sim.completed.iter().any(|record| record.session == SessionKind::Practice) {
            println!("{route_id} completed Practice after {} frames", frame + 1);
            return Ok(());
        }
    }
    println!("{route_id} recorded {frames} frames");
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {
    panic!("route telemetry requires native filesystem access");
}
