use frankenrace_render::format::{
    ACCENT_LIME, ACCENT_LIME_TEXT, ACCENT_XENON, BG_ELEVATED, BG_PLATE_OPAQUE, BG_WELL,
    BORDER_HAIRLINE, TELEM_COLD, TELEM_OPTIMAL, TELEM_REDLINE, TELEM_REDLINE_BORDER,
    TELEM_REDLINE_SOFT, TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, clean_car_title,
    draw_scanlines, sanitize_scenario_title,
};
use frankenrace_render::text::{FontKind, TextAlign, draw_text};
use frankenrace_render3d::Camera3dMode;
use frankenrace_sim::{CityFilter, KMH_PER_UNIT, ScenarioKind, all_scenarios, track_catalog};
use masonry::core::BrushIndex;
use masonry::imaging::Painter;
use masonry::imaging::record::Scene;
use masonry::kurbo::{BezPath, Line, Rect, Size, Stroke};
use masonry::layout::AsUnit;
use masonry::parley::{FontContext, FontWeight, LayoutContext};
use masonry::peniko::Color;
use masonry::properties::Padding;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use xilem::style::Style as _;
use xilem::view::{
    FlexExt as _, ObjectFit, canvas, checkbox, flex_col, flex_row, image, label, sized_box,
    slider, text_input,
};
use xilem::{AnyWidgetView, WidgetView};

use crate::state::{
    AppState, GarageSubTab, LAB_DOCK_HEIGHT_PX, LabScenarioFilter, PIT_WALL_OVERLAY_WIDTH_PX,
    PitTab,
};
use crate::theme::{
    ChevronDir, body_text, chevron_button, collapsible_bar, console_row_button, ghost_button,
    hairline_divider, homologation_stamp, keycap_button, micro_tab_button, mono_font, mono_text,
    muted_text, pill_button, pill_button_dis, primary_button, record_button, section_bar,
    spec_hairline_strip, status_badge, ui_font, vector_chevron, vfd_cell, well_box,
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

fn scenario_tag(kind: ScenarioKind) -> &'static str {
    if LabScenarioFilter::Suspension.matches_kind(kind) {
        "SUSP"
    } else if LabScenarioFilter::Handling.matches_kind(kind) {
        "HNDL"
    } else {
        "ACCL"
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

/// Engineering-only corner load/temp/damper matrix inside sidebar telemetry (no HUD overlap).
fn render_corner_engineering_canvas(
    state: &AppState,
    scene: &mut Scene,
    size: Size,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
) {
    let w = size.width.max(1.0);
    let h = size.height.max(1.0);
    let mut painter = Painter::new(scene);

    let bg = Rect::new(0.0, 0.0, w, h);
    painter.fill(bg, BG_WELL).draw();
    draw_scanlines(&mut painter, bg, 8);
    painter.stroke(bg, &Stroke::new(1.0), BORDER_HAIRLINE).draw();

    let car = state.sim.player();
    let d = car.dynamics;
    // Sim wheels: [0: FR, 1: FL, 2: RR, 3: RL] -> explicit [FL, FR, RL, RR] mapping
    let corners = [("FL", 1usize), ("FR", 0usize), ("RL", 3usize), ("RR", 2usize)];

    // Column headers (proportional widths so narrow 340px overlay rail never clips right column)
    let hdr_y = 14.0;
    let cols = [w * 0.03, w * 0.22, w * 0.42, w * 0.63, w - 8.0];
    for (i, (x, title)) in [
        (cols[0], "CORNER"),
        (cols[1], "TEMP"),
        (cols[2], "LOAD kN"),
        (cols[3], "TRAVEL"),
        (cols[4], "SLIP °"),
    ]
    .iter()
    .enumerate()
    {
        draw_text(
            painter.by_ref_mut(),
            font_cx,
            layout_cx,
            title,
            *x,
            hdr_y,
            9.0,
            FontWeight::BOLD,
            TEXT_MUTED,
            if i == 4 {
                TextAlign::Right
            } else {
                TextAlign::Left
            },
            FontKind::Mono,
        );
    }

    painter
        .stroke(
            Line::new((6.0, 18.0), (w - 6.0, 18.0)),
            &Stroke::new(1.0),
            BORDER_HAIRLINE,
        )
        .draw();

    for (idx, (tag, wi)) in corners.iter().enumerate() {
        let row_y = 20.0 + idx as f64 * 17.0;
        if idx % 2 == 1 {
            painter
                .fill(
                    Rect::new(2.0, row_y - 1.0, w - 2.0, row_y + 15.0),
                    Color::from_rgba8(255, 255, 255, 7),
                )
                .draw();
        }
        let wheel = d.wheels[*wi];
        let temp = if wheel.temp_c > 1.0 {
            wheel.temp_c
        } else {
            35.0
        };
        let t_col = thermal_color(temp);
        let load_kn = wheel.load_n / 1000.0;
        let travel_mm = wheel.susp_travel_m * 1000.0;
        let slip_deg = wheel.slip_angle_rad.to_degrees();

        draw_text(
            painter.by_ref_mut(),
            font_cx,
            layout_cx,
            tag,
            cols[0],
            row_y + 11.0,
            9.5,
            FontWeight::BOLD,
            TEXT_PRIMARY,
            TextAlign::Left,
            FontKind::Mono,
        );
        draw_text(
            painter.by_ref_mut(),
            font_cx,
            layout_cx,
            &format!("{temp:>3.0}°C"),
            cols[1],
            row_y + 11.0,
            9.5,
            FontWeight::BOLD,
            t_col,
            TextAlign::Left,
            FontKind::Mono,
        );
        draw_text(
            painter.by_ref_mut(),
            font_cx,
            layout_cx,
            &format!("{load_kn:>5.2}"),
            cols[2],
            row_y + 11.0,
            9.5,
            FontWeight::MEDIUM,
            TEXT_SECONDARY,
            TextAlign::Left,
            FontKind::Mono,
        );
        draw_text(
            painter.by_ref_mut(),
            font_cx,
            layout_cx,
            &format!("{travel_mm:>+5.1}mm"),
            cols[3],
            row_y + 11.0,
            9.5,
            FontWeight::MEDIUM,
            ACCENT_XENON,
            TextAlign::Left,
            FontKind::Mono,
        );
        draw_text(
            painter.by_ref_mut(),
            font_cx,
            layout_cx,
            &format!("{slip_deg:>+5.1}"),
            cols[4],
            row_y + 11.0,
            9.5,
            FontWeight::MEDIUM,
            if slip_deg.abs() > 6.0 {
                ACCENT_LIME
            } else {
                TEXT_MUTED
            },
            TextAlign::Right,
            FontKind::Mono,
        );
    }
}

/// Wide horizontal 10s rolling trace oscilloscope inside the Lab Bottom Transport Deck.
fn render_bottom_trace_canvas(
    state: &AppState,
    scene: &mut Scene,
    size: Size,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
) {
    let w = size.width.max(1.0);
    let h = size.height.max(1.0);
    let mut painter = Painter::new(scene);

    let bg = Rect::new(0.0, 0.0, w, h);
    painter.fill(bg, BG_WELL).draw();
    draw_scanlines(&mut painter, bg, 8);
    painter.stroke(bg, &Stroke::new(1.0), BORDER_HAIRLINE).draw();

    draw_text(
        painter.by_ref_mut(),
        font_cx,
        layout_cx,
        "10s TRACE",
        7.0,
        12.0,
        8.0,
        FontWeight::BOLD,
        TEXT_MUTED,
        TextAlign::Left,
        FontKind::Mono,
    );
    for (x_off, lbl, col) in [
        (w - 54.0, "AY", ACCENT_XENON),
        (w - 30.0, "YAW", ACCENT_LIME),
        (w - 6.0, "STR", TELEM_OPTIMAL),
    ] {
        draw_text(
            painter.by_ref_mut(),
            font_cx,
            layout_cx,
            lbl,
            x_off,
            12.0,
            8.0,
            FontWeight::BOLD,
            col,
            TextAlign::Right,
            FontKind::Mono,
        );
    }

    let py0 = 15.0;
    let ph = (h - py0 - 4.0).max(8.0);
    let plot_rect = Rect::new(4.0, py0, (w - 4.0).max(10.0), py0 + ph);

    for frac in [0.25, 0.5, 0.75] {
        let y = py0 + ph * frac;
        let alpha = if (frac - 0.5).abs() < 0.01 { 48 } else { 18 };
        painter
            .stroke(
                Line::new((plot_rect.x0, y), (plot_rect.x1, y)),
                &Stroke::new(1.0),
                Color::from_rgba8(255, 255, 255, alpha),
            )
            .draw();
    }

    let history = &state.sim.lab.rolling_history;
    if history.len() >= 2 {
        let t_end = history.last().map_or(0.0, |p| p[0]);
        let t_start = (t_end - 10.0).max(history.first().map_or(0.0, |p| p[0]));
        let span = (t_end - t_start).max(0.5);

        painter.with_fill_clip(plot_rect, |painter| {
            let channels = [
                (1usize, 2.0_f64, ACCENT_XENON),
                (2usize, 2.5_f64, ACCENT_LIME),
                (3usize, 0.7_f64, TELEM_OPTIMAL),
            ];
            for (idx, scale, col) in channels {
                let mut path = BezPath::new();
                let mut started = false;
                for pt in history.iter().step_by(2) {
                    if pt[0] < t_start {
                        continue;
                    }
                    let nx = ((pt[0] - t_start) / span).clamp(0.0, 1.0);
                    let ny = (0.5 - (pt[idx] / scale) * 0.44).clamp(0.05, 0.95);
                    let px = plot_rect.x0 + nx * plot_rect.width();
                    let py = py0 + ny * ph;
                    if !started {
                        path.move_to((px, py));
                        started = true;
                    } else {
                        path.line_to((px, py));
                    }
                }
                if started {
                    painter.stroke(&path, &Stroke::new(1.5), col).draw();
                }
            }
        });
    } else {
        draw_text(
            painter.by_ref_mut(),
            font_cx,
            layout_cx,
            "DRIVE TO STREAM 120 HZ WAVEFORMS",
            w * 0.5,
            py0 + ph * 0.65,
            8.5,
            FontWeight::MEDIUM,
            TEXT_DIM,
            TextAlign::Center,
            FontKind::Mono,
        );
    }
}

fn active_vehicle_strip(state: &AppState) -> impl WidgetView<AppState> + use<> {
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
    let trans_str = if gear.cvt.is_some() {
        "CVT".to_string()
    } else {
        format!("{}MT", gear.gear_count)
    };
    let specs = vec![
        format!("{:.0} kW", gear.power_kw),
        format!("{:.0} kg", gear.operating_mass_kg()),
        layout_str.to_string(),
        trans_str,
    ];

    flex_col((
        flex_col((
            flex_row((
                flex_row((
                    homologation_stamp(&spec.game_short),
                    label(trim_chars(&clean_car_title(spec), 19))
                        .font(crate::theme::display_font())
                        .weight(FontWeight::BLACK)
                        .text_size(19.)
                        .color(TEXT_PRIMARY)
                        .flex(1.),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(7.px())
                .flex(1.0),
                ghost_button("Swap Car", |s: &mut AppState| {
                    s.garage_slot = 0;
                    s.garage_subtab = GarageSubTab::Catalog;
                    s.switch_tab(PitTab::Garage);
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
            crate::theme::power_scale(gear.power_kw, gear.operating_mass_kg()),
            collapsible_bar(
                "Vehicle specifications",
                layout_str,
                state.lab_open_specs,
                |s| {
                    s.lab_open_specs = !s.lab_open_specs;
                },
            ),
            state.lab_open_specs.then(|| spec_hairline_strip(&specs)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(6.px(), 6.px()))
        .gap(4.px()),
        hairline_divider(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn scenarios_and_spots_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let active_scen = state.sim.lab.active_scenario_id.clone();
    let active_spot = state.sim.lab.active_spot_id.clone();
    let has_active_item = active_scen.is_some() || active_spot.is_some();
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
                    || sanitize_scenario_title(s.name)
                        .to_ascii_lowercase()
                        .contains(&query_lower)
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
    const LAB_PAGE_SIZE: usize = 6;
    let total_pages = total_rows.div_ceil(LAB_PAGE_SIZE).max(1);
    let page = state.lab_scenario_page.min(total_pages - 1);
    let page_start = page * LAB_PAGE_SIZE;
    let page_end = (page_start + LAB_PAGE_SIZE).min(total_rows);

    let count_badge_str = format!("{} | {}/{}", total_rows, page + 1, total_pages);
    let mut all_rows: Vec<Box<AnyWidgetView<AppState>>> = Vec::with_capacity(total_rows);

    for s in matching_scens {
        let id = s.id.to_string();
        let is_active = active_scen.as_deref() == Some(s.id);
        let alt_stripe = (all_rows.len() % 2) == 1;
        let tag = scenario_tag(s.kind);
        let display = trim_chars(&sanitize_scenario_title(s.name), 27);
        let lead_badge: Box<AnyWidgetView<AppState>> = if is_active {
            Box::new(vector_chevron(ChevronDir::Right, 10.0, ACCENT_LIME_TEXT))
        } else {
            Box::new(
                label(tag)
                    .text_size(9.5)
                    .font(mono_font())
                    .weight(FontWeight::BOLD)
                    .color(TEXT_DIM),
            )
        };
        let row = console_row_button(
            is_active,
            alt_stripe,
            28.0,
            flex_row((
                lead_badge,
                label(display)
                    .text_size(12.0)
                    .font(ui_font())
                    .weight(if is_active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .color(if is_active {
                        ACCENT_LIME_TEXT
                    } else {
                        TEXT_PRIMARY
                    })
                    .flex(1.0),
                is_active.then(|| {
                    label("×")
                        .text_size(11.0)
                        .font(mono_font())
                        .weight(FontWeight::BOLD)
                        .color(ACCENT_LIME_TEXT)
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
            move |state: &mut AppState| {
                if is_active {
                    state.sim.return_to_lab_freeroam();
                } else {
                    state.sim.start_lab_scenario(&id);
                }
                state.visual3d.snap_interpolation();
            },
        );
        all_rows.push(Box::new(row));
    }

    for sp in matching_spots {
        let id = sp.id.clone();
        let is_active = active_spot.as_deref() == Some(sp.id.as_str());
        let alt_stripe = (all_rows.len() % 2) == 1;
        let display = trim_chars(&sanitize_scenario_title(&sp.name), 27);
        let lead_badge: Box<AnyWidgetView<AppState>> = if is_active {
            Box::new(vector_chevron(ChevronDir::Right, 10.0, ACCENT_LIME_TEXT))
        } else {
            Box::new(
                label("SPOT")
                    .text_size(9.5)
                    .font(mono_font())
                    .weight(FontWeight::BOLD)
                    .color(TEXT_DIM),
            )
        };
        let row = console_row_button(
            is_active,
            alt_stripe,
            28.0,
            flex_row((
                lead_badge,
                label(display)
                    .text_size(12.0)
                    .font(ui_font())
                    .weight(if is_active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .color(if is_active {
                        ACCENT_LIME_TEXT
                    } else {
                        TEXT_PRIMARY
                    })
                    .flex(1.0),
                is_active.then(|| {
                    label("×")
                        .text_size(11.0)
                        .font(mono_font())
                        .weight(FontWeight::BOLD)
                        .color(ACCENT_LIME_TEXT)
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
            move |state: &mut AppState| {
                if is_active {
                    state.sim.return_to_lab_freeroam();
                } else {
                    state.sim.start_lab_spot(&id);
                }
                state.visual3d.snap_interpolation();
            },
        );
        all_rows.push(Box::new(row));
    }

    let list_rows: Vec<Box<AnyWidgetView<AppState>>> = if total_rows == 0 {
        vec![Box::new(muted_text(
            "No tests or spots match the current filter.",
        ))]
    } else {
        all_rows.drain(page_start..page_end).collect()
    };

    let runner = &state.sim.scenario_runner;
    let active_title = runner
        .active
        .as_ref()
        .map(|spec| trim_chars(&sanitize_scenario_title(spec.name), 22))
        .or_else(|| {
            active_spot
                .as_deref()
                .map(|s| trim_chars(&sanitize_scenario_title(s), 22))
        })
        .unwrap_or_else(|| "Free Roam (Open Pad)".to_string());
    let active_sub = runner
        .active
        .as_ref()
        .map(|_| {
            format!(
                "{} | {:.2}s{}",
                trim_chars(&runner.phase, 18),
                runner.elapsed_s,
                if runner.human_took_over { " | MANUAL" } else { "" }
            )
        })
        .unwrap_or_else(|| {
            format!(
                "T#{} | t={:.2}s",
                state.sim.lab.sim_tick, state.sim.race_time
            )
        });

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
            .map(|s| trim_chars(s, 15))
            .unwrap_or_else(|| "session".to_string());
        sized_box(
            flex_row((
                status_badge("● REC", TELEM_REDLINE, TELEM_REDLINE, Color::WHITE),
                mono_text(
                    format!("{dir_short} | {}ev/{}m/{drops}d", r.event_count, r.marker_count),
                    TELEM_REDLINE,
                ),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
        )
        .padding(Padding::from_vh(3.px(), 5.px()))
        .background_color(TELEM_REDLINE_SOFT)
        .border(TELEM_REDLINE_BORDER, 1.px())
        .corner_radius(0.px())
    });

    let filter_btn = |f: LabScenarioFilter| {
        micro_tab_button(f.short_label(), filter == f, move |s: &mut AppState| {
            s.lab_scenario_filter = f;
            s.lab_scenario_page = 0;
        })
        .flex(1.0)
    };

    let status_msg = state.lab_status_msg.clone().map(|m| trim_chars(&m, 40));

    flex_col((
        section_bar("CHOOSE A TEST", Some(count_badge_str)),
        flex_col((
            well_box(
                flex_col((
                    flex_row((
                        label(active_title)
                            .font(crate::theme::display_font())
                            .weight(FontWeight::BOLD)
                            .text_size(15.)
                            .color(TEXT_PRIMARY)
                            .flex(1.),
                        flex_row((
                            chevron_button(ChevronDir::Left, false, |s: &mut AppState| {
                                s.sim.cycle_lab_item(-1);
                                s.visual3d.snap_interpolation();
                            }),
                            chevron_button(ChevronDir::Right, false, |s: &mut AppState| {
                                s.sim.cycle_lab_item(1);
                                s.visual3d.snap_interpolation();
                            }),
                            ghost_button("Reset [R]", |s: &mut AppState| {
                                s.sim.reset_active_lab_item();
                                s.visual3d.snap_interpolation();
                            }),
                        ))
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .gap(3.px()),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(4.px()),
                    flex_row((
                        mono_text(active_sub, TEXT_MUTED).flex(1.0),
                        has_active_item.then(|| {
                            ghost_button("× Free Roam", |s: &mut AppState| {
                                s.sim.return_to_lab_freeroam();
                                s.visual3d.snap_interpolation();
                            })
                        }),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(4.px()),
                    rec_bar,
                    status_msg.map(|msg| mono_text(msg, ACCENT_XENON)),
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
            .gap(2.px()),
            flex_row((
                text_input(state.lab_scenario_query.clone(), |s: &mut AppState, val| {
                    s.lab_scenario_query = val;
                    s.lab_scenario_page = 0;
                })
                .placeholder("Search tests or obstacles…")
                .flex(1.0),
                has_query.then(|| {
                    ghost_button("Clear", |s: &mut AppState| {
                        s.lab_scenario_query.clear();
                        s.lab_scenario_page = 0;
                    })
                }),
                chevron_button(ChevronDir::Left, page == 0, |s: &mut AppState| {
                    s.lab_scenario_page = s.lab_scenario_page.saturating_sub(1);
                }),
                chevron_button(ChevronDir::Right, page + 1 >= total_pages, |s: &mut AppState| {
                    s.lab_scenario_page += 1;
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(4.px()),
            flex_col(list_rows)
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(1.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(5.px(), 6.px()))
        .gap(5.px()),
        hairline_divider(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn live_telemetry_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let car = state.sim.player();
    let d = car.dynamics;
    let speed_kmh = car.speed * KMH_PER_UNIT;
    let ax_g = d.ax_mps2 / 9.81;
    let ay_g = d.ay_mps2 / 9.81;
    let open = state.lab_open_telemetry;
    let summary = format!("{speed_kmh:.0} km/h | G{}", d.gear);
    let slip_specs = vec![
        format!("Slip F/R {:+.2}/{:+.2}", d.front_slip_rad, d.rear_slip_rad),
        format!("Yaw {:+.2}", car.ang_vel),
        trim_chars(car.surface_name, 14),
    ];

    flex_col((
        collapsible_bar("LIVE 120 HZ TELEMETRY", summary, open, |s: &mut AppState| {
            s.lab_open_telemetry = !s.lab_open_telemetry;
        }),
        open.then(|| {
            flex_col((
                // Borderless 4-column VFD digital strip separated by 1px vertical hairlines
                sized_box(
                    flex_row((
                        vfd_cell("KM/H", format!("{speed_kmh:.0}"), TEXT_PRIMARY).flex(1.0),
                        sized_box(label(""))
                            .dims((1.px(), 26.px()))
                            .background_color(BORDER_HAIRLINE),
                        vfd_cell(
                            format!("RPM · G{}", d.gear),
                            format!("{:.0}", d.rpm),
                            ACCENT_LIME,
                        )
                        .flex(1.0),
                        sized_box(label(""))
                            .dims((1.px(), 26.px()))
                            .background_color(BORDER_HAIRLINE),
                        vfd_cell("LAT G", format!("{ay_g:+.2}g"), ACCENT_XENON).flex(1.0),
                        sized_box(label(""))
                            .dims((1.px(), 26.px()))
                            .background_color(BORDER_HAIRLINE),
                        vfd_cell("LONG G", format!("{ax_g:+.2}g"), TELEM_OPTIMAL).flex(1.0),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center),
                )
                .padding(Padding::from_vh(4.px(), 4.px()))
                .background_color(BG_WELL)
                .border(BORDER_HAIRLINE, 1.px()),
                sized_box(
                    canvas(|state: &mut AppState, ctx, scene: &mut Scene, size: Size| {
                        let (font_cx, layout_cx) = ctx.text_contexts();
                        render_corner_engineering_canvas(state, scene, size, font_cx, layout_cx);
                    })
                    .alt_text("120 Hz corner wheel temperature, load, travel and damper velocity"),
                )
                .height(92.px()),
                spec_hairline_strip(&slip_specs),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .padding(Padding::from_vh(5.px(), 6.px()))
            .gap(5.px())
        }),
        hairline_divider(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn camera_and_lighting_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let open = state.lab_open_camera;
    let cam = state.visual3d.camera_mode;
    let tod_h = state.visual3d.time_of_day_hours;
    let tod_hr = tod_h.floor() as u32 % 24;
    let tod_min = ((tod_h.fract()) * 60.0).floor() as u32 % 60;
    let tod_label = format!("{tod_hr:02}:{tod_min:02}");
    let wx_lbl = format!("Weather: {}", state.sim.weather_mode.label());
    let summary = format!("{} | {tod_label}", cam.label());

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

    flex_col((
        collapsible_bar("CAMERA & LIGHTING", summary, open, |s: &mut AppState| {
            s.lab_open_camera = !s.lab_open_camera;
        }),
        open.then(|| {
            flex_col((
                flex_row((
                    cam_btn("Chase", Camera3dMode::FarChase),
                    cam_btn("Close", Camera3dMode::TightChase),
                    cam_btn("Orbit", Camera3dMode::Orbit),
                ))
                .gap(4.px()),
                flex_row((
                    cam_btn("Hood", Camera3dMode::Bonnet),
                    cam_btn("Bumper", Camera3dMode::Bumper),
                    ghost_button("Reset Cam", |s: &mut AppState| {
                        s.visual3d.reset_camera();
                    })
                    .flex(1.0),
                ))
                .gap(4.px()),
                flex_row((
                    muted_text("Time of Day"),
                    mono_text(
                        format!("{tod_label} ({})", state.sim.light.label()),
                        ACCENT_LIME,
                    ),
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
                    pill_button(
                        if state.visual3d.auto_time_cycle {
                            "Sky: AUTO"
                        } else {
                            "Sky: MANUAL"
                        },
                        state.visual3d.auto_time_cycle,
                        |s: &mut AppState| {
                            s.visual3d.auto_time_cycle = !s.visual3d.auto_time_cycle;
                        },
                    ),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(4.px()),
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
            .padding(Padding::from_vh(5.px(), 6.px()))
            .gap(5.px())
        }),
        hairline_divider(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn map_and_traffic_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let open = state.lab_open_map;
    let cat = track_catalog();
    let route = state.sim.active_route();
    let ai_count = state.sim.lab.ai_count;
    let traffic_mode = state.sim.lab.traffic_mode;
    let filter = state.track_city_filter;
    let clean_route = trim_chars(&sanitize_scenario_title(&route.name), 18);
    let summary = format!("{clean_route} | {ai_count} AI");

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

    flex_col((
        collapsible_bar("MAP & TRAFFIC", summary, open, |s: &mut AppState| {
            s.lab_open_map = !s.lab_open_map;
        }),
        open.then(|| {
            flex_col((
                flex_row((
                    body_text(trim_chars(&sanitize_scenario_title(&route.name), 26)),
                    mono_text(format!("{:.2} km", route.length_m / 1000.0), ACCENT_LIME),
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
                    pill_button("< Prev Map", false, |s: &mut AppState| {
                        let f = s.track_city_filter;
                        s.sim.cycle_track(f, -1);
                    })
                    .flex(1.0),
                    pill_button("Next Map >", false, |s: &mut AppState| {
                        let f = s.track_city_filter;
                        s.sim.cycle_track(f, 1);
                    })
                    .flex(1.0),
                ))
                .gap(4.px()),
                flex_row((
                    muted_text("Traffic"),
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
            .padding(Padding::from_vh(5.px(), 6.px()))
            .gap(5.px())
        }),
        hairline_divider(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn quick_inspector_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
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
        format!("{ev_count} ev | {frame_count} jpg")
    } else {
        "idle".to_string()
    };

    let ev_summary = if let Some(ev) = qi.events.get(qi.selected_event_idx) {
        format!(
            "Ev {}/{}: {} @ T#{} ({:.2}s)",
            qi.selected_event_idx + 1,
            ev_count,
            trim_chars(&ev.kind, 14),
            ev.tick_start,
            ev.t_start_s,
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

    flex_col((
        collapsible_bar("SESSION INSPECTOR", summary, open, |s: &mut AppState| {
            s.lab_open_inspector = !s.lab_open_inspector;
        }),
        open.then(|| {
            flex_col((
                mono_text(session_label, ACCENT_LIME),
                report_err.map(|e| {
                    sized_box(mono_text(format!("Error: {}", trim_chars(&e, 34)), TELEM_REDLINE))
                        .padding(Padding::all(5.px()))
                        .background_color(TELEM_REDLINE_SOFT)
                        .border(TELEM_REDLINE_BORDER, 1.px())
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
                .gap(4.px()),
                flex_row((
                    pill_button_dis("< Prev Ev", false, qi.selected_event_idx == 0, |s: &mut AppState| {
                        let cur = s.quick_inspector.selected_event_idx;
                        if cur > 0 {
                            s.quick_inspector.select_event(cur - 1);
                        }
                    })
                    .flex(1.0),
                    pill_button_dis(
                        "Next Ev >",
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
                .gap(4.px()),
                mono_text(ev_summary, ACCENT_XENON),
                flex_row((
                    pill_button_dis("< Frame", false, qi.selected_frame_idx == 0, |s: &mut AppState| {
                        let cur = s.quick_inspector.selected_frame_idx;
                        if cur > 0 {
                            s.quick_inspector.select_frame(cur - 1);
                        }
                    })
                    .flex(1.0),
                    pill_button_dis(
                        "Frame >",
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
                .gap(4.px()),
                muted_text(frame_summary),
                brush.map(|img_brush| {
                    sized_box(image(img_brush).fit(ObjectFit::Contain))
                        .height(132.px())
                        .background_color(BG_WELL)
                        .border(BORDER_HAIRLINE, 1.px())
                }),
                (!telem.is_empty()).then(|| well_box(mono_text(trim_chars(&telem, 46), ACCENT_XENON))),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .padding(Padding::from_vh(5.px(), 6.px()))
            .gap(5.px())
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

pub fn lab_tab(state: &AppState) -> impl WidgetView<AppState> + use<> {
    flex_col((
        active_vehicle_strip(state),
        scenarios_and_spots_section(state),
        live_telemetry_section(state),
        camera_and_lighting_section(state),
        map_and_traffic_section(state),
        quick_inspector_section(state),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(0.px())
}

/// Expanded Lab Transport & 10s Trace Scrubbing Deck (60px dock height).
///
/// Houses Record [1], Mark [2], Pause [4], Step [5], SlowMo [6] plus active session filename
/// beside the wide horizontal 10s TRACE oscilloscope canvas (`AY`, `YAW`, `STR`).
pub fn lab_bottom_bar(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let rec = state.sim.lab_recorder.is_some();
    let paused = state.sim.lab.paused;
    let scale = state.sim.lab.time_scale();

    let rec_name = state
        .sim
        .lab_recorder
        .as_ref()
        .and_then(|r| r.session_dir.file_name())
        .and_then(|s| s.to_str())
        .or_else(|| {
            state
                .quick_inspector
                .session_dir
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
        })
        .unwrap_or("standby-trace");
    let rec_meta = if let Some(r) = &state.sim.lab_recorder {
        format!("{} | {}t/{}m", trim_chars(rec_name, 16), r.tick_count, r.marker_count)
    } else {
        trim_chars(rec_name, 20)
    };
    let right_reserve = if state.is_rail_overlay() && state.pit_wall_open {
        PIT_WALL_OVERLAY_WIDTH_PX + 8.0
    } else {
        8.0
    };

    sized_box(
        flex_row((
            // Left: Two-row compact transport deck (~450px wide so 992px stage never clips)
            flex_col((
                flex_row((
                    record_button(rec, if rec { "■ Stop [1]" } else { "● Rec [1]" }, |s: &mut AppState| {
                        s.toggle_lab_recording();
                    }),
                    keycap_button("2", "Mark", false, !rec, |s: &mut AppState| {
                        s.trigger_lab_marker();
                    }),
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
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(4.px()),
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
                    sized_box(
                        mono_text(
                            rec_meta,
                            if rec { TELEM_REDLINE } else { TEXT_MUTED },
                        ),
                    )
                    .padding(Padding::from_vh(2.px(), 6.px()))
                    .background_color(BG_ELEVATED)
                    .border(BORDER_HAIRLINE, 1.px()),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(4.px()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(3.px()),
            // Right/Center Flex: Wide 10s TRACE Telemetry Waveform Canvas
            sized_box(
                canvas(|state: &mut AppState, ctx, scene: &mut Scene, size: Size| {
                    let (font_cx, layout_cx) = ctx.text_contexts();
                    render_bottom_trace_canvas(state, scene, size, font_cx, layout_cx);
                })
                .alt_text("10 second live telemetry trace oscilloscope for AY, YAW, and STR"),
            )
            .height(50.px())
            .flex(1.0),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(8.px()),
    )
    .height(LAB_DOCK_HEIGHT_PX.px())
    .padding(Padding {
        left: 8.px(),
        right: right_reserve.px(),
        top: 4.px(),
        bottom: 4.px(),
    })
    .background_color(BG_PLATE_OPAQUE)
    .border(BORDER_HAIRLINE, 1.px())
    .corner_radius(0.px())
}
