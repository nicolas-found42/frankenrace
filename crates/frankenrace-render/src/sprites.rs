use std::f64::consts::TAU;
use std::sync::OnceLock;

use frankenrace_sim::{CarModelSpec, CarState, LightMode};
use masonry::imaging::{Composite, ImageBrushRef, PaintSink, Painter};
use masonry::kurbo::{Affine, BezPath, Circle, Ellipse, Line, Point, Rect, Stroke, Vec2};
use masonry::parley::{FontContext, FontWeight, LayoutContext};
use masonry::peniko::{
    BlendMode, Color, ColorStop, ColorStops, Extend, Gradient, ImageData,
    RadialGradientPosition,
};

use crate::car_sprites::CarSpriteCache;
use crate::text::{FontKind, TextAlign, draw_text};

struct CarPaths {
    outline: BezPath,
    diffuser: BezPath,
    cockpit: BezPath,
    windshield: BezPath,
    roof: BezPath,
    hood: BezPath,
    headlamp_housing: BezPath,
    front_vent: BezPath,
    mirror: BezPath,
    tail_lamp: BezPath,
    side_intake: BezPath,
    rear_wing: BezPath,
}

fn car_paths() -> &'static CarPaths {
    static PATHS: OnceLock<CarPaths> = OnceLock::new();
    PATHS.get_or_init(|| {
        let mut outline = BezPath::new();
        outline.move_to((-21.0, -8.0));
        outline.quad_to((-20.0, -11.0), (-15.0, -11.0));
        outline.line_to((-9.0, -11.0));
        outline.quad_to((-5.0, -9.4), (3.0, -9.6));
        outline.line_to((10.0, -10.8));
        outline.quad_to((17.0, -11.1), (21.0, -8.9));
        outline.quad_to((24.0, -6.5), (24.0, -2.0));
        outline.line_to((24.0, 3.0));
        outline.quad_to((23.7, 8.9), (19.5, 10.0));
        outline.quad_to((15.0, 11.0), (9.0, 10.6));
        outline.line_to((2.0, 9.5));
        outline.quad_to((-5.0, 9.2), (-10.0, 11.0));
        outline.line_to((-17.0, 11.0));
        outline.quad_to((-22.0, 10.6), (-22.0, 7.0));
        outline.line_to((-22.0, -5.0));
        outline.close_path();

        let mut diffuser = BezPath::new();
        diffuser.move_to((-17.0, -6.0));
        diffuser.line_to((-12.0, -7.0));
        diffuser.line_to((-8.0, -6.8));
        diffuser.line_to((-4.0, -5.2));
        diffuser.line_to((-4.0, 5.3));
        diffuser.line_to((-9.0, 6.7));
        diffuser.line_to((-15.0, 6.0));
        diffuser.close_path();

        let mut cockpit = BezPath::new();
        cockpit.move_to((-8.0, -7.0));
        cockpit.quad_to((-3.0, -9.0), (2.0, -8.7));
        cockpit.line_to((8.0, -7.6));
        cockpit.quad_to((11.0, -4.1), (11.0, 0.0));
        cockpit.quad_to((11.0, 4.2), (8.0, 7.2));
        cockpit.line_to((2.0, 8.1));
        cockpit.quad_to((-5.0, 8.2), (-8.0, 6.5));
        cockpit.close_path();

        let mut windshield = BezPath::new();
        windshield.move_to((0.7, -7.7));
        windshield.line_to((6.3, -7.0));
        windshield.quad_to((9.4, -4.7), (10.0, 0.0));
        windshield.quad_to((9.7, 4.2), (7.0, 6.8));
        windshield.line_to((1.6, 7.1));
        windshield.quad_to((4.6, 0.2), (0.7, -7.7));
        windshield.close_path();

        let mut roof = BezPath::new();
        roof.move_to((-8.0, -5.9));
        roof.quad_to((-3.3, -7.6), (1.0, -6.3));
        roof.quad_to((4.0, 0.5), (1.0, 6.0));
        roof.line_to((-7.4, 5.6));
        roof.quad_to((-5.7, 0.0), (-8.0, -5.9));
        roof.close_path();

        let mut hood = BezPath::new();
        hood.move_to((11.0, -6.2));
        hood.line_to((17.7, -6.7));
        hood.line_to((21.0, -4.8));
        hood.line_to((21.8, 3.5));
        hood.line_to((17.0, 5.9));
        hood.line_to((11.4, 5.5));
        hood.quad_to((13.8, 0.0), (11.0, -6.2));
        hood.close_path();

        let mut headlamp_housing = BezPath::new();
        headlamp_housing.move_to((15.0, -8.4));
        headlamp_housing.quad_to((20.1, -9.2), (22.1, -6.4));
        headlamp_housing.line_to((21.2, -5.4));
        headlamp_housing.line_to((16.0, -6.8));
        headlamp_housing.close_path();

        let mut front_vent = BezPath::new();
        front_vent.move_to((12.0, -6.9));
        front_vent.line_to((15.0, -6.3));
        front_vent.line_to((13.4, -5.2));
        front_vent.line_to((11.0, -5.6));
        front_vent.close_path();

        let mut mirror = BezPath::new();
        mirror.move_to((4.0, -8.4));
        mirror.line_to((5.1, -11.4));
        mirror.line_to((4.7, -12.4));
        mirror.line_to((2.6, -12.2));
        mirror.line_to((2.5, -10.9));
        mirror.line_to((3.4, -10.8));
        mirror.line_to((2.8, -8.4));
        mirror.close_path();

        let mut tail_lamp = BezPath::new();
        tail_lamp.move_to((-20.7, -9.0));
        tail_lamp.line_to((-17.4, -9.3));
        tail_lamp.line_to((-17.7, -7.8));
        tail_lamp.line_to((-20.7, -7.1));
        tail_lamp.close_path();

        let mut side_intake = BezPath::new();
        side_intake.move_to((-17.0, -9.8));
        side_intake.line_to((-10.0, -10.5));
        side_intake.line_to((-9.5, -9.7));
        side_intake.line_to((-16.0, -8.8));
        side_intake.close_path();

        let mut rear_wing = BezPath::new();
        rear_wing.move_to((-22.0, -10.8));
        rear_wing.line_to((-19.7, -10.8));
        rear_wing.line_to((-19.6, 10.8));
        rear_wing.line_to((-22.0, 10.8));
        rear_wing.close_path();

        CarPaths {
            outline,
            diffuser,
            cockpit,
            windshield,
            roof,
            hood,
            headlamp_housing,
            front_vent,
            mirror,
            tail_lamp,
            side_intake,
            rear_wing,
        }
    })
}

fn car_paint(name: &str) -> (Color, Color, Color, &'static str) {
    match name {
        "YOU" => (
            Color::from_rgb8(0x9c, 0x17, 0x21),
            Color::from_rgb8(0xdd, 0x36, 0x31),
            Color::from_rgb8(0xff, 0xbc, 0x99),
            "7",
        ),
        "NOVA" => (
            Color::from_rgb8(0x42, 0x57, 0x24),
            Color::from_rgb8(0x8e, 0xa9, 0x36),
            Color::from_rgb8(0xd0, 0xd9, 0x95),
            "3",
        ),
        "APEX" => (
            Color::from_rgb8(0x17, 0x53, 0x6d),
            Color::from_rgb8(0x32, 0x8c, 0xa4),
            Color::from_rgb8(0xc5, 0xe4, 0xe7),
            "6",
        ),
        _ => (
            Color::from_rgb8(0xaa, 0x6d, 0x10),
            Color::from_rgb8(0xee, 0xbd, 0x40),
            Color::from_rgb8(0xff, 0xe1, 0x99),
            "9",
        ),
    }
}

fn suit_color(name: &str) -> Color {
    match name {
        "YOU" => Color::from_rgb8(0x9a, 0x30, 0x29),
        "NOVA" => Color::from_rgb8(0x78, 0x83, 0x48),
        "VOLT" => Color::from_rgb8(0xae, 0x93, 0x57),
        _ => Color::from_rgb8(0x49, 0x7a, 0x89),
    }
}

fn body_grad(stops: &[(f32, Color)]) -> Gradient {
    let mut grad = Gradient::new_linear((1.0, -10.0), (-3.0, 12.0));
    grad.stops = ColorStops(stops.iter().map(|&(o, c)| ColorStop::from((o, c))).collect());
    grad
}

#[allow(clippy::too_many_arguments)]
pub fn draw_car_vector<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<masonry::core::BrushIndex>,
    world_xf: Affine,
    name: &str,
    speed: f64,
    pit_phase: i32,
    braking_visual: bool,
    wetness: f64,
    light: LightMode,
    beam: &ImageData,
    roof_signal: i32,
) {
    // 1. Headlamp beams at dusk/night
    if light != LightMode::Day {
        let base_alpha = if light == LightMode::Night { 0.65f32 } else { 0.26f32 };
        let alpha = base_alpha * if pit_phase == 3 { 0.55 } else { 1.0 };
        let scale_x = 137.0 / beam.width as f64;
        let scale_y = 68.0 / beam.height as f64;
        for side in [-1.0, 1.0] {
            let beam_xf = world_xf
                * Affine::translate((21.0, side * 7.0))
                * Affine::rotate(side * 0.055)
                * Affine::translate((0.0, -34.0))
                * Affine::scale_non_uniform(scale_x, scale_y);
            painter
                .fill(
                    Rect::new(0.0, 0.0, beam.width as f64, beam.height as f64),
                    ImageBrushRef::from(beam),
                )
                .transform(beam_xf)
                .composite(Composite::new(BlendMode::default(), alpha))
                .draw();
        }
    }

    // 2. Wet spray cone
    if wetness > 0.14 && speed > 90.0 {
        let size = (speed * 0.16).min(78.0) * wetness;
        let mut spray = Gradient {
            kind: RadialGradientPosition {
                start_center: Point::new(-27.0, 0.0),
                start_radius: 1.0,
                end_center: Point::new(-30.0 - size * 0.38, 0.0),
                end_radius: (size * 0.8 + 10.0) as f32,
            }
            .into(),
            extend: Extend::Pad,
            ..Default::default()
        };
        let a0 = (0.11 * wetness).clamp(0.0, 1.0) as f32;
        spray.stops = ColorStops(
            [
                ColorStop::from((0.0, Color::from_rgba8(210, 217, 216, (a0 * 255.0) as u8))),
                ColorStop::from((1.0, Color::from_rgba8(197, 208, 212, 0))),
            ]
            .into_iter()
            .collect(),
        );
        let mut cone = BezPath::new();
        cone.move_to((-18.0, -8.0));
        cone.line_to((-31.0 - size, -7.0 - size * 0.3));
        cone.line_to((-31.0 - size, 7.0 + size * 0.3));
        cone.line_to((-18.0, 8.0));
        cone.close_path();
        painter.fill(&cone, &spray).transform(world_xf).draw();
    }

    // 3. Procedural vector car chassis
    let p = car_paths();
    let (dark, mid, light_c, number) = car_paint(name);

    // Drop shadow
    painter
        .fill(&p.outline, Color::from_rgba8(16, 18, 19, 140))
        .transform(world_xf * Affine::translate((1.4, 1.7)))
        .draw();

    // Metallic body fill + dark rim stroke
    let outline_grad = body_grad(&[
        (0.0, light_c),
        (0.1, mid),
        (0.23, dark),
        (0.31, mid),
        (0.47, light_c),
        (0.68, mid),
        (0.87, dark),
        (1.0, Color::from_rgb8(0x22, 0x27, 0x2a)),
    ]);
    painter.fill(&p.outline, &outline_grad).transform(world_xf).draw();
    painter
        .stroke(&p.outline, &Stroke::new(0.5), Color::from_rgb8(0x23, 0x29, 0x2a))
        .transform(world_xf)
        .draw();

    // Rear diffuser
    let diff_grad = body_grad(&[
        (0.0, Color::from_rgb8(0x78, 0x92, 0x9b)),
        (0.45, Color::from_rgb8(0x1b, 0x2c, 0x32)),
        (1.0, Color::from_rgb8(0x10, 0x1b, 0x20)),
    ]);
    painter.fill(&p.diffuser, &diff_grad).transform(world_xf).draw();
    painter
        .stroke(&p.diffuser, &Stroke::new(0.25), Color::from_rgb8(0xa3, 0xab, 0xa5))
        .transform(world_xf)
        .draw();

    // Cockpit cabin
    painter
        .fill(&p.cockpit, Color::from_rgb8(0x0d, 0x1b, 0x20))
        .transform(world_xf)
        .draw();
    painter
        .stroke(&p.cockpit, &Stroke::new(0.38), light_c)
        .transform(world_xf)
        .draw();

    // Windshield glass
    let glass_grad = body_grad(&[
        (0.0, Color::from_rgb8(0x6b, 0x84, 0x89)),
        (0.37, Color::from_rgb8(0x35, 0x46, 0x4d)),
        (0.65, Color::from_rgb8(0x1c, 0x2b, 0x34)),
        (1.0, Color::from_rgb8(0x82, 0x99, 0x9d)),
    ]);
    painter.fill(&p.windshield, &glass_grad).transform(world_xf).draw();
    painter
        .stroke(&p.windshield, &Stroke::new(0.25), Color::from_rgb8(0x16, 0x23, 0x2b))
        .transform(world_xf)
        .draw();

    // Roof panel
    let roof_grad = body_grad(&[(0.0, light_c), (0.47, mid), (1.0, dark)]);
    painter.fill(&p.roof, &roof_grad).transform(world_xf).draw();
    painter
        .stroke(&p.roof, &Stroke::new(0.25), Color::from_rgb8(0x3b, 0x42, 0x40))
        .transform(world_xf)
        .draw();

    // Hood panel
    let hood_grad = body_grad(&[(0.0, dark), (0.31, mid), (0.58, light_c), (1.0, mid)]);
    painter.fill(&p.hood, &hood_grad).transform(world_xf).draw();
    painter
        .stroke(&p.hood, &Stroke::new(0.24), Color::from_rgb8(0x54, 0x5a, 0x55))
        .transform(world_xf)
        .draw();

    // Symmetric left/right details
    for sign in [-1.0, 1.0] {
        let sx = world_xf * Affine::scale_non_uniform(1.0, sign);
        painter
            .fill(&p.headlamp_housing, Color::from_rgb8(0xde, 0xdf, 0xcd))
            .transform(sx)
            .draw();
        painter
            .stroke(&p.headlamp_housing, &Stroke::new(0.3), Color::from_rgb8(0x35, 0x3e, 0x3f))
            .transform(sx)
            .draw();
        painter
            .fill(&p.front_vent, Color::from_rgb8(0x30, 0x36, 0x3b))
            .transform(sx)
            .draw();
        painter.fill(&p.mirror, mid).transform(sx).draw();
        painter
            .stroke(&p.mirror, &Stroke::new(0.3), Color::from_rgb8(0x22, 0x29, 0x2b))
            .transform(sx)
            .draw();
        painter
            .fill(&p.tail_lamp, Color::from_rgb8(0xa4, 0x1e, 0x22))
            .transform(sx)
            .draw();
        painter
            .fill(&p.side_intake, Color::from_rgb8(0x45, 0x47, 0x4a))
            .transform(sx)
            .draw();
    }

    // Rear wing
    painter
        .fill(&p.rear_wing, Color::from_rgb8(0x29, 0x32, 0x37))
        .transform(world_xf)
        .draw();
    painter
        .stroke(&p.rear_wing, &Stroke::new(0.27), Color::from_rgb8(0x90, 0x98, 0x94))
        .transform(world_xf)
        .draw();

    // Roof number plate
    painter
        .fill(Rect::new(-5.9, -2.9, 0.1, 2.8), Color::from_rgb8(0xe9, 0xe8, 0xda))
        .transform(world_xf)
        .draw();
    // Draw number text in car local coordinates via transform
    {
        let mut num_scene = masonry::imaging::record::Scene::new();
        {
            let mut np = Painter::new(&mut num_scene);
            draw_text(
                &mut np,
                font_cx,
                layout_cx,
                number,
                -3.0,
                1.2,
                4.6,
                FontWeight::BOLD,
                Color::from_rgb8(0x23, 0x2a, 0x2d),
                TextAlign::Center,
                FontKind::Sans,
            );
        }
        // Replay transformed glyphs onto painter
        for cmd in num_scene.commands() {
            if let masonry::imaging::record::Command::Draw(id) = cmd
                && let masonry::imaging::record::Draw::GlyphRun(run) = num_scene.draw_op(*id)
            {
                painter
                    .glyphs(&run.font, run.brush.as_ref())
                    .transform(world_xf * run.transform)
                    .glyph_transform(run.glyph_transform)
                    .font_size(run.font_size)
                    .normalized_coords(&run.normalized_coords)
                    .draw(&run.style, &run.glyphs);
            }
        }
    }

    // Night body tint (clipped to car outline)
    if light == LightMode::Night {
        painter
            .fill(&p.outline, Color::from_rgba8(8, 17, 33, 100))
            .transform(world_xf)
            .draw();
    }

    // Tail / brake lamps
    if braking_visual || light != LightMode::Day {
        let color = if braking_visual {
            Color::from_rgb8(0xff, 0x54, 0x42)
        } else {
            Color::from_rgb8(0xb3, 0x35, 0x25)
        };
        for y in [-7.3, 7.3] {
            painter
                .fill(Rect::new(-21.0, y - 1.1, -19.5, y + 1.1), color)
                .transform(world_xf)
                .draw();
        }
    }

    // Piet roof proximity warning lamp
    if roof_signal != 0 {
        let y0 = if roof_signal > 0 { -8.9 } else { 8.1 };
        painter
            .fill(Rect::new(2.6, y0, 4.9, y0 + 0.8), Color::from_rgb8(0xee, 0xb8, 0x63))
            .transform(world_xf)
            .draw();
    }
}

fn sprite_frame_transform(spec: &CarModelSpec, canvas_w: f64, canvas_h: f64) -> Affine {
    let Some([left, top, right, bottom]) = spec.sprite_frame_rect() else {
        return Affine::IDENTITY;
    };
    let frame_length_m = spec.canvas_m * (right - left);
    let scale = spec.length_m / frame_length_m;
    Affine::scale(scale)
        * Affine::translate((
            (0.5 - (left + right) * 0.5) * canvas_w,
            (0.5 - (top + bottom) * 0.5) * canvas_h,
        ))
}

#[cfg(test)]
mod sprite_frame_tests {
    use super::sprite_frame_transform;
    use frankenrace_sim::{WORLD_UNITS_PER_METER, car_catalog};
    use masonry::kurbo::{Affine, Point};

    #[test]
    fn qualifies_stock_coupe_length_and_keeps_aspect_and_center() {
        let spec = car_catalog().by_id("ford-racing-2/49_coupe").unwrap();
        let (w, h) = spec.draw_dimensions();
        let correction = sprite_frame_transform(spec, w, h);
        let [a, b, c, d, _, _] = correction.as_coeffs();
        assert_eq!(a, d);
        assert_eq!((b, c), (0.0, 0.0));
        let [left, _, right, _] = spec.sprite_frame_rect().unwrap();
        let right = correction * Point::new((right - 0.5) * w, 0.0);
        let left = correction * Point::new((left - 0.5) * w, 0.0);
        let length = right.distance(left) / WORLD_UNITS_PER_METER;
        assert!((length - spec.running_gear().length_m).abs() < 1e-9);
        assert!((left.x + right.x).abs() < 1e-9);
    }

    #[test]
    fn alternate_variant_and_nonqualifying_sprites_keep_existing_transforms() {
        for id in [
            "ford-racing-2/49_coupe_movie",
            "ford-racing-2/gt90",
            "gran-turismo/gt_simulation_cc67n",
            "gran-turismo/gt_simulation_hcvrn",
            "midnight-club-3-remix/mc3_vp_d_duc_smart_05",
        ] {
            let spec = car_catalog().by_id(id).unwrap();
            let (w, h) = spec.draw_dimensions();
            assert_eq!(sprite_frame_transform(spec, w, h), Affine::IDENTITY);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_car_model<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<masonry::core::BrushIndex>,
    cam_xf: Affine,
    car_x: f64,
    car_y: f64,
    car_angle: f64,
    susp_xf: Affine,
    heave: f64,
    spec: &CarModelSpec,
    sprites: &mut CarSpriteCache,
    name: &str,
    speed: f64,
    pit_phase: i32,
    braking_visual: bool,
    wetness: f64,
    light: LightMode,
    beam: &ImageData,
    roof_signal: i32,
) {
    let base_xf = cam_xf * Affine::translate((car_x, car_y)) * Affine::rotate(car_angle);
    let body_shift = Affine::translate((
        spec.running_gear().body_center_offset_m() * frankenrace_sim::WORLD_UNITS_PER_METER,
        0.0,
    ));
    let car_xf = base_xf * susp_xf * body_shift;

    let Some(sprite_set) = sprites.get_car(spec) else {
        draw_car_vector(
            painter,
            font_cx,
            layout_cx,
            car_xf,
            name,
            speed,
            pit_phase,
            braking_visual,
            wetness,
            light,
            beam,
            roof_signal,
        );
        return;
    };

    let (draw_w, draw_h) = spec.draw_dimensions();
    let frame_xf = sprite_frame_transform(spec, draw_w, draw_h);
    let car_xf = car_xf * frame_xf;
    let tail_x = spec.tail_local_x();
    let half_w = spec.half_width_local();

    // 1. Headlamp beams at dusk/night anchored to exact 3D headlamp coordinates
    if light != LightMode::Day {
        let base_alpha = if light == LightMode::Night { 0.65f32 } else { 0.26f32 };
        let alpha = base_alpha * if pit_phase == 3 { 0.55 } else { 1.0 };
        let scale_x = 137.0 / beam.width as f64;
        let scale_y = (if spec.is_bike() { 54.0 } else { 68.0 }) / beam.height as f64;
        for lamp in &spec.headlamps {
            let (lx, ly) = spec.local_point(*lamp);
            let side_sign = if ly < -0.5 {
                -1.0
            } else if ly > 0.5 {
                1.0
            } else {
                0.0
            };
            let beam_xf = car_xf
                * Affine::translate((lx, ly))
                * Affine::rotate(side_sign * 0.045)
                * Affine::translate((0.0, -(scale_y * beam.height as f64) * 0.5))
                * Affine::scale_non_uniform(scale_x, scale_y);
            painter
                .fill(
                    Rect::new(0.0, 0.0, beam.width as f64, beam.height as f64),
                    ImageBrushRef::from(beam),
                )
                .transform(beam_xf)
                .composite(Composite::new(BlendMode::default(), alpha))
                .draw();
        }
    }

    // 2. Wet track spray cone anchored behind actual rear bumper
    if wetness > 0.14 && speed > 90.0 {
        let size = (speed * 0.16).min(78.0) * wetness;
        let mut spray = Gradient {
            kind: RadialGradientPosition {
                start_center: Point::new(tail_x - 2.0, 0.0),
                start_radius: 1.0,
                end_center: Point::new(tail_x - 4.0 - size * 0.25, 0.0),
                end_radius: (size * 0.72 + 6.0) as f32,
            }
            .into(),
            extend: Extend::Pad,
            ..Default::default()
        };
        let a0 = (0.14 * wetness).clamp(0.0, 1.0) as f32;
        spray.stops = ColorStops(
            [
                ColorStop::from((0.0, Color::from_rgba8(210, 219, 222, (a0 * 255.0) as u8))),
                ColorStop::from((0.55, Color::from_rgba8(198, 210, 215, (a0 * 95.0) as u8))),
                ColorStop::from((1.0, Color::from_rgba8(197, 208, 212, 0))),
            ]
            .into_iter()
            .collect(),
        );
        let spray_hw = (half_w * 0.80).max(4.5);
        let mut cone = BezPath::new();
        cone.move_to((tail_x + 1.0, -spray_hw));
        cone.line_to((tail_x - 14.0 - size * 1.15, -spray_hw - size * 0.34));
        cone.line_to((tail_x - 14.0 - size * 1.15, spray_hw + size * 0.34));
        cone.line_to((tail_x + 1.0, spray_hw));
        cone.close_path();
        painter.fill(&cone, &spray).transform(car_xf).draw();
    }

    // 3. Silhouette-accurate world-space cast shadow + grounded contact AO
    let shadow_rect = Rect::new(
        0.0,
        0.0,
        sprite_set.shadow.width as f64,
        sprite_set.shadow.height as f64,
    );
    let sh_sx = draw_w / sprite_set.shadow.width as f64;
    let sh_sy = draw_h / sprite_set.shadow.height as f64;
    let lift = heave.abs() * 0.45;

    // World-space directional sun cast shadow aligned with Dijon-Prenois aerial shadows (N-NW)
    if light != LightMode::Night {
        let (sun_dx, sun_dy, cast_alpha) = match light {
            LightMode::Day => (-2.2 - lift * 0.65, -3.8 - lift * 0.95, 0.50f32),
            LightMode::Dusk => (-3.4 - lift * 0.85, -5.4 - lift * 1.15, 0.38f32),
            LightMode::Night => (0.0, 0.0, 0.0),
        };
        let cast_xf = cam_xf
            * Affine::translate((car_x + sun_dx, car_y + sun_dy))
            * Affine::rotate(car_angle)
            * body_shift
            * frame_xf
            * Affine::scale_non_uniform(sh_sx * 1.03, sh_sy * 1.03)
            * Affine::translate((
                -(sprite_set.shadow.width as f64) * 0.5,
                -(sprite_set.shadow.height as f64) * 0.5,
            ));
        painter
            .fill(shadow_rect, ImageBrushRef::from(&sprite_set.shadow))
            .transform(cast_xf)
            .composite(Composite::new(BlendMode::default(), cast_alpha))
            .draw();
    }

    // Tight under-car contact AO grounds chassis and tires onto the asphalt in all light modes
    let ao_alpha = match light {
        LightMode::Day => 0.72f32,
        LightMode::Dusk => 0.64f32,
        LightMode::Night => 0.80f32,
    };
    let ao_xf = base_xf * body_shift
        * frame_xf
        * Affine::scale_non_uniform(sh_sx * 1.04, sh_sy * 1.04)
        * Affine::translate((
            -(sprite_set.shadow.width as f64) * 0.5,
            -(sprite_set.shadow.height as f64) * 0.5,
        ));
    painter
        .fill(shadow_rect, ImageBrushRef::from(&sprite_set.shadow))
        .transform(ao_xf)
        .composite(Composite::new(BlendMode::default(), ao_alpha))
        .draw();

    // 4. High-resolution Cycles PBR top-down car sprite (cached Day/Dusk/Night atmospheric grade)
    let img = sprite_set.image_for_light(light);
    let img_xf = car_xf
        * Affine::scale_non_uniform(draw_w / img.width as f64, draw_h / img.height as f64)
        * Affine::translate((-(img.width as f64) * 0.5, -(img.height as f64) * 0.5));
    painter.draw_image(img, img_xf);

    // 5. Night pit-garage warm floodlight reflection boost when in the lit pit complex
    if light == LightMode::Night && (-860.0..=-90.0).contains(&car_x) && (660.0..=920.0).contains(&car_y) {
        let dy = ((car_y - 806.0) / 110.0).abs();
        let boost = (1.0 - dy).clamp(0.0, 1.0) as f32;
        if boost > 0.05 {
            let mut glow = Gradient {
                kind: RadialGradientPosition {
                    start_center: Point::new(0.0, 0.0),
                    start_radius: 1.0,
                    end_center: Point::new(0.0, 0.0),
                    end_radius: (draw_w * 0.46) as f32,
                }
                .into(),
                extend: Extend::Pad,
                ..Default::default()
            };
            glow.stops = ColorStops(
                [
                    ColorStop::from((
                        0.0,
                        Color::from_rgba8(255, 214, 148, (boost * 68.0).round() as u8),
                    )),
                    ColorStop::from((1.0, Color::from_rgba8(255, 198, 120, 0))),
                ]
                .into_iter()
                .collect(),
            );
            painter
                .fill(
                    Ellipse::new((0.0, 0.0), (draw_w * 0.42, half_w * 0.92), 0.0),
                    &glow,
                )
                .transform(car_xf)
                .draw();
        }
    }

    // 6. Real-time headlamp optical bloom at dusk/night
    if light != LightMode::Day {
        let (core_a, halo_a) = if light == LightMode::Night {
            (225u8, 125u8)
        } else {
            (135u8, 65u8)
        };
        let bloom_r = if spec.is_bike() { 5.2 } else { 4.6 };
        for lamp in &spec.headlamps {
            let (lx, ly) = spec.local_point(*lamp);
            let mut glow = Gradient {
                kind: RadialGradientPosition {
                    start_center: Point::new(lx, ly),
                    start_radius: 0.4,
                    end_center: Point::new(lx, ly),
                    end_radius: bloom_r as f32,
                }
                .into(),
                extend: Extend::Pad,
                ..Default::default()
            };
            glow.stops = ColorStops(
                [
                    ColorStop::from((0.0, Color::from_rgba8(255, 253, 240, core_a))),
                    ColorStop::from((0.35, Color::from_rgba8(255, 244, 206, halo_a))),
                    ColorStop::from((1.0, Color::from_rgba8(255, 238, 185, 0))),
                ]
                .into_iter()
                .collect(),
            );
            painter
                .fill(Circle::new((lx, ly), bloom_r), &glow)
                .transform(car_xf)
                .draw();
        }
    }

    // 7. Real-time tail & brake lamp optical bloom anchored to exact 3D taillamp coordinates
    if braking_visual || light != LightMode::Day {
        let (core_a, mid_a, bloom_r) = if braking_visual {
            (242u8, 138u8, if spec.is_bike() { 5.4 } else { 5.2 })
        } else {
            (185u8, 72u8, if spec.is_bike() { 3.8 } else { 3.6 })
        };
        for lamp in &spec.taillamps {
            let (tx, ty) = spec.local_point(*lamp);
            let mut glow = Gradient {
                kind: RadialGradientPosition {
                    start_center: Point::new(tx, ty),
                    start_radius: 0.4,
                    end_center: Point::new(tx, ty),
                    end_radius: bloom_r as f32,
                }
                .into(),
                extend: Extend::Pad,
                ..Default::default()
            };
            glow.stops = ColorStops(
                [
                    ColorStop::from((0.0, Color::from_rgba8(255, 88, 66, core_a))),
                    ColorStop::from((0.38, Color::from_rgba8(255, 36, 24, mid_a))),
                    ColorStop::from((1.0, Color::from_rgba8(220, 20, 14, 0))),
                ]
                .into_iter()
                .collect(),
            );
            painter
                .fill(Circle::new((tx, ty), bloom_r), &glow)
                .transform(car_xf)
                .draw();
        }
    }

    // 8. Piet roof proximity warning signal
    if roof_signal != 0 {
        let y0 = if roof_signal > 0 {
            -(half_w + 1.0)
        } else {
            half_w + 0.2
        };
        painter
            .fill(Rect::new(2.0, y0, 4.8, y0 + 0.85), Color::from_rgb8(0xee, 0xb8, 0x63))
            .transform(car_xf)
            .draw();
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_oval<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    xf: Affine,
    x: f64,
    y: f64,
    rx: f64,
    ry: f64,
    angle: f64,
    color: Color,
) {
    let ell = Ellipse::new(Point::new(x, y), Vec2::new(rx, ry), angle);
    painter.fill(ell, color).transform(xf).draw();
}

fn draw_tyre<S: PaintSink + ?Sized>(painter: &mut Painter<'_, S>, xf: Affine, x: f64, y: f64) {
    draw_oval(painter, xf, x + 0.4, y + 0.5, 3.4, 3.4, 0.0, Color::from_rgba8(21, 25, 25, 77));
    draw_oval(painter, xf, x, y, 3.2, 3.2, 0.0, Color::from_rgb8(0x29, 0x2e, 0x30));
    draw_oval(painter, xf, x - 0.2, y - 0.2, 1.93, 1.93, 0.0, Color::from_rgb8(0x55, 0x5c, 0x5b));
    draw_oval(painter, xf, x, y, 0.86, 0.86, 0.0, Color::from_rgb8(0x25, 0x2c, 0x2d));
}

#[allow(clippy::too_many_arguments)]
pub fn draw_pit_crew<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    cam_xf: Affine,
    car: &CarState,
    time: f64,
    stall_station: f64,
    px: f64,
    py: f64,
    ang: f64,
) {
    if car.stall_index < 0 {
        return;
    }
    let s = stall_station;

    let age = (time - car.phase_since).max(0.0);
    let near = (1.0 - (car.s - s).abs() / 2.3).max(0.0);
    let engaged = if car.pit_phase == 3 {
        1.0
    } else if car.pit_phase == 2 || car.pit_phase == 4 {
        near
    } else {
        0.0
    };

    let xf = cam_xf * Affine::translate((px, py)) * Affine::rotate(ang);

    // Tool cart + spare tyre + air hose
    painter
        .fill(Rect::new(-18.0, 23.0, -10.2, 27.1), Color::from_rgb8(0x73, 0x7a, 0x78))
        .transform(xf)
        .draw();
    painter
        .fill(Rect::new(-18.0, 24.5, -10.2, 26.7), Color::from_rgb8(0x41, 0x4b, 0x4d))
        .transform(xf)
        .draw();
    painter
        .fill(Rect::new(-17.7, 23.0, -10.5, 23.55), Color::from_rgb8(0xb0, 0xb4, 0xaa))
        .transform(xf)
        .draw();
    draw_tyre(painter, xf, -23.0, 24.0);

    let mut hose = BezPath::new();
    hose.move_to((-15.0, 26.0));
    hose.curve_to((-8.0, 19.0), (-19.0, 19.0), (-10.0, 17.0));
    painter
        .stroke(&hose, &Stroke::new(0.5), Color::from_rgb8(0x53, 0x59, 0x57))
        .transform(xf)
        .draw();

    if engaged > 0.005 {
        let pulse = if car.pit_phase == 3 {
            (age * 8.0).sin()
        } else {
            0.0
        };
        let suit = suit_color(car.name);
        for side in [-1.0, 1.0] {
            for axle in [-13.0, 13.0] {
                let x = axle + (if side < 0.0 { -3.8 } else { 2.5 }) * (1.0 - engaged);
                let y = side * (15.0 + (1.0 - engaged) * 6.0);
                draw_oval(
                    painter,
                    xf,
                    x - 0.7,
                    y - 1.15,
                    3.1,
                    2.4,
                    0.3,
                    Color::from_rgba8(28, 31, 30, 84),
                );
                draw_oval(
                    painter,
                    xf,
                    x - 0.9,
                    y + side * 0.85,
                    2.25,
                    1.8,
                    side * 0.3,
                    Color::from_rgb8(0x32, 0x3b, 0x3d),
                );
                draw_oval(painter, xf, x + 0.25, y, 2.5, 1.9, side * 0.4, suit);
                draw_oval(
                    painter,
                    xf,
                    x + 0.25 + pulse * 0.25,
                    y - side * 1.2,
                    1.28,
                    1.19,
                    0.0,
                    Color::from_rgb8(0xb8, 0xbe, 0xb6),
                );
                draw_oval(
                    painter,
                    xf,
                    x + 0.4,
                    y - side * 1.62,
                    1.03,
                    0.61,
                    0.0,
                    Color::from_rgb8(0x48, 0x55, 0x56),
                );
                draw_oval(
                    painter,
                    xf,
                    x + 0.3 + pulse * 0.3,
                    y - side * 3.0,
                    0.65,
                    1.45,
                    side * 0.4,
                    Color::from_rgb8(0x34, 0x3b, 0x3c),
                );
            }
        }
        if car.pit_phase == 3 {
            draw_tyre(painter, xf, -12.0, 20.5);
            draw_tyre(painter, xf, 12.0, -20.3);
        }
    }
}

pub fn draw_gantry<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    cam_xf: Affine,
    x: f64,
    y: f64,
    angle: f64,
    red: u8,
    green: bool,
) {
    let xf = cam_xf * Affine::translate((x, y)) * Affine::rotate(angle);
    painter
        .fill(Rect::new(5.0, -91.0, 10.0, 98.0), Color::from_rgba8(28, 32, 32, 64))
        .transform(xf)
        .draw();

    let steel = Color::from_rgb8(0x70, 0x77, 0x76);
    let truss_stroke = Stroke::new(1.4);
    painter
        .stroke(Rect::new(-2.4, -92.0, 2.4, 92.0), &truss_stroke, steel)
        .transform(xf)
        .draw();
    let mut lattice = BezPath::new();
    let mut i = -91.0;
    while i < 91.0 {
        lattice.move_to((-2.4, i));
        lattice.line_to((2.4, i + 6.0));
        i += 6.0;
    }
    painter.stroke(&lattice, &truss_stroke, steel).transform(xf).draw();

    painter
        .fill(Rect::new(-5.0, -12.0, 5.0, 12.0), Color::from_rgb8(0x27, 0x2d, 0x2d))
        .transform(xf)
        .draw();
    for i in 0..3u8 {
        let color = if green {
            Color::from_rgb8(0x7a, 0xb8, 0x88)
        } else if i < red {
            Color::from_rgb8(0xff, 0x3f, 0x32)
        } else {
            Color::from_rgb8(0x4c, 0x4c, 0x45)
        };
        painter
            .fill(Circle::new((0.3, -7.0 + f64::from(i) * 7.0), 1.65), color)
            .transform(xf)
            .draw();
    }
    let _ = (TAU, Line::new((0.0, 0.0), (0.0, 0.0)));
}
