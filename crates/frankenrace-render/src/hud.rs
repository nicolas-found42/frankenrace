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
    ACCENT_LIME, ACCENT_XENON, BG_ELEVATED, BG_PLATE, BG_WELL, BORDER_BEVEL_HI, BORDER_BEVEL_LO,
    BORDER_HAIRLINE, LIVERY, TELEM_COLD, TELEM_OPTIMAL, TELEM_PURPLE, TELEM_REDLINE, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY, draw_chamfered_plate, draw_race_mark, sanitize_scenario_title,
    stripe,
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
        ACCENT_LIME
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
    let name = if clean_route.starts_with(&clean_city) {
        clean_route
    } else {
        format!("{clean_city} · {clean_route}")
    };
    trim_chars(&name, 29).to_ascii_uppercase()
}

/// The same backing geometry keeps session and race clocks in a stable position.
fn timing_backplate<S: PaintSink + ?Sized>(painter: &mut Painter<'_, S>, right: f64) {
    painter
        .fill(
            stripe(Rect::new(right - 231., 20., right, 103.), 14.),
            BG_PLATE,
        )
        .draw();
    painter
        .fill(stripe(Rect::new(right - 224., 20., right, 57.), 7.), LIVERY)
        .draw();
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
        ACCENT_LIME.with_alpha(alpha),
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
            ("SCROLL BANNER", "Cars"),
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
    painter
        .fill(stripe(Rect::new(20., 20., 331., 103.), 14.), BG_PLATE)
        .draw();
    painter
        .fill(stripe(Rect::new(28., 20., 331., 57.), 7.), LIVERY)
        .draw();
    draw_race_mark(painter, 43., 30., 16.);
    let scenario_raw = sim
        .scenario_runner
        .active
        .as_ref()
        .map(|s| s.name)
        .or(sim.lab.active_scenario_id.as_deref())
        .or(sim.lab.active_spot_id.as_deref())
        .unwrap_or("Free Roam (Open Pad)");
    let scenario_title = trim_chars(&sanitize_scenario_title(scenario_raw), 22);
    draw_text_skewed(
        painter,
        font_cx,
        layout_cx,
        &scenario_title.to_ascii_uppercase(),
        80.,
        46.,
        21.,
        FontWeight::BLACK,
        TEXT_PRIMARY,
        None,
        TextAlign::Left,
        FontKind::Display,
        -5.,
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
        40.0,
        76.0,
        12.0,
        FontWeight::BOLD,
        if sim.lab.paused {
            ACCENT_LIME
        } else {
            TELEM_OPTIMAL
        },
        TextAlign::Left,
        FontKind::Mono,
    );

    if sim.lab_recorder.is_some() {
        let rx = 248.0;
        let ry = 61.0;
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
        37.0,
        94.0,
        11.0,
        FontWeight::BOLD,
        TEXT_SECONDARY,
        TextAlign::Left,
        FontKind::Sans,
    );

    let right = vw - 20.;
    timing_backplate(painter, right);
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "LAB CLOCK",
        right - 209.,
        44.,
        11.,
        FontWeight::BOLD,
        TEXT_PRIMARY,
        TextAlign::Left,
        FontKind::Sans,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format_time(sim.race_time),
        right - 20.,
        47.,
        23.,
        FontWeight::BOLD,
        TEXT_PRIMARY,
        TextAlign::Right,
        FontKind::Mono,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "FIXED STEP",
        right - 212.,
        84.,
        12.,
        FontWeight::BOLD,
        TEXT_SECONDARY,
        TextAlign::Left,
        FontKind::Sans,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!("120 Hz   {}×", sim.lab.time_scale()),
        right - 28.,
        85.,
        14.,
        FontWeight::BOLD,
        ACCENT_LIME,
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

    let car_count = sim.cars.len();
    let lap = sim.cars[player_idx].lap.clamp(1, sim.total_laps);
    let finished = sim.cars[player_idx].finished;
    let next_cp = sim.cars[player_idx].next_cp;
    let last_lap = sim.cars[player_idx].last_lap_time;
    let lap_start = sim.cars[player_idx].lap_start_time;
    let best_lap = sim.cars[player_idx].best_lap;

    // Oversized race numbers interlock with the two timing ribbons.
    painter
        .fill(stripe(Rect::new(16., 18., 278., 105.), 17.), BG_PLATE)
        .draw();
    painter
        .fill(stripe(Rect::new(20., 16., 151., 80.), 13.), ACCENT_LIME)
        .draw();
    painter
        .fill(stripe(Rect::new(136., 16., 279., 80.), 13.), LIVERY)
        .draw();
    draw_race_mark(painter, 226., 25., 19.);
    for row in 0..3 {
        for col in 0..4 {
            if (row + col) % 2 == 0 {
                let u = 225. + f64::from(col) * 10. - f64::from(row) * 2.;
                let v = 50. + f64::from(row) * 10.;
                painter
                    .fill(
                        stripe(Rect::new(u, v, u + 12., v + 10.), 2.),
                        Color::WHITE.with_alpha(0.32),
                    )
                    .draw();
            }
        }
    }
    for (x, label, value, total, ink) in [
        (33., "POS", rank.to_string(), car_count.to_string(), BG_WELL),
        (
            145.,
            "LAP",
            lap.to_string(),
            sim.total_laps.to_string(),
            Color::WHITE,
        ),
    ] {
        let height = if value.len() > 1 { 22. } else { 43. };
        crate::lettering::lettering(painter, &value, x, 48. - height * 0.5, height, ink);
        draw_text(
            painter,
            font_cx,
            layout_cx,
            label,
            x + 50.,
            41.,
            13.,
            FontWeight::BLACK,
            ink,
            TextAlign::Left,
            FontKind::Sans,
        );
        draw_text(
            painter,
            font_cx,
            layout_cx,
            &format!("/ {total}"),
            x + 46.,
            68.,
            18.,
            FontWeight::BLACK,
            ink,
            TextAlign::Left,
            FontKind::Display,
        );
    }
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &clean_route_badge(sim),
        36.,
        95.,
        11.,
        FontWeight::BOLD,
        TEXT_PRIMARY,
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
    let pitch = 237. / SECTOR_COUNT as f64;
    for s in 0..SECTOR_COUNT as i32 {
        let x = 21. + f64::from(s) * pitch;
        let fill = if s < cleared {
            TELEM_OPTIMAL
        } else if s == active_sector {
            ACCENT_LIME
        } else {
            BORDER_HAIRLINE
        };
        painter
            .fill(stripe(Rect::new(x, 106., x + pitch - 2., 111.), 1.5), fill)
            .draw();
    }
    let tr_r = vw - 20.;
    timing_backplate(painter, tr_r);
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
        if finished { "LAST LAP" } else { "LAP TIME" },
        tr_r - 209.,
        44.,
        11.,
        FontWeight::BOLD,
        TEXT_PRIMARY,
        TextAlign::Left,
        FontKind::Sans,
    );
    let time = format_time(cur_lap_sec);
    let units = (time.len() - 2) as f64 * 0.935 + 0.98;
    let height = (131. / units).min(19.);
    crate::lettering::lettering(
        painter,
        &time,
        tr_r - 15. - units * height,
        38. - height * 0.5,
        height,
        Color::WHITE,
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
    // Hold the actual time gained against the previous best after a record.
    let (label, delta, delta_col) = match sim.feedback.split {
        Some((sector, delta)) => (
            format!("S{sector} vs BEST"),
            format!("{delta:+.2} s"),
            if delta <= 0. {
                TELEM_OPTIMAL
            } else {
                TELEM_REDLINE
            },
        ),
        None => (
            "SPLIT vs BEST".to_string(),
            "−GAIN +LOSS".to_string(),
            TEXT_MUTED,
        ),
    };
    for (y, label, value, color) in [
        (
            76.,
            "BEST LAP",
            if best_lap.is_finite() {
                format_time(best_lap)
            } else {
                "SET LAP 1".to_string()
            },
            best_col,
        ),
        (96., label.as_str(), delta, delta_col),
    ] {
        draw_text(
            painter,
            font_cx,
            layout_cx,
            label,
            tr_r - 212.,
            y,
            12.,
            FontWeight::BOLD,
            TEXT_SECONDARY,
            TextAlign::Left,
            FontKind::Sans,
        );
        draw_text(
            painter,
            font_cx,
            layout_cx,
            &value,
            tr_r - 28.,
            y,
            if y == 96. && sim.feedback.split.is_none() {
                12.
            } else {
                15.
            },
            FontWeight::BOLD,
            color,
            TextAlign::Right,
            FontKind::Mono,
        );
    }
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
    let cy = if vw < 820. { 123. } else { 23. };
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

/// Fit the same projected route to a menu thumbnail or the driving HUD.
/// Return the transform as well so all live markers use exactly the same scale.
pub fn route_outline(sim: &WeekendSim, area: Rect) -> (BezPath, f64, f64, f64) {
    let map_x = area.x0;
    let map_y = area.y0;
    let map_w = area.width();
    let map_h = area.height();
    let span_x = (sim.track.max_x - sim.track.min_x).max(1.0);
    let span_y = (sim.track.max_y - sim.track.min_y).max(1.0);
    let m_scale = ((map_w) / span_x).min((map_h) / span_y);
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

    (full_path, m_scale, m_off_x, m_off_y)
}

fn draw_frameless_track_map<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    sim: &WeekendSim,
    vh: f64,
    lab_mode: bool,
) {
    let map_w = if vh < 660. { 142. } else { 184. };
    let map_h = if vh < 660. { 118. } else { 145. };
    let map_x = 20.0;
    let map_y = if lab_mode {
        vh - map_h - 14.0
    } else {
        vh - map_h - 42.0
    };

    // Separate the route from the asphalt and painted kerbs on bright tracks.
    painter
        .fill(
            stripe(
                Rect::new(
                    map_x - 4.,
                    map_y - 4.,
                    map_x + map_w + 5.,
                    map_y + map_h + 4.,
                ),
                16.,
            ),
            BG_WELL.with_alpha(0.86),
        )
        .draw();
    let (full_path, m_scale, m_off_x, m_off_y) = route_outline(
        sim,
        Rect::new(
            map_x + 11.,
            map_y + 11.,
            map_x + map_w - 11.,
            map_y + map_h - 11.,
        ),
    );
    painter
        .stroke(&full_path, &Stroke::new(13.), BG_WELL.with_alpha(0.38))
        .draw();
    painter
        .stroke(&full_path, &Stroke::new(8.0), BG_WELL)
        .draw();
    painter
        .stroke(&full_path, &Stroke::new(4.5), Color::WHITE)
        .draw();

    // Highlight the active sector using the actual checkpoint stations.
    if !lab_mode
        && sim.phase == RacePhase::Racing
        && sim.track.pts_x.len() == frankenrace_sim::TRACK_N
    {
        let next = sim.player().next_cp.rem_euclid(SECTOR_COUNT as i32) as usize;
        let begin = frankenrace_sim::CP_INDICES[(next + SECTOR_COUNT - 1) % SECTOR_COUNT] as usize;
        let end = if next == 0 {
            frankenrace_sim::TRACK_N
        } else {
            frankenrace_sim::CP_INDICES[next] as usize
        };
        let mut section = BezPath::new();
        for station in begin..=end {
            let i = station % frankenrace_sim::TRACK_N;
            let pt = (
                sim.track.pts_x[i] * m_scale + m_off_x,
                sim.track.pts_y[i] * m_scale + m_off_y,
            );
            if station == begin {
                section.move_to(pt);
            } else {
                section.line_to(pt);
            }
        }
        painter
            .stroke(section, &Stroke::new(5.), ACCENT_LIME)
            .draw();
    }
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

    // Triangular directional arrows for cars (lime/white player, silver/tinted rivals)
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
    let min_sep = 13.0_f64;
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
            let sz = if c.is_player { 10.5 } else { 5.5 };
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
                ACCENT_LIME
            } else {
                Color::from_rgb8(0xd0, 0xd5, 0xdd)
            };
            if c.is_player {
                painter.fill(Circle::new((cx, cy), 12.), BG_WELL).draw();
                painter
                    .stroke(Circle::new((cx, cy), 12.), &Stroke::new(1.6), ACCENT_LIME)
                    .draw();
            }
            painter.fill(&tri, fill).draw();
            painter
                .stroke(
                    &tri,
                    &Stroke::new(if c.is_player { 1.4 } else { 1.0 }),
                    BG_WELL,
                )
                .draw();
        }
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
        Color::from_rgb8(0x8a, 0x96, 0xb1)
    };
    let bg = if active {
        ACCENT_LIME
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
                Color::from_rgba8(218, 255, 54, 75),
            )
            .draw();
    }
    painter.fill(r, bg).draw();
    painter.stroke(r, &Stroke::new(1.0), border).draw();
    // Top micro status slit inside lens
    let slit_col = if active {
        Color::from_rgb8(0x0b, 0x0c, 0x0e)
    } else if armed {
        ACCENT_LIME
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
        9.0 * sc_f,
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
    let accent = if near_lock {
        TELEM_REDLINE
    } else {
        ACCENT_LIME
    };

    draw_chamfered_plate(
        painter,
        pod_x,
        pod_y,
        pod_w,
        pod_h,
        11.0 * sc,
        BG_PLATE,
        Color::from_rgba8(255, 255, 255, 48),
        Color::from_rgba8(0, 0, 0, 235),
        true,
    );

    // Matching top-left lime telemetry keyline notch
    painter
        .fill(
            Rect::new(
                pod_x + 12.0 * sc,
                pod_y + 1.0,
                pod_x + 42.0 * sc,
                pod_y + 3.0,
            ),
            ACCENT_LIME,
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

    // Center horn boss & lime alignment pin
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
    painter
        .fill(Circle::new((cx, cy), 1.6 * sc), ACCENT_LIME)
        .draw();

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
    player: &CarState,
    player_gear: &RunningGear,
    vw: f64,
    vh: f64,
    lab_mode: bool,
) {
    // The instrument deck scales to leave the car visible beside a narrow Pit Wall.
    let sc = (vw / 890.).clamp(0.68, 1.);
    let sc_f: f32 = sc as f32;
    let cl_w = (308.0 * sc).round();
    let cl_h = (134.0 * sc).round();
    let cl_x = (vw - cl_w - 16.0).max(8.0);
    let cl_y = if lab_mode {
        vh - cl_h - 14.0
    } else {
        vh - cl_h - 49.0
    };

    // Keep the steering pod beside the map throughout the drawer animation.
    let pod_w = (88.0 * sc).round();
    let pod_x = if vh < 660. { 178. } else { 220. };
    if pod_x + pod_w < vw * 0.35 {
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

    let div_x = cl_x + 190. * sc;
    draw_chamfered_plate(
        painter,
        div_x + 4. * sc,
        cl_y,
        cl_w - 194. * sc,
        cl_h,
        10. * sc,
        BG_PLATE,
        BORDER_HAIRLINE,
        BG_WELL,
        true,
    );

    let rpm = player.dynamics.rpm;
    let revs = (rpm / player_gear.redline_rpm.max(2000.)).clamp(0., 1.);
    let near_shift = revs >= 0.82
        && !player.dynamics.reverse_selected
        && player.dynamics.gear > 0
        && player.dynamics.gear < player_gear.gear_count
        && player_gear.cvt.is_none()
        && player_gear.hybrid.is_none();
    let x = |n: f64| cl_x + n * sc;
    let y = |n: f64| cl_y + n * sc;
    let hub = Point::new(x(94.), y(35.));
    let rim = |r: f64, t: f64| {
        let a = (0.83 + 1.34 * t) * PI;
        Point::new(hub.x + r * sc * a.cos(), hub.y + r * sc * a.sin())
    };
    painter.fill(Circle::new(hub, 94. * sc), BG_PLATE).draw();
    // Break the sweep into the same slanted flashes as the timing ribbon.
    for i in 0..3 {
        let a = x(5. + f64::from(i) * 11.);
        painter
            .fill(
                stripe(Rect::new(a, y(130.), a + 15. * sc, y(136.)), 7. * sc),
                LIVERY,
            )
            .draw();
    }
    painter
        .stroke(
            Circle::new(hub, 93. * sc),
            &Stroke::new(2. * sc),
            BORDER_HAIRLINE,
        )
        .draw();
    painter
        .fill(
            stripe(Rect::new(x(4.), y(83.), x(187.), y(134.)), 10. * sc),
            BG_WELL,
        )
        .draw();
    // Redline and tick positions follow the selected engine, including motorcycles.
    for i in 0..=60 {
        let f = f64::from(i) / 60.;
        let color = match (revs >= f && revs > 0., f >= 0.85) {
            (true, true) => TELEM_REDLINE,
            (true, false) => ACCENT_LIME,
            (false, true) => Color::from_rgb8(176, 42, 64),
            (false, false) => BORDER_HAIRLINE,
        };
        let tick = if i % 5 == 0 { 74. } else { 80. };
        painter
            .stroke(
                Line::new(rim(tick, f), rim(89., f)),
                &Stroke::new(4.3 * sc),
                color,
            )
            .draw();
    }
    // Keep the end labels clear of the speed unit and shift indicator.
    let step = (player_gear.redline_rpm / 4_000.).round().max(1.) * 1000.;
    for i in 1..=6 {
        let f = f64::from(i) * step / player_gear.redline_rpm.max(2000.);
        if f >= 0.90 {
            break;
        }
        let pt = rim(65., f);
        let mark = (step * f64::from(i) / 1000.) as i32;
        draw_text(
            painter,
            font_cx,
            layout_cx,
            &mark.to_string(),
            pt.x,
            pt.y + 4. * sc,
            10.5 * sc_f,
            FontWeight::BOLD,
            TEXT_SECONDARY,
            TextAlign::Center,
            FontKind::Mono,
        );
    }
    painter
        .stroke(
            Line::new(rim(72., revs), rim(94., revs)),
            &Stroke::new(3.3 * sc),
            Color::WHITE,
        )
        .draw();
    let gear_bg = if near_shift {
        TELEM_REDLINE
    } else {
        ACCENT_LIME
    };
    let gear_fg = if near_shift { Color::WHITE } else { BG_WELL };
    painter
        .fill(
            stripe(Rect::new(x(72.), y(-18.), x(116.), y(13.)), 9. * sc),
            gear_bg,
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

    draw_text_skewed(
        painter,
        font_cx,
        layout_cx,
        &gear_str,
        x(94.),
        y(7.),
        28. * sc_f,
        FontWeight::BLACK,
        gear_fg,
        None,
        TextAlign::Center,
        FontKind::Display,
        -5.,
    );
    let speed = kmh.max(0).to_string();
    let height = if speed.len() > 3 { 28. } else { 37. };
    // Reserve three tabular places. The tens and ones columns never move.
    crate::lettering::lettering(
        painter,
        &speed,
        x(146. - 0.935 * speed.len() as f64 * height),
        y(56. - height),
        height * sc,
        Color::WHITE,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        "km/h",
        x(54.),
        y(74.),
        12. * sc_f,
        FontWeight::BOLD,
        TEXT_PRIMARY,
        TextAlign::Center,
        FontKind::Sans,
    );
    let reading = if near_shift {
        "SHIFT ▲".into()
    } else {
        format!("{rpm:.0} RPM")
    };
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &reading,
        x(121.),
        y(74.),
        11. * sc_f,
        FontWeight::BOLD,
        if near_shift {
            TELEM_REDLINE
        } else {
            TEXT_SECONDARY
        },
        TextAlign::Center,
        FontKind::Mono,
    );
    for (row, label, level, color) in [
        (105., "THROTTLE", player.throttle, TELEM_OPTIMAL),
        (121., "BRAKE", player.brake, TELEM_REDLINE),
    ] {
        draw_text(
            painter,
            font_cx,
            layout_cx,
            label,
            x(13.),
            y(row),
            11. * sc_f,
            FontWeight::BLACK,
            TEXT_SECONDARY,
            TextAlign::Left,
            FontKind::Sans,
        );
        let meter = Rect::new(x(79.), y(row - 9.), x(171.), y(row));
        painter.fill(meter, BORDER_HAIRLINE).draw();
        painter
            .stroke(meter, &Stroke::new(1.), color.with_alpha(0.9))
            .draw();
        if level > 0. {
            painter
                .fill(
                    Rect::new(
                        meter.x0,
                        meter.y0,
                        meter.x0 + meter.width() * level.clamp(0., 1.),
                        meter.y1,
                    ),
                    color,
                )
                .draw();
        }
    }

    // --- 4. Right Bay: Enthusia VGS 4-Corner Chassis + Calibrated G-Bullseye + Stencil Assist Lenses ---
    let d = &player.dynamics;
    let rx = div_x + 8.0 * sc;
    let ry = cl_y + 18.0 * sc;
    for (cx, label) in [(22., "TIRES"), (76., "G-FORCE")] {
        draw_text(
            painter,
            font_cx,
            layout_cx,
            label,
            rx + cx * sc,
            cl_y + 15. * sc,
            9.8 * sc_f,
            FontWeight::BOLD,
            TEXT_SECONDARY,
            TextAlign::Center,
            FontKind::Sans,
        );
    }
    // Subtle chassis axle & spine linkage connecting the 4 corners
    let strut_col = TEXT_MUTED;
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
            ACCENT_LIME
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
                        ACCENT_LIME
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
        11.0 * sc_f,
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
        .stroke(
            Line::new((g_cx, g_cy), (px, py)),
            &Stroke::new(1.6 * sc),
            ACCENT_LIME,
        )
        .draw();
    painter
        .fill(
            Circle::new((px, py), 4.5 * sc),
            Color::from_rgba8(218, 255, 54, 70),
        )
        .draw();
    painter
        .fill(Circle::new((px, py), 2.8 * sc), ACCENT_LIME)
        .draw();
    painter
        .fill(Circle::new((px, py), 1.1 * sc), Color::WHITE)
        .draw();

    let g_total = ax_g.hypot(ay_g).min(4.0);
    draw_text(
        painter,
        font_cx,
        layout_cx,
        &format!("{g_total:.2}G"),
        g_cx,
        ry + 73.0 * sc,
        11. * sc_f,
        FontWeight::BOLD,
        if g_total >= 0.80 {
            ACCENT_LIME
        } else {
            ACCENT_XENON
        },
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
    let lens_h = 17.0 * sc;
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
                    &player,
                    &player_gear,
                    hud_vw,
                    vh,
                    true,
                );
            }
        }
        HudMode::Race => {
            if !sim.started || sim.ended || sim.replay_open {
                // Grid, classification and film controls own the stage.
                return;
            }
            draw_race_broadcast_corners(painter, font_cx, layout_cx, sim, player_idx, hud_vw);
            draw_frameless_track_map(painter, sim, vh, false);
            draw_start_gantry_5(painter, font_cx, layout_cx, sim, hud_vw);

            let player = sim.cars[player_idx].clone();
            let player_gear = sim.effective_running_gear(player.name);
            draw_unified_cluster(
                painter,
                font_cx,
                layout_cx,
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

            if sim.phase == RacePhase::Racing {
                let feedback = &sim.feedback;
                if feedback.gain_seconds > 0. && feedback.gain != 0 {
                    let gain = feedback.gain;
                    let color = if gain > 0 {
                        TELEM_OPTIMAL
                    } else {
                        TELEM_REDLINE
                    };
                    painter
                        .fill(stripe(Rect::new(20., 115., 133., 139.), 6.), BG_PLATE)
                        .draw();
                    draw_text(
                        painter,
                        font_cx,
                        layout_cx,
                        &format!("{gain:+} PLACE{}", if gain.abs() > 1 { "S" } else { "" }),
                        32.,
                        132.,
                        13.,
                        FontWeight::BLACK,
                        color,
                        TextAlign::Left,
                        FontKind::Display,
                    );
                }
                for (i, occupied) in frankenrace_sim::race_feedback::alongside(&player, &sim.cars)
                    .iter()
                    .enumerate()
                {
                    if *occupied {
                        let side = if i == 0 { 1. } else { -1. };
                        let x = if i == 0 { 12. } else { hud_vw - 12. };
                        let cy = vh * 0.52;
                        let mut arrow = BezPath::new();
                        arrow.move_to((x, cy));
                        arrow.line_to((x + side * 18., cy - 21.));
                        arrow.line_to((x + side * 18., cy + 21.));
                        arrow.close_path();
                        painter.fill(&arrow, ACCENT_LIME).draw();
                        painter.stroke(&arrow, &Stroke::new(2.), BG_WELL).draw();
                    }
                }
                let notice = if sim.wrong_way_timer > 0.25 {
                    Some(("WRONG WAY", "Turn around to rejoin", TELEM_REDLINE))
                } else if let Some((ruling, _)) = &feedback.denial {
                    Some(("GATE DENIED", ruling.as_str(), TELEM_REDLINE))
                } else if feedback.worn {
                    Some(("TIRES WORN", "Box for fresh tires", TELEM_REDLINE))
                } else if sim.banner_timer > 0. {
                    Some((
                        sim.banner_text.as_str(),
                        sim.banner_sub.as_str(),
                        if sim.banner_text == "PERSONAL BEST" {
                            TELEM_PURPLE
                        } else {
                            ACCENT_LIME
                        },
                    ))
                } else {
                    None
                };
                if let Some((title, detail, color)) = notice {
                    let cx = hud_vw * 0.5;
                    let y = if hud_vw >= 940. { 25. } else { 148. };
                    painter
                        .fill(
                            stripe(Rect::new(cx - 181., y, cx + 181., y + 59.), 13.),
                            BG_PLATE,
                        )
                        .draw();
                    draw_text_skewed(
                        painter,
                        font_cx,
                        layout_cx,
                        title,
                        cx,
                        y + 27.,
                        25.,
                        FontWeight::BLACK,
                        color,
                        None,
                        TextAlign::Center,
                        FontKind::Display,
                        -7.,
                    );
                    draw_text(
                        painter,
                        font_cx,
                        layout_cx,
                        detail,
                        cx,
                        y + 47.,
                        13.,
                        FontWeight::BOLD,
                        TEXT_PRIMARY,
                        TextAlign::Center,
                        FontKind::Sans,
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
