use std::f64::consts::FRAC_PI_2;

use frankenrace_sim::{
    CameraView, LightMode, RacePhase, TRACK_N, WORLD_BOUNDS, WORLD_UNITS_PER_METER, WeatherMode,
    WeekendSim, physics, sector_of,
};
use masonry::core::BrushIndex;
use masonry::imaging::{Composite, PaintSink, Painter, record::Scene};
use masonry::kurbo::{Affine, BezPath, Cap, Circle, Line, Point, Rect, RoundedRect, Size, Stroke};
use masonry::parley::{FontContext, FontWeight, LayoutContext};
use masonry::peniko::{
    BlendMode, Color, ColorStop, ColorStops, Extend, Gradient, RadialGradientPosition,
};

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
            if sim.is_dijon() {
                x = -98.0;
                y = -90.0;
                zoom = (vw / 2910.0).min(vh / 2050.0);
            } else {
                let span_x = (sim.track.max_x - sim.track.min_x).max(600.0) * 1.18;
                let span_y = (sim.track.max_y - sim.track.min_y).max(600.0) * 1.18;
                x = (sim.track.min_x + sim.track.max_x) * 0.5;
                y = (sim.track.min_y + sim.track.max_y) * 0.5;
                zoom = (vw / span_x).min(vh / span_y);
            }
        }
        CameraView::Stand => {
            if sim.is_dijon() {
                x = -426.0;
                y = 805.0;
                zoom = (vw / 1000.0).min(vh / 615.0);
                rot = -0.19;
                y_scale = 0.68;
            } else {
                let (sx, sy, ang) = sim.lane_at(296.0, 28.0);
                x = sx;
                y = sy;
                zoom = (vw / 1100.0).min(vh / 680.0);
                rot = -ang - 0.14;
                y_scale = 0.72;
            }
        }
        CameraView::Entry => {
            if sim.is_dijon() {
                x = -838.0;
                y = 664.0;
                zoom = (vw / 440.0).min(vh / 375.0);
                rot = 0.23;
                y_scale = 0.88;
            } else {
                let (sx, sy, ang) = sim.lane_at(264.0, 12.0);
                x = sx;
                y = sy;
                zoom = (vw / 520.0).min(vh / 420.0);
                rot = -ang + 0.18;
                y_scale = 0.88;
            }
        }
        CameraView::Exit => {
            if sim.is_dijon() {
                x = -132.0;
                y = 736.0;
                zoom = (vw / 440.0).min(vh / 375.0);
                rot = -0.22;
                y_scale = 0.88;
            } else {
                let (sx, sy, ang) = sim.lane_at(2.0, 0.0);
                x = sx;
                y = sy;
                zoom = (vw / 520.0).min(vh / 420.0);
                rot = -ang - 0.18;
                y_scale = 0.88;
            }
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

fn visible_world_rect(cam_xf: Affine, vw: f64, vh: f64) -> (f64, f64, f64, f64) {
    let inv = cam_xf.inverse();
    let corners = [
        inv * Point::new(0.0, 0.0),
        inv * Point::new(vw, 0.0),
        inv * Point::new(vw, vh),
        inv * Point::new(0.0, vh),
    ];
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for p in corners {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    (min_x, min_y, max_x, max_y)
}

/// Draws Midnight Club 3-style checkered start/finish stripe, subtle curb route boundary ribbons,
/// and glowing corner apex chevrons so open-world city turns read clearly at 240 km/h.
fn draw_city_route_cues<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    cam_xf: Affine,
    sim: &WeekendSim,
    vis: (f64, f64, f64, f64),
) {
    let (min_wx, min_wy, max_wx, max_wy) = vis;
    let pad = 260.0;
    let night_boost: f64 = match sim.light {
        LightMode::Day => 0.85,
        LightMode::Dusk => 1.0,
        LightMode::Night => 1.25,
    };

    // 1. Subtle dashed racing corridor curb edge ribbons
    let mut left_path = BezPath::new();
    let mut right_path = BezPath::new();
    for i in 0..TRACK_N {
        let px = sim.track.pts_x[i];
        let py = sim.track.pts_y[i];
        let nx = sim.track.norm_x[i];
        let ny = sim.track.norm_y[i];
        let lw = sim.barriers.limit(i as f64, -1.0);
        let rw = sim.barriers.limit(i as f64, 1.0);
        let lx = px - nx * lw;
        let ly = py - ny * lw;
        let rx = px + nx * rw;
        let ry = py + ny * rw;
        if i == 0 {
            left_path.move_to((lx, ly));
            right_path.move_to((rx, ry));
        } else {
            left_path.line_to((lx, ly));
            right_path.line_to((rx, ry));
        }
    }
    left_path.close_path();
    right_path.close_path();

    let edge_alpha = (92.0 * night_boost).clamp(60.0, 150.0) as u8;
    let edge_stroke = Stroke::new(4.0).with_dashes(0.0, [26.0, 22.0]);
    let edge_col = Color::from_rgba8(0x00, 0xd4, 0xff, edge_alpha);
    painter
        .stroke(&left_path, &edge_stroke, edge_col)
        .transform(cam_xf)
        .draw();
    painter
        .stroke(&right_path, &edge_stroke, edge_col)
        .transform(cam_xf)
        .draw();

    // 2. Corner apex direction chevrons on outer curb of bends
    let mut chev_path = BezPath::new();
    let mut glow_path = BezPath::new();
    let chev_stride = 2usize;
    for i in (0..TRACK_N).step_by(chev_stride) {
        let c = sim.track.curv[i];
        if c.abs() < 0.0019 {
            continue;
        }
        let px = sim.track.pts_x[i];
        let py = sim.track.pts_y[i];
        if px < min_wx - pad || px > max_wx + pad || py < min_wy - pad || py > max_wy + pad {
            continue;
        }
        // Outside of the turn: if curv > 0 (turning toward +norm), outer barrier is -norm
        let out_sign = if c > 0.0 { -1.0 } else { 1.0 };
        let hw = sim.barriers.limit(i as f64, out_sign);
        let tx = sim.track.tan_x[i];
        let ty = sim.track.tan_y[i];
        let nx = sim.track.norm_x[i];
        let ny = sim.track.norm_y[i];
        let cx = px + nx * out_sign * (hw + 6.0);
        let cy = py + ny * out_sign * (hw + 6.0);
        let wing_f = 13.0;
        let wing_s = 11.0;
        let p0 = (cx - tx * wing_f - nx * out_sign * wing_s, cy - ty * wing_f - ny * out_sign * wing_s);
        let tip = (cx + tx * wing_f, cy + ty * wing_f);
        let p1 = (cx - tx * wing_f + nx * out_sign * wing_s, cy - ty * wing_f + ny * out_sign * wing_s);
        chev_path.move_to(p0);
        chev_path.line_to(tip);
        chev_path.line_to(p1);
        glow_path.move_to(p0);
        glow_path.line_to(tip);
        glow_path.line_to(p1);
    }
    let glow_a = (72.0 * night_boost).clamp(45.0, 125.0) as u8;
    let core_a = (188.0 * night_boost).clamp(150.0, 240.0) as u8;
    painter
        .stroke(
            &glow_path,
            &Stroke::new(9.5).with_caps(Cap::Round),
            Color::from_rgba8(0xff, 0xb7, 0x03, glow_a),
        )
        .transform(cam_xf)
        .draw();
    painter
        .stroke(
            &chev_path,
            &Stroke::new(3.6).with_caps(Cap::Round),
            Color::from_rgba8(0xff, 0xe1, 0x69, core_a),
        )
        .transform(cam_xf)
        .draw();

    // 3. Crisp checkered start/finish stripe across street at station 0
    let sfx = sim.track.pts_x[0];
    let sfy = sim.track.pts_y[0];
    if sfx >= min_wx - pad && sfx <= max_wx + pad && sfy >= min_wy - pad && sfy <= max_wy + pad {
        let ang = sim.track.tan_y[0].atan2(sim.track.tan_x[0]);
        let hw = sim.barriers.limit(0.0, 1.0).min(150.0);
        let sf_xf = cam_xf * Affine::translate((sfx, sfy)) * Affine::rotate(ang);
        let sq = 11.0;
        let rows = ((hw * 2.0) / sq).ceil() as i32;
        let y0 = -f64::from(rows) * sq * 0.5;
        for c_i in 0..2 {
            let x = -sq + f64::from(c_i) * sq;
            for r_i in 0..rows {
                let y = y0 + f64::from(r_i) * sq;
                let col = if (r_i + c_i) % 2 == 0 {
                    Color::from_rgba8(248, 250, 252, 224)
                } else {
                    Color::from_rgba8(16, 20, 28, 224)
                };
                painter
                    .fill(Rect::new(x, y, x + sq, y + sq), col)
                    .transform(sf_xf)
                    .draw();
            }
        }
    }
}

pub fn draw_ground_and_wet<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    cam_xf: Affine,
    vw: f64,
    vh: f64,
    resources: &mut RenderResources,
    sim: &mut WeekendSim,
    wet_override: Option<[f64; 6]>,
) {
    let water = wet_override.unwrap_or(sim.water);

    if let Some(city) = sim.active_city() {
        let [ox, oy, span_w, span_h] = city.world_bounds();
        let vis = visible_world_rect(cam_xf, vw, vh);

        // 1. Full-city overview backdrop (instant coverage everywhere + Wide/Replay LOD)
        if let Some(ov) = resources.map_tiles.get_overview(&city.id, sim.light) {
            let ov_xf = cam_xf
                * Affine::translate((ox, oy))
                * Affine::scale_non_uniform(span_w / ov.width as f64, span_h / ov.height as f64);
            painter.draw_image(ov, ov_xf);
        }

        // 2. Stream visible 6.4 px/meter HD 1024x1024 tiles inside the camera frustum
        //    (skipping tile fan-out in Wide/Replay overview zoom where overview.webp is already >= 1:1)
        let tile_w = city.tile_world_size();
        let (min_wx, min_wy, max_wx, max_wy) = vis;
        let gx0 = ((min_wx - ox) / tile_w).floor() as i32;
        let gx1 = ((max_wx - ox) / tile_w).floor() as i32;
        let gz0 = ((min_wy - oy) / tile_w).floor() as i32;
        let gz1 = ((max_wy - oy) / tile_w).floor() as i32;

        let mut visible_tiles = Vec::with_capacity(9);
        for gx in gx0.max(0)..=gx1.min(city.grid_w - 1) {
            for gz in gz0.max(0)..=gz1.min(city.grid_h - 1) {
                if city.has_tile(gx, gz) {
                    visible_tiles.push((gx, gz));
                }
            }
        }
        if visible_tiles.len() <= 9 {
            for (gx, gz) in visible_tiles {
                if let Some(tile_img) = resources.map_tiles.get_tile(&city.id, gx, gz, sim.light) {
                    let tx = ox + f64::from(gx) * tile_w;
                    let ty = oy + f64::from(gz) * tile_w;
                    // Tiny 0.5u overscan eliminates subpixel hairline seams under rotated Pursuit camera
                    let tile_xf = cam_xf
                        * Affine::translate((tx - 0.5, ty - 0.5))
                        * Affine::scale_non_uniform(
                            (tile_w + 1.0) / tile_img.width as f64,
                            (tile_w + 1.0) / tile_img.height as f64,
                        );
                    painter.draw_image(tile_img, tile_xf);
                }
            }
        }

        // 3. Dusk / Night city streetlamp warm amber light pools (extracted from MC3 city props!)
        if sim.light != LightMode::Day && (max_wx - min_wx) < 4200.0 {
            let (core_a, mid_a, radius) = if sim.light == LightMode::Night {
                (76u8, 30u8, 128.0)
            } else {
                (28u8, 11u8, 108.0)
            };
            let pad = radius + 20.0;
            let mut drawn = 0usize;
            for &[lx, ly] in &city.streetlamps_world {
                if lx < min_wx - pad || lx > max_wx + pad || ly < min_wy - pad || ly > max_wy + pad {
                    continue;
                }
                let mut glow = Gradient {
                    kind: RadialGradientPosition {
                        start_center: Point::new(lx, ly),
                        start_radius: 2.0,
                        end_center: Point::new(lx, ly),
                        end_radius: radius as f32,
                    }
                    .into(),
                    extend: Extend::Pad,
                    ..Default::default()
                };
                glow.stops = ColorStops(
                    [
                        ColorStop::from((0.0, Color::from_rgba8(255, 212, 132, core_a))),
                        ColorStop::from((0.45, Color::from_rgba8(255, 178, 86, mid_a))),
                        ColorStop::from((1.0, Color::from_rgba8(255, 160, 64, 0))),
                    ]
                    .into_iter()
                    .collect(),
                );
                painter
                    .fill(Circle::new((lx, ly), radius), &glow)
                    .transform(cam_xf)
                    .draw();
                drawn += 1;
                if drawn >= 40 {
                    break;
                }
            }
        }

        // 4. Per-city GLSL ES wet-surface rain reflections mapped onto real .aib streets
        if let Some(surface_png) = resources.map_tiles.get_surface_map_png(&city.id) {
            resources.wet_surface.set_surface_map(&city.id, &surface_png);
        }
        if let Some(wet_img) = resources.wet_surface.update(&water, sim.light, &mut sim.rt) {
            let wet_xf = cam_xf
                * Affine::translate((ox, oy))
                * Affine::scale_non_uniform(span_w / wet_img.width as f64, span_h / wet_img.height as f64);
            painter.draw_image(wet_img, wet_xf);
        }

        // 5. MC3 street circuit curb guides, apex chevrons, and checkered start/finish stripe
        draw_city_route_cues(painter, cam_xf, sim, vis);
        return;
    }

    // Classic Dijon-Prenois embedded venue plate + wet surface
    resources.wet_surface.ensure_dijon_surface();
    let [bx, by, bw, bh] = WORLD_BOUNDS;
    let plate = resources.venue_plate(sim.light);
    let plate_xf = cam_xf
        * Affine::translate((bx, by))
        * Affine::scale_non_uniform(bw / plate.width as f64, bh / plate.height as f64);
    painter.draw_image(plate, plate_xf);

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

        // 1. Ground plate / MC3 open-world city tiles + GLSL ES wet surface overlay
        draw_ground_and_wet(painter, cam_xf, vw, vh, resources, sim, None);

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
                    let lat = sim.pit_service_offset(st, stall);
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
            let spec = car_specs[i];
            let (offset_x, offset_y, length_scale, width_scale) = if spec.is_bike() {
                let (lean_sin, lean_cos) = car.dynamics.lean_rad.sin_cos();
                let cg_height = spec.running_gear().operating_cg_height_m();
                (0.0, lean_sin * cg_height * WORLD_UNITS_PER_METER, 1.0, lean_cos)
            } else {
                let cg_u = spec.running_gear().operating_cg_height_m() * WORLD_UNITS_PER_METER;
                let roll_rad = car.dynamics.attitude.roll_rad.clamp(-0.14, 0.14);
                let pitch_rad = car.dynamics.attitude.pitch_rad.clamp(-0.10, 0.10);
                // Pitch > 0 = braking dive (weight/body shifts forward); roll > 0 = leans toward outside (-y).
                let pitch_shift = pitch_rad * cg_u * 1.4;
                let roll_shift = -roll_rad * cg_u * 1.8 + car.body_roll * 0.35;
                let len_s = (1.0 - pitch_rad.abs() * 0.35).clamp(0.92, 1.0);
                let wid_s = (1.0 - roll_rad.abs() * 0.45 - car.body_roll.abs() * 0.015).clamp(0.90, 1.0);
                (pitch_shift, roll_shift, len_s, wid_s)
            };
            let susp_xf = Affine::translate((offset_x, car.heave + offset_y))
                * Affine::scale_non_uniform(length_scale, width_scale)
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
                spec,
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
                let body_offset =
                    spec.running_gear().body_center_offset_m() * WORLD_UNITS_PER_METER;
                let (sin, cos) = car.angle.sin_cos();
                let sp = cam_xf * masonry::kurbo::Point::new(
                    car.x + cos * body_offset,
                    car.y + sin * body_offset,
                );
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

/// Renders ONLY the transparent Vello HUD overlay (no opaque 2D world background)
/// for compositing directly over the native Metal 3D viewport.
pub fn render_hud_overlay(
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
    if !sim.show_hud {
        return;
    }
    let clip = Rect::new(0.0, 0.0, vw, vh);
    let mut painter = Painter::new(scene);
    painter.with_fill_clip(clip, |painter| {
        draw_hud(painter, font_cx, layout_cx, sim, vw, vh);
    });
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
