use std::f64::consts::{PI, TAU};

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
    let alpha: f32 = if garage_mode || paused_or_countdown {
        0.95
    } else if speed_kmh <= 10.0 {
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
    painter.fill(Rect::new(x, y, x + w, y + h), BG_WELL).draw();
    painter
        .stroke(Rect::new(x, y, x + w, y + h), &Stroke::new(1.0), BORDER_HAIRLINE)
        .draw();

    const SEGMENTS: usize = 12;
    let seg_h = (h - 2.0) / SEGMENTS as f64;
    let active_segs = ((frac.clamp(0.0, 1.0) * SEGMENTS as f64).round() as usize).min(SEGMENTS);
    for s in 0..SEGMENTS {
        let sy1 = y + h - 1.5 - (s as f64) * seg_h;
        let sy0 = sy1 - (seg_h - 1.5);
        let col = if s < active_segs {
            fill_color
        } else {
            Color::from_rgba8(255, 255, 255, 16)
        };
        painter.fill(Rect::new(x + 1.0, sy0, x + w - 1.0, sy1), col).draw();
    }
}

fn draw_assist_stencil<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    x: f64,
    y: f64,
    label: &str,
    armed: bool,
    active: bool,
) {
    let fg = if active {
        ACCENT_AMBER
    } else if armed {
        TEXT_PRIMARY
    } else {
        Color::from_rgb8(0x3a, 0x3f, 0x48)
    };
    let bg = if active {
        Color::from_rgba8(255, 176, 0, 42)
    } else {
        BG_WELL
    };
    let border = if active {
        ACCENT_AMBER
    } else if armed {
        BORDER_BEVEL_HI
    } else {
        Color::from_rgba8(255, 255, 255, 16)
    };
    let r = Rect::new(x, y, x + 32.0, y + 13.0);
    painter.fill(r, bg).draw();
    painter.stroke(r, &Stroke::new(1.0), border).draw();
    draw_text(
        painter,
        font_cx,
        layout_cx,
        label,
        x + 16.0,
        y + 9.8,
        8.0,
        FontWeight::BOLD,
        fg,
        TextAlign::Center,
        FontKind::Mono,
    );
}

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
    // Spec 3.4: 280x124px max footprint chamfered instrument housing (uses 276x122px)
    let cl_w = 276.0;
    let cl_h = 122.0;
    let cl_x = (vw - cl_w - 16.0).max(8.0);
    let cl_y = if lab_mode {
        vh - cl_h - 14.0
    } else {
        vh - cl_h - 40.0
    };

    draw_chamfered_plate(
        painter,
        cl_x,
        cl_y,
        cl_w,
        cl_h,
        10.0,
        Color::from_rgba8(16, 18, 22, 240),
        BORDER_BEVEL_HI,
        BORDER_BEVEL_LO,
        true,
    );

    // Subtle interior divider separating Tach+Pedals (left 168px) from VGS 4-corner diagram (right 108px)
    let div_x = cl_x + 168.0;
    painter
        .stroke(
            Line::new((div_x, cl_y + 8.0), (div_x, cl_y + cl_h - 8.0)),
            &Stroke::new(1.0),
            BORDER_HAIRLINE,
        )
        .draw();

    // --- 1. Flanking Vertical Pedal Meters (6px x 72px) ---
    let pedal_y = cl_y + 20.0;
    draw_pedal_bar(
        painter,
        cl_x + 8.0,
        pedal_y,
        6.0,
        72.0,
        player.brake,
        TELEM_REDLINE,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "B",
        cl_x + 11.0,
        pedal_y + 82.0,
        7.5,
        FontWeight::BOLD,
        if player.brake > 0.05 { TELEM_REDLINE } else { TEXT_DIM },
        TextAlign::Center,
        FontKind::Mono,
    );
    draw_pedal_bar(
        painter,
        div_x - 14.0,
        pedal_y,
        6.0,
        72.0,
        player.throttle,
        TELEM_OPTIMAL,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "T",
        div_x - 11.0,
        pedal_y + 82.0,
        7.5,
        FontWeight::BOLD,
        if player.throttle > 0.05 { TELEM_OPTIMAL } else { TEXT_DIM },
        TextAlign::Center,
        FontKind::Mono,
    );

    // --- 2. 210° Swept Tachometer (0..=9 ×1000 RPM) + Needle + Octagonal Shift Lamp ---
    let t_cx = cl_x + 84.0;
    let t_cy = cl_y + 62.0;
    let t_r = 46.0;
    let start_a = PI * (165.0 / 180.0); // lower-left (-195° from +x -> 165° in screen y-down)
    let sweep_a = PI * (210.0 / 180.0); // 210° clockwise
    let redline_rpm = player_gear.redline_rpm.max(2000.0);
    let max_k = (redline_rpm / 1000.0).ceil().clamp(9.0, 12.0);
    let max_dial_rpm = max_k * 1000.0;
    let red_start_k = (redline_rpm / 1000.0 - 0.5).clamp(6.5, max_k - 1.0);

    // Outer subtle arc track
    painter
        .stroke(
            Arc::new(
                Point::new(t_cx, t_cy),
                Vec2::new(t_r, t_r),
                start_a,
                sweep_a,
                0.0,
            ),
            &Stroke::new(2.0),
            BORDER_HAIRLINE,
        )
        .draw();

    // Redline arc highlight
    let red_start_frac = (red_start_k / max_k).clamp(0.0, 1.0);
    painter
        .stroke(
            Arc::new(
                Point::new(t_cx, t_cy),
                Vec2::new(t_r, t_r),
                start_a + sweep_a * red_start_frac,
                sweep_a * (1.0 - red_start_frac),
                0.0,
            ),
            &Stroke::new(3.0),
            TELEM_REDLINE,
        )
        .draw();

    // Major & Minor calibrated ticks (0..=9)
    let total_half_steps = (max_k as i32) * 2;
    for step in 0..=total_half_steps {
        let k_val = f64::from(step) * 0.5;
        let frac = (k_val / max_k).clamp(0.0, 1.0);
        let ang = start_a + sweep_a * frac;
        let is_major = step % 2 == 0;
        let is_red = k_val >= red_start_k;
        let r_in = if is_major { t_r - 7.0 } else { t_r - 4.0 };
        let tick_col = if is_red {
            TELEM_REDLINE
        } else if is_major {
            TEXT_PRIMARY
        } else {
            TEXT_DIM
        };
        painter
            .stroke(
                Line::new(
                    (t_cx + ang.cos() * r_in, t_cy + ang.sin() * r_in),
                    (t_cx + ang.cos() * (t_r + 1.0), t_cy + ang.sin() * (t_r + 1.0)),
                ),
                &Stroke::new(if is_major { 1.6 } else { 0.9 }),
                tick_col,
            )
            .draw();

        if is_major {
            let num_r = t_r - 14.0;
            draw_text(
                painter,
                font_cx,
                layout_cx,
                &format!("{}", (step / 2)),
                t_cx + ang.cos() * num_r,
                t_cy + ang.sin() * num_r + 3.0,
                7.5,
                FontWeight::BOLD,
                if is_red { TELEM_REDLINE } else { TEXT_MUTED },
                TextAlign::Center,
                FontKind::Mono,
            );
        }
    }

    // RPM needle (Xenon / Amber glow)
    let rpm_frac = (player.dynamics.rpm / max_dial_rpm).clamp(0.0, 1.0);
    let needle_ang = start_a + sweep_a * rpm_frac;
    let near_shift = player.dynamics.rpm >= redline_rpm * 0.90;
    let needle_col = if near_shift {
        TELEM_REDLINE
    } else {
        ACCENT_AMBER
    };
    painter
        .stroke(
            Line::new(
                (t_cx - needle_ang.cos() * 6.0, t_cy - needle_ang.sin() * 6.0),
                (
                    t_cx + needle_ang.cos() * (t_r - 3.0),
                    t_cy + needle_ang.sin() * (t_r - 3.0),
                ),
            ),
            &Stroke::new(2.2).with_caps(Cap::Round),
            needle_col,
        )
        .draw();
    painter.fill(Circle::new((t_cx, t_cy), 4.0), BG_ELEVATED).draw();
    painter
        .stroke(Circle::new((t_cx, t_cy), 4.0), &Stroke::new(1.2), ACCENT_XENON)
        .draw();

    // Octagonal shift-light LED
    let sx = cl_x + 142.0;
    let sy = cl_y + 15.0;
    let oct_r = 5.5;
    let mut oct = BezPath::new();
    for k in 0..8 {
        let a = PI * 0.125 + (k as f64) * (TAU / 8.0);
        let p = (sx + a.cos() * oct_r, sy + a.sin() * oct_r);
        if k == 0 {
            oct.move_to(p);
        } else {
            oct.line_to(p);
        }
    }
    oct.close_path();
    let shift_flash = near_shift && ((sim.race_time * 16.0).sin() > -0.2);
    painter
        .fill(
            &oct,
            if shift_flash {
                TELEM_REDLINE
            } else if near_shift {
                Color::from_rgb8(0x6e, 0x16, 0x1e)
            } else {
                Color::from_rgb8(0x22, 0x25, 0x2c)
            },
        )
        .draw();
    painter
        .stroke(
            &oct,
            &Stroke::new(1.0),
            if shift_flash { ACCENT_XENON } else { BORDER_HAIRLINE },
        )
        .draw();

    // --- 3. Chamfered Amber-Backlit Recessed LCD Gear & Speed Core ---
    let lcd_x = cl_x + 36.0;
    let lcd_y = cl_y + 66.0;
    let lcd_w = 98.0;
    let lcd_h = 34.0;
    painter
        .fill(
            Rect::new(lcd_x, lcd_y, lcd_x + lcd_w, lcd_y + lcd_h),
            Color::from_rgba8(255, 176, 0, 26),
        )
        .draw();
    painter
        .stroke(
            Rect::new(lcd_x, lcd_y, lcd_x + lcd_w, lcd_y + lcd_h),
            &Stroke::new(1.0),
            Color::from_rgba8(255, 176, 0, 130),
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

    // Gear well inside left of LCD
    painter
        .fill(
            Rect::new(lcd_x + 3.0, lcd_y + 3.0, lcd_x + 28.0, lcd_y + lcd_h - 3.0),
            ACCENT_AMBER,
        )
        .draw();
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &gear_str,
        lcd_x + 15.5,
        lcd_y + 26.5,
        25.0,
        FontWeight::BLACK,
        Color::from_rgb8(0x0b, 0x0c, 0x0e),
        TextAlign::Center,
        FontKind::Display,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!("{kmh:>3}"),
        lcd_x + lcd_w - 6.0,
        lcd_y + 24.5,
        24.0,
        FontWeight::BLACK,
        TEXT_PRIMARY,
        TextAlign::Right,
        FontKind::Mono,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "km/h",
        lcd_x + lcd_w - 6.0,
        lcd_y + 32.5,
        7.5,
        FontWeight::BOLD,
        ACCENT_AMBER,
        TextAlign::Right,
        FontKind::Sans,
    );

    // Assist Stencil Lamps below LCD
    let d = &player.dynamics;
    let any_abs = d.wheels.iter().any(|w| w.abs_active);
    let abs_resolved = player_gear.assists.abs_mode.resolve(player_gear.abs_enabled);
    let abs_armed = abs_resolved[0] || abs_resolved[1];
    let tcs_lvl = player_gear.assists.tcs_clamped();
    let assist_y = cl_y + cl_h - 17.5;
    draw_assist_stencil(painter, font_cx, layout_cx, cl_x + 34.0, assist_y, "ABS", abs_armed, any_abs);
    draw_assist_stencil(
        painter,
        font_cx,
        layout_cx,
        cl_x + 69.0,
        assist_y,
        "TCS",
        tcs_lvl > 0,
        d.tcs_active,
    );
    draw_assist_stencil(
        painter,
        font_cx,
        layout_cx,
        cl_x + 104.0,
        assist_y,
        "ASM",
        player_gear.assists.asm_enabled,
        d.asm_active,
    );

    // --- 4. Right Subpanel: Enthusia VGS 4-Corner Tire & Suspension Mini-Diagram + 0.57G Crosshair ---
    let rx = div_x + 8.0;
    let ry = cl_y + 10.0;
    // Sim wheels: [0: FR, 1: FL, 2: RR, 3: RL] -> render [FL, FR, RL, RR]
    let corner_layout = [
        (1usize, rx + 6.0, ry + 6.0, rx + 1.0),   // FL
        (0usize, rx + 26.0, ry + 6.0, rx + 40.0), // FR
        (3usize, rx + 6.0, ry + 38.0, rx + 1.0),  // RL
        (2usize, rx + 26.0, ry + 38.0, rx + 40.0), // RR
    ];
    let mut max_temp = 0.0_f64;
    for (wi, tx, ty, sx_bar) in corner_layout {
        let w = d.wheels[wi];
        let temp = if w.temp_c > 1.0 { w.temp_c } else { 35.0 };
        max_temp = max_temp.max(temp);
        let t_col = tire_temp_color(temp);

        // 12x22 proportional treaded silhouette
        let t_rect = Rect::new(tx, ty, tx + 12.0, ty + 22.0);
        painter.fill(t_rect, t_col).draw();
        // Subtle tread groove lines
        let groove_c = Color::from_rgba8(10, 11, 13, 140);
        for gy in [ty + 5.0, ty + 11.0, ty + 17.0] {
            painter
                .stroke(
                    Line::new((tx + 2.0, gy), (tx + 10.0, gy)),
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
            Color::from_rgba8(255, 255, 255, 110)
        };
        painter.stroke(t_rect, &Stroke::new(1.0), border_c).draw();

        // Flanking 3px vertical suspension-compression bar
        let s_rect = Rect::new(sx_bar, ty, sx_bar + 3.0, ty + 22.0);
        painter.fill(s_rect, BG_WELL).draw();
        let comp = ((w.susp_travel_m / 0.08).clamp(0.0, 1.0)) * 22.0;
        if comp > 0.5 {
            painter
                .fill(
                    Rect::new(sx_bar, ty + 22.0 - comp, sx_bar + 3.0, ty + 22.0),
                    ACCENT_XENON,
                )
                .draw();
        }
    }

    // Compact Enthusia-style VGS G-Force crosshair ring
    let g_cx = rx + 70.0;
    let g_cy = ry + 32.0;
    let g_r = 17.5;
    painter.fill(Circle::new((g_cx, g_cy), g_r), BG_WELL).draw();
    painter
        .stroke(Circle::new((g_cx, g_cy), g_r), &Stroke::new(1.0), BORDER_HAIRLINE)
        .draw();
    painter
        .stroke(
            Circle::new((g_cx, g_cy), g_r * 0.52),
            &Stroke::new(0.8),
            Color::from_rgba8(255, 255, 255, 26),
        )
        .draw();
    painter
        .stroke(
            Line::new((g_cx - g_r + 2.0, g_cy), (g_cx + g_r - 2.0, g_cy)),
            &Stroke::new(0.8),
            Color::from_rgba8(255, 255, 255, 34),
        )
        .draw();
    painter
        .stroke(
            Line::new((g_cx, g_cy - g_r + 2.0), (g_cx, g_cy + g_r - 2.0)),
            &Stroke::new(0.8),
            Color::from_rgba8(255, 255, 255, 34),
        )
        .draw();

    let ax_g = d.ax_mps2 / 9.81;
    let ay_g = d.ay_mps2 / 9.81;
    let px = g_cx + (ay_g / 1.5).clamp(-1.0, 1.0) * (g_r - 3.5);
    let py = g_cy - (ax_g / 1.5).clamp(-1.0, 1.0) * (g_r - 3.5);
    painter
        .stroke(Line::new((g_cx, g_cy), (px, py)), &Stroke::new(1.3), ACCENT_AMBER)
        .draw();
    painter.fill(Circle::new((px, py), 3.0), ACCENT_AMBER).draw();

    let g_total = ax_g.hypot(ay_g).min(4.0);
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!("{g_total:.2}G"),
        g_cx,
        ry + 62.0,
        9.5,
        FontWeight::BOLD,
        ACCENT_XENON,
        TextAlign::Center,
        FontKind::Mono,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!("{max_temp:.0}°C"),
        rx + 22.0,
        ry + 73.0,
        9.0,
        FontWeight::BOLD,
        tire_temp_color(max_temp),
        TextAlign::Center,
        FontKind::Mono,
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
}
