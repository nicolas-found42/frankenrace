use std::f64::consts::PI;

use frankenrace_sim::{
    COUNTDOWN_SECONDS, CarState, KMH_PER_UNIT, RacePhase, SECTOR_COUNT, WeekendSim, format_time,
    vehicle::RunningGear,
};
use masonry::core::BrushIndex;
use masonry::imaging::{Composite, PaintSink, Painter};
use masonry::kurbo::{Arc, BezPath, Cap, Circle, Line, Point, Rect, RoundedRect, Stroke, Vec2};
use masonry::parley::{FontContext, FontWeight, LayoutContext};
use masonry::peniko::{BlendMode, Color};

use crate::format::{
    ACCENT_AMBER, ACCENT_XENON, BG_ELEVATED, BG_PLATE, BG_WELL, BORDER_BEVEL_HI, BORDER_BEVEL_LO,
    BORDER_HAIRLINE, TELEM_COLD, TELEM_OPTIMAL, TELEM_PURPLE, TELEM_REDLINE, TEXT_DIM, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY, draw_chamfered_plate, sanitize_scenario_title,
};
use crate::text::{FontKind, TextAlign, draw_text, draw_text_shadowed, draw_text_skewed};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudMode {
    Lab,
    Garage,
    Race,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudRenderOptions {
    pub mode: HudMode,
    /// In Lab mode, hides the viewport bottom-right instrument cluster when the sidebar
    /// 120 Hz telemetry drawer is expanded so telemetry does not duplicate.
    pub hide_tach_cluster: bool,
    pub pit_wall_open: bool,
    /// Right-edge inset (px) reserved for an overlay drawer on narrow (<1280px) viewports
    /// so top-right timing/clock and bottom-right cluster remain unobstructed.
    pub right_inset: f64,
}

impl HudRenderOptions {
    pub fn from_sim(sim: &WeekendSim) -> Self {
        Self {
            mode: if sim.is_lab_mode() {
                HudMode::Lab
            } else {
                HudMode::Race
            },
            hide_tach_cluster: false,
            pit_wall_open: true,
            right_inset: 0.0,
        }
    }
}

fn tire_temp_color(temp_c: f64) -> Color {
    if temp_c < 60.0 {
        TELEM_COLD
    } else if temp_c <= 95.0 {
        TELEM_OPTIMAL
    } else if temp_c <= 115.0 {
        ACCENT_AMBER
    } else {
        TELEM_REDLINE
    }
}

fn trim_chars(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        input.to_string()
    } else {
        let mut s: String = input.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

fn clean_route_badge(sim: &WeekendSim) -> String {
    let route = sim.active_route();
    let city_tag = sim.active_city().map_or("CLASSIC", |c| c.name.as_str());
    let route_clean = route.name.split(" (").next().unwrap_or(&route.name);
    let clean_city = sanitize_scenario_title(city_tag);
    let clean_route = sanitize_scenario_title(route_clean);
    trim_chars(&format!("{clean_city} | {clean_route}"), 34).to_ascii_uppercase()
}

/// Draws a `-8°` skewed horizontal gradient backing strip (linear-gradient fade) without rounded borders.
fn draw_skewed_gradient_strip<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    from_right: bool,
) {
    const STEPS: usize = 20;
    let slant = h * (-8.0_f64).to_radians().tan();
    let step_w = w / STEPS as f64;
    for i in 0..STEPS {
        let t = (i as f64 + 0.5) / STEPS as f64;
        // Hold near-opaque smoked asphalt across the primary text region (0..55%),
        // then ramp smoothly to transparent so white/grey broadcast text pops over bright sky.
        let dist = if from_right { 1.0 - t } else { t };
        let alpha_frac = if dist <= 0.55 {
            1.0 - dist * 0.25
        } else {
            (1.0 - (dist - 0.55) / 0.45) * 0.86
        };
        let alpha = (alpha_frac.clamp(0.0, 1.0) * 238.0).round() as u8;
        if alpha == 0 {
            continue;
        }
        let sx0 = x + i as f64 * step_w;
        let sx1 = sx0 + step_w + 0.6;
        let mut strip = BezPath::new();
        strip.move_to((sx0 - slant * 0.5, y));
        strip.line_to((sx1 - slant * 0.5, y));
        strip.line_to((sx1 + slant * 0.5, y + h));
        strip.line_to((sx0 + slant * 0.5, y + h));
        strip.close_path();
        painter
            .fill(&strip, Color::from_rgba8(10, 11, 13, alpha))
            .draw();
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_bevel_keycap<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    x: f64,
    y: f64,
    key: &str,
    desc: &str,
    alpha: f32,
) -> f64 {
    let key_w = (key.chars().count() as f64 * 6.8 + 12.0).max(24.0);
    let cap_h = 18.0;
    let desc_w = desc.chars().count() as f64 * 6.4 + 6.0;
    let comp = Composite::new(BlendMode::default(), alpha);

    let r = RoundedRect::new(x, y, x + key_w, y + cap_h, 2.0);
    painter.fill(r, BG_ELEVATED).composite(comp).draw();
    painter
        .stroke(r, &Stroke::new(1.0), BORDER_BEVEL_HI)
        .composite(comp)
        .draw();
    draw_text(
        painter,
        font_cx,
        layout_cx,
        key,
        x + key_w * 0.5,
        y + 12.5,
        9.5,
        FontWeight::BOLD,
        ACCENT_AMBER,
        TextAlign::Center,
        FontKind::Mono,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        desc,
        x + key_w + 5.0,
        y + 12.5,
        10.5,
        FontWeight::MEDIUM,
        Color::from_rgba8(0xf0, 0xf2, 0xf5, (alpha * 255.0) as u8),
        TextAlign::Left,
        FontKind::Sans,
    );
    key_w + 5.0 + desc_w + 10.0
}

#[allow(clippy::too_many_arguments)]
fn draw_keycap_legend<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    vw: f64,
    vh: f64,
    speed_kmh: f64,
    garage_mode: bool,
    paused_or_countdown: bool,
) {
    if vw < 520.0 {
        return;
    }
    // Spec: auto-fade smoothly to 0% opacity once speed > 15 km/h (except stationary/paused)
    let alpha: f32 = if garage_mode || paused_or_countdown || speed_kmh <= 10.0 {
        0.95
    } else if speed_kmh >= 15.0 {
        0.0
    } else {
        ((15.0 - speed_kmh) / 5.0).clamp(0.0, 1.0) as f32 * 0.95
    };
    if alpha <= 0.02 {
        return;
    }

    let items: &[(&str, &str)] = if garage_mode {
        &[
            ("L-DRAG", "Orbit"),
            ("SCROLL", "Zoom"),
            ("TAB", "Pit Wall"),
        ]
    } else if vw < 920.0 {
        &[
            ("WASD", "Drive"),
            ("SPACE", "E-Brake"),
            ("R", "Reset"),
            ("TAB", "Pit Wall"),
        ]
    } else {
        &[
            ("WASD", "Drive"),
            ("SPACE", "E-Brake"),
            ("P", "Pit"),
            ("R", "Reset"),
            ("TAB", "Pit Wall"),
        ]
    };

    let total_w: f64 = items
        .iter()
        .map(|(k, d)| {
            (k.chars().count() as f64 * 6.8 + 12.0).max(24.0)
                + 5.0
                + (d.chars().count() as f64 * 6.4 + 6.0)
                + 10.0
        })
        .sum::<f64>()
        + 10.0;
    let strip_w = total_w.min((vw - 40.0).max(240.0));
    let strip_h = 26.0;
    let sx = (vw - strip_w) * 0.5;
    let sy = vh - strip_h - 12.0;

    let comp = Composite::new(BlendMode::default(), alpha);
    painter
        .fill(
            RoundedRect::new(sx, sy, sx + strip_w, sy + strip_h, 2.0),
            BG_PLATE,
        )
        .composite(comp)
        .draw();
    painter
        .stroke(
            RoundedRect::new(sx, sy, sx + strip_w, sy + strip_h, 2.0),
            &Stroke::new(1.0),
            BORDER_HAIRLINE,
        )
        .composite(comp)
        .draw();

    let mut cur_x = sx + 8.0;
    for (k, d) in items {
        if cur_x + 48.0 > sx + strip_w {
            break;
        }
        cur_x += draw_bevel_keycap(painter, font_cx, layout_cx, cur_x, sy + 4.0, k, d, alpha);
    }
}

fn draw_lab_corners<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    sim: &WeekendSim,
    vw: f64,
) {
    // Top-left frameless Lab status strip (sanitized scenario title + tick counter + REC)
    draw_skewed_gradient_strip(painter, 12.0, 14.0, 320.0, 56.0, false);

    let scenario_raw = sim
        .scenario_runner
        .active
        .as_ref()
        .map(|s| s.name)
        .or(sim.lab.active_scenario_id.as_deref())
        .or(sim.lab.active_spot_id.as_deref())
        .unwrap_or("Free Roam (Open Pad)");
    let scenario_title = trim_chars(&sanitize_scenario_title(scenario_raw), 28);

    draw_text_skewed(
        painter,
        font_cx,
        layout_cx,
        &scenario_title.to_ascii_uppercase(),
        22.0,
        38.0,
        20.0,
        FontWeight::BLACK,
        TEXT_PRIMARY,
        Some(Color::BLACK),
        TextAlign::Left,
        FontKind::Display,
        -8.0,
    );

    let tick_info = if sim.lab.paused {
        format!("PAUSED | T#{}", sim.lab.sim_tick)
    } else {
        format!("{}x | T#{}", sim.lab.time_scale(), sim.lab.sim_tick)
    };
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &tick_info,
        22.0,
        58.0,
        11.0,
        FontWeight::BOLD,
        if sim.lab.paused {
            ACCENT_AMBER
        } else {
            TELEM_OPTIMAL
        },
        TextAlign::Left,
        FontKind::Mono,
    );

    if sim.lab_recorder.is_some() {
        let rx = 258.0;
        let ry = 18.0;
        draw_chamfered_plate(
            painter,
            rx,
            ry,
            56.0,
            20.0,
            5.0,
            TELEM_REDLINE,
            ACCENT_XENON,
            Color::BLACK,
            false,
        );
        draw_text(
            painter,
            font_cx,
            layout_cx,
            "● REC",
            rx + 28.0,
            ry + 13.5,
            9.5,
            FontWeight::BLACK,
            Color::WHITE,
            TextAlign::Center,
            FontKind::Mono,
        );
    }

    // Subtle track line below
    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        &clean_route_badge(sim),
        22.0,
        82.0,
        9.5,
        FontWeight::BOLD,
        TEXT_SECONDARY,
        TextAlign::Left,
        FontKind::Sans,
    );

    // Top-right Lab Clock + 120 Hz step badge (zero MUTED warning here)
    draw_skewed_gradient_strip(painter, (vw - 290.0).max(0.0), 14.0, 278.0, 56.0, true);
    let tr_r = vw - 22.0;
    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        "LAB CLOCK",
        tr_r - 92.0,
        34.0,
        10.0,
        FontWeight::BOLD,
        ACCENT_XENON,
        TextAlign::Right,
        FontKind::Sans,
    );
    draw_text_skewed(
        painter,
        font_cx,
        layout_cx,
        &format_time(sim.race_time),
        tr_r,
        36.0,
        18.0,
        FontWeight::BOLD,
        TEXT_PRIMARY,
        Some(Color::BLACK),
        TextAlign::Right,
        FontKind::Mono,
        -4.0,
    );
    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        "FIXED STEP",
        tr_r - 92.0,
        56.0,
        10.0,
        FontWeight::BOLD,
        ACCENT_XENON,
        TextAlign::Right,
        FontKind::Sans,
    );
    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        &format!("120 Hz | {}x", sim.lab.time_scale()),
        tr_r,
        56.0,
        12.0,
        FontWeight::BOLD,
        ACCENT_AMBER,
        TextAlign::Right,
        FontKind::Mono,
    );
}

fn draw_race_broadcast_corners<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    sim: &mut WeekendSim,
    player_idx: usize,
    vw: f64,
) {
    let rank = sim.cars[player_idx].rank;
    let ordinal = sim.rt.ordinal(rank).to_ascii_uppercase();
    let car_count = sim.cars.len();
    let lap = sim.cars[player_idx].lap.clamp(1, sim.total_laps);
    let finished = sim.cars[player_idx].finished;
    let next_cp = sim.cars[player_idx].next_cp;
    let last_lap = sim.cars[player_idx].last_lap_time;
    let lap_start = sim.cars[player_idx].lap_start_time;
    let best_lap = sim.cars[player_idx].best_lap;

    // 1. Top-Left Skewed Broadcast POS & LAP plate (no card box, no cyan top bar)
    draw_skewed_gradient_strip(painter, 12.0, 14.0, 290.0, 72.0, false);

    let rank_color = match rank {
        1 => ACCENT_AMBER,
        2 => TEXT_PRIMARY,
        3 => Color::from_rgb8(0xd9, 0x77, 0x06),
        _ => TEXT_PRIMARY,
    };

    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        "POS",
        24.0,
        28.0,
        10.0,
        FontWeight::BOLD,
        TEXT_SECONDARY,
        TextAlign::Left,
        FontKind::Sans,
    );
    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        "LAP",
        136.0,
        28.0,
        10.0,
        FontWeight::BOLD,
        TEXT_SECONDARY,
        TextAlign::Left,
        FontKind::Sans,
    );

    draw_text_skewed(
        painter,
        font_cx,
        layout_cx,
        &ordinal,
        22.0,
        62.0,
        36.0,
        FontWeight::BLACK,
        rank_color,
        Some(Color::BLACK),
        TextAlign::Left,
        FontKind::Display,
        -8.0,
    );
    draw_text_skewed(
        painter,
        font_cx,
        layout_cx,
        &format!("/{car_count}"),
        84.0,
        62.0,
        16.0,
        FontWeight::BOLD,
        TEXT_MUTED,
        Some(Color::BLACK),
        TextAlign::Left,
        FontKind::Display,
        -8.0,
    );
    draw_text_skewed(
        painter,
        font_cx,
        layout_cx,
        &format!("{lap}/{}", sim.total_laps),
        134.0,
        62.0,
        30.0,
        FontWeight::BLACK,
        TEXT_PRIMARY,
        Some(Color::BLACK),
        TextAlign::Left,
        FontKind::Display,
        -8.0,
    );

    // Compact amber/green sector pips under POS/LAP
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
            let sx = 24.0 + f64::from(s) * 29.0;
            let bar = Rect::new(sx, 71.0, sx + 24.0, 75.0);
            if s < cleared {
                painter.fill(bar, TELEM_OPTIMAL).draw();
            } else if s == active_sector {
                painter.fill(bar, ACCENT_AMBER).draw();
            } else {
                painter
                    .fill(bar, Color::from_rgba8(255, 255, 255, 38))
                    .draw();
            }
        }
    }

    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        &clean_route_badge(sim),
        24.0,
        93.0,
        9.5,
        FontWeight::BOLD,
        TEXT_SECONDARY,
        TextAlign::Left,
        FontKind::Sans,
    );

    // 2. Top-Right Frameless Broadcast Timing Plate (CURRENT | BEST | DELTA; no MUTED text)
    draw_skewed_gradient_strip(painter, (vw - 320.0).max(0.0), 14.0, 308.0, 72.0, true);
    let tr_r = vw - 22.0;
    let cur_lap_sec = if sim.phase == RacePhase::Countdown {
        0.0
    } else if finished {
        last_lap
    } else {
        sim.race_time - lap_start
    };

    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        "CURRENT",
        tr_r - 102.0,
        34.0,
        10.0,
        FontWeight::BOLD,
        ACCENT_XENON,
        TextAlign::Right,
        FontKind::Sans,
    );
    draw_text_skewed(
        painter,
        font_cx,
        layout_cx,
        &format_time(cur_lap_sec),
        tr_r,
        36.0,
        18.0,
        FontWeight::BOLD,
        TEXT_PRIMARY,
        Some(Color::BLACK),
        TextAlign::Right,
        FontKind::Mono,
        -4.0,
    );

    let session_best = sim
        .cars
        .iter()
        .map(|c| c.best_lap)
        .filter(|t| t.is_finite())
        .fold(f64::INFINITY, f64::min);
    let best_is_purple =
        best_lap.is_finite() && (best_lap - session_best).abs() < 1e-3 && sim.cars.len() > 1;
    let best_col = if best_is_purple {
        TELEM_PURPLE
    } else if best_lap.is_finite() {
        TELEM_OPTIMAL
    } else {
        TEXT_SECONDARY
    };
    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        "BEST",
        tr_r - 102.0,
        56.0,
        10.0,
        FontWeight::BOLD,
        ACCENT_XENON,
        TextAlign::Right,
        FontKind::Sans,
    );
    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        &format_time(best_lap),
        tr_r,
        56.0,
        14.0,
        FontWeight::BOLD,
        best_col,
        TextAlign::Right,
        FontKind::Mono,
    );

    let (delta_str, delta_col) = if best_lap.is_finite() && last_lap.is_finite() {
        let diff = last_lap - best_lap;
        if diff <= 0.001 {
            (format!("-{:.2}s", diff.abs()), TELEM_OPTIMAL)
        } else {
            (format!("+{diff:.2}s"), ACCENT_AMBER)
        }
    } else {
        ("--.--".to_string(), TEXT_SECONDARY)
    };
    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        "DELTA",
        tr_r - 102.0,
        75.0,
        10.0,
        FontWeight::BOLD,
        ACCENT_XENON,
        TextAlign::Right,
        FontKind::Sans,
    );
    draw_text_shadowed(
        painter,
        font_cx,
        layout_cx,
        &delta_str,
        tr_r,
        75.0,
        12.5,
        FontWeight::BOLD,
        delta_col,
        TextAlign::Right,
        FontKind::Mono,
    );
}

fn draw_start_gantry_5<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    sim: &WeekendSim,
    vw: f64,
) {
    if !(sim.started && (sim.phase == RacePhase::Countdown || sim.go_banner_timer > 0.0)) {
        return;
    }

    let cw = 232.0;
    let ch = 50.0;
    let cx = (vw - cw) * 0.5;
    let cy = 18.0;
    let is_go = sim.phase != RacePhase::Countdown;

    draw_chamfered_plate(
        painter,
        cx,
        cy,
        cw,
        ch,
        8.0,
        Color::from_rgba8(14, 16, 20, 240),
        BORDER_BEVEL_HI,
        BORDER_BEVEL_LO,
        true,
    );

    let lit_count = if is_go {
        5
    } else {
        let frac = ((COUNTDOWN_SECONDS - sim.countdown_timer) / COUNTDOWN_SECONDS).clamp(0.0, 1.0);
        ((frac * 5.0).ceil() as i32).clamp(1, 5)
    };

    for i in 0..5 {
        let lx = cx + 32.0 + f64::from(i) * 42.0;
        let ly = cy + 25.0;
        // Recessed lens housing
        painter
            .fill(Circle::new((lx, ly), 13.5), BG_WELL)
            .draw();
        painter
            .stroke(Circle::new((lx, ly), 13.5), &Stroke::new(1.2), BORDER_HAIRLINE)
            .draw();

        let col = if is_go {
            let alpha = (sim.go_banner_timer / 0.65).clamp(0.25, 1.0);
            TELEM_OPTIMAL.with_alpha(alpha as f32)
        } else if i < lit_count {
            TELEM_REDLINE
        } else {
            Color::from_rgb8(0x26, 0x16, 0x19)
        };
        painter.fill(Circle::new((lx, ly), 10.0), col).draw();
        if is_go || i < lit_count {
            painter
                .fill(
                    Circle::new((lx - 2.5, ly - 2.5), 2.5),
                    Color::from_rgba8(255, 255, 255, 120),
                )
                .draw();
        }
    }

    if is_go {
        let alpha = (sim.go_banner_timer / 0.65).clamp(0.0, 1.0).powf(0.75);
        let a_u8 = (alpha * 255.0) as u8;
        draw_text_skewed(
            painter,
            font_cx,
            layout_cx,
            "GO!",
            vw * 0.5,
            cy + ch + 38.0,
            40.0,
            FontWeight::BLACK,
            Color::from_rgba8(0x34, 0xd0, 0x58, a_u8),
            Some(Color::from_rgba8(0, 0, 0, a_u8)),
            TextAlign::Center,
            FontKind::Display,
            -8.0,
        );
    }
}

fn draw_frameless_track_map<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    sim: &WeekendSim,
    vh: f64,
    lab_mode: bool,
) {
    // Spec: Bottom-left frameless track spline (delete rounded container card)
    let map_w = 152.0;
    let map_h = 116.0;
    let map_x = 20.0;
    let map_y = if lab_mode {
        vh - map_h - 14.0
    } else {
        vh - map_h - 42.0
    };

    let span_x = (sim.track.max_x - sim.track.min_x).max(1.0);
    let span_y = (sim.track.max_y - sim.track.min_y).max(1.0);
    let m_scale = ((map_w - 22.0) / span_x).min((map_h - 22.0) / span_y);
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

    // Spec 3.3: 5px #0A0B0D outer casing + 2.5px #D0D5DD inner tarmac line
    painter
        .stroke(&full_path, &Stroke::new(5.0), BG_WELL)
        .draw();
    painter
        .stroke(
            &full_path,
            &Stroke::new(2.5),
            Color::from_rgb8(0xd0, 0xd5, 0xdd),
        )
        .draw();

    // Subtle corner/sector tick marks along track sample points
    let n_pts = sim.track.pts_x.len();
    if n_pts >= 24 {
        let step = (n_pts / 6).max(1);
        for i in (step..n_pts).step_by(step) {
            let j = (i + 1) % n_pts;
            let px = sim.track.pts_x[i] * m_scale + m_off_x;
            let py = sim.track.pts_y[i] * m_scale + m_off_y;
            let tx = sim.track.pts_x[j] - sim.track.pts_x[i];
            let ty = sim.track.pts_y[j] - sim.track.pts_y[i];
            let l = tx.hypot(ty).max(1e-6);
            let nx = -ty / l;
            let ny = tx / l;
            painter
                .stroke(
                    Line::new((px - nx * 3.0, py - ny * 3.0), (px + nx * 3.0, py + ny * 3.0)),
                    &Stroke::new(1.2),
                    Color::from_rgba8(208, 213, 221, 140),
                )
                .draw();
        }
    }

    // Crisp perpendicular white Start/Finish tick mark
    if n_pts >= 2 {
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
                    (sfx - sf_nx * 6.0, sfy - sf_ny * 6.0),
                    (sfx + sf_nx * 6.0, sfy + sf_ny * 6.0),
                ),
                &Stroke::new(2.5),
                Color::WHITE,
            )
            .draw();
    }

    // Triangular directional arrows for cars (amber/white player, silver/tinted rivals)
    let mut marker_pos: Vec<(f64, f64)> = sim
        .cars
        .iter()
        .map(|c| {
            (
                (c.x * m_scale + m_off_x).clamp(map_x + 6.0, map_x + map_w - 6.0),
                (c.y * m_scale + m_off_y).clamp(map_y + 6.0, map_y + map_h - 6.0),
            )
        })
        .collect();
    let min_sep = 9.0_f64;
    for _ in 0..4 {
        for i in 0..marker_pos.len() {
            for j in (i + 1)..marker_pos.len() {
                let mut dx = marker_pos[j].0 - marker_pos[i].0;
                let mut dy = marker_pos[j].1 - marker_pos[i].1;
                let dist = dx.hypot(dy);
                if dist < min_sep {
                    if dist < 1e-3 {
                        let a = sim.cars[i].angle + ((i + j) as f64) * 1.15;
                        dx = a.cos();
                        dy = a.sin();
                    } else {
                        dx /= dist;
                        dy /= dist;
                    }
                    let push = (min_sep - dist) * 0.5;
                    marker_pos[i].0 -= dx * push;
                    marker_pos[i].1 -= dy * push;
                    marker_pos[j].0 += dx * push;
                    marker_pos[j].1 += dy * push;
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
            let sz = if c.is_player { 6.2 } else { 4.8 };
            let dir_x = c.angle.cos();
            let dir_y = c.angle.sin();
            let perp_x = -dir_y;
            let perp_y = dir_x;
            let mut tri = BezPath::new();
            tri.move_to((cx + dir_x * sz, cy + dir_y * sz));
            tri.line_to((cx - dir_x * sz * 0.7 + perp_x * sz * 0.65, cy - dir_y * sz * 0.7 + perp_y * sz * 0.65));
            tri.line_to((cx - dir_x * sz * 0.35, cy - dir_y * sz * 0.35));
            tri.line_to((cx - dir_x * sz * 0.7 - perp_x * sz * 0.65, cy - dir_y * sz * 0.7 - perp_y * sz * 0.65));
            tri.close_path();

            let fill = if c.is_player {
                ACCENT_AMBER
            } else {
                Color::from_rgb8(0xd0, 0xd5, 0xdd)
            };
            painter.fill(&tri, fill).draw();
            painter
                .stroke(
                    &tri,
                    &Stroke::new(if c.is_player { 1.4 } else { 1.0 }),
                    if c.is_player { Color::WHITE } else { BG_WELL },
                )
                .draw();
        }
    }
}

fn draw_pedal_bar<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    frac: f64,
    fill_color: Color,
) {
    let clamped = frac.clamp(0.0, 1.0);
    // Recessed vertical trough
    painter
        .fill(Rect::new(x, y, x + w, y + h), Color::from_rgb8(0x07, 0x08, 0x0a))
        .draw();
    painter
        .stroke(Rect::new(x, y, x + w, y + h), &Stroke::new(1.0), BORDER_HAIRLINE)
        .draw();
    // 50% calibration side tick
    let mid_y = y + h * 0.5;
    painter
        .stroke(
            Line::new((x - 1.5, mid_y), (x + w + 1.5, mid_y)),
            &Stroke::new(0.8),
            Color::from_rgba8(255, 255, 255, 48),
        )
        .draw();

    const SEGMENTS: usize = 14;
    let inner_h = h - 3.0;
    let seg_h = inner_h / SEGMENTS as f64;
    let active_segs = ((clamped * SEGMENTS as f64).round() as usize).min(SEGMENTS);
    for s in 0..SEGMENTS {
        let sy1 = y + h - 1.5 - (s as f64) * seg_h;
        let sy0 = sy1 - (seg_h - 1.4);
        let col = if s < active_segs {
            if s + 1 == active_segs {
                // Bright leading peak segment cap
                Color::from_rgba8(255, 255, 255, 235)
            } else {
                fill_color
            }
        } else {
            Color::from_rgba8(255, 255, 255, 16)
        };
        painter.fill(Rect::new(x + 1.2, sy0, x + w - 1.2, sy1), col).draw();
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_assist_stencil<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    label: &str,
    armed: bool,
    active: bool,
    sc_f: f32,
) {
    let fg = if active {
        Color::from_rgb8(0x0b, 0x0c, 0x0e)
    } else if armed {
        ACCENT_XENON
    } else {
        Color::from_rgb8(0x46, 0x4c, 0x58)
    };
    let bg = if active {
        ACCENT_AMBER
    } else if armed {
        Color::from_rgb8(0x16, 0x19, 0x20)
    } else {
        Color::from_rgb8(0x0b, 0x0c, 0x0f)
    };
    let border = if active {
        Color::WHITE
    } else if armed {
        Color::from_rgba8(220, 232, 255, 120)
    } else {
        Color::from_rgba8(255, 255, 255, 20)
    };
    let r = RoundedRect::new(x, y, x + w, y + h, 1.5);
    if active {
        painter
            .fill(
                RoundedRect::new(x - 1.0, y - 1.0, x + w + 1.0, y + h + 1.0, 2.0),
                Color::from_rgba8(255, 176, 0, 75),
            )
            .draw();
    }
    painter.fill(r, bg).draw();
    painter.stroke(r, &Stroke::new(1.0), border).draw();
    // Top micro status slit inside lens
    let slit_col = if active {
        Color::from_rgb8(0x0b, 0x0c, 0x0e)
    } else if armed {
        ACCENT_AMBER
    } else {
        Color::from_rgba8(255, 255, 255, 16)
    };
    painter
        .fill(Rect::new(x + 4.0, y + 1.8, x + w - 4.0, y + 2.8), slit_col)
        .draw();

    draw_text(
        painter,
        font_cx,
        layout_cx,
        label,
        x + w * 0.5,
        y + h - 3.3 * f64::from(sc_f),
        7.8 * sc_f,
        FontWeight::EXTRA_BOLD,
        fg,
        TextAlign::Center,
        FontKind::Mono,
    );
}

const STEER_VISUAL_LOCK_DEG: f64 = 270.0;

/// Maps normalized `player.steer` (`[-1, +1]`, positive = right turn per `input.right - input.left`)
/// to screen-space wheel angle in radians (positive = clockwise right, negative = CCW left).
fn steer_wheel_rotation_rad(steer: f64) -> f64 {
    steer.clamp(-1.0, 1.0) * STEER_VISUAL_LOCK_DEG.to_radians()
}

/// Formats normalized steering input into the compact VFD readout (`0° CTR`, `L 135°`, `R 210°`).
fn format_steer_readout(steer: f64) -> String {
    let clamped = steer.clamp(-1.0, 1.0);
    let deg = (clamped.abs() * STEER_VISUAL_LOCK_DEG).round() as i32;
    if deg <= 2 {
        "0° CTR".to_string()
    } else if clamped < 0.0 {
        format!("L {deg}°")
    } else {
        format!("R {deg}°")
    }
}

/// Renders the Left-Dock Satellite Steering Pod (88x134 scaled) beside the tachometer housing.
#[allow(clippy::too_many_arguments)]
fn draw_steering_pod<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    pod_x: f64,
    pod_y: f64,
    pod_w: f64,
    pod_h: f64,
    sc: f64,
    sc_f: f32,
    steer: f64,
) {
    let clamped = steer.clamp(-1.0, 1.0);
    let abs_steer = clamped.abs();
    let near_lock = abs_steer >= 0.80;
    let accent = if near_lock { TELEM_REDLINE } else { ACCENT_AMBER };

    draw_chamfered_plate(
        painter,
        pod_x,
        pod_y,
        pod_w,
        pod_h,
        11.0 * sc,
        Color::from_rgba8(14, 16, 20, 244),
        Color::from_rgba8(255, 255, 255, 48),
        Color::from_rgba8(0, 0, 0, 235),
        true,
    );

    // Matching top-left amber telemetry keyline notch
    painter
        .fill(
            Rect::new(pod_x + 12.0 * sc, pod_y + 1.0, pod_x + 42.0 * sc, pod_y + 3.0),
            ACCENT_AMBER,
        )
        .draw();

    let cx = pod_x + pod_w * 0.5;
    let cy = pod_y + 56.0 * sc;

    draw_text(
        painter,
        font_cx,
        layout_cx,
        "STEER",
        cx,
        pod_y + 13.0 * sc,
        8.0 * sc_f,
        FontWeight::EXTRA_BOLD,
        TEXT_SECONDARY,
        TextAlign::Center,
        FontKind::Mono,
    );

    // Recessed circular dial dish
    let dish_r = 34.0 * sc;
    painter
        .fill(Circle::new((cx, cy), dish_r), Color::from_rgb8(0x0b, 0x0d, 0x10))
        .draw();
    painter
        .stroke(
            Circle::new((cx, cy), dish_r),
            &Stroke::new(1.2 * sc),
            Color::from_rgba8(200, 214, 232, 55),
        )
        .draw();

    // 270° bidirectional lock-sweep track + end ticks + 12-o'clock TDC pip
    let arc_r = 31.2 * sc;
    painter
        .stroke(
            Arc::new(
                Point::new(cx, cy),
                Vec2::new(arc_r, arc_r),
                0.75 * PI,
                1.5 * PI,
                0.0,
            ),
            &Stroke::new(3.0 * sc).with_caps(Cap::Butt),
            Color::from_rgba8(48, 55, 68, 215),
        )
        .draw();
    for deg in [135.0_f64, 45.0] {
        let a = deg.to_radians();
        let (sa, ca) = a.sin_cos();
        painter
            .stroke(
                Line::new(
                    (cx + ca * (arc_r - 2.0 * sc), cy + sa * (arc_r - 2.0 * sc)),
                    (cx + ca * (arc_r + 2.2 * sc), cy + sa * (arc_r + 2.2 * sc)),
                ),
                &Stroke::new(1.2 * sc),
                Color::from_rgba8(140, 154, 174, 170),
            )
            .draw();
    }
    if abs_steer > 0.01 {
        let sweep = clamped * (0.75 * PI);
        painter
            .stroke(
                Arc::new(
                    Point::new(cx, cy),
                    Vec2::new(arc_r, arc_r),
                    -0.5 * PI,
                    sweep,
                    0.0,
                ),
                &Stroke::new(3.0 * sc).with_caps(Cap::Butt),
                accent,
            )
            .draw();
    }
    painter
        .stroke(
            Line::new(
                (cx, cy - arc_r - 2.2 * sc),
                (cx, cy - arc_r + 2.6 * sc),
            ),
            &Stroke::new(1.4 * sc),
            TEXT_PRIMARY,
        )
        .draw();

    // Sculpted 3-spoke motorsport wheel rotated by live steering angle
    let rot = steer_wheel_rotation_rad(steer);
    let (sr, cr) = rot.sin_cos();
    let rot_pt = |lx: f64, ly: f64| -> (f64, f64) { (cx + lx * cr - ly * sr, cy + lx * sr + ly * cr) };
    let wheel_r = 25.0 * sc;
    let rim_w = 5.0 * sc;

    // Wheel drop shadow
    painter
        .stroke(
            Circle::new((cx, cy + 1.5 * sc), wheel_r),
            &Stroke::new(rim_w + 1.5 * sc),
            Color::from_rgba8(0, 0, 0, 150),
        )
        .draw();

    // Brushed titanium 3-spoke Y-frame (left, right, bottom)
    let rim_inner = wheel_r - rim_w * 0.35;
    let spokes: [[(f64, f64); 4]; 3] = [
        [
            (-rim_inner, -wheel_r * 0.14),
            (-wheel_r * 0.22, -wheel_r * 0.19),
            (-wheel_r * 0.22, wheel_r * 0.19),
            (-rim_inner, wheel_r * 0.12),
        ],
        [
            (rim_inner, -wheel_r * 0.14),
            (wheel_r * 0.22, -wheel_r * 0.19),
            (wheel_r * 0.22, wheel_r * 0.19),
            (rim_inner, wheel_r * 0.12),
        ],
        [
            (-wheel_r * 0.19, wheel_r * 0.20),
            (wheel_r * 0.19, wheel_r * 0.20),
            (wheel_r * 0.13, rim_inner),
            (-wheel_r * 0.13, rim_inner),
        ],
    ];
    for pts in spokes {
        let mut poly = BezPath::new();
        poly.move_to(rot_pt(pts[0].0, pts[0].1));
        for p in &pts[1..] {
            poly.line_to(rot_pt(p.0, p.1));
        }
        poly.close_path();
        painter.fill(&poly, Color::from_rgb8(0x2e, 0x34, 0x3e)).draw();
        painter
            .stroke(&poly, &Stroke::new(0.8 * sc), Color::from_rgb8(0x16, 0x19, 0x1f))
            .draw();
        painter
            .stroke(
                Line::new(rot_pt(pts[0].0, pts[0].1), rot_pt(pts[1].0, pts[1].1)),
                &Stroke::new(0.9 * sc),
                Color::from_rgb8(0x5c, 0x66, 0x78),
            )
            .draw();
    }

    // Layered cylindrical leather rim
    painter
        .stroke(
            Circle::new((cx, cy), wheel_r),
            &Stroke::new(rim_w),
            Color::from_rgb8(0x12, 0x15, 0x1a),
        )
        .draw();
    painter
        .stroke(
            Circle::new((cx, cy), wheel_r - rim_w * 0.08),
            &Stroke::new(rim_w * 0.68),
            Color::from_rgb8(0x36, 0x3c, 0x46),
        )
        .draw();
    painter
        .stroke(
            Circle::new((cx, cy), wheel_r - rim_w * 0.18),
            &Stroke::new(rim_w * 0.24),
            Color::from_rgba8(96, 106, 122, 185),
        )
        .draw();

    // 10 & 2 o'clock grip bolsters
    let bolster_r = wheel_r - rim_w * 0.12;
    let bolster_sweep = 22.0_f64.to_radians();
    for local_start in [-156.0_f64, -46.0] {
        painter
            .stroke(
                Arc::new(
                    Point::new(cx, cy),
                    Vec2::new(bolster_r, bolster_r),
                    rot + local_start.to_radians(),
                    bolster_sweep,
                    0.0,
                ),
                &Stroke::new(rim_w * 0.45).with_caps(Cap::Round),
                Color::from_rgb8(0x48, 0x50, 0x5d),
            )
            .draw();
    }

    // 12 o'clock crimson TDC stripe + GT4-inspired 3/6/9 ice-blue reference bands
    let r_in = wheel_r - rim_w * 0.48;
    let r_out = wheel_r + rim_w * 0.48;
    let draw_rim_band = |painter: &mut Painter<'_, S>, local_a: f64, width: f64, col: Color| {
        let (sa, ca) = (local_a + rot).sin_cos();
        painter
            .stroke(
                Line::new((cx + ca * r_in, cy + sa * r_in), (cx + ca * r_out, cy + sa * r_out)),
                &Stroke::new(width).with_caps(Cap::Butt),
                col,
            )
            .draw();
    };
    draw_rim_band(painter, -0.5 * PI, 3.2 * sc, TELEM_REDLINE);
    draw_rim_band(painter, -0.5 * PI, 1.1 * sc, Color::from_rgba8(255, 145, 150, 220));
    let band_blue = Color::from_rgb8(0x82, 0xb2, 0xee);
    draw_rim_band(painter, 0.0, 2.0 * sc, band_blue);
    draw_rim_band(painter, 0.5 * PI, 2.0 * sc, band_blue);
    draw_rim_band(painter, PI, 2.0 * sc, band_blue);

    // Center horn boss & amber alignment pin
    let hub_r = 8.0 * sc;
    painter
        .fill(Circle::new((cx, cy), hub_r), Color::from_rgb8(0x16, 0x19, 0x1f))
        .draw();
    painter
        .stroke(
            Circle::new((cx, cy), hub_r),
            &Stroke::new(1.1 * sc),
            Color::from_rgb8(0x6c, 0x78, 0x8a),
        )
        .draw();
    painter
        .fill(Circle::new((cx, cy), 4.8 * sc), Color::from_rgb8(0x0c, 0x0e, 0x12))
        .draw();
    painter.fill(Circle::new((cx, cy), 1.6 * sc), ACCENT_AMBER).draw();

    // Bottom recessed VFD steer angle pill
    let pill_w = 68.0 * sc;
    let pill_h = 20.0 * sc;
    let px0 = cx - pill_w * 0.5;
    let py0 = pod_y + pod_h - 29.0 * sc;
    let pill_rect = RoundedRect::new(px0, py0, px0 + pill_w, py0 + pill_h, 3.0 * sc);
    painter
        .fill(pill_rect, Color::from_rgb8(0x09, 0x0b, 0x0e))
        .draw();
    painter
        .stroke(pill_rect, &Stroke::new(1.0 * sc), BORDER_HAIRLINE)
        .draw();

    let readout = format_steer_readout(steer);
    let readout_col = if abs_steer * STEER_VISUAL_LOCK_DEG <= 2.0 {
        TEXT_MUTED
    } else {
        accent
    };
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &readout,
        cx,
        py0 + pill_h * 0.5 + 3.2 * sc,
        9.8 * sc_f,
        FontWeight::EXTRA_BOLD,
        readout_col,
        TextAlign::Center,
        FontKind::Mono,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_unified_cluster<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    sim: &WeekendSim,
    player: &CarState,
    player_gear: &RunningGear,
    vw: f64,
    vh: f64,
    lab_mode: bool,
) {
    // Machined Asymmetric Instrument Cluster (308x134 standard; 286x124 compact on <760px viewports).
    let sc: f64 = if vw < 760.0 { 286.0 / 308.0 } else { 1.0 };
    let sc_f: f32 = sc as f32;
    let cl_w = (308.0 * sc).round();
    let cl_h = (134.0 * sc).round();
    let cl_x = (vw - cl_w - 16.0).max(8.0);
    let cl_y = if lab_mode {
        vh - cl_h - 14.0
    } else {
        vh - cl_h - 40.0
    };

    // Option A: Left-Dock Satellite Steering Pod (88x134 docked 6px left of Brake bar)
    let pod_w = (88.0 * sc).round();
    let pod_gap = (6.0 * sc).round();
    let pod_x = cl_x - pod_gap - pod_w;
    if pod_x >= 8.0 {
        draw_steering_pod(
            painter,
            font_cx,
            layout_cx,
            pod_x,
            cl_y,
            pod_w,
            cl_h,
            sc,
            sc_f,
            player.steer,
        );
    }

    draw_chamfered_plate(
        painter,
        cl_x,
        cl_y,
        cl_w,
        cl_h,
        11.0 * sc,
        Color::from_rgba8(14, 16, 20, 244),
        Color::from_rgba8(255, 255, 255, 48),
        Color::from_rgba8(0, 0, 0, 235),
        true,
    );

    // Subtle machined inner metallic frame rim & amber telemetry keyline notch at top-left
    painter
        .fill(
            Rect::new(cl_x + 12.0 * sc, cl_y + 1.0, cl_x + 42.0 * sc, cl_y + 3.0),
            ACCENT_AMBER,
        )
        .draw();

    // Brushed interior divider separating Analog/VFD Left Bay from Enthusia VGS Right Bay
    let div_x = cl_x + 190.0 * sc;
    painter
        .stroke(
            Line::new((div_x, cl_y + 9.0 * sc), (div_x, cl_y + cl_h - 9.0 * sc)),
            &Stroke::new(1.0),
            BORDER_HAIRLINE,
        )
        .draw();

    // --- 1. Flanking Segmented Pedal Meters (Brake left, Throttle right) ---
    let pedal_y = cl_y + 13.0 * sc;
    let pedal_h = 88.0 * sc;
    let b_x = cl_x + 9.0 * sc;
    draw_pedal_bar(
        painter,
        b_x,
        pedal_y,
        7.0 * sc,
        pedal_h,
        player.brake,
        TELEM_REDLINE,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "B",
        b_x + 3.5 * sc,
        pedal_y + pedal_h + 11.5 * sc,
        8.0 * sc_f,
        FontWeight::EXTRA_BOLD,
        if player.brake > 0.05 { TELEM_REDLINE } else { TEXT_SECONDARY },
        TextAlign::Center,
        FontKind::Mono,
    );

    let t_x = div_x - 16.0 * sc;
    draw_pedal_bar(
        painter,
        t_x,
        pedal_y,
        7.0 * sc,
        pedal_h,
        player.throttle,
        TELEM_OPTIMAL,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "T",
        t_x + 3.5 * sc,
        pedal_y + pedal_h + 11.5 * sc,
        8.0 * sc_f,
        FontWeight::EXTRA_BOLD,
        if player.throttle > 0.05 { TELEM_OPTIMAL } else { TEXT_SECONDARY },
        TextAlign::Center,
        FontKind::Mono,
    );

    // --- 2. Open-Cutout 215° Chrono Tachometer (145° -> 360°, zero numeral/LCD/tail overlap) ---
    let t_cx = cl_x + 76.0 * sc;
    let t_cy = cl_y + 60.0 * sc;
    let t_r = 46.5 * sc;
    let start_a = PI * (145.0 / 180.0); // lower-left (0 RPM clear left of LCD)
    let sweep_a = PI * (215.0 / 180.0); // terminates at 360° (horizontal right, clear above LCD)
    let redline_rpm = player_gear.redline_rpm.max(2000.0);
    let max_k = (redline_rpm / 1000.0).ceil().clamp(9.0, 12.0);
    let max_dial_rpm = max_k * 1000.0;
    let red_start_k = (redline_rpm / 1000.0 - 0.5).clamp(6.5, max_k - 1.0);
    let red_start_frac = (red_start_k / max_k).clamp(0.0, 1.0);
    let rpm_frac = (player.dynamics.rpm / max_dial_rpm).clamp(0.0, 1.0);
    let near_shift = player.dynamics.rpm >= redline_rpm * 0.88;

    // Recessed circular dial bowl (layered concentric carbon dish + outer metallic bezel)
    painter
        .fill(
            Circle::new((t_cx, t_cy), t_r + 5.0 * sc),
            Color::from_rgb8(0x0b, 0x0d, 0x10),
        )
        .draw();
    painter
        .fill(
            Circle::new((t_cx, t_cy), t_r - 2.0 * sc),
            Color::from_rgb8(0x10, 0x13, 0x18),
        )
        .draw();
    painter
        .stroke(
            Arc::new(
                Point::new(t_cx, t_cy),
                Vec2::new(t_r + 4.5 * sc, t_r + 4.5 * sc),
                start_a - 0.04,
                sweep_a + 0.08,
                0.0,
            ),
            &Stroke::new(1.5 * sc),
            Color::from_rgba8(200, 214, 232, 65),
        )
        .draw();
    // Subtle top-left crystal specular arc
    painter
        .stroke(
            Arc::new(
                Point::new(t_cx, t_cy),
                Vec2::new(t_r + 1.5 * sc, t_r + 1.5 * sc),
                PI * 1.05,
                PI * 0.42,
                0.0,
            ),
            &Stroke::new(1.2 * sc),
            Color::from_rgba8(255, 255, 255, 28),
        )
        .draw();

    // Dark recessed scale track groove
    painter
        .stroke(
            Arc::new(
                Point::new(t_cx, t_cy),
                Vec2::new(t_r - 1.5 * sc, t_r - 1.5 * sc),
                start_a,
                sweep_a,
                0.0,
            ),
            &Stroke::new(5.0 * sc),
            Color::from_rgba8(255, 255, 255, 16),
        )
        .draw();

    // Redline radial zone glow + crisp rim band
    painter
        .stroke(
            Arc::new(
                Point::new(t_cx, t_cy),
                Vec2::new(t_r - 2.0 * sc, t_r - 2.0 * sc),
                start_a + sweep_a * red_start_frac,
                sweep_a * (1.0 - red_start_frac),
                0.0,
            ),
            &Stroke::new(6.0 * sc),
            Color::from_rgba8(230, 46, 58, 75),
        )
        .draw();
    painter
        .stroke(
            Arc::new(
                Point::new(t_cx, t_cy),
                Vec2::new(t_r, t_r),
                start_a + sweep_a * red_start_frac,
                sweep_a * (1.0 - red_start_frac),
                0.0,
            ),
            &Stroke::new(2.2 * sc),
            TELEM_REDLINE,
        )
        .draw();

    // Luminous swept RPM ribbon trailing needle (MCLA/MC3 inspired progressive ribbon)
    if rpm_frac > 0.005 {
        let normal_end = rpm_frac.min(red_start_frac);
        if normal_end > 0.0 {
            painter
                .stroke(
                    Arc::new(
                        Point::new(t_cx, t_cy),
                        Vec2::new(t_r - 2.0 * sc, t_r - 2.0 * sc),
                        start_a,
                        sweep_a * normal_end,
                        0.0,
                    ),
                    &Stroke::new(5.5 * sc),
                    Color::from_rgba8(255, 176, 0, 56),
                )
                .draw();
            painter
                .stroke(
                    Arc::new(
                        Point::new(t_cx, t_cy),
                        Vec2::new(t_r, t_r),
                        start_a,
                        sweep_a * normal_end,
                        0.0,
                    ),
                    &Stroke::new(2.0 * sc),
                    ACCENT_AMBER,
                )
                .draw();
        }
        if rpm_frac > red_start_frac {
            painter
                .stroke(
                    Arc::new(
                        Point::new(t_cx, t_cy),
                        Vec2::new(t_r - 2.0 * sc, t_r - 2.0 * sc),
                        start_a + sweep_a * red_start_frac,
                        sweep_a * (rpm_frac - red_start_frac),
                        0.0,
                    ),
                    &Stroke::new(6.0 * sc),
                    Color::from_rgba8(230, 46, 58, 130),
                )
                .draw();
            painter
                .stroke(
                    Arc::new(
                        Point::new(t_cx, t_cy),
                        Vec2::new(t_r, t_r),
                        start_a + sweep_a * red_start_frac,
                        sweep_a * (rpm_frac - red_start_frac),
                        0.0,
                    ),
                    &Stroke::new(2.5 * sc),
                    Color::from_rgb8(0xff, 0x52, 0x5c),
                )
                .draw();
        }
    }

    // Calibrated major (1000 RPM) & minor (500 RPM) radial ticks + clean numerals inside cut arc
    let total_half_steps = (max_k as i32) * 2;
    for step in 0..=total_half_steps {
        let k_val = f64::from(step) * 0.5;
        let frac = (k_val / max_k).clamp(0.0, 1.0);
        let ang = start_a + sweep_a * frac;
        let is_major = step % 2 == 0;
        let is_red = k_val >= red_start_k;
        let lit = rpm_frac >= frac - 0.01;
        let r_in = if is_major { t_r - 7.5 * sc } else { t_r - 4.0 * sc };
        let r_out = t_r + 1.2 * sc;
        let tick_col = if is_red {
            TELEM_REDLINE
        } else if is_major && lit {
            ACCENT_AMBER
        } else if is_major {
            TEXT_PRIMARY
        } else {
            TEXT_MUTED
        };
        painter
            .stroke(
                Line::new(
                    (t_cx + ang.cos() * r_in, t_cy + ang.sin() * r_in),
                    (t_cx + ang.cos() * r_out, t_cy + ang.sin() * r_out),
                ),
                &Stroke::new((if is_major { 1.7 } else { 0.9 }) * sc),
                tick_col,
            )
            .draw();

        if is_major {
            let num_r = t_r - 13.5 * sc;
            draw_text(
                painter,
                font_cx,
                layout_cx,
                &format!("{}", step / 2),
                t_cx + ang.cos() * num_r,
                t_cy + ang.sin() * num_r + 2.8 * sc,
                7.6 * sc_f,
                FontWeight::EXTRA_BOLD,
                if is_red {
                    Color::from_rgb8(0xff, 0x62, 0x6b)
                } else if lit {
                    TEXT_PRIMARY
                } else {
                    TEXT_SECONDARY
                },
                TextAlign::Center,
                FontKind::Mono,
            );
        }
    }

    // Dial engraving below 12 o'clock (clear of center hub & LCD)
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "x1000 r/min",
        t_cx,
        t_cy - 16.5 * sc,
        6.2 * sc_f,
        FontWeight::BOLD,
        TEXT_DIM,
        TextAlign::Center,
        FontKind::Mono,
    );

    // Recessed Curved 7-LED Progressive Shift-Light Pod along upper-right dial shoulder
    let lr = t_r + 7.5 * sc;
    let pod_start = PI * (294.0 / 180.0);
    let pod_sweep = PI * (58.0 / 180.0);
    painter
        .stroke(
            Arc::new(
                Point::new(t_cx, t_cy),
                Vec2::new(lr, lr),
                pod_start,
                pod_sweep,
                0.0,
            ),
            &Stroke::new(9.6 * sc).with_caps(Cap::Round),
            Color::from_rgb8(0x2c, 0x32, 0x3d),
        )
        .draw();
    painter
        .stroke(
            Arc::new(
                Point::new(t_cx, t_cy),
                Vec2::new(lr, lr),
                pod_start,
                pod_sweep,
                0.0,
            ),
            &Stroke::new(7.4 * sc).with_caps(Cap::Round),
            Color::from_rgb8(0x07, 0x09, 0x0c),
        )
        .draw();

    let shift_flash = (sim.race_time * 16.0).sin() > -0.15;
    let red_ratio = (player.dynamics.rpm / redline_rpm).clamp(0.0, 1.15);
    for led_idx in 0..7 {
        let led_ang = PI * ((296.0 + f64::from(led_idx) * 9.0) / 180.0);
        let lx = t_cx + led_ang.cos() * lr;
        let ly = t_cy + led_ang.sin() * lr;
        let thresh = 0.70 + f64::from(led_idx) * 0.042;
        let active_led = red_ratio >= thresh && (red_ratio < 0.95 || shift_flash || led_idx < 5);
        let on_col = match led_idx {
            0..=1 => TELEM_OPTIMAL,
            2..=4 => ACCENT_AMBER,
            _ => TELEM_REDLINE,
        };
        let fill_c = if active_led {
            on_col
        } else {
            Color::from_rgb8(0x28, 0x2e, 0x38)
        };
        if active_led {
            painter
                .fill(Circle::new((lx, ly), 3.8 * sc), on_col.with_alpha(0.40))
                .draw();
        }
        painter.fill(Circle::new((lx, ly), 2.1 * sc), fill_c).draw();
        painter
            .stroke(
                Circle::new((lx, ly), 2.1 * sc),
                &Stroke::new(0.75),
                if active_led {
                    Color::WHITE
                } else {
                    Color::from_rgba8(255, 255, 255, 54)
                },
            )
            .draw();
    }

    // --- 3. Sunken Dual-Cell VFD Digital Gear & Speed Core (clean bottom-right cutout) ---
    let lcd_x = cl_x + 74.0 * sc;
    let lcd_y = cl_y + 79.0 * sc;
    let lcd_w = 91.0 * sc;
    let lcd_h = 39.0 * sc;
    let lcd_rect = RoundedRect::new(lcd_x, lcd_y, lcd_x + lcd_w, lcd_y + lcd_h, 2.0);
    // Recessed smoked glass LCD pocket
    painter
        .fill(lcd_rect, Color::from_rgba8(9, 11, 14, 248))
        .draw();
    painter
        .fill(
            Rect::new(lcd_x + 1.0, lcd_y + 1.0, lcd_x + lcd_w - 1.0, lcd_y + 16.0 * sc),
            Color::from_rgba8(255, 255, 255, 9),
        )
        .draw();
    painter
        .stroke(
            lcd_rect,
            &Stroke::new(1.1),
            if near_shift {
                Color::from_rgba8(230, 46, 58, 195)
            } else {
                Color::from_rgba8(255, 176, 0, 145)
            },
        )
        .draw();

    let gear_str = if player.dynamics.reverse_selected {
        "R".to_string()
    } else if player_gear.cvt.is_some() || player_gear.hybrid.is_some() {
        "D".to_string()
    } else if player.dynamics.gear == 0 {
        "N".to_string()
    } else {
        player.dynamics.gear.to_string()
    };
    let kmh = (player.speed * KMH_PER_UNIT).round() as i32;

    // Left Gear Monolith Block (shifts urgent crimson near redline)
    let gear_bg = if near_shift { TELEM_REDLINE } else { ACCENT_AMBER };
    let gear_fg = if near_shift {
        Color::WHITE
    } else {
        Color::from_rgb8(0x0b, 0x0c, 0x0e)
    };
    let g_box = RoundedRect::new(
        lcd_x + 3.5 * sc,
        lcd_y + 3.5 * sc,
        lcd_x + 30.5 * sc,
        lcd_y + lcd_h - 3.5 * sc,
        1.5,
    );
    painter.fill(g_box, gear_bg).draw();
    draw_text_skewed(
        painter,
        font_cx,
        layout_cx,
        &gear_str,
        lcd_x + 17.0 * sc,
        lcd_y + 28.5 * sc,
        24.5 * sc_f,
        FontWeight::BLACK,
        gear_fg,
        None,
        TextAlign::Center,
        FontKind::Display,
        -8.0,
    );

    // Subtle VFD ghost "888" segments behind active km/h digits
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "888",
        lcd_x + lcd_w - 6.0 * sc,
        lcd_y + 26.5 * sc,
        24.0 * sc_f,
        FontWeight::BLACK,
        Color::from_rgba8(255, 176, 0, 18),
        TextAlign::Right,
        FontKind::Mono,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!("{kmh:>3}"),
        lcd_x + lcd_w - 6.0 * sc,
        lcd_y + 26.5 * sc,
        24.0 * sc_f,
        FontWeight::BLACK,
        TEXT_PRIMARY,
        TextAlign::Right,
        FontKind::Mono,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "KM/H",
        lcd_x + lcd_w - 6.0 * sc,
        lcd_y + 36.8 * sc,
        7.5 * sc_f,
        FontWeight::EXTRA_BOLD,
        ACCENT_AMBER,
        TextAlign::Right,
        FontKind::Mono,
    );

    // Sculpted Tapered Racing Needle + 3-Ring Machined Center Hub (drawn AFTER dial & rim)
    let needle_ang = start_a + sweep_a * rpm_frac;
    let dir = Vec2::new(needle_ang.cos(), needle_ang.sin());
    let perp = Vec2::new(-dir.y, dir.x);
    let tail = -5.5 * sc;
    let tip = t_r - 2.2 * sc;
    let w_tail = 2.4 * sc;
    let w_tip = 0.65 * sc;

    let make_needle = |dx: f64, dy: f64| {
        let c = Vec2::new(t_cx + dx, t_cy + dy);
        let p0 = c + dir * tail + perp * w_tail;
        let p1 = c + dir * tip + perp * w_tip;
        let p2 = c + dir * tip - perp * w_tip;
        let p3 = c + dir * tail - perp * w_tail;
        let mut path = BezPath::new();
        path.move_to((p0.x, p0.y));
        path.line_to((p1.x, p1.y));
        path.line_to((p2.x, p2.y));
        path.line_to((p3.x, p3.y));
        path.close_path();
        path
    };

    // Drop shadow
    painter
        .fill(make_needle(1.5 * sc, 2.0 * sc), Color::from_rgba8(0, 0, 0, 165))
        .draw();
    let needle_body_col = if near_shift {
        TELEM_REDLINE
    } else {
        ACCENT_AMBER
    };
    painter.fill(make_needle(0.0, 0.0), needle_body_col).draw();
    // Fine luminous xenon spine down center of needle
    painter
        .stroke(
            Line::new(
                (t_cx + dir.x * (5.0 * sc), t_cy + dir.y * (5.0 * sc)),
                (t_cx + dir.x * (tip - 0.5 * sc), t_cy + dir.y * (tip - 0.5 * sc)),
            ),
            &Stroke::new(1.1 * sc).with_caps(Cap::Round),
            Color::WHITE,
        )
        .draw();
    // 3-ring machined aluminum center hub
    painter
        .fill(Circle::new((t_cx, t_cy), 6.2 * sc), Color::from_rgb8(0x1b, 0x1e, 0x25))
        .draw();
    painter
        .stroke(
            Circle::new((t_cx, t_cy), 5.6 * sc),
            &Stroke::new(1.4 * sc),
            Color::from_rgb8(0xd4, 0xdc, 0xe8),
        )
        .draw();
    painter
        .fill(Circle::new((t_cx, t_cy), 2.3 * sc), Color::from_rgb8(0x0b, 0x0d, 0x10))
        .draw();

    // --- 4. Right Bay: Enthusia VGS 4-Corner Chassis + Calibrated G-Bullseye + Stencil Assist Lenses ---
    let d = &player.dynamics;
    let rx = div_x + 7.0 * sc;
    let ry = cl_y + 10.0 * sc;
    // Subtle chassis axle & spine linkage connecting the 4 corners
    let strut_col = Color::from_rgb8(0x28, 0x2e, 0x3a);
    let axle_cx = rx + 22.0 * sc;
    let front_ay = ry + 14.5 * sc;
    let rear_ay = ry + 47.5 * sc;
    painter
        .stroke(
            Line::new((rx + 12.0 * sc, front_ay), (rx + 32.0 * sc, front_ay)),
            &Stroke::new(1.5),
            strut_col,
        )
        .draw();
    painter
        .stroke(
            Line::new((rx + 12.0 * sc, rear_ay), (rx + 32.0 * sc, rear_ay)),
            &Stroke::new(1.5),
            strut_col,
        )
        .draw();
    painter
        .stroke(
            Line::new((axle_cx, front_ay), (axle_cx, rear_ay)),
            &Stroke::new(1.5),
            strut_col,
        )
        .draw();
    painter
        .fill(
            Circle::new((axle_cx, (front_ay + rear_ay) * 0.5), 2.0 * sc),
            Color::from_rgb8(0x4a, 0x52, 0x64),
        )
        .draw();
    // Sim wheels: [0: FR, 1: FL, 2: RR, 3: RL] -> render [FL, FR, RL, RR]
    let corner_layout = [
        (1usize, rx + 6.0 * sc, ry + 3.0 * sc, rx + 1.0 * sc),   // FL
        (0usize, rx + 26.0 * sc, ry + 3.0 * sc, rx + 40.0 * sc), // FR
        (3usize, rx + 6.0 * sc, ry + 36.0 * sc, rx + 1.0 * sc),  // RL
        (2usize, rx + 26.0 * sc, ry + 36.0 * sc, rx + 40.0 * sc), // RR
    ];
    let mut max_temp = 0.0_f64;
    for (wi, tx, ty, sx_bar) in corner_layout {
        let w = d.wheels[wi];
        let temp = if w.temp_c > 1.0 { w.temp_c } else { 35.0 };
        max_temp = max_temp.max(temp);
        let t_col = tire_temp_color(temp);

        let tw = 12.5 * sc;
        let th = 23.0 * sc;
        let t_rect = RoundedRect::new(tx, ty, tx + tw, ty + th, 1.5);
        painter.fill(t_rect, t_col).draw();
        // Top highlight rim + subtle recessed tread grooves
        painter
            .fill(
                Rect::new(tx + 1.5, ty + 1.5, tx + tw - 1.5, ty + 3.5),
                Color::from_rgba8(255, 255, 255, 70),
            )
            .draw();
        let groove_c = Color::from_rgba8(10, 11, 13, 145);
        for gy in [ty + 6.0 * sc, ty + 11.5 * sc, ty + 17.0 * sc] {
            painter
                .stroke(
                    Line::new((tx + 2.0, gy), (tx + tw - 2.0, gy)),
                    &Stroke::new(1.0),
                    groove_c,
                )
                .draw();
        }
        let border_c = if w.locked {
            TELEM_REDLINE
        } else if w.abs_active {
            ACCENT_AMBER
        } else {
            Color::from_rgba8(255, 255, 255, 130)
        };
        painter.stroke(t_rect, &Stroke::new(1.0), border_c).draw();

        // Flanking 3.2px vertical suspension compression + load meter
        let s_rect = Rect::new(sx_bar, ty, sx_bar + 3.2 * sc, ty + th);
        painter.fill(s_rect, BG_WELL).draw();
        let comp = ((w.susp_travel_m / 0.08).clamp(0.0, 1.0)) * th;
        if comp > 0.5 {
            painter
                .fill(
                    Rect::new(sx_bar, ty + th - comp, sx_bar + 3.2 * sc, ty + th),
                    if comp > th * 0.78 {
                        ACCENT_AMBER
                    } else {
                        ACCENT_XENON
                    },
                )
                .draw();
        }
    }

    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!("{max_temp:.0}°C"),
        rx + 22.0 * sc,
        ry + 73.0 * sc,
        9.0 * sc_f,
        FontWeight::BOLD,
        tire_temp_color(max_temp),
        TextAlign::Center,
        FontKind::Mono,
    );

    // Calibrated Enthusia VGS G-Force Bullseye (0.5G / 1.0G / 1.5G rings + vector tether)
    let g_cx = rx + 76.0 * sc;
    let g_cy = ry + 32.0 * sc;
    let g_r = 21.5 * sc;
    painter.fill(Circle::new((g_cx, g_cy), g_r), BG_WELL).draw();
    painter
        .stroke(Circle::new((g_cx, g_cy), g_r), &Stroke::new(1.1), BORDER_BEVEL_HI)
        .draw();
    painter
        .stroke(
            Circle::new((g_cx, g_cy), g_r * 0.66),
            &Stroke::new(0.8),
            Color::from_rgba8(255, 255, 255, 34),
        )
        .draw();
    painter
        .stroke(
            Circle::new((g_cx, g_cy), g_r * 0.33),
            &Stroke::new(0.8),
            Color::from_rgba8(255, 255, 255, 24),
        )
        .draw();
    painter
        .stroke(
            Line::new((g_cx - g_r + 2.0, g_cy), (g_cx + g_r - 2.0, g_cy)),
            &Stroke::new(0.8),
            Color::from_rgba8(255, 255, 255, 38),
        )
        .draw();
    painter
        .stroke(
            Line::new((g_cx, g_cy - g_r + 2.0), (g_cx, g_cy + g_r - 2.0)),
            &Stroke::new(0.8),
            Color::from_rgba8(255, 255, 255, 38),
        )
        .draw();
    // Cardinal perimeter calibration ticks (N/S/E/W at rim)
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        painter
            .stroke(
                Line::new(
                    (g_cx + dx * (g_r - 3.5), g_cy + dy * (g_r - 3.5)),
                    (g_cx + dx * g_r, g_cy + dy * g_r),
                ),
                &Stroke::new(1.2),
                Color::from_rgba8(255, 255, 255, 90),
            )
            .draw();
    }

    let ax_g = d.ax_mps2 / 9.81;
    let ay_g = d.ay_mps2 / 9.81;
    let px = g_cx + (ay_g / 1.5).clamp(-1.0, 1.0) * (g_r - 3.5);
    let py = g_cy - (ax_g / 1.5).clamp(-1.0, 1.0) * (g_r - 3.5);
    painter
        .stroke(Line::new((g_cx, g_cy), (px, py)), &Stroke::new(1.6 * sc), ACCENT_AMBER)
        .draw();
    painter
        .fill(Circle::new((px, py), 4.5 * sc), Color::from_rgba8(255, 176, 0, 70))
        .draw();
    painter.fill(Circle::new((px, py), 2.8 * sc), ACCENT_AMBER).draw();
    painter.fill(Circle::new((px, py), 1.1 * sc), Color::WHITE).draw();

    let g_total = ax_g.hypot(ay_g).min(4.0);
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!("{g_total:.2}G"),
        g_cx,
        ry + 68.0 * sc,
        9.2 * sc_f,
        FontWeight::BOLD,
        if g_total >= 0.80 { ACCENT_AMBER } else { ACCENT_XENON },
        TextAlign::Center,
        FontKind::Mono,
    );

    // Backlit Dashboard Assist Stencil Lenses (ABS | TCS | ASM) cleanly aligned at Right Bay base
    let any_abs = d.wheels.iter().any(|w| w.abs_active);
    let abs_resolved = player_gear.assists.abs_mode.resolve(player_gear.abs_enabled);
    let abs_armed = abs_resolved[0] || abs_resolved[1];
    let tcs_lvl = player_gear.assists.tcs_clamped();
    let assist_y = cl_y + cl_h - 23.0 * sc;
    let lens_w = 32.0 * sc;
    let lens_h = 15.0 * sc;
    let lens_gap = 2.5 * sc;
    draw_assist_stencil(
        painter,
        font_cx,
        layout_cx,
        rx,
        assist_y,
        lens_w,
        lens_h,
        "ABS",
        abs_armed,
        any_abs,
        sc_f,
    );
    draw_assist_stencil(
        painter,
        font_cx,
        layout_cx,
        rx + lens_w + lens_gap,
        assist_y,
        lens_w,
        lens_h,
        "TCS",
        tcs_lvl > 0,
        d.tcs_active,
        sc_f,
    );
    draw_assist_stencil(
        painter,
        font_cx,
        layout_cx,
        rx + (lens_w + lens_gap) * 2.0,
        assist_y,
        lens_w,
        lens_h,
        "ASM",
        player_gear.assists.asm_enabled,
        d.asm_active,
        sc_f,
    );
}

pub fn draw_hud<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    sim: &mut WeekendSim,
    vw: f64,
    vh: f64,
    opts: HudRenderOptions,
) {
    let Some(player_idx) = sim.cars.iter().position(|c| c.is_player) else {
        return;
    };
    let speed_kmh = sim.cars[player_idx].speed * KMH_PER_UNIT;
    let hud_vw = (vw - opts.right_inset.max(0.0)).max(320.0);

    match opts.mode {
        HudMode::Garage => {
            // Spec Section 4 matrix: Garage hides ALL race HUD boxes/tach/minimap to keep 3D floor clean,
            // leaving only the compact Keycap Legend Bar.
            draw_keycap_legend(painter, font_cx, layout_cx, hud_vw, vh, 0.0, true, true);
        }
        HudMode::Lab => {
            draw_lab_corners(painter, font_cx, layout_cx, sim, hud_vw);
            draw_frameless_track_map(painter, sim, vh, true);
            if !opts.hide_tach_cluster {
                let player = sim.cars[player_idx].clone();
                let player_gear = sim.effective_running_gear(player.name);
                draw_unified_cluster(
                    painter,
                    font_cx,
                    layout_cx,
                    sim,
                    &player,
                    &player_gear,
                    hud_vw,
                    vh,
                    true,
                );
            }
        }
        HudMode::Race => {
            draw_race_broadcast_corners(painter, font_cx, layout_cx, sim, player_idx, hud_vw);
            draw_frameless_track_map(painter, sim, vh, false);
            draw_start_gantry_5(painter, font_cx, layout_cx, sim, hud_vw);

            let player = sim.cars[player_idx].clone();
            let player_gear = sim.effective_running_gear(player.name);
            draw_unified_cluster(
                painter,
                font_cx,
                layout_cx,
                sim,
                &player,
                &player_gear,
                hud_vw,
                vh,
                false,
            );

            draw_keycap_legend(
                painter,
                font_cx,
                layout_cx,
                hud_vw,
                vh,
                speed_kmh,
                false,
                sim.phase == RacePhase::Countdown,
            );

            // Race alerts (lap banner / wrong-way warning)
            if sim.phase == RacePhase::Racing {
                if sim.banner_timer > 0.0 {
                    let a = (sim.banner_timer.clamp(0.0, 1.0) * 255.0) as u8;
                    draw_text_skewed(
                        painter,
                        font_cx,
                        layout_cx,
                        &sim.banner_text,
                        vw * 0.5,
                        78.0,
                        32.0,
                        FontWeight::BLACK,
                        Color::from_rgba8(0xff, 0xb0, 0x00, a),
                        Some(Color::from_rgba8(0, 0, 0, a)),
                        TextAlign::Center,
                        FontKind::Display,
                        -8.0,
                    );
                    draw_text(
                        painter,
                        font_cx,
                        layout_cx,
                        &sim.banner_sub,
                        vw * 0.5,
                        101.0,
                        13.5,
                        FontWeight::BOLD,
                        Color::from_rgba8(0xf0, 0xf2, 0xf5, a),
                        TextAlign::Center,
                        FontKind::Mono,
                    );
                }
                if sim.wrong_way_timer > 0.25 {
                    let pulse = (0.65 + 0.35 * (sim.race_time * 15.0).sin()) as f32;
                    let ax = vw * 0.5 - 104.0;
                    let ay = 122.0;
                    draw_chamfered_plate(
                        painter,
                        ax,
                        ay,
                        208.0,
                        38.0,
                        8.0,
                        Color::from_rgba8(230, 46, 58, (235.0 * pulse) as u8),
                        ACCENT_XENON,
                        Color::BLACK,
                        true,
                    );
                    draw_text_skewed(
                        painter,
                        font_cx,
                        layout_cx,
                        "! WRONG WAY !",
                        vw * 0.5,
                        ay + 27.0,
                        20.0,
                        FontWeight::BLACK,
                        Color::WHITE,
                        Some(Color::BLACK),
                        TextAlign::Center,
                        FontKind::Display,
                        -8.0,
                    );
                }
            }
        }
    }
}

/// Renders ONLY the transparent Vello HUD overlay using `HudRenderOptions` inferred from `sim`.
pub fn render_hud_overlay(
    sim: &mut WeekendSim,
    resources: &mut crate::RenderResources,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    scene: &mut masonry::imaging::record::Scene,
    size: masonry::kurbo::Size,
) {
    let opts = HudRenderOptions::from_sim(sim);
    render_hud_overlay_with_options(sim, resources, font_cx, layout_cx, scene, size, opts);
}

pub fn render_hud_overlay_with_options(
    sim: &mut WeekendSim,
    resources: &mut crate::RenderResources,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    scene: &mut masonry::imaging::record::Scene,
    size: masonry::kurbo::Size,
    opts: HudRenderOptions,
) {
    resources.ensure_fonts(font_cx);
    let vw = size.width.max(1.0);
    let vh = size.height.max(1.0);
    if !sim.show_hud && opts.mode != HudMode::Garage {
        return;
    }
    let clip = Rect::new(0.0, 0.0, vw, vh);
    let mut painter = Painter::new(scene);
    painter.with_fill_clip(clip, |painter| {
        draw_hud(painter, font_cx, layout_cx, sim, vw, vh, opts);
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
    fn vello_hud_overlay_respects_mode_visibility_rules() {
        let mut sim = WeekendSim::new(true).expect("WeekendSim");
        sim.enter_lab_mode();
        sim.step_fixed(1.0 / 120.0, InputState::default(), 1280.0, 720.0);
        let mut resources = crate::RenderResources::new();
        let mut font_cx = FontContext::new();
        let mut layout_cx = LayoutContext::new();

        let mut full_lab = masonry::imaging::record::Scene::new();
        render_hud_overlay_with_options(
            &mut sim,
            &mut resources,
            &mut font_cx,
            &mut layout_cx,
            &mut full_lab,
            masonry::kurbo::Size::new(1280.0, 720.0),
            HudRenderOptions {
                mode: HudMode::Lab,
                hide_tach_cluster: false,
                pit_wall_open: true,
                right_inset: 0.0,
            },
        );
        full_lab.validate().expect("Lab HUD valid");

        let mut hidden_tach_lab = masonry::imaging::record::Scene::new();
        render_hud_overlay_with_options(
            &mut sim,
            &mut resources,
            &mut font_cx,
            &mut layout_cx,
            &mut hidden_tach_lab,
            masonry::kurbo::Size::new(1280.0, 720.0),
            HudRenderOptions {
                mode: HudMode::Lab,
                hide_tach_cluster: true,
                pit_wall_open: true,
                right_inset: 0.0,
            },
        );
        assert!(
            hidden_tach_lab.commands().len() + 20 < full_lab.commands().len(),
            "Expanding sidebar telemetry must hide duplicate bottom-right cluster"
        );

        let mut narrow_inset_lab = masonry::imaging::record::Scene::new();
        render_hud_overlay_with_options(
            &mut sim,
            &mut resources,
            &mut font_cx,
            &mut layout_cx,
            &mut narrow_inset_lab,
            masonry::kurbo::Size::new(1024.0, 680.0),
            HudRenderOptions {
                mode: HudMode::Lab,
                hide_tach_cluster: false,
                pit_wall_open: true,
                right_inset: 340.0,
            },
        );
        narrow_inset_lab
            .validate()
            .expect("Narrow HUD with 340px right_inset valid");
        assert!(
            narrow_inset_lab.commands().len() > 20,
            "Narrow inset Lab HUD still draws plates and tach cluster"
        );

        let mut garage_scene = masonry::imaging::record::Scene::new();
        render_hud_overlay_with_options(
            &mut sim,
            &mut resources,
            &mut font_cx,
            &mut layout_cx,
            &mut garage_scene,
            masonry::kurbo::Size::new(1280.0, 720.0),
            HudRenderOptions {
                mode: HudMode::Garage,
                hide_tach_cluster: true,
                pit_wall_open: true,
                right_inset: 0.0,
            },
        );
        garage_scene.validate().expect("Garage HUD valid");
        assert!(
            garage_scene.commands().len() < hidden_tach_lab.commands().len(),
            "Garage mode suppresses corner HUD and keeps only keycap strip"
        );
    }

    #[test]
    fn steering_pod_readout_and_rotation_match_sim_sign_convention() {
        assert_eq!(format_steer_readout(0.0), "0° CTR");
        assert_eq!(format_steer_readout(0.005), "0° CTR");
        // Negative steer turns left (input.left) => L readout & CCW screen rotation (negative rad)
        assert_eq!(format_steer_readout(-0.5), "L 135°");
        assert_eq!(format_steer_readout(-1.8), "L 270°");
        // Positive steer turns right (input.right) => R readout & CW screen rotation (positive rad)
        assert_eq!(format_steer_readout(0.5), "R 135°");
        assert_eq!(format_steer_readout(1.8), "R 270°");

        assert!(steer_wheel_rotation_rad(0.0).abs() < 1e-9);
        assert!(steer_wheel_rotation_rad(-0.5) < 0.0);
        assert!(steer_wheel_rotation_rad(0.5) > 0.0);
        assert!(
            (steer_wheel_rotation_rad(-1.0) + 270.0_f64.to_radians()).abs() < 1e-9
        );
        assert!(
            (steer_wheel_rotation_rad(2.0) - 270.0_f64.to_radians()).abs() < 1e-9
        );
    }
}
