use std::f64::consts::PI;

use frankenrace_sim::{
    COUNTDOWN_SECONDS, KMH_PER_UNIT, RacePhase, SECTOR_COUNT, WeekendSim, format_time,
};
use masonry::core::BrushIndex;
use masonry::imaging::{Composite, PaintSink, Painter};
use masonry::kurbo::{Arc, BezPath, Cap, Circle, Line, Point, Rect, RoundedRect, Stroke, Vec2};
use masonry::parley::{FontContext, FontWeight, LayoutContext};
use masonry::peniko::{BlendMode, Color};

use crate::text::{FontKind, TextAlign, draw_text};

fn tire_temp_color(temp_c: f64) -> Color {
    if temp_c < 55.0 {
        Color::from_rgb8(0x38, 0xbd, 0xf8)
    } else if temp_c < 75.0 {
        Color::from_rgb8(0x22, 0xd3, 0xee)
    } else if temp_c <= 105.0 {
        Color::from_rgb8(0x38, 0xef, 0x7d)
    } else if temp_c <= 122.0 {
        Color::from_rgb8(0xff, 0xb7, 0x03)
    } else {
        Color::from_rgb8(0xff, 0x2a, 0x54)
    }
}

fn draw_assist_pill<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    bounds: Rect,
    label: &str,
    armed: bool,
    active: bool,
) {
    let rr = RoundedRect::from_rect(bounds, 4.0);
    let (bg, border, text_c) = if active {
        (
            Color::from_rgba8(255, 183, 3, 225),
            Color::from_rgb8(0xff, 0xe0, 0x82),
            Color::from_rgb8(0x0b, 0x0f, 0x16),
        )
    } else if armed {
        (
            Color::from_rgba8(0, 212, 255, 38),
            Color::from_rgba8(0, 212, 255, 130),
            Color::from_rgb8(0xe2, 0xe8, 0xf0),
        )
    } else {
        (
            Color::from_rgba8(255, 255, 255, 14),
            Color::from_rgba8(255, 255, 255, 34),
            Color::from_rgb8(0x64, 0x74, 0x8b),
        )
    };
    painter.fill(rr, bg).draw();
    painter.stroke(rr, &Stroke::new(1.0), border).draw();
    draw_text(
        painter,
        font_cx,
        layout_cx,
        label,
        bounds.center().x,
        bounds.y0 + 11.5,
        9.0,
        FontWeight::EXTRA_BOLD,
        text_c,
        TextAlign::Center,
        FontKind::Mono,
    );
}

fn draw_panel<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    radius: f64,
    border_alpha: u8,
) {
    let rr = RoundedRect::new(x, y, x + w, y + h, radius);
    painter.fill(rr, Color::from_rgba8(10, 14, 21, 224)).draw();
    painter
        .stroke(rr, &Stroke::new(1.2), Color::from_rgba8(255, 255, 255, border_alpha))
        .draw();
}

fn draw_panel_accent_rule<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    x: f64,
    y: f64,
    w: f64,
    color: Color,
) {
    let rule = RoundedRect::new(x + 12.0, y, x + w - 12.0, y + 2.0, 1.0);
    painter.fill(rule, color).draw();
}

pub fn draw_hud<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    sim: &mut WeekendSim,
    vw: f64,
    vh: f64,
) {
    let Some(player_idx) = sim.cars.iter().position(|c| c.is_player) else {
        return;
    };
    let rank = sim.cars[player_idx].rank;
    let ordinal = sim.rt.ordinal(rank);
    let car_count = sim.cars.len();
    let lap = sim.cars[player_idx].lap.clamp(1, sim.total_laps);
    let finished = sim.cars[player_idx].finished;
    let next_cp = sim.cars[player_idx].next_cp;
    let last_lap = sim.cars[player_idx].last_lap_time;
    let lap_start = sim.cars[player_idx].lap_start_time;
    let best_lap = sim.cars[player_idx].best_lap;
    let speed = sim.cars[player_idx].speed;
    let drift_level = sim.cars[player_idx].drift_level;
    let on_grass = sim.cars[player_idx].on_grass;

    // 1. Position card (top-left) — in Lab mode, show PHYSICS LAB · FREE ROAM card
    let tl_w = 246.0;
    let label_c = Color::from_rgb8(0x94, 0xa3, 0xb8);
    let lab_mode = sim.is_lab_mode();
    draw_panel(painter, 18.0, 18.0, tl_w, 86.0, 10.0, 34);
    draw_panel_accent_rule(
        painter,
        18.0,
        18.0,
        tl_w,
        if lab_mode {
            Color::from_rgba8(0, 212, 255, 190)
        } else {
            Color::from_rgba8(245, 196, 81, 190)
        },
    );
    if lab_mode {
        draw_text(
            painter,
            font_cx,
            layout_cx,
            "PHYSICS LAB · FREE ROAM",
            30.0,
            37.0,
            10.0,
            FontWeight::EXTRA_BOLD,
            Color::from_rgb8(0x00, 0xd4, 0xff),
            TextAlign::Left,
            FontKind::Mono,
        );
        if sim.lab_recorder.is_some() {
            let rec_rr = RoundedRect::new(tl_w - 36.0, 24.0, tl_w + 8.0, 41.0, 4.0);
            painter
                .fill(rec_rr, Color::from_rgba8(220, 38, 38, 225))
                .draw();
            draw_text(
                painter,
                font_cx,
                layout_cx,
                "● REC",
                tl_w - 14.0,
                36.0,
                8.5,
                FontWeight::BLACK,
                Color::WHITE,
                TextAlign::Center,
                FontKind::Mono,
            );
        }
        let item_name = sim
            .lab
            .active_scenario_id
            .as_deref()
            .or(sim.lab.active_spot_id.as_deref())
            .unwrap_or("free roam (open test)");
        let item_trim: String = if item_name.chars().count() > 24 {
            let mut s: String = item_name.chars().take(23).collect();
            s.push('…');
            s
        } else {
            item_name.to_string()
        };
        draw_text(
            painter,
            font_cx,
            layout_cx,
            &item_trim,
            30.0,
            63.0,
            13.0,
            FontWeight::BOLD,
            Color::from_rgb8(0xf8, 0xfa, 0xfc),
            TextAlign::Left,
            FontKind::Mono,
        );
        let scale_label = if sim.lab.paused {
            "PAUSED".to_string()
        } else {
            format!("{}x · T#{}", sim.lab.time_scale(), sim.lab.sim_tick)
        };
        draw_text(
            painter,
            font_cx,
            layout_cx,
            &format!("{}  {}", format_time(sim.race_time), scale_label),
            30.0,
            88.0,
            11.0,
            FontWeight::BOLD,
            if sim.lab.paused {
                Color::from_rgb8(0xff, 0xb7, 0x03)
            } else {
                Color::from_rgb8(0x38, 0xef, 0x7d)
            },
            TextAlign::Left,
            FontKind::Mono,
        );
    } else {
        let rank_color = match rank {
            1 => Color::from_rgb8(0xff, 0xd1, 0x66),
            2 => Color::from_rgb8(0xe2, 0xe8, 0xf0),
            3 => Color::from_rgb8(0xf4, 0xa2, 0x61),
            _ => Color::from_rgb8(0x94, 0xa3, 0xb8),
        };
        draw_text(
            painter,
            font_cx,
            layout_cx,
            "POSITION",
            32.0,
            38.0,
            11.0,
            FontWeight::BOLD,
            label_c,
            TextAlign::Left,
            FontKind::Sans,
        );
        draw_text(
            painter,
            font_cx,
            layout_cx,
            "LAP",
            152.0,
            38.0,
            11.0,
            FontWeight::BOLD,
            label_c,
            TextAlign::Left,
            FontKind::Sans,
        );
        draw_text(
            painter,
            font_cx,
            layout_cx,
            &ordinal,
            32.0,
            71.0,
            28.0,
            FontWeight::EXTRA_BOLD,
            rank_color,
            TextAlign::Left,
            FontKind::Sans,
        );
        draw_text(
            painter,
            font_cx,
            layout_cx,
            &format!("/ {car_count}"),
            88.0,
            71.0,
            15.0,
            FontWeight::BOLD,
            Color::from_rgb8(0x64, 0x74, 0x8b),
            TextAlign::Left,
            FontKind::Sans,
        );
        draw_text(
            painter,
            font_cx,
            layout_cx,
            &format!("{lap}/{}", sim.total_laps),
            152.0,
            71.0,
            26.0,
            FontWeight::EXTRA_BOLD,
            Color::from_rgb8(0xf8, 0xfa, 0xfc),
            TextAlign::Left,
            FontKind::Sans,
        );
        let cleared = if finished {
            SECTOR_COUNT as i32
        } else if sim.phase == RacePhase::Countdown {
            -1
        } else {
            (if next_cp == 0 {
                SECTOR_COUNT as i32
            } else {
                next_cp
            }) - 1
        };
        let active_sector = if sim.phase == RacePhase::Racing && !finished {
            cleared.clamp(0, SECTOR_COUNT as i32 - 1)
        } else {
            -1
        };
        if sim.phase != RacePhase::Countdown {
            for s in 0..SECTOR_COUNT as i32 {
                let sx = 32.0 + f64::from(s) * 31.5;
                let bar = RoundedRect::new(sx, 86.0, sx + 26.0, 92.0, 3.0);
                if s < cleared {
                    painter.fill(bar, Color::from_rgb8(0x00, 0xd4, 0xff)).draw();
                } else if s == active_sector {
                    painter
                        .fill(bar, Color::from_rgba8(0, 212, 255, 95))
                        .draw();
                    painter
                        .stroke(bar, &Stroke::new(1.1), Color::from_rgb8(0x7d, 0xd3, 0xfc))
                        .draw();
                } else {
                    painter
                        .fill(bar, Color::from_rgba8(255, 255, 255, 30))
                        .draw();
                }
            }
        }
    }

    // 1b. Active City & Street Circuit badge (widened cleanly so full route name fits)
    let route = sim.active_route();
    let city_tag = sim
        .active_city()
        .map_or("CLASSIC", |c| c.name.as_str());
    let clean_name = route
        .name
        .split(" (")
        .next()
        .unwrap_or(&route.name);
    let raw_badge = format!(
        "{} · {}",
        city_tag.to_uppercase(),
        clean_name.to_uppercase()
    );
    let badge_w = 264.0_f64.max(tl_w);
    let max_chars = 34usize;
    let badge_text = if raw_badge.chars().count() > max_chars {
        let mut s: String = raw_badge.chars().take(max_chars - 1).collect();
        s.push('…');
        s
    } else {
        raw_badge
    };
    draw_panel(painter, 18.0, 112.0, badge_w, 26.0, 7.0, 32);
    painter
        .fill(Circle::new((30.0, 125.0), 3.5), Color::from_rgb8(0x00, 0xd4, 0xff))
        .draw();
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &badge_text,
        40.0,
        129.0,
        9.5,
        FontWeight::BOLD,
        Color::from_rgb8(0xe2, 0xe8, 0xf0),
        TextAlign::Left,
        FontKind::Mono,
    );

    // 2. Timer card (top-right)
    let tr_w = 228.0;
    let tr_x = vw - tr_w - 18.0;
    draw_panel(painter, tr_x, 18.0, tr_w, 92.0, 10.0, 34);
    draw_panel_accent_rule(
        painter,
        tr_x,
        18.0,
        tr_w,
        Color::from_rgba8(0, 212, 255, 165),
    );
    let cur_lap_sec = if sim.phase == RacePhase::Countdown {
        0.0
    } else if finished {
        last_lap
    } else {
        sim.race_time - lap_start
    };
    draw_text(
        painter,
        font_cx,
        layout_cx,
        if lab_mode { "LAB CLOCK" } else { "CURRENT LAP" },
        tr_x + 16.0,
        40.0,
        11.0,
        FontWeight::BOLD,
        label_c,
        TextAlign::Left,
        FontKind::Sans,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        if lab_mode { "FIXED STEP" } else { "BEST LAP" },
        tr_x + 16.0,
        66.0,
        11.0,
        FontWeight::BOLD,
        label_c,
        TextAlign::Left,
        FontKind::Sans,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "AUDIO [M]",
        tr_x + 16.0,
        92.0,
        11.0,
        FontWeight::BOLD,
        label_c,
        TextAlign::Left,
        FontKind::Sans,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format_time(if lab_mode { sim.race_time } else { cur_lap_sec }),
        tr_x + tr_w - 16.0,
        41.0,
        16.0,
        FontWeight::EXTRA_BOLD,
        Color::from_rgb8(0xf8, 0xfa, 0xfc),
        TextAlign::Right,
        FontKind::Mono,
    );
    let best_col = if lab_mode {
        Color::from_rgb8(0x00, 0xd4, 0xff)
    } else if best_lap.is_finite() {
        Color::from_rgb8(0x38, 0xef, 0x7d)
    } else {
        Color::from_rgb8(0x64, 0x74, 0x8b)
    };
    let lab_step_str = if lab_mode {
        format!("120 Hz · {}x", sim.lab.time_scale())
    } else {
        format_time(best_lap)
    };
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &lab_step_str,
        tr_x + tr_w - 16.0,
        67.0,
        if lab_mode { 13.0 } else { 16.0 },
        FontWeight::EXTRA_BOLD,
        best_col,
        TextAlign::Right,
        FontKind::Mono,
    );
    let muted = sim.audio.is_muted();
    draw_text(
        painter,
        font_cx,
        layout_cx,
        if muted { "MUTED" } else { "SYNTH ON" },
        tr_x + tr_w - 16.0,
        92.0,
        11.0,
        FontWeight::BOLD,
        if muted {
            Color::from_rgb8(0xff, 0x2a, 0x54)
        } else {
            Color::from_rgb8(0x00, 0xd4, 0xff)
        },
        TextAlign::Right,
        FontKind::Sans,
    );

    // 3. Logo Minimap (bottom-left)
    let map_w = 184.0;
    let map_h = 136.0;
    let map_x = 18.0;
    let map_y = vh - map_h - 18.0;
    draw_panel(painter, map_x, map_y, map_w, map_h, 12.0, 38);
    let span_x = (sim.track.max_x - sim.track.min_x).max(1.0);
    let span_y = (sim.track.max_y - sim.track.min_y).max(1.0);
    let m_scale = ((map_w - 40.0) / span_x).min((map_h - 40.0) / span_y);
    let m_off_x = map_x + map_w * 0.5 - (sim.track.min_x + sim.track.max_x) * 0.5 * m_scale;
    let m_off_y = map_y + map_h * 0.5 - (sim.track.min_y + sim.track.max_y) * 0.5 * m_scale;

    let mut full_path = BezPath::new();
    if !sim.logo_path.is_empty() {
        let first = sim.logo_path[0].0;
        full_path.move_to((m_off_x + m_scale * first[0], m_off_y - m_scale * first[1]));
        for seg in &sim.logo_path {
            let p = seg.1;
            full_path.line_to((m_off_x + m_scale * p[0], m_off_y - m_scale * p[1]));
        }
        full_path.close_path();
    } else if !sim.track.pts_x.is_empty() {
        full_path.move_to((
            m_off_x + m_scale * sim.track.pts_x[0],
            m_off_y + m_scale * sim.track.pts_y[0],
        ));
        for i in (2..sim.track.pts_x.len()).step_by(2) {
            full_path.line_to((
                m_off_x + m_scale * sim.track.pts_x[i],
                m_off_y + m_scale * sim.track.pts_y[i],
            ));
        }
        full_path.close_path();
    }
    painter
        .stroke(
            &full_path,
            &Stroke::new(6.8),
            Color::from_rgba8(186, 204, 226, 165),
        )
        .draw();
    painter
        .stroke(&full_path, &Stroke::new(3.6), Color::from_rgb8(0x1e, 0x29, 0x3b))
        .draw();
    if !sim.logo_path.is_empty() && sim.phase == RacePhase::Countdown && sim.started {
        let portion = ((COUNTDOWN_SECONDS - sim.countdown_timer) / 3.05).clamp(0.0, 1.0);
        if portion > 0.01 && portion < 1.0 {
            let n = ((sim.logo_path.len() as f64 * portion).floor() as usize).max(1);
            let mut trace_path = BezPath::new();
            let first = sim.logo_path[0].0;
            trace_path.move_to((m_off_x + m_scale * first[0], m_off_y - m_scale * first[1]));
            for seg in sim.logo_path.iter().take(n) {
                let p = seg.1;
                trace_path.line_to((m_off_x + m_scale * p[0], m_off_y - m_scale * p[1]));
            }
            painter
                .stroke(
                    &trace_path,
                    &Stroke::new(2.2),
                    Color::from_rgba8(0, 212, 255, 190),
                )
                .draw();
            let tip = sim.logo_path[n - 1].1;
            let tx = m_off_x + tip[0] * m_scale;
            let ty = m_off_y - tip[1] * m_scale;
            painter
                .fill(
                    Circle::new((tx, ty), 2.5),
                    Color::from_rgb8(0xf7, 0xf4, 0xd4),
                )
                .draw();
        }
    }
    // Start/finish line marker on minimap (perpendicular to track direction)
    let sfx = sim.track.pts_x[0] * m_scale + m_off_x;
    let sfy = sim.track.pts_y[0] * m_scale + m_off_y;
    let sf_tx = sim.track.pts_x[1] - sim.track.pts_x[0];
    let sf_ty = sim.track.pts_y[1] - sim.track.pts_y[0];
    let sf_len = sf_tx.hypot(sf_ty).max(1e-6);
    let sf_nx = -sf_ty / sf_len;
    let sf_ny = sf_tx / sf_len;
    painter
        .stroke(
            Line::new(
                (sfx - sf_nx * 5.5, sfy - sf_ny * 5.5),
                (sfx + sf_nx * 5.5, sfy + sf_ny * 5.5),
            ),
            &Stroke::new(2.5),
            Color::WHITE,
        )
        .draw();

    // Project car markers and deterministically de-cluster tight packs so all 4 dots remain visible.
    let pad_x0 = map_x + 11.0;
    let pad_x1 = map_x + map_w - 11.0;
    let pad_y0 = map_y + 11.0;
    let pad_y1 = map_y + map_h - 11.0;
    let mut marker_pos: Vec<(f64, f64)> = sim
        .cars
        .iter()
        .map(|c| {
            (
                (c.x * m_scale + m_off_x).clamp(pad_x0, pad_x1),
                (c.y * m_scale + m_off_y).clamp(pad_y0, pad_y1),
            )
        })
        .collect();
    let min_sep = 10.5_f64;
    for _ in 0..5 {
        for i in 0..marker_pos.len() {
            for j in (i + 1)..marker_pos.len() {
                let mut dx = marker_pos[j].0 - marker_pos[i].0;
                let mut dy = marker_pos[j].1 - marker_pos[i].1;
                let dist = dx.hypot(dy);
                if dist < min_sep {
                    if dist < 1e-3 {
                        // Deterministic spread aligned to car headings/grid index when coinciding
                        let a = sim.cars[i].angle + ((i + j) as f64) * 1.15;
                        dx = a.cos();
                        dy = a.sin();
                    } else {
                        dx /= dist;
                        dy /= dist;
                    }
                    let push = (min_sep - dist) * 0.52;
                    marker_pos[i].0 = (marker_pos[i].0 - dx * push).clamp(pad_x0, pad_x1);
                    marker_pos[i].1 = (marker_pos[i].1 - dy * push).clamp(pad_y0, pad_y1);
                    marker_pos[j].0 = (marker_pos[j].0 + dx * push).clamp(pad_x0, pad_x1);
                    marker_pos[j].1 = (marker_pos[j].1 + dy * push).clamp(pad_y0, pad_y1);
                }
            }
        }
    }
    for pass in 0..2 {
        for (idx, c) in sim.cars.iter().enumerate() {
            if (pass == 0 && c.is_player) || (pass == 1 && !c.is_player) {
                continue;
            }
            let (cx, cy) = marker_pos[idx];
            let r = if c.is_player { 5.2 } else { 4.1 };
            let col = Color::from_rgb8(c.color[0], c.color[1], c.color[2]);
            painter.fill(Circle::new((cx, cy), r), col).draw();
            if c.is_player {
                painter
                    .stroke(Circle::new((cx, cy), r), &Stroke::new(1.8), Color::WHITE)
                    .draw();
                let hx = cx + c.angle.cos() * (r + 1.8);
                let hy = cy + c.angle.sin() * (r + 1.8);
                painter.fill(Circle::new((hx, hy), 1.6), Color::WHITE).draw();
            } else {
                painter
                    .stroke(
                        Circle::new((cx, cy), r),
                        &Stroke::new(1.3),
                        Color::from_rgba8(11, 15, 22, 235),
                    )
                    .draw();
            }
        }
    }

    // 4. Speedometer + Tachometer Arc (bottom-right)
    let sp_w = 176.0;
    let sp_h = 136.0;
    let sp_x = vw - sp_w - 18.0;
    let sp_y = vh - sp_h - 18.0;
    draw_panel(painter, sp_x, sp_y, sp_w, sp_h, 12.0, 38);
    let player = &sim.cars[player_idx];
    let player_gear = sim.effective_running_gear(player.name);
    let g_cx = sp_x + sp_w * 0.5;
    let g_cy = sp_y + 70.0;
    let arc_r = 44.0;
    let start_a = PI * 0.86;
    let sweep_full = PI * 1.28;
    let kmh = (speed * KMH_PER_UNIT).round() as i32;
    let redline_rpm = player_gear.redline_rpm.max(1500.0);
    let rpm_frac = (player.dynamics.rpm / redline_rpm).clamp(0.0, 1.0);
    let display_frac = rpm_frac.max(0.06);
    let gauge_stroke = Stroke::new(8.0).with_caps(Cap::Round);
    let bg_arc = Arc::new(
        Point::new(g_cx, g_cy),
        Vec2::new(arc_r, arc_r),
        start_a,
        sweep_full,
        0.0,
    );
    painter
        .stroke(bg_arc, &gauge_stroke, Color::from_rgba8(255, 255, 255, 34))
        .draw();
    let fg_arc = Arc::new(
        Point::new(g_cx, g_cy),
        Vec2::new(arc_r, arc_r),
        start_a,
        sweep_full * display_frac,
        0.0,
    );
    let col = if rpm_frac > 0.85 {
        Color::from_rgb8(0xff, 0x2a, 0x54)
    } else if rpm_frac > 0.65 {
        Color::from_rgb8(0xff, 0xb7, 0x03)
    } else {
        Color::from_rgb8(0x00, 0xd4, 0xff)
    };
    painter.stroke(fg_arc, &gauge_stroke, col).draw();
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &kmh.to_string(),
        g_cx,
        g_cy + 7.0,
        28.0,
        FontWeight::BLACK,
        Color::from_rgb8(0xf8, 0xfa, 0xfc),
        TextAlign::Center,
        FontKind::Display,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!(
            "km/h · {} · {:.0} rpm",
            if player.dynamics.reverse_selected {
                "R".into()
            } else if player_gear.cvt.is_some() || player_gear.hybrid.is_some() {
                "D".into()
            } else {
                player.dynamics.gear.max(1).to_string()
            },
            player.dynamics.rpm
        ),
        g_cx,
        sp_y + 115.0,
        10.0,
        FontWeight::BOLD,
        Color::from_rgb8(0xcb, 0xd5, 0xe1),
        TextAlign::Center,
        FontKind::Sans,
    );
    if drift_level > 0.35 && !on_grass {
        draw_text(
            painter,
            font_cx,
            layout_cx,
            ">> DRIFT <<",
            g_cx,
            sp_y + 16.0,
            10.5,
            FontWeight::EXTRA_BOLD,
            Color::from_rgb8(0xff, 0xb7, 0x03),
            TextAlign::Center,
            FontKind::Sans,
        );
    } else if on_grass && speed > 40.0 {
        draw_text(
            painter,
            font_cx,
            layout_cx,
            "OFF-TRACK DRAG",
            g_cx,
            sp_y + 16.0,
            10.5,
            FontWeight::EXTRA_BOLD,
            Color::from_rgb8(0x38, 0xef, 0x7d),
            TextAlign::Center,
            FontKind::Sans,
        );
    }

    // 4b. 4-Wheel Chassis, Tire Heat, Attitude, Boost & Assists card (above Speedometer)
    if vh >= 380.0 && !player_gear.is_motorcycle {
        let ch_w = sp_w;
        let ch_h = 114.0;
        let ch_x = sp_x;
        let ch_y = sp_y - ch_h - 10.0;
        draw_panel(painter, ch_x, ch_y, ch_w, ch_h, 12.0, 36);

        let d = &player.dynamics;
        let static_corner_n = (player_gear.operating_mass_kg() * 9.81 * 0.25).max(100.0);

        // 4-corner tire diagram: FL, FR (top), RL, RR (bottom)
        let tire_coords = [
            (ch_x + 14.0, ch_y + 12.0), // FL
            (ch_x + 42.0, ch_y + 12.0), // FR
            (ch_x + 14.0, ch_y + 42.0), // RL
            (ch_x + 42.0, ch_y + 42.0), // RR
        ];
        // Subtle chassis H-frame behind tires
        let frame_c = Color::from_rgba8(148, 163, 184, 70);
        painter
            .stroke(
                Line::new((ch_x + 22.0, ch_y + 24.0), (ch_x + 50.0, ch_y + 24.0)),
                &Stroke::new(2.0),
                frame_c,
            )
            .draw();
        painter
            .stroke(
                Line::new((ch_x + 22.0, ch_y + 54.0), (ch_x + 50.0, ch_y + 54.0)),
                &Stroke::new(2.0),
                frame_c,
            )
            .draw();
        painter
            .stroke(
                Line::new((ch_x + 36.0, ch_y + 24.0), (ch_x + 36.0, ch_y + 54.0)),
                &Stroke::new(2.0),
                frame_c,
            )
            .draw();

        let mut max_temp = 0.0_f64;
        let mut any_abs = false;
        let mut any_lock = false;
        for (i, &(tx, ty)) in tire_coords.iter().enumerate() {
            let w = d.wheels[i];
            let temp = if w.temp_c > 1.0 { w.temp_c } else { 35.0 };
            max_temp = max_temp.max(temp);
            any_abs |= w.abs_active;
            any_lock |= w.locked;

            let rr = RoundedRect::new(tx, ty, tx + 16.0, ty + 24.0, 4.0);
            let fill_c = tire_temp_color(temp);
            painter.fill(rr, fill_c).draw();

            // Load-share fill bar along the bottom of each tire icon
            let load_frac = (w.load_n / (static_corner_n * 1.8)).clamp(0.0, 1.0);
            let bar_h = 20.0 * load_frac;
            if bar_h > 1.0 {
                painter
                    .fill(
                        RoundedRect::new(tx + 3.0, ty + 22.0 - bar_h, tx + 13.0, ty + 22.0, 2.0),
                        Color::from_rgba8(11, 15, 22, 130),
                    )
                    .draw();
            }

            let (stroke_w, border_c) = if w.locked {
                (2.2, Color::from_rgb8(0xff, 0x2a, 0x54))
            } else if w.abs_active {
                (2.0, Color::from_rgb8(0xff, 0xb7, 0x03))
            } else if w.on_grass {
                (1.6, Color::from_rgb8(0x38, 0xef, 0x7d))
            } else if w.on_curb {
                (1.6, Color::from_rgb8(0xff, 0xd1, 0x66))
            } else {
                (1.0, Color::from_rgba8(255, 255, 255, 110))
            };
            painter.stroke(rr, &Stroke::new(stroke_w), border_c).draw();
        }
        let temp_note = if any_lock {
            "LOCKUP".to_string()
        } else {
            format!("{max_temp:.0}°C")
        };
        draw_text(
            painter,
            font_cx,
            layout_cx,
            &temp_note,
            ch_x + 36.0,
            ch_y + 80.0,
            9.5,
            FontWeight::BOLD,
            if any_lock {
                Color::from_rgb8(0xff, 0x2a, 0x54)
            } else {
                tire_temp_color(max_temp)
            },
            TextAlign::Center,
            FontKind::Mono,
        );

        // Right-top: Pitch & Roll Attitude scope
        let sc_cx = ch_x + 120.0;
        let sc_cy = ch_y + 30.0;
        let sc_r = 18.0;
        painter
            .fill(Circle::new((sc_cx, sc_cy), sc_r), Color::from_rgba8(15, 23, 42, 220))
            .draw();
        painter
            .stroke(
                Circle::new((sc_cx, sc_cy), sc_r),
                &Stroke::new(1.2),
                Color::from_rgba8(148, 163, 184, 120),
            )
            .draw();
        painter
            .stroke(
                Line::new((sc_cx - sc_r + 3.0, sc_cy), (sc_cx + sc_r - 3.0, sc_cy)),
                &Stroke::new(0.8),
                Color::from_rgba8(148, 163, 184, 80),
            )
            .draw();
        painter
            .stroke(
                Line::new((sc_cx, sc_cy - sc_r + 3.0), (sc_cx, sc_cy + sc_r - 3.0)),
                &Stroke::new(0.8),
                Color::from_rgba8(148, 163, 184, 80),
            )
            .draw();
        let roll_deg = d.attitude.roll_rad.to_degrees();
        let pitch_deg = d.attitude.pitch_rad.to_degrees();
        let dot_x = sc_cx + (roll_deg / 5.0).clamp(-1.0, 1.0) * (sc_r - 4.0);
        // Pitch > 0 (braking dive) moves indicator upward toward front; squat moves downward.
        let dot_y = sc_cy - (pitch_deg / 4.0).clamp(-1.0, 1.0) * (sc_r - 4.0);
        painter
            .fill(Circle::new((dot_x, dot_y), 3.6), Color::from_rgb8(0x00, 0xd4, 0xff))
            .draw();
        draw_text(
            painter,
            font_cx,
            layout_cx,
            &format!("R{roll_deg:+.1} P{pitch_deg:+.1}"),
            sc_cx,
            ch_y + 58.0,
            8.5,
            FontWeight::BOLD,
            label_c,
            TextAlign::Center,
            FontKind::Mono,
        );

        // Right-middle: Turbo Boost bar (or AWD split / G-force bar for NA cars)
        let bx = ch_x + 74.0;
        let by = ch_y + 66.0;
        let bw = 90.0;
        let bh = 12.0;
        if let Some(turbo) = player_gear.turbo {
            let boost_frac = d.turbo_boost.clamp(0.0, 1.0);
            let boost_bar = boost_frac * turbo.peak_boost_bar;
            painter
                .fill(
                    RoundedRect::new(bx, by, bx + bw, by + bh, 3.0),
                    Color::from_rgba8(255, 255, 255, 24),
                )
                .draw();
            if boost_frac > 0.01 {
                let bc = if boost_frac > 0.85 {
                    Color::from_rgb8(0xff, 0xb7, 0x03)
                } else {
                    Color::from_rgb8(0x00, 0xd4, 0xff)
                };
                painter
                    .fill(
                        RoundedRect::new(bx, by, bx + bw * boost_frac, by + bh, 3.0),
                        bc,
                    )
                    .draw();
            }
            draw_text(
                painter,
                font_cx,
                layout_cx,
                &format!("BST {boost_bar:.2}b"),
                bx + bw * 0.5,
                by + 9.5,
                8.5,
                FontWeight::EXTRA_BOLD,
                Color::from_rgb8(0xf8, 0xfa, 0xfc),
                TextAlign::Center,
                FontKind::Mono,
            );
        } else if player_gear.is_awd() {
            let f_pct = (d.active_front_drive_fraction * 100.0).round() as i32;
            painter
                .fill(
                    RoundedRect::new(bx, by, bx + bw, by + bh, 3.0),
                    Color::from_rgba8(255, 255, 255, 24),
                )
                .draw();
            painter
                .fill(
                    RoundedRect::new(bx, by, bx + bw * d.active_front_drive_fraction.clamp(0.0, 1.0), by + bh, 3.0),
                    Color::from_rgb8(0x00, 0xd4, 0xff),
                )
                .draw();
            draw_text(
                painter,
                font_cx,
                layout_cx,
                &format!("AWD {f_pct}% F"),
                bx + bw * 0.5,
                by + 9.5,
                8.5,
                FontWeight::EXTRA_BOLD,
                Color::from_rgb8(0xf8, 0xfa, 0xfc),
                TextAlign::Center,
                FontKind::Mono,
            );
        } else {
            let g_total = (d.ax_mps2.hypot(d.ay_mps2) / 9.81).min(4.0);
            draw_text(
                painter,
                font_cx,
                layout_cx,
                &format!("{g_total:.2}G LAT {:.1}", d.ay_mps2.abs() / 9.81),
                bx + bw * 0.5,
                by + 9.5,
                8.5,
                FontWeight::BOLD,
                label_c,
                TextAlign::Center,
                FontKind::Mono,
            );
        }

        // Bottom strip: ABS / TCS / ASM status pills
        let abs_resolved = player_gear.assists.abs_mode.resolve(player_gear.abs_enabled);
        let abs_armed = abs_resolved[0] || abs_resolved[1];
        let tcs_lvl = player_gear.assists.tcs_clamped();
        let tcs_lbl = if tcs_lvl > 0 {
            format!("TCS{tcs_lvl}")
        } else {
            "TCS".to_string()
        };
        let pill_y = ch_y + ch_h - 24.0;
        draw_assist_pill(
            painter,
            font_cx,
            layout_cx,
            Rect::new(ch_x + 12.0, pill_y, ch_x + 58.0, pill_y + 16.0),
            "ABS",
            abs_armed,
            any_abs,
        );
        draw_assist_pill(
            painter,
            font_cx,
            layout_cx,
            Rect::new(ch_x + 65.0, pill_y, ch_x + 111.0, pill_y + 16.0),
            &tcs_lbl,
            tcs_lvl > 0,
            d.tcs_active,
        );
        draw_assist_pill(
            painter,
            font_cx,
            layout_cx,
            Rect::new(ch_x + 118.0, pill_y, ch_x + 164.0, pill_y + 16.0),
            "ASM",
            player_gear.assists.asm_enabled,
            d.asm_active,
        );
    }

    // 5. Controls legend (bottom center) — adapts cleanly to narrow viewports without vanishing
    if vw > 580.0 {
        let avail_center = (vw - 412.0).max(0.0);
        if avail_center >= 180.0 {
            let compact = avail_center < 380.0;
            let leg_w = avail_center.min(524.0);
            let leg_h = if compact { 26.0 } else { 30.0 };
            let alpha = if sim.phase == RacePhase::Countdown {
                0.96
            } else {
                (0.88 + (sim.legend_fade_timer / 9.0) * 0.08).clamp(0.88, 0.96)
            } as f32;
            let leg_x = (vw - leg_w) * 0.5;
            let leg_y = vh - leg_h - 16.0;
            let rr = RoundedRect::new(leg_x, leg_y, leg_x + leg_w, leg_y + leg_h, 8.0);
            let comp = Composite::new(BlendMode::default(), alpha);
            painter
                .fill(rr, Color::from_rgba8(10, 14, 21, 224))
                .composite(comp)
                .draw();
            painter
                .stroke(rr, &Stroke::new(1.1), Color::from_rgba8(255, 255, 255, 36))
                .composite(comp)
                .draw();
            let text_str = if compact {
                "WASD Drive · Space Brake · R Reset"
            } else {
                "WASD / Arrows Drive · B Rev · Space Handbrake · P Pit · R Reset · M Mute"
            };
            draw_text(
                painter,
                font_cx,
                layout_cx,
                text_str,
                vw * 0.5,
                leg_y + if compact { 16.5 } else { 19.0 },
                if compact { 9.5 } else { 10.5 },
                FontWeight::SEMI_BOLD,
                Color::from_rgba8(226, 232, 240, (alpha * 255.0) as u8),
                TextAlign::Center,
                FontKind::Sans,
            );
        }
    }

    // 6. Countdown lights overlay (Verilog gantry lamps) — crisp text-only GO! with zero murky modal box
    if sim.started && (sim.phase == RacePhase::Countdown || sim.go_banner_timer > 0.0) {
        let is_go = sim.phase != RacePhase::Countdown;
        if is_go {
            let alpha = (sim.go_banner_timer / 0.65).clamp(0.0, 1.0).powf(0.75);
            let a_u8 = (alpha * 255.0) as u8;
            let sh_u8 = (alpha * 200.0) as u8;
            // Clean drop-shadowed emerald GO! text directly over the track (no murky gray box)
            draw_text(
                painter,
                font_cx,
                layout_cx,
                "GO!",
                vw * 0.5 + 2.0,
                88.0 + 2.0,
                46.0,
                FontWeight::BLACK,
                Color::from_rgba8(6, 12, 18, sh_u8),
                TextAlign::Center,
                FontKind::Display,
            );
            draw_text(
                painter,
                font_cx,
                layout_cx,
                "GO!",
                vw * 0.5,
                88.0,
                46.0,
                FontWeight::BLACK,
                Color::from_rgba8(0x38, 0xef, 0x7d, a_u8),
                TextAlign::Center,
                FontKind::Display,
            );
        } else {
            let cw = 236.0;
            let cx = (vw - cw) * 0.5;
            let cy = 22.0;
            let rr = RoundedRect::new(cx, cy, cx + cw, cy + 96.0, 14.0);
            painter.fill(rr, Color::from_rgba8(12, 15, 23, 224)).draw();
            painter
                .stroke(rr, &Stroke::new(1.5), Color::from_rgba8(255, 255, 255, 48))
                .draw();
            let lit_red = sim.red_count();
            for i in 0..3 {
                let lx = cx + 58.0 + f64::from(i) * 60.0;
                let ly = cy + 34.0;
                let col = if i < lit_red {
                    Color::from_rgb8(0xff, 0x2a, 0x54)
                } else {
                    Color::from_rgb8(0x25, 0x2a, 0x38)
                };
                painter.fill(Circle::new((lx, ly), 16.0), col).draw();
                painter
                    .stroke(
                        Circle::new((lx, ly), 16.0),
                        &Stroke::new(1.8),
                        Color::from_rgba8(255, 255, 255, 64),
                    )
                    .draw();
            }
            let msg = (sim.countdown_timer.ceil() as i32).clamp(1, 3).to_string();
            draw_text(
                painter,
                font_cx,
                layout_cx,
                &msg,
                vw * 0.5,
                cy + 84.0,
                26.0,
                FontWeight::BLACK,
                Color::from_rgb8(0xf8, 0xfa, 0xfc),
                TextAlign::Center,
                FontKind::Display,
            );
        }
    }

    // 7. Lap / Wrong-way alerts (suppressed in Lab free-roam mode)
    if !lab_mode && sim.phase == RacePhase::Racing {
        if sim.banner_timer > 0.0 {
            let a = (sim.banner_timer.clamp(0.0, 1.0) * 255.0) as u8;
            draw_text(
                painter,
                font_cx,
                layout_cx,
                &sim.banner_text,
                vw * 0.5,
                82.0,
                32.0,
                FontWeight::BLACK,
                Color::from_rgba8(0xff, 0xd1, 0x66, a),
                TextAlign::Center,
                FontKind::Display,
            );
            draw_text(
                painter,
                font_cx,
                layout_cx,
                &sim.banner_sub,
                vw * 0.5,
                105.0,
                15.0,
                FontWeight::BOLD,
                Color::from_rgba8(0xf8, 0xfa, 0xfc, a),
                TextAlign::Center,
                FontKind::Mono,
            );
        }
        if sim.wrong_way_timer > 0.25 {
            let pulse = (0.65 + 0.35 * (sim.race_time * 15.0).sin()) as f32;
            let rr = RoundedRect::new(vw * 0.5 - 105.0, 128.0, vw * 0.5 + 105.0, 170.0, 8.0);
            painter
                .fill(
                    rr,
                    Color::from_rgba8(220, 20, 60, (230.0 * pulse) as u8),
                )
                .draw();
            draw_text(
                painter,
                font_cx,
                layout_cx,
                "! WRONG WAY !",
                vw * 0.5,
                156.0,
                20.0,
                FontWeight::BLACK,
                Color::from_rgba8(255, 255, 255, (255.0 * pulse) as u8),
                TextAlign::Center,
                FontKind::Display,
            );
        }
    }
}

/// Renders ONLY the transparent Vello HUD overlay (no opaque 2D background)
/// for zero-readback compositing over the native Metal 3D viewport.
pub fn render_hud_overlay(
    sim: &mut WeekendSim,
    resources: &mut crate::RenderResources,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    scene: &mut masonry::imaging::record::Scene,
    size: masonry::kurbo::Size,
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
    fn vello_hud_overlay_renders_live_race_frame_and_validates() {
        let mut sim = WeekendSim::new(true).expect("WeekendSim");
        sim.start_from_grid();
        sim.light = LightMode::Night;
        for _ in 0..40 {
            sim.step(0.05, InputState::default(), 1280.0, 720.0);
        }
        let mut resources = crate::RenderResources::new();
        let mut font_cx = FontContext::new();
        let mut layout_cx = LayoutContext::new();
        let mut scene = masonry::imaging::record::Scene::new();
        render_hud_overlay(
            &mut sim,
            &mut resources,
            &mut font_cx,
            &mut layout_cx,
            &mut scene,
            masonry::kurbo::Size::new(1280.0, 720.0),
        );
        scene.validate().expect("Vello HUD scene must be valid");
        assert!(scene.commands().len() > 30);
    }

    #[test]
    fn vello_hud_overlay_renders_lab_mode_card_and_validates() {
        let mut sim = WeekendSim::new(true).expect("WeekendSim");
        sim.enter_lab_mode();
        sim.step_fixed(1.0 / 120.0, InputState::default(), 1280.0, 720.0);
        let mut resources = crate::RenderResources::new();
        let mut font_cx = FontContext::new();
        let mut layout_cx = LayoutContext::new();
        let mut scene = masonry::imaging::record::Scene::new();
        render_hud_overlay(
            &mut sim,
            &mut resources,
            &mut font_cx,
            &mut layout_cx,
            &mut scene,
            masonry::kurbo::Size::new(1280.0, 720.0),
        );
        scene.validate().expect("Vello Lab HUD scene must be valid");
        assert!(scene.commands().len() > 30);
    }
}
