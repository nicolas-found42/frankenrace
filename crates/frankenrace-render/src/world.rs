use std::f64::consts::FRAC_PI_2;

use frankenrace_sim::{
    CameraView, RacePhase, WORLD_BOUNDS, WeatherMode, WeekendSim, physics, sector_of,
};
use masonry::core::BrushIndex;
use masonry::imaging::{Composite, PaintSink, Painter, record::Scene};
use masonry::kurbo::{Affine, BezPath, Cap, Circle, Line, Rect, RoundedRect, Size, Stroke};
use masonry::parley::{FontContext, FontWeight, LayoutContext};
use masonry::peniko::{BlendMode, Color};

use crate::assets::RenderResources;
use crate::hud::draw_hud;
use crate::replay_render::render_replay_film;
use crate::sprites::{draw_car_model, draw_gantry, draw_pit_crew};
use crate::text::{FontKind, TextAlign, draw_text};

fn particle_color(color_id: f32) -> Color {
    match color_id.round() as i32 {
        0 => Color::from_rgb8(0xff, 0x99, 0x00), // COL_BOOST_ORANGE
        1 => Color::from_rgb8(0x00, 0xd4, 0xff), // COL_BOOST_BLUE
        2 => Color::from_rgba8(225, 232, 240, 165), // COL_TIRE_SMOKE
        3 => Color::from_rgb8(0x4d, 0x7c, 0x2f), // COL_TURF_GREEN
        4 => Color::from_rgb8(0x6e, 0x52, 0x33), // COL_TURF_BROWN
        5 => Color::from_rgb8(0xff, 0xd1, 0x66), // COL_SPARK_GOLD
        _ => Color::from_rgb8(0xff, 0x7b, 0x00), // COL_SPARK_ORANGE
    }
}

fn compute_camera_affine(sim: &mut WeekendSim, vw: f64, vh: f64) -> Affine {
    let (px, py, p_ang) = sim
        .cars
        .iter()
        .find(|c| c.is_player)
        .map_or((0.0, 0.0, 0.0), |c| (c.x, c.y, c.angle));
    let mut x = sim.cam_x;
    let mut y = sim.cam_y;
    let mut zoom = sim.cam_zoom;
    let mut rot = 0.0;
    let mut y_scale = 1.0;

    match sim.camera {
        CameraView::Follow => {}
        CameraView::Wide => {
            x = -98.0;
            y = -90.0;
            zoom = (vw / 2910.0).min(vh / 2050.0);
        }
        CameraView::Stand => {
            x = -426.0;
            y = 805.0;
            zoom = (vw / 1000.0).min(vh / 615.0);
            rot = -0.19;
            y_scale = 0.68;
        }
        CameraView::Entry => {
            x = -838.0;
            y = 664.0;
            zoom = (vw / 440.0).min(vh / 375.0);
            rot = 0.23;
            y_scale = 0.88;
        }
        CameraView::Exit => {
            x = -132.0;
            y = 736.0;
            zoom = (vw / 440.0).min(vh / 375.0);
            rot = -0.22;
            y_scale = 0.88;
        }
        CameraView::Pursuit => {
            x = px;
            y = py;
            zoom = (vw / 440.0).min(vh / 320.0);
            let target = -p_ang - FRAC_PI_2;
            let cur = sim.pursuit_angle.unwrap_or(target);
            let next = cur + (target - cur).sin().atan2((target - cur).cos()) * 0.13;
            sim.pursuit_angle = Some(next);
            rot = next;
            y_scale = 0.83;
        }
        CameraView::Service => {
            x = px;
            y = py;
            zoom = (vw / 211.0).min(vh / 165.0);
            rot = -0.26;
            y_scale = 0.84;
        }
    }

    let (shake_x, shake_y) = if sim.cam_shake > 0.0 {
        (
            (sim.rng.next_f64() - 0.5) * sim.cam_shake,
            (sim.rng.next_f64() - 0.5) * sim.cam_shake,
        )
    } else {
        (0.0, 0.0)
    };

    Affine::translate((vw * 0.5 + shake_x, vh * 0.5 + shake_y))
        * Affine::scale_non_uniform(zoom, zoom * y_scale)
        * Affine::rotate(rot)
        * Affine::translate((-x, -y))
}

pub fn draw_ground_and_wet<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    cam_xf: Affine,
    resources: &mut RenderResources,
    sim: &mut WeekendSim,
    wet_override: Option<[f64; 6]>,
) {
    let [bx, by, bw, bh] = WORLD_BOUNDS;
    let plate = resources.venue_plate(sim.light);
    let plate_xf = cam_xf
        * Affine::translate((bx, by))
        * Affine::scale_non_uniform(bw / plate.width as f64, bh / plate.height as f64);
    painter.draw_image(plate, plate_xf);

    let water = wet_override.unwrap_or(sim.water);
    if let Some(wet_img) = resources.wet_surface.update(&water, sim.light, &mut sim.rt) {
        let wet_xf = cam_xf
            * Affine::translate((bx, by))
            * Affine::scale_non_uniform(bw / wet_img.width as f64, bh / wet_img.height as f64);
        painter.draw_image(wet_img, wet_xf);
    }
}

fn draw_rain<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    sim: &WeekendSim,
    vw: f64,
    vh: f64,
) {
    if !sim.active && sim.weather_mode != WeatherMode::Rain {
        return;
    }
    let player_s = sim
        .cars
        .iter()
        .find(|c| c.is_player)
        .map_or(0.0, |c| c.s);
    let amount = sim.showers[sector_of(player_s)];
    if amount < 0.012 {
        return;
    }
    painter
        .fill(
            Rect::new(0.0, 0.0, vw, vh),
            Color::from_rgba8(78, 114, 143, (0.11 * amount * 255.0).round() as u8),
        )
        .draw();
    let count = ((if sim.camera == CameraView::Wide { 36.0 } else { 82.0 }) * amount).ceil() as i32;
    let mut path = BezPath::new();
    for i in 0..count {
        let fi = f64::from(i);
        let x = ((fi * 197.0 + sim.race_time * 122.0).rem_euclid(vw + 14.0)) - 14.0;
        let y = ((fi * 79.0 + sim.race_time * (455.0 + f64::from(i % 5) * 22.0))
            .rem_euclid(vh + 18.0))
            - 18.0;
        path.move_to((x, y));
        path.line_to((x - 2.3, y + 8.0));
    }
    painter
        .stroke(
            &path,
            &Stroke::new(0.72),
            Color::from_rgba8(
                217,
                239,
                252,
                ((0.09 + 0.17 * amount) * 255.0).round() as u8,
            ),
        )
        .draw();
}

pub fn render_race_canvas(
    sim: &mut WeekendSim,
    resources: &mut RenderResources,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    scene: &mut Scene,
    size: Size,
) {
    resources.ensure_fonts(font_cx);
    let vw = size.width.max(1.0);
    let vh = size.height.max(1.0);
    let mut painter = Painter::new(scene);

    if sim.replay_open {
        render_replay_film(&mut painter, font_cx, layout_cx, sim, resources, vw, vh);
        return;
    }

    painter.with_fill_clip(Rect::new(0.0, 0.0, vw, vh), |painter| {
        painter.fill_rect(
            Rect::new(0.0, 0.0, vw, vh),
            Color::from_rgb8(0x11, 0x11, 0x11),
        );

        let cam_xf = compute_camera_affine(sim, vw, vh);

        // 1. Ground plate + GLSL ES wet surface overlay
        draw_ground_and_wet(painter, cam_xf, resources, sim, None);

        // 2. Skid marks
        let skid_stroke = Stroke::new(4.2).with_caps(Cap::Round);
        for s in &sim.fx.skids {
            if s.alpha <= 0.01 {
                continue;
            }
            let a = (s.alpha.clamp(0.0, 1.0) * 255.0) as u8;
            let line = Line::new(
                (f64::from(s.x1), f64::from(s.y1)),
                (f64::from(s.x2), f64::from(s.y2)),
            );
            painter
                .stroke(line, &skid_stroke, Color::from_rgba8(10, 11, 14, a))
                .transform(cam_xf)
                .draw();
        }

        // 3. Particles
        for p in &sim.fx.particles {
            let alpha = (p.life / p.max_life.max(1e-4)).clamp(0.0, 1.0);
            let col = particle_color(p.color_id);
            painter
                .fill(
                    Circle::new((f64::from(p.x), f64::from(p.y)), f64::from(p.size)),
                    col,
                )
                .transform(cam_xf)
                .composite(Composite::new(BlendMode::default(), alpha))
                .draw();
        }

        // 4. Cars + MATLAB suspension pose + Piet roof badge + Pit crew
        let light = sim.light;
        let show_labels = sim.show_labels;
        let race_time = sim.race_time;
        let water = sim.water;
        let beam = resources.headlamp_beam.clone();

        // Precompute pit crew positions so we don't double-borrow `sim`
        let crew_poses: Vec<Option<(f64, f64, f64, f64)>> = (0..sim.cars.len())
            .map(|i| {
                let stall = sim.cars[i].stall_index;
                if stall < 0 {
                    None
                } else {
                    let st = sim.rt.swift_stall_station(stall);
                    let lat = sim.rt.swift_service_offset(st, stall);
                    let (px, py, ang) = sim.lane_at(st, lat);
                    Some((st, px, py, ang))
                }
            })
            .collect();

        let car_specs: Vec<_> = sim
            .cars
            .iter()
            .map(|c| sim.car_model_for(c.name))
            .collect();

        for (i, car) in sim.cars.iter().enumerate() {
            let susp_xf = Affine::translate((0.0, car.heave + car.body_roll * 0.7))
                * Affine::scale_non_uniform(1.0, 1.0 - car.body_roll.abs() * 0.035)
                * Affine::rotate(car.heave * 0.012);
            let wetness = water[sector_of(car.s)];
            draw_car_model(
                painter,
                font_cx,
                layout_cx,
                cam_xf,
                car.x,
                car.y,
                car.angle,
                susp_xf,
                car.heave,
                car_specs[i],
                &mut resources.car_sprites,
                car.name,
                car.speed,
                car.pit_phase,
                car.braking_visual,
                wetness,
                light,
                &beam,
                car.roof_signal,
            );

            if show_labels {
                let sp = cam_xf * masonry::kurbo::Point::new(car.x, car.y);
                let label = if car.is_player {
                    format!("P{} YOU", car.rank)
                } else {
                    format!("P{} {}", car.rank, car.name)
                };
                let pill = RoundedRect::new(sp.x - 26.0, sp.y - 35.0, sp.x + 26.0, sp.y - 20.0, 4.0);
                painter
                    .fill(pill, Color::from_rgba8(12, 15, 22, 184))
                    .draw();
                let tc = if car.is_player {
                    Color::WHITE
                } else {
                    Color::from_rgb8(car.color[0], car.color[1], car.color[2])
                };
                draw_text(
                    painter,
                    font_cx,
                    layout_cx,
                    &label,
                    sp.x,
                    sp.y - 24.0,
                    10.0,
                    FontWeight::BOLD,
                    tc,
                    TextAlign::Center,
                    FontKind::Sans,
                );
            }

            if let Some((st, px, py, ang)) = crew_poses[i] {
                draw_pit_crew(painter, cam_xf, car, race_time, st, px, py, ang);
            }
        }

        // 5. Start/Finish gantry (Verilog lights)
        let sf_x = sim.track.pts_x[0];
        let sf_y = sim.track.pts_y[0];
        let sf_ang = sim.track.tan_y[0].atan2(sim.track.tan_x[0]);
        let red_lit = if sim.phase == RacePhase::Countdown {
            sim.red_count() as u8
        } else {
            0
        };
        draw_gantry(
            painter,
            cam_xf,
            sf_x,
            sf_y,
            sf_ang,
            red_lit,
            sim.go_banner_timer > 0.0,
        );

        // 6. Rain streaks
        draw_rain(painter, sim, vw, vh);

        // 7. Race HUD
        if sim.show_hud {
            draw_hud(painter, font_cx, layout_cx, sim, vw, vh);
        }
    });
    let _ = physics::MAX_PARTICLES;
}

#[cfg(test)]
mod tests {
    use super::*;
    use frankenrace_sim::{InputState, LightMode};

    #[test]
    fn vello_scene_renders_live_race_frame_and_validates() {
        let mut sim = WeekendSim::new(true).expect("WeekendSim");
        sim.start_from_grid();
        sim.light = LightMode::Night;
        sim.water = [0.6; 6];
        sim.showers = [0.4; 6];
        for _ in 0..80 {
            sim.step(0.05, InputState::default(), 1000.0, 640.0);
        }
        let mut resources = RenderResources::new();
        let mut font_cx = FontContext::new();
        let mut layout_cx = LayoutContext::new();
        let mut scene = Scene::new();
        render_race_canvas(
            &mut sim,
            &mut resources,
            &mut font_cx,
            &mut layout_cx,
            &mut scene,
            Size::new(1000.0, 640.0),
        );
        scene.validate().expect("Vello imaging scene must be valid");
        assert!(
            scene.commands().len() > 50,
            "expected rich Vello command stream, got {}",
            scene.commands().len()
        );
        assert!(
            sim.rt.metrics.get("GLSL ES").copied().unwrap_or(0) >= 1,
            "expected GLSL ES wet shader execution"
        );
    }
}
