use frankenrace_render::text::{FontKind, TextAlign, draw_text};
use frankenrace_render3d::Camera3dMode;
use frankenrace_sim::{
    CityFilter, KMH_PER_UNIT, ScenarioKind, all_scenarios, track_catalog,
};
use masonry::core::BrushIndex;
use masonry::imaging::Painter;
use masonry::imaging::record::Scene;
use masonry::kurbo::{BezPath, Circle, Line, Rect, RoundedRect, Size, Stroke};
use masonry::layout::AsUnit;
use masonry::parley::{FontContext, FontWeight, LayoutContext};
use masonry::peniko::Color;
use masonry::properties::Padding;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use xilem::style::Style as _;
use xilem::view::{
    FlexExt as _, ObjectFit, button, canvas, checkbox, flex_col, flex_row, image, label,
    sized_box, slider, text_input,
};
use xilem::{AnyWidgetView, WidgetView};

use crate::state::{AppState, GarageSubTab, LabScenarioFilter, PitTab};
use crate::theme::{
    ACCENT_CYAN, ACCENT_CYAN_BORDER, ACCENT_CYAN_SOFT, ACCENT_GOLD, ACCENT_GOLD_BORDER,
    ACCENT_GOLD_SOFT, ACCENT_GREEN, ACCENT_RED, ACCENT_RED_BORDER, ACCENT_RED_SOFT, BG_RAIL,
    BG_WELL, BORDER_CARD, BORDER_SUBTLE, FLAG_YELLOW, TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY, body_text, card_box, collapsible_bar, ghost_button, keycap_button, metric_tile,
    mono_font, mono_text, muted_text, pill_button, pill_button_dis, primary_button, record_button,
    section_heading, status_badge, well_box,
};

fn trim_chars(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        input.to_string()
    } else {
        let mut s: String = input.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

fn thermal_color(temp_c: f64) -> Color {
    if temp_c < 55.0 {
        Color::from_rgb8(0x38, 0xbd, 0xf8)
    } else if temp_c < 75.0 {
        Color::from_rgb8(0x22, 0xd3, 0xee)
    } else if temp_c <= 105.0 {
        ACCENT_GREEN
    } else if temp_c <= 122.0 {
        FLAG_YELLOW
    } else {
        ACCENT_RED
    }
}

fn scenario_tag(kind: ScenarioKind) -> &'static str {
    if LabScenarioFilter::Suspension.matches_kind(kind) {
        "SUSP"
    } else if LabScenarioFilter::Handling.matches_kind(kind) {
        "HNDL"
    } else {
        "ACCL"
    }
}

fn render_telemetry_studio_canvas(
    state: &AppState,
    scene: &mut Scene,
    size: Size,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
) {
    let w = size.width.max(1.0);
    let h = size.height.max(1.0);
    let mut painter = Painter::new(scene);

    let bg = RoundedRect::new(0.0, 0.0, w, h, 7.0);
    painter.fill(bg, BG_WELL).draw();
    painter.stroke(bg, &Stroke::new(1.0), BORDER_SUBTLE).draw();

    let car = state.sim.player();
    let d = car.dynamics;
    let history = &state.sim.lab.rolling_history;

    // Divider between left corner/G instrumentation and right 10s rolling plot
    let split_x = (w * 0.42).clamp(112.0, 140.0);
    painter
        .stroke(
            Line::new((split_x, 6.0), (split_x, h - 6.0)),
            &Stroke::new(1.0),
            BORDER_SUBTLE,
        )
        .draw();

    // --- Left Top: 4-Corner Suspension Travel & Tire Thermal Blocks ---
    draw_text(
        painter.by_ref_mut(),
        font_cx,
        layout_cx,
        "SUSP & TIRE °C",
        8.0,
        15.0,
        8.5,
        FontWeight::BOLD,
        TEXT_DIM,
        TextAlign::Left,
        FontKind::Mono,
    );

    // Sim wheel order: [0: FR, 1: FL, 2: RR, 3: RL]; display FL, FR, RL, RR
    let corners = [
        ("FL", 1usize),
        ("FR", 0usize),
        ("RL", 3usize),
        ("RR", 2usize),
    ];
    let col_w = (split_x - 16.0) / 4.0;
    let bar_top = 20.0;
    let bar_h = 32.0;
    let mid_y = bar_top + bar_h * 0.5;

    // Zero datum line across suspension meters
    painter
        .stroke(
            Line::new((8.0, mid_y), (split_x - 8.0, mid_y)),
            &Stroke::new(1.0),
            Color::from_rgba8(255, 255, 255, 42),
        )
        .draw();

    for (idx, (tag, wi)) in corners.iter().enumerate() {
        let cx = 8.0 + idx as f64 * col_w;
        let bar_x = cx + (col_w - 12.0) * 0.5;
        let track = RoundedRect::new(bar_x, bar_top, bar_x + 12.0, bar_top + bar_h, 3.0);
        painter
            .fill(track, Color::from_rgba8(255, 255, 255, 14))
            .draw();

        let travel_m = d.wheels[*wi].susp_travel_m;
        let norm = (travel_m / 0.08).clamp(-1.0, 1.0);
        let fill_len = (norm.abs() * (bar_h * 0.48)).max(1.5);
        let (y0, y1, col) = if norm >= 0.0 {
            (mid_y - fill_len, mid_y, ACCENT_CYAN)
        } else {
            (mid_y, mid_y + fill_len, ACCENT_GOLD)
        };
        let fill_rr = RoundedRect::new(bar_x + 1.5, y0, bar_x + 10.5, y1, 2.0);
        painter.fill(fill_rr, col).draw();

        // Corner temp pill underneath
        let temp_c = d.wheels[*wi].temp_c;
        let t_col = thermal_color(temp_c);
        let t_box = RoundedRect::new(cx + 2.0, bar_top + bar_h + 4.0, cx + col_w - 2.0, bar_top + bar_h + 21.0, 3.0);
        painter
            .fill(t_box, t_col.with_alpha(0.20))
            .draw();
        painter
            .stroke(t_box, &Stroke::new(1.0), t_col.with_alpha(0.65))
            .draw();
        draw_text(
            painter.by_ref_mut(),
            font_cx,
            layout_cx,
            &format!("{tag}"),
            cx + col_w * 0.5,
            bar_top + bar_h + 15.5,
            8.0,
            FontWeight::BOLD,
            t_col,
            TextAlign::Center,
            FontKind::Mono,
        );
    }

    // --- Left Bottom: G-Force Friction Circle ---
    let g_cx = split_x * 0.5;
    let g_cy = h - 22.0;
    let g_r = 17.5;
    let ring = Circle::new((g_cx, g_cy), g_r);
    painter
        .fill(ring, Color::from_rgba8(255, 255, 255, 10))
        .draw();
    painter
        .stroke(ring, &Stroke::new(1.0), Color::from_rgba8(255, 255, 255, 42))
        .draw();
    painter
        .stroke(
            Circle::new((g_cx, g_cy), g_r * 0.55),
            &Stroke::new(0.8),
            Color::from_rgba8(255, 255, 255, 20),
        )
        .draw();
    painter
        .stroke(
            Line::new((g_cx - g_r, g_cy), (g_cx + g_r, g_cy)),
            &Stroke::new(0.8),
            Color::from_rgba8(255, 255, 255, 24),
        )
        .draw();
    painter
        .stroke(
            Line::new((g_cx, g_cy - g_r), (g_cx, g_cy + g_r)),
            &Stroke::new(0.8),
            Color::from_rgba8(255, 255, 255, 24),
        )
        .draw();

    let ax_g = (d.ax_mps2 / 9.81).clamp(-1.6, 1.6);
    let ay_g = (d.ay_mps2 / 9.81).clamp(-1.6, 1.6);
    let gx = g_cx + (ay_g / 1.5) * (g_r - 3.0);
    let gy = g_cy - (ax_g / 1.5) * (g_r - 3.0);
    painter
        .stroke(Line::new((g_cx, g_cy), (gx, gy)), &Stroke::new(1.5), ACCENT_CYAN)
        .draw();
    painter
        .fill(Circle::new((gx, gy), 3.4), ACCENT_CYAN)
        .draw();
    draw_text(
        painter.by_ref_mut(),
        font_cx,
        layout_cx,
        "1.5g",
        8.0,
        h - 8.0,
        8.0,
        FontWeight::MEDIUM,
        TEXT_DIM,
        TextAlign::Left,
        FontKind::Mono,
    );

    // --- Right Zone: 10s Rolling Oscilloscope ---
    let px0 = split_x + 8.0;
    let pw = (w - px0 - 8.0).max(20.0);
    let py0 = 22.0;
    let ph = (h - py0 - 10.0).max(20.0);

    draw_text(
        painter.by_ref_mut(),
        font_cx,
        layout_cx,
        "10s TRACE",
        px0,
        15.0,
        8.5,
        FontWeight::BOLD,
        TEXT_DIM,
        TextAlign::Left,
        FontKind::Mono,
    );
    draw_text(
        painter.by_ref_mut(),
        font_cx,
        layout_cx,
        "AY",
        w - 58.0,
        15.0,
        8.0,
        FontWeight::BOLD,
        ACCENT_CYAN,
        TextAlign::Right,
        FontKind::Mono,
    );
    draw_text(
        painter.by_ref_mut(),
        font_cx,
        layout_cx,
        "YAW",
        w - 32.0,
        15.0,
        8.0,
        FontWeight::BOLD,
        ACCENT_GOLD,
        TextAlign::Right,
        FontKind::Mono,
    );
    draw_text(
        painter.by_ref_mut(),
        font_cx,
        layout_cx,
        "STR",
        w - 8.0,
        15.0,
        8.0,
        FontWeight::BOLD,
        ACCENT_GREEN,
        TextAlign::Right,
        FontKind::Mono,
    );

    let plot_rect = Rect::new(px0, py0, px0 + pw, py0 + ph);
    painter
        .fill(RoundedRect::from_rect(plot_rect, 4.0), Color::from_rgba8(0, 0, 0, 68))
        .draw();

    for frac in [0.25, 0.5, 0.75] {
        let y = py0 + ph * frac;
        let alpha = if (frac - 0.5).abs() < 0.01 { 46 } else { 18 };
        painter
            .stroke(
                Line::new((px0, y), (px0 + pw, y)),
                &Stroke::new(1.0),
                Color::from_rgba8(255, 255, 255, alpha),
            )
            .draw();
    }

    if history.len() >= 2 {
        let t_end = history.last().map_or(0.0, |p| p[0]);
        let t_start = (t_end - 10.0).max(history.first().map_or(0.0, |p| p[0]));
        let span = (t_end - t_start).max(0.5);

        painter.with_fill_clip(plot_rect, |painter| {
            let channels = [
                (1usize, 2.0_f64, ACCENT_CYAN),
                (2usize, 2.5_f64, ACCENT_GOLD),
                (3usize, 0.7_f64, ACCENT_GREEN),
            ];
            for (idx, scale, col) in channels {
                let mut path = BezPath::new();
                let mut started = false;
                for pt in history.iter().step_by(2) {
                    if pt[0] < t_start {
                        continue;
                    }
                    let nx = ((pt[0] - t_start) / span).clamp(0.0, 1.0);
                    let ny = (0.5 - (pt[idx] / scale) * 0.44).clamp(0.04, 0.96);
                    let px = px0 + nx * pw;
                    let py = py0 + ny * ph;
                    if !started {
                        path.move_to((px, py));
                        started = true;
                    } else {
                        path.line_to((px, py));
                    }
                }
                if started {
                    painter.stroke(&path, &Stroke::new(1.75), col).draw();
                }
            }
        });
    }
}

trait PainterMutExt<'a, S: masonry::imaging::PaintSink + ?Sized> {
    fn by_ref_mut(&mut self) -> &mut Painter<'a, S>;
}

impl<'a, S: masonry::imaging::PaintSink + ?Sized> PainterMutExt<'a, S> for Painter<'a, S> {
    fn by_ref_mut(&mut self) -> &mut Painter<'a, S> {
        self
    }
}

fn active_vehicle_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let spec = state.sim.car_model_for("YOU");
    let gear = state.sim.effective_running_gear_for_slot(0);
    let layout_str = if gear.is_motorcycle {
        "Moto"
    } else if gear.is_awd() {
        "AWD"
    } else if gear.front_drive_fraction > 0.55 {
        "FWD"
    } else {
        "RWD"
    };
    let stats_line = format!(
        "{:.0} kW · {:.0} kg · {} · {}-Spd",
        gear.power_kw,
        gear.operating_mass_kg(),
        layout_str,
        gear.gear_count
    );

    card_box(
        flex_col((
            flex_row((
                flex_row((
                    section_heading("TEST VEHICLE"),
                    status_badge(
                        spec.game_short.clone(),
                        ACCENT_CYAN_SOFT,
                        ACCENT_CYAN_BORDER,
                        ACCENT_CYAN,
                    ),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(6.px()),
                pill_button("Swap Car →", false, |s: &mut AppState| {
                    s.garage_slot = 0;
                    s.garage_subtab = GarageSubTab::Catalog;
                    s.switch_tab(PitTab::Garage);
                }),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center),
            body_text(trim_chars(&spec.name, 34)),
            mono_text(stats_line, TEXT_MUTED),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(4.px()),
    )
}

fn scenarios_and_spots_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let active_scen = state.sim.lab.active_scenario_id.clone();
    let active_spot = state.sim.lab.active_spot_id.clone();
    let filter = state.lab_scenario_filter;
    let query_lower = state.lab_scenario_query.trim().to_ascii_lowercase();
    let has_query = !state.lab_scenario_query.is_empty();

    let max_milestone = if track_catalog().route_by_id("proving-ground/flat_pad").is_some() {
        2
    } else {
        1
    };

    let all_scens: Vec<_> = all_scenarios()
        .into_iter()
        .filter(|s| s.milestone <= max_milestone)
        .collect();

    let matching_scens: Vec<_> = all_scens
        .iter()
        .filter(|s| {
            filter.matches_kind(s.kind)
                && (query_lower.is_empty()
                    || s.name.to_ascii_lowercase().contains(&query_lower)
                    || s.id.to_ascii_lowercase().contains(&query_lower)
                    || s.description.to_ascii_lowercase().contains(&query_lower))
        })
        .collect();

    let matching_spots: Vec<_> = if matches!(filter, LabScenarioFilter::All | LabScenarioFilter::Spots)
    {
        state
            .sim
            .spots
            .iter()
            .filter(|sp| {
                query_lower.is_empty()
                    || sp.name.to_ascii_lowercase().contains(&query_lower)
                    || sp.id.to_ascii_lowercase().contains(&query_lower)
                    || sp.note.to_ascii_lowercase().contains(&query_lower)
            })
            .collect()
    } else {
        Vec::new()
    };

    let total_rows = matching_scens.len() + matching_spots.len();
    const LAB_PAGE_SIZE: usize = 5;
    let total_pages = total_rows.div_ceil(LAB_PAGE_SIZE).max(1);
    let page = state.lab_scenario_page.min(total_pages - 1);
    let page_start = page * LAB_PAGE_SIZE;
    let page_end = (page_start + LAB_PAGE_SIZE).min(total_rows);

    let count_badge_str = format!("{} tests · {}/{}", total_rows, page + 1, total_pages);
    let mut all_rows: Vec<Box<AnyWidgetView<AppState>>> = Vec::with_capacity(total_rows);

    for s in matching_scens {
        let id = s.id.to_string();
        let is_active = active_scen.as_deref() == Some(s.id);
        let tag = scenario_tag(s.kind);
        let row = button(
            flex_row((
                label(if is_active { "▶" } else { tag })
                    .text_size(9.5)
                    .font(mono_font())
                    .weight(FontWeight::BOLD)
                    .color(if is_active { ACCENT_CYAN } else { TEXT_DIM }),
                label(trim_chars(s.name, 26))
                    .text_size(11.5)
                    .weight(if is_active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .color(if is_active {
                        TEXT_PRIMARY
                    } else {
                        TEXT_SECONDARY
                    })
                    .flex(1.0),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
            move |state: &mut AppState| {
                state.sim.start_lab_scenario(&id);
                state.visual3d.snap_interpolation();
            },
        )
        .padding(Padding::from_vh(4.px(), 8.px()))
        .background_color(if is_active {
            ACCENT_CYAN_SOFT
        } else {
            BG_WELL
        })
        .border(
            if is_active {
                ACCENT_CYAN_BORDER
            } else {
                BORDER_SUBTLE
            },
            1.px(),
        )
        .corner_radius(5.px());
        all_rows.push(Box::new(row));
    }

    for sp in matching_spots {
        let id = sp.id.clone();
        let is_active = active_spot.as_deref() == Some(sp.id.as_str());
        let row = button(
            flex_row((
                label(if is_active { "★" } else { "SPOT" })
                    .text_size(9.5)
                    .font(mono_font())
                    .weight(FontWeight::BOLD)
                    .color(if is_active { ACCENT_GOLD } else { TEXT_DIM }),
                label(trim_chars(&sp.name, 26))
                    .text_size(11.5)
                    .weight(if is_active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .color(if is_active {
                        TEXT_PRIMARY
                    } else {
                        TEXT_SECONDARY
                    })
                    .flex(1.0),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
            move |state: &mut AppState| {
                state.sim.start_lab_spot(&id);
                state.visual3d.snap_interpolation();
            },
        )
        .padding(Padding::from_vh(4.px(), 8.px()))
        .background_color(if is_active {
            ACCENT_GOLD_SOFT
        } else {
            BG_WELL
        })
        .border(
            if is_active {
                ACCENT_GOLD_BORDER
            } else {
                BORDER_SUBTLE
            },
            1.px(),
        )
        .corner_radius(5.px());
        all_rows.push(Box::new(row));
    }

    let mut list_rows: Vec<Box<AnyWidgetView<AppState>>> = if total_rows == 0 {
        vec![Box::new(muted_text(
            "No tests or spots match the current filter.",
        ))]
    } else {
        all_rows.drain(page_start..page_end).collect()
    };
    let _ = &mut list_rows;

    let runner = &state.sim.scenario_runner;
    let active_title = runner
        .active
        .as_ref()
        .map(|spec| trim_chars(spec.name, 20))
        .or_else(|| active_spot.as_deref().map(|s| trim_chars(s, 20)))
        .unwrap_or_else(|| "Free Roam (Open Pad)".to_string());
    let active_sub = runner
        .active
        .as_ref()
        .map(|_| {
            format!(
                "{} · {:.2}s{}",
                trim_chars(&runner.phase, 22),
                runner.elapsed_s,
                if runner.human_took_over {
                    " · MANUAL"
                } else {
                    ""
                }
            )
        })
        .unwrap_or_else(|| format!("T#{} · t={:.2}s", state.sim.lab.sim_tick, state.sim.race_time));

    let rec_bar = state.sim.lab_recorder.as_ref().map(|r| {
        let drops = state
            .capture_encoder
            .as_ref()
            .and_then(|e| e.lock().ok().map(|g| g.dropped_count()))
            .unwrap_or(0);
        let dir_short = r
            .session_dir
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| trim_chars(s, 14))
            .unwrap_or_else(|| "session".to_string());
        sized_box(
            flex_row((
                status_badge("● REC", ACCENT_RED_SOFT, ACCENT_RED_BORDER, ACCENT_RED),
                mono_text(
                    format!("{dir_short} · {}ev/{}m/{drops}d", r.event_count, r.marker_count),
                    ACCENT_RED,
                ),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
        )
        .padding(Padding::from_vh(4.px(), 6.px()))
        .background_color(ACCENT_RED_SOFT)
        .border(ACCENT_RED_BORDER, 1.px())
        .corner_radius(5.px())
    });

    let filter_btn = |f: LabScenarioFilter| {
        pill_button(f.short_label(), filter == f, move |s: &mut AppState| {
            s.lab_scenario_filter = f;
            s.lab_scenario_page = 0;
        })
        .flex(1.0)
    };

    let status_msg = state.lab_status_msg.clone().map(|m| trim_chars(&m, 40));

    card_box(
        flex_col((
            flex_row((
                section_heading("SCENARIOS & OBSTACLES"),
                flex_row((
                    mono_text(count_badge_str, TEXT_MUTED),
                    pill_button_dis("‹", false, page == 0, |s: &mut AppState| {
                        s.lab_scenario_page = s.lab_scenario_page.saturating_sub(1);
                    }),
                    pill_button_dis("›", false, page + 1 >= total_pages, |s: &mut AppState| {
                        s.lab_scenario_page += 1;
                    }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(4.px()),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center),
            well_box(
                flex_col((
                    flex_row((
                        body_text(active_title).flex(1.0),
                        flex_row((
                            ghost_button("‹", |s: &mut AppState| {
                                s.sim.cycle_lab_item(-1);
                                s.visual3d.snap_interpolation();
                            }),
                            ghost_button("›", |s: &mut AppState| {
                                s.sim.cycle_lab_item(1);
                                s.visual3d.snap_interpolation();
                            }),
                            ghost_button("Reset", |s: &mut AppState| {
                                s.sim.reset_active_lab_item();
                                s.visual3d.snap_interpolation();
                            }),
                        ))
                        .gap(3.px()),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(4.px()),
                    mono_text(active_sub, ACCENT_GOLD),
                    rec_bar,
                    status_msg.map(|msg| mono_text(msg, ACCENT_CYAN)),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(3.px()),
            ),
            flex_row((
                filter_btn(LabScenarioFilter::All),
                filter_btn(LabScenarioFilter::Suspension),
                filter_btn(LabScenarioFilter::Handling),
                filter_btn(LabScenarioFilter::AccelBrake),
                filter_btn(LabScenarioFilter::Spots),
            ))
            .gap(4.px()),
            flex_row((
                text_input(state.lab_scenario_query.clone(), |s: &mut AppState, val| {
                    s.lab_scenario_query = val;
                    s.lab_scenario_page = 0;
                })
                .placeholder("Search scenarios or obstacles…")
                .flex(1.0),
                has_query.then(|| {
                    ghost_button("Clear", |s: &mut AppState| {
                        s.lab_scenario_query.clear();
                        s.lab_scenario_page = 0;
                    })
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(4.px()),
            flex_col(list_rows)
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(3.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn live_telemetry_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let car = state.sim.player();
    let d = car.dynamics;
    let speed_kmh = car.speed * KMH_PER_UNIT;
    let ax_g = d.ax_mps2 / 9.81;
    let ay_g = d.ay_mps2 / 9.81;
    let open = state.lab_open_telemetry;
    let summary = format!("{speed_kmh:.0} km/h · G{}", d.gear);
    let footer = format!(
        "Slip F/R {:+.2}/{:+.2} · Yaw {:+.2} · {}",
        d.front_slip_rad,
        d.rear_slip_rad,
        car.ang_vel,
        trim_chars(car.surface_name, 14)
    );

    card_box(
        flex_col((
            collapsible_bar("LIVE 120 HZ TELEMETRY", summary, open, |s: &mut AppState| {
                s.lab_open_telemetry = !s.lab_open_telemetry;
            }),
            open.then(|| {
                flex_col((
                    flex_row((
                        metric_tile("KM/H", format!("{speed_kmh:.0}"), ACCENT_CYAN).flex(1.0),
                        metric_tile(
                            format!("GEAR {}", d.gear),
                            format!("{:.0}", d.rpm),
                            TEXT_PRIMARY,
                        )
                        .flex(1.0),
                        metric_tile("LAT G", format!("{ay_g:+.2}g"), ACCENT_GOLD).flex(1.0),
                        metric_tile("LONG G", format!("{ax_g:+.2}g"), ACCENT_GREEN).flex(1.0),
                    ))
                    .gap(4.px()),
                    sized_box(
                        canvas(|state: &mut AppState, ctx, scene: &mut Scene, size: Size| {
                            let (font_cx, layout_cx) = ctx.text_contexts();
                            render_telemetry_studio_canvas(state, scene, size, font_cx, layout_cx);
                        })
                        .alt_text("120 Hz suspension, tire thermal, G-circle and oscilloscope telemetry"),
                    )
                    .height(124.px()),
                    mono_text(footer, TEXT_MUTED),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(5.px())
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn camera_and_lighting_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let open = state.lab_open_camera;
    let cam = state.visual3d.camera_mode;
    let tod_h = state.visual3d.time_of_day_hours;
    let tod_hr = tod_h.floor() as u32 % 24;
    let tod_min = ((tod_h.fract()) * 60.0).floor() as u32 % 60;
    let tod_label = format!("{tod_hr:02}:{tod_min:02}");
    let wx_lbl = format!("Weather: {}", state.sim.weather_mode.label());
    let summary = format!("{} · {tod_label}", cam.label());

    let cam_btn = |lbl: &'static str, mode: Camera3dMode| {
        pill_button(lbl, cam == mode, move |s: &mut AppState| {
            s.visual3d.camera_mode = mode;
            s.visual3d.reset_camera_drag();
        })
        .flex(1.0)
    };
    let tod_btn = |lbl: &'static str, hour: f32| {
        let active = (tod_h - hour).abs() < 1.0;
        pill_button(lbl, active, move |s: &mut AppState| {
            s.visual3d.time_of_day_hours = hour;
            s.visual3d.auto_time_cycle = false;
        })
        .flex(1.0)
    };

    card_box(
        flex_col((
            collapsible_bar("CAMERA & LIGHTING", summary, open, |s: &mut AppState| {
                s.lab_open_camera = !s.lab_open_camera;
            }),
            open.then(|| {
                flex_col((
                    flex_row((
                        cam_btn("Chase", Camera3dMode::FarChase),
                        cam_btn("Close", Camera3dMode::TightChase),
                        cam_btn("Side/Orbit", Camera3dMode::Orbit),
                    ))
                    .gap(4.px()),
                    flex_row((
                        cam_btn("Hood", Camera3dMode::Bonnet),
                        cam_btn("Bumper", Camera3dMode::Bumper),
                        ghost_button("Reset Drag", |s: &mut AppState| {
                            s.visual3d.reset_camera_drag();
                        })
                        .flex(1.0),
                    ))
                    .gap(4.px()),
                    flex_row((
                        muted_text("Time of Day"),
                        mono_text(format!("{tod_label} ({})", state.sim.light.label()), ACCENT_GOLD),
                    ))
                    .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                    .cross_axis_alignment(CrossAxisAlignment::Center),
                    slider(0.0, 23.95, f64::from(tod_h), |s: &mut AppState, v| {
                        s.visual3d.time_of_day_hours = v as f32;
                        s.visual3d.auto_time_cycle = false;
                    }),
                    flex_row((
                        tod_btn("Dawn", 6.2),
                        tod_btn("Noon", 12.0),
                        tod_btn("Dusk", 17.8),
                        tod_btn("Night", 22.0),
                    ))
                    .gap(4.px()),
                    flex_row((
                        pill_button(wx_lbl, false, |s: &mut AppState| {
                            let next = s.sim.weather_mode.next();
                            s.sim.set_weather_mode(next);
                        })
                        .flex(1.0),
                        checkbox("Auto Sky", state.visual3d.auto_time_cycle, |s: &mut AppState, v| {
                            s.visual3d.auto_time_cycle = v;
                        }),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(6.px()),
                    flex_row((
                        checkbox("Viewport HUD", state.sim.show_hud, |s: &mut AppState, v| {
                            s.sim.show_hud = v;
                        }),
                        checkbox("Car Labels", state.sim.show_labels, |s: &mut AppState, v| {
                            s.sim.show_labels = v;
                        }),
                    ))
                    .gap(12.px()),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(5.px())
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn map_and_traffic_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let open = state.lab_open_map;
    let cat = track_catalog();
    let route = state.sim.active_route();
    let ai_count = state.sim.lab.ai_count;
    let traffic_mode = state.sim.lab.traffic_mode;
    let filter = state.track_city_filter;
    let summary = format!("{} · {} AI", trim_chars(&route.name, 16), ai_count);

    let city_btn = |cf: CityFilter| {
        pill_button(cf.short_label(), filter == cf, move |s: &mut AppState| {
            s.track_city_filter = cf;
            if let Some(slug) = cf.slug()
                && s.sim.active_route().city_id != slug
            {
                let cat_now = track_catalog();
                if let Some(&idx) = cat_now.filter_routes(cf).first() {
                    let id = cat_now.routes[idx].id.clone();
                    s.sim.set_track(&id);
                }
            }
        })
        .flex(1.0)
    };

    let ai_btn = |n: usize| {
        pill_button(format!("{n}"), ai_count == n, move |s: &mut AppState| {
            let mode = s.sim.lab.traffic_mode;
            s.sim.set_lab_ai_count(n, mode);
        })
        .flex(1.0)
    };

    card_box(
        flex_col((
            collapsible_bar("MAP & TRAFFIC", summary, open, |s: &mut AppState| {
                s.lab_open_map = !s.lab_open_map;
            }),
            open.then(|| {
                flex_col((
                    flex_row((
                        body_text(trim_chars(&route.name, 26)),
                        mono_text(format!("{:.2} km", route.length_m / 1000.0), ACCENT_CYAN),
                    ))
                    .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                    .cross_axis_alignment(CrossAxisAlignment::Center),
                    flex_row((
                        city_btn(CityFilter::All),
                        city_btn(CityFilter::SanDiego),
                        city_btn(CityFilter::ProvingGround),
                        city_btn(CityFilter::Dijon),
                        city_btn(CityFilter::Gt4),
                    ))
                    .gap(4.px()),
                    flex_row((
                        pill_button("‹ Prev Map", false, |s: &mut AppState| {
                            let f = s.track_city_filter;
                            s.sim.cycle_track(f, -1);
                        })
                        .flex(1.0),
                        pill_button("Next Map ›", false, |s: &mut AppState| {
                            let f = s.track_city_filter;
                            s.sim.cycle_track(f, 1);
                        })
                        .flex(1.0),
                    ))
                    .gap(5.px()),
                    flex_row((
                        muted_text("Traffic:"),
                        ai_btn(0),
                        ai_btn(1),
                        ai_btn(2),
                        ai_btn(3),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(4.px()),
                    flex_row((
                        pill_button(
                            format!("Behavior: {}", traffic_mode.label()),
                            false,
                            |s: &mut AppState| {
                                let next = s.sim.lab.traffic_mode.toggle();
                                let count = s.sim.lab.ai_count;
                                s.sim.set_lab_ai_count(count, next);
                            },
                        )
                        .flex(1.0),
                        mono_text(format!("{} maps", cat.routes.len()), TEXT_DIM),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(6.px()),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(5.px())
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn quick_inspector_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let open = state.lab_open_inspector;
    let qi = &state.quick_inspector;
    let report_err = state.sim.lab.last_report_error.clone();
    let session_label = qi
        .session_dir
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .map(|s| trim_chars(s, 30))
        .or_else(|| {
            state
                .sim
                .lab
                .last_session_dir
                .as_deref()
                .map(|s| trim_chars(s, 30))
        })
        .unwrap_or_else(|| "No session loaded".to_string());

    let ev_count = qi.events.len();
    let frame_count = qi.frame_paths.len();
    let summary = if ev_count > 0 || frame_count > 0 {
        format!("{ev_count} ev · {frame_count} jpg")
    } else {
        "idle".to_string()
    };

    let ev_summary = if let Some(ev) = qi.events.get(qi.selected_event_idx) {
        format!(
            "Ev {}/{}: {} @ T#{} ({:.2}s) sev {:.2}",
            qi.selected_event_idx + 1,
            ev_count,
            trim_chars(&ev.kind, 16),
            ev.tick_start,
            ev.t_start_s,
            ev.severity
        )
    } else {
        "0 recorded events".to_string()
    };
    let frame_summary = if let Some(p) = qi.frame_paths.get(qi.selected_frame_idx) {
        format!(
            "Frame {}/{}: {}",
            qi.selected_frame_idx + 1,
            frame_count,
            p.file_name().and_then(|s| s.to_str()).unwrap_or("frame.jpg")
        )
    } else {
        "No keyframes in session".to_string()
    };
    let brush = qi.decoded_frame.clone();
    let telem = qi.telemetry_line.clone();

    card_box(
        flex_col((
            collapsible_bar("SESSION INSPECTOR", summary, open, |s: &mut AppState| {
                s.lab_open_inspector = !s.lab_open_inspector;
            }),
            open.then(|| {
                flex_col((
                    mono_text(session_label, ACCENT_GOLD),
                    report_err.map(|e| {
                        sized_box(mono_text(format!("Report error: {}", trim_chars(&e, 34)), ACCENT_RED))
                            .padding(Padding::all(5.px()))
                            .background_color(ACCENT_RED_SOFT)
                            .border(ACCENT_RED_BORDER, 1.px())
                            .corner_radius(4.px())
                    }),
                    flex_row((
                        primary_button("Load Latest", |s: &mut AppState| {
                            if !s.quick_inspector.load_latest_from_disk() {
                                s.lab_status_msg = Some("No saved recordings found".to_string());
                            }
                        })
                        .flex(1.0),
                        pill_button("Open Folder", false, |s: &mut AppState| {
                            s.open_recordings_folder();
                        })
                        .flex(1.0),
                    ))
                    .gap(5.px()),
                    flex_row((
                        pill_button_dis("‹ Prev Ev", false, qi.selected_event_idx == 0, |s: &mut AppState| {
                            let cur = s.quick_inspector.selected_event_idx;
                            if cur > 0 {
                                s.quick_inspector.select_event(cur - 1);
                            }
                        })
                        .flex(1.0),
                        pill_button_dis(
                            "Next Ev ›",
                            false,
                            qi.selected_event_idx + 1 >= ev_count,
                            |s: &mut AppState| {
                                let cur = s.quick_inspector.selected_event_idx;
                                if cur + 1 < s.quick_inspector.events.len() {
                                    s.quick_inspector.select_event(cur + 1);
                                }
                            },
                        )
                        .flex(1.0),
                    ))
                    .gap(5.px()),
                    mono_text(ev_summary, FLAG_YELLOW),
                    flex_row((
                        pill_button_dis("‹ Frame", false, qi.selected_frame_idx == 0, |s: &mut AppState| {
                            let cur = s.quick_inspector.selected_frame_idx;
                            if cur > 0 {
                                s.quick_inspector.select_frame(cur - 1);
                            }
                        })
                        .flex(1.0),
                        pill_button_dis(
                            "Frame ›",
                            false,
                            qi.selected_frame_idx + 1 >= frame_count,
                            |s: &mut AppState| {
                                let cur = s.quick_inspector.selected_frame_idx;
                                if cur + 1 < s.quick_inspector.frame_paths.len() {
                                    s.quick_inspector.select_frame(cur + 1);
                                }
                            },
                        )
                        .flex(1.0),
                    ))
                    .gap(5.px()),
                    muted_text(frame_summary),
                    brush.map(|img_brush| {
                        sized_box(image(img_brush).fit(ObjectFit::Contain))
                            .height(136.px())
                            .background_color(BG_WELL)
                            .border(BORDER_CARD, 1.px())
                            .corner_radius(6.px())
                    }),
                    (!telem.is_empty()).then(|| well_box(mono_text(trim_chars(&telem, 46), ACCENT_CYAN))),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(5.px())
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

pub fn lab_tab(state: &AppState) -> impl WidgetView<AppState> + use<> {
    flex_col((
        active_vehicle_card(state),
        scenarios_and_spots_card(state),
        live_telemetry_card(state),
        camera_and_lighting_card(state),
        map_and_traffic_card(state),
        quick_inspector_card(state),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(8.px())
}

fn dock_divider() -> impl WidgetView<AppState> {
    sized_box(label(""))
        .width(1.px())
        .height(22.px())
        .background_color(BORDER_CARD)
}

pub fn lab_bottom_bar(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let rec = state.sim.lab_recorder.is_some();
    let paused = state.sim.lab.paused;
    let scale = state.sim.lab.time_scale();
    let rec_badge = state.sim.lab_recorder.as_ref().map(|r| {
        status_badge(
            format!("{}t·{}m", r.tick_count, r.marker_count),
            ACCENT_RED_SOFT,
            ACCENT_RED_BORDER,
            ACCENT_RED,
        )
    });

    sized_box(
        flex_row((
            // Group 1: Capture
            flex_row((
                record_button(rec, if rec { "■ Stop [1]" } else { "● Rec [1]" }, |s: &mut AppState| {
                    s.toggle_lab_recording();
                }),
                keycap_button("2", "Mark", false, !rec, |s: &mut AppState| {
                    s.trigger_lab_marker();
                }),
                rec_badge,
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(4.px()),
            dock_divider(),
            // Group 2: Fixed Clock
            flex_row((
                keycap_button(
                    "4",
                    if paused { "Play" } else { "Pause" },
                    paused,
                    false,
                    |s: &mut AppState| {
                        s.sim.lab.paused = !s.sim.lab.paused;
                    },
                ),
                keycap_button("5", "Step", false, false, |s: &mut AppState| {
                    s.sim.lab.paused = true;
                    s.sim.lab.step_once = true;
                }),
                keycap_button(
                    "6",
                    format!("{scale}x"),
                    (scale - 1.0).abs() > 0.01,
                    false,
                    |s: &mut AppState| {
                        let next_s = s.sim.lab.cycle_time_scale();
                        s.lab_status_msg = Some(format!("Lab time scale: {next_s}x"));
                    },
                ),
                keycap_button("3", "Reset", false, false, |s: &mut AppState| {
                    s.sim.reset_active_lab_item();
                    s.visual3d.snap_interpolation();
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(4.px()),
            dock_divider(),
            // Group 3: Flow & Camera
            flex_row((
                keycap_button("7", "Spot", false, false, |s: &mut AppState| {
                    if let Ok(sp) = s.sim.bookmark_current_spot() {
                        s.lab_status_msg = Some(format!("Bookmarked: {}", sp.id));
                    }
                }),
                keycap_button("8", "Next", false, false, |s: &mut AppState| {
                    s.sim.cycle_lab_item(1);
                    s.visual3d.snap_interpolation();
                }),
                keycap_button("C", "Cam", false, false, |s: &mut AppState| {
                    s.visual3d.camera_mode = s.visual3d.camera_mode.next_driving();
                    s.visual3d.reset_camera_drag();
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(4.px()),
        ))
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(6.px()),
    )
    .height(44.px())
    .padding(Padding::from_vh(5.px(), 10.px()))
    .background_color(BG_RAIL)
    .border(BORDER_SUBTLE, 1.px())
}
