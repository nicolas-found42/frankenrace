use frankenrace_sim::{SECTOR_COUNT, WeekendSim};
use masonry::core::BrushIndex;
use masonry::imaging::{PaintSink, Painter};
use masonry::kurbo::{Affine, Rect, RoundedRect, Stroke};
use masonry::parley::{FontContext, FontWeight, LayoutContext};
use masonry::peniko::Color;

use crate::assets::RenderResources;
use crate::sprites::draw_car_model;
use crate::text::{FontKind, TextAlign, draw_text};
use crate::world::draw_ground_and_wet;

pub fn render_replay_film<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    sim: &mut WeekendSim,
    resources: &mut RenderResources,
    vw: f64,
    vh: f64,
) {
    painter.fill_rect(
        Rect::new(0.0, 0.0, vw, vh),
        Color::from_rgb8(0x17, 0x2e, 0x27),
    );

    let Some(frame) = sim.replay_sample else {
        draw_text(
            painter,
            font_cx,
            layout_cx,
            "No replay frames recorded yet.",
            vw * 0.5,
            vh * 0.5,
            16.0,
            FontWeight::BOLD,
            Color::WHITE,
            TextAlign::Center,
            FontKind::Sans,
        );
        return;
    };

    let span_x = (sim.track.max_x - sim.track.min_x).max(1.0);
    let span_y = (sim.track.max_y - sim.track.min_y).max(1.0);
    let scale = ((vw - 75.0) / span_x).min((vh - 110.0) / span_y);
    let ox = -((sim.track.min_x + sim.track.max_x) * 0.5) * scale + vw * 0.5;
    let oy = -((sim.track.min_y + sim.track.max_y) * 0.5) * scale + (vh - 44.0) * 0.5;
    let fit_xf = Affine::translate((ox, oy)) * Affine::scale(scale);

    let water_lvl = (frame[1] / 100.0).clamp(0.0, 1.0);
    draw_ground_and_wet(
        painter,
        fit_xf,
        vw,
        vh,
        resources,
        sim,
        Some([water_lvl; SECTOR_COUNT]),
    );

    let beam = resources.headlamp_beam.clone();
    let light = sim.light;
    let car_specs: Vec<_> = sim
        .cars
        .iter()
        .take(4)
        .map(|c| sim.replay_model_for(c.name))
        .collect();
    for (i, c) in sim.cars.iter().take(4).enumerate() {
        let k = 3 + i * 4;
        let state_bits = frame[k + 3] as i32;
        let pit_phase = if (state_bits & 2) != 0 { 3 } else { 0 };
        draw_car_model(
            painter,
            font_cx,
            layout_cx,
            fit_xf,
            frame[k],
            frame[k + 1],
            frame[k + 2],
            Affine::IDENTITY,
            0.0,
            car_specs[i],
            &mut resources.car_sprites,
            c.name,
            240.0,
            pit_phase,
            false,
            0.0,
            light,
            &beam,
            0,
        );
    }

    // Top replay badge
    let pill = RoundedRect::new(16.0, 14.0, 212.0, 44.0, 8.0);
    painter.fill(pill, Color::from_rgba8(13, 17, 26, 224)).draw();
    painter
        .stroke(pill, &Stroke::new(1.2), Color::from_rgba8(255, 255, 255, 45))
        .draw();
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!(
            "REPLAY  {:.1}s / {:.1}s",
            sim.replay_playhead_ms / 1000.0,
            f64::from(sim.replay_duration_ms) / 1000.0
        ),
        28.0,
        34.0,
        13.0,
        FontWeight::BOLD,
        Color::from_rgb8(0xff, 0xd1, 0x66),
        TextAlign::Left,
        FontKind::Mono,
    );

    // Bottom caption + order ribbon
    let bar = Rect::new(0.0, vh - 58.0, vw, vh);
    painter.fill_rect(bar, Color::from_rgba8(13, 17, 26, 232));
    let latest = sim
        .replay_events
        .iter()
        .rev()
        .find(|(ms, _)| f64::from(*ms) <= sim.replay_playhead_ms)
        .map_or("Lights out", |(_, t)| t.as_str());
    let caption = format!("{latest} · Track water {}%", frame[1].round() as i32);
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &caption,
        18.0,
        vh - 34.0,
        13.0,
        FontWeight::SEMI_BOLD,
        Color::from_rgb8(0xf8, 0xfa, 0xfc),
        TextAlign::Left,
        FontKind::Sans,
    );

    let mut order: Vec<(&str, i32)> = sim
        .cars
        .iter()
        .take(4)
        .enumerate()
        .map(|(i, c)| (c.name, frame[6 + i * 4] as i32))
        .collect();
    order.sort_by_key(|(_, st)| st >> 4);
    let order_str = order
        .iter()
        .map(|(name, st)| format!("{name}{}", if st & 1 != 0 { " W" } else { " S" }))
        .collect::<Vec<_>>()
        .join("  /  ");
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &order_str,
        18.0,
        vh - 14.0,
        12.0,
        FontWeight::BOLD,
        Color::from_rgb8(0x94, 0xa3, 0xb8),
        TextAlign::Left,
        FontKind::Mono,
    );
}
