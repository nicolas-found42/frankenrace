use frankenrace_render::format::{
    ACCENT_LIME, ACCENT_LIME_TEXT, ACCENT_XENON, BG_ELEVATED, BG_ROW_ALT, BG_ROW_EVEN, BG_WELL,
    BORDER_BEVEL_HI, BORDER_HAIRLINE, TELEM_COLD, TELEM_OPTIMAL, TEXT_DIM, TEXT_MUTED,
    TEXT_PRIMARY, clean_car_title, clean_catalog_columns, display_driver_name,
    sanitize_scenario_title,
};
use frankenrace_render::render_lap_plot;
use frankenrace_sim::{
    CityFilter, GameFilter, GarageSetup, ROSTER, SECTOR_COUNT, car_catalog, track_catalog,
};
use masonry::imaging::Painter;
use masonry::imaging::record::Scene;
use masonry::kurbo::{BezPath, Line, Rect, Size, Stroke};
use masonry::layout::AsUnit;
use masonry::parley::FontWeight;
use masonry::peniko::Color;
use masonry::properties::Padding;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use xilem::style::Style as _;
use xilem::view::{
    FlexExt as _, button, canvas, checkbox, flex_col, flex_row, label, portal, prose, sized_box,
    slider, text_input,
};
use xilem::{AnyWidgetView, WidgetView};

use crate::lab_panel::lab_tab;
use crate::state::{
    AppState, GarageSubTab, PIT_WALL_OVERLAY_WIDTH_PX, PIT_WALL_WIDTH_PX, PitTab,
};
use crate::theme::{
    BG_RAIL, BG_RAIL_OVERLAY, ChevronDir, body_text, collapsible_bar, console_row_button,
    display_font, ghost_button, hairline_divider, homologation_stamp, micro_tab_button,
    mode_tab_button, mono_font, mono_text, muted_text, pill_button, pill_button_dis,
    primary_button, section_bar, spec_hairline_strip, ui_font, vector_chevron, well_box,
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

fn next_city_filter(cur: CityFilter) -> CityFilter {
    let idx = CityFilter::ALL
        .iter()
        .position(|c| *c == cur)
        .unwrap_or(0);
    CityFilter::ALL[(idx + 1) % CityFilter::ALL.len()]
}

// --- Custom Calibrated Ruler & Bipolar Toe Bar Renderer (Vello) ---

fn render_ruler_track_canvas(
    scene: &mut Scene,
    size: Size,
    min: f64,
    max: f64,
    value: f64,
    bipolar_zero: bool,
) {
    let w = size.width.max(1.0);
    let h = size.height.max(1.0);
    let mut painter = Painter::new(scene);

    let bg = Rect::new(0.0, 0.0, w, h);
    painter.fill(bg, BG_WELL).draw();
    painter.stroke(bg, &Stroke::new(1.0), BORDER_HAIRLINE).draw();

    let span = (max - min).max(1e-6);
    let norm = ((value - min) / span).clamp(0.0, 1.0);
    let cur_x = 2.0 + norm * (w - 4.0);

    // Fill track: center-origin if bipolar (Toe), else left-origin
    if bipolar_zero {
        let zero_norm = ((0.0 - min) / span).clamp(0.0, 1.0);
        let zx = 2.0 + zero_norm * (w - 4.0);
        let (x0, x1) = if cur_x >= zx {
            (zx, cur_x)
        } else {
            (cur_x, zx)
        };
        if (x1 - x0) > 0.5 {
            painter
                .fill(
                    Rect::new(x0, 3.0, x1, h - 3.0),
                    ACCENT_LIME.with_alpha(0.36),
                )
                .draw();
        }
        // Center 0.00° datum mark
        painter
            .stroke(
                Line::new((zx, 1.0), (zx, h - 1.0)),
                &Stroke::new(1.5),
                ACCENT_XENON,
            )
            .draw();
    } else if norm > 0.005 {
        painter
            .fill(
                Rect::new(2.0, 3.0, cur_x, h - 3.0),
                ACCENT_LIME.with_alpha(0.28),
            )
            .draw();
    }

    // Calibrated ruler tick marks
    const TICKS: usize = 16;
    for i in 1..TICKS {
        let tx = 2.0 + (i as f64 / TICKS as f64) * (w - 4.0);
        let major = i % 4 == 0;
        let th = if major { h * 0.48 } else { h * 0.28 };
        painter
            .stroke(
                Line::new((tx, h - th), (tx, h - 1.0)),
                &Stroke::new(1.0),
                Color::from_rgba8(255, 255, 255, if major { 64 } else { 28 }),
            )
            .draw();
    }

    // Sharp 4px x 14px lime vertical slider cursor + FM2/GT4 downward pointer triangle
    let cx0 = (cur_x - 2.0).clamp(1.0, (w - 5.0).max(1.0));
    painter
        .fill(
            Rect::new(cx0, 2.0, cx0 + 4.0, (h - 1.0).max(3.0)),
            ACCENT_LIME,
        )
        .draw();
    let mut ptr = BezPath::new();
    ptr.move_to((cur_x - 3.5, 1.0));
    ptr.line_to((cur_x + 3.5, 1.0));
    ptr.line_to((cur_x, 5.5));
    ptr.close_path();
    painter.fill(&ptr, ACCENT_XENON).draw();
}

// --- Timing Tower & Race Panel ---

fn timing_tower_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let rows: Vec<_> = if state.sim.tower.is_empty() {
        let mut cars: Vec<_> = state.sim.cars.iter().collect();
        cars.sort_by_key(|car| car.rank);
        cars.into_iter()
            .enumerate()
            .map(|(i, c)| {
                let comp = if c.compound == 1 { "W" } else { "S" };
                let pos_col = match c.rank {
                    1 => ACCENT_LIME,
                    2 => TEXT_PRIMARY,
                    3 => Color::from_rgb8(0xcd, 0x7f, 0x32),
                    _ => TEXT_MUTED,
                };
                let driver_label = display_driver_name(c.name);
                sized_box(
                    flex_row((
                        label(format!("P{}", c.rank))
                            .text_size(11.0)
                            .font(mono_font())
                            .weight(FontWeight::BLACK)
                            .color(pos_col),
                        label(driver_label.to_string())
                            .text_size(11.5)
                            .font(ui_font())
                            .weight(if c.is_player {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .color(if c.is_player {
                                ACCENT_LIME
                            } else {
                                TEXT_PRIMARY
                            })
                            .flex(1.0),
                        mono_text(format!("[{comp}] L{}", c.lap), TEXT_MUTED),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(6.px()),
                )
                .height(28.px())
                .padding(Padding::from_vh(2.px(), 8.px()))
                .background_color(if c.is_player {
                    BG_ELEVATED
                } else if i % 2 == 1 {
                    BG_ROW_ALT
                } else {
                    BG_ROW_EVEN
                })
            })
            .collect()
    } else {
        let leader_elapsed = state.sim.tower[0].elapsed;
        state
            .sim
            .tower
            .iter()
            .enumerate()
            .map(|(idx, row)| {
                let is_you = row.driver == "YOU";
                let gap = if idx == 0 {
                    "LEAD".to_string()
                } else {
                    format!("+{:.2}s", (row.elapsed - leader_elapsed).max(0.0))
                };
                let pos_col = match idx {
                    0 => ACCENT_LIME,
                    1 => TEXT_PRIMARY,
                    2 => Color::from_rgb8(0xcd, 0x7f, 0x32),
                    _ => TEXT_MUTED,
                };
                sized_box(
                    flex_row((
                        label(format!("P{}", idx + 1))
                            .text_size(11.0)
                            .font(mono_font())
                            .weight(FontWeight::BLACK)
                            .color(pos_col),
                        label(display_driver_name(&row.driver).to_string())
                            .text_size(11.5)
                            .font(ui_font())
                            .weight(if is_you {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .color(if is_you { ACCENT_LIME } else { TEXT_PRIMARY })
                            .flex(1.0),
                        mono_text(
                            format!("L{}S{} {:.1}s {gap}", row.lap, row.sector, row.duration),
                            if is_you { ACCENT_XENON } else { TEXT_MUTED },
                        ),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(6.px()),
                )
                .height(28.px())
                .padding(Padding::from_vh(2.px(), 8.px()))
                .background_color(if is_you {
                    BG_ELEVATED
                } else if idx % 2 == 1 {
                    BG_ROW_ALT
                } else {
                    BG_ROW_EVEN
                })
            })
            .collect()
    };

    flex_col((
        section_bar(
            "TIMING TOWER",
            Some(if state.sim.tower.is_empty() {
                format!("{} CARS", state.sim.cars.len())
            } else {
                "SPLIT   GAP TO P1".into()
            }),
        ),
        flex_col(rows)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .padding(Padding::from_vh(4.px(), 4.px()))
            .gap(1.px()),
        hairline_divider(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn race_grid_assignment_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let slot = state.garage_slot.min(ROSTER.len() - 1);
    let slot_buttons: Vec<_> = ROSTER
        .iter()
        .enumerate()
        .map(|(i, drv)| {
            let short_lbl = if *drv == "YOU" {
                "YOU"
            } else {
                display_driver_name(drv)
            };
            pill_button(
                short_lbl
                    .split_once(". ")
                    .map_or(short_lbl, |(_, surname)| surname),
                i == slot,
                move |s: &mut AppState| {
                    s.garage_slot = i;
                },
            )
            .flex(1.0)
        })
        .collect();

    let spec = state.sim.car_model_for(ROSTER[slot]);

    flex_col((
        section_bar("DRIVER & OPPONENT SLOTS", None),
        flex_col((
            flex_row(slot_buttons).gap(3.px()),
            flex_row((
                homologation_stamp(&spec.game_short),
                body_text(trim_chars(&clean_car_title(spec), 24)).flex(1.0),
                ghost_button("Swap", |s: &mut AppState| {
                    s.garage_subtab = GarageSubTab::Catalog;
                    s.switch_tab(PitTab::Garage);
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(6.px(), 6.px()))
        .gap(5.px()),
        hairline_divider(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

pub(crate) fn circuit_preview() -> impl WidgetView<AppState> {
    sized_box(
        canvas(|state: &mut AppState, _, scene: &mut Scene, size: Size| {
            let mut painter = Painter::new(scene);
            let (outline, _, _, _) = frankenrace_render::hud::route_outline(
                &state.sim,
                Rect::new(5., 5., size.width - 5., size.height - 5.),
            );
            painter.stroke(&outline, &Stroke::new(5.), BG_WELL).draw();
            painter
                .stroke(outline, &Stroke::new(2.25), ACCENT_LIME)
                .draw();
        })
        .alt_text("Active course outline"),
    )
    .dims((68.px(), 54.px()))
}

fn circuit_selector_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let cat = track_catalog();
    let active = state.sim.active_route();
    let filter = state.track_city_filter;
    let count = cat.count_by_city(filter);
    let series_lbl = format!("Series: {} ({count})", filter.label());
    let city_name = state
        .sim
        .active_city()
        .map_or("Classic Circuit", |c| c.name.as_str());
    let route_line = trim_chars(
        &if active.name.starts_with(city_name) {
            sanitize_scenario_title(&active.name)
        } else {
            format!(
                "{} · {}",
                sanitize_scenario_title(city_name),
                sanitize_scenario_title(&active.name)
            )
        },
        34,
    );
    let meta_items = vec![
        format!("{:.2} km", active.length_m / 1000.0),
        active.source_badge().to_string(),
        format!("{}% sky", (active.sky_clear * 100.0).round() as i32),
    ];

    flex_col((
        section_bar("CIRCUIT & EVENT", Some(format!("{} tracks", cat.routes.len()))),
        flex_col((
            well_box(
                flex_row((
                    circuit_preview(),
                    flex_col((body_text(route_line), spec_hairline_strip(&meta_items)))
                        .cross_axis_alignment(CrossAxisAlignment::Start)
                        .gap(3.px())
                        .flex(1.),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(10.px()),
            ),
            pill_button(series_lbl, filter != CityFilter::All, |state: &mut AppState| {
                let next = next_city_filter(state.track_city_filter);
                state.track_city_filter = next;
                if let Some(slug) = next.slug()
                    && state.sim.active_route().city_id != slug
                {
                    let cat_now = track_catalog();
                    let matches = cat_now.filter_routes(next);
                    if let Some(&first_idx) = matches.first() {
                        let id = cat_now.routes[first_idx].id.clone();
                        state.sim.set_track(&id);
                    }
                }
            }),
            flex_row((
                pill_button("< Prev Route", false, |state: &mut AppState| {
                    let f = state.track_city_filter;
                    state.sim.cycle_track(f, -1);
                })
                .flex(1.0),
                pill_button("Next Route >", false, |state: &mut AppState| {
                    let f = state.track_city_filter;
                    state.sim.cycle_track(f, 1);
                })
                .flex(1.0),
            ))
            .gap(4.px()),
            state.sim.world_collider.is_some().then(|| {
                let is_free = state.sim.free_roam;
                let surf = state.sim.player().surface_name;
                let elev = state.sim.player().elev_m;
                flex_row((
                    pill_button(
                        if is_free { "Mode: Free Roam" } else { "Mode: Circuit" },
                        is_free,
                        |state: &mut AppState| {
                            state.sim.free_roam = !state.sim.free_roam;
                        },
                    )
                    .flex(1.0),
                    mono_text(format!("{surf} | {elev:+.1}m"), ACCENT_LIME),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(6.px())
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(5.px(), 6.px()))
        .gap(5.px()),
        hairline_divider(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn conditions_and_pit_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let weather_now = state.sim.weather_label.clone();
    let tire_status = state.sim.tire_status.clone();
    let pit_label = state.sim.pit_call_label.clone();
    let can_pit = state.sim.can_request_pit();
    let tire_choice = state.sim.tire_choice;

    // Compact 6-cell horizontal sector bar (replaces 6 floating pills)
    let sector_cells: Vec<_> = (0..SECTOR_COUNT)
        .map(|i| {
            let pct = (state.sim.water[i] * 100.0).round() as i32;
            let yellow = state.sim.flags[i] != 0;
            let (bg, fg) = if yellow {
                (ACCENT_LIME, ACCENT_LIME_TEXT)
            } else if pct > 35 {
                (TELEM_COLD, Color::WHITE)
            } else {
                (BG_ROW_ALT, TEXT_MUTED)
            };
            sized_box(
                flex_col((
                    label(format!("S{}", i + 1))
                        .text_size(8.0)
                        .font(mono_font())
                        .weight(FontWeight::BOLD)
                        .color(fg),
                    label(format!("{pct}%"))
                        .text_size(8.5)
                        .font(mono_font())
                        .weight(FontWeight::BOLD)
                        .color(if yellow {
                            ACCENT_LIME_TEXT
                        } else {
                            TEXT_PRIMARY
                        }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(1.px()),
            )
            .padding(Padding::from_vh(2.px(), 2.px()))
            .background_color(bg)
            .border(BORDER_HAIRLINE, 1.px())
            .flex(1.0)
        })
        .collect();

    flex_col((
        section_bar("TIRE STRATEGY & PIT", None),
        flex_col((
            flex_row((body_text(weather_now), mono_text(tire_status, ACCENT_LIME)))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center),
            flex_row(sector_cells).gap(0.px()),
            flex_row((
                pill_button("Slicks [S]", tire_choice == 0, |state: &mut AppState| {
                    state.sim.tire_choice = 0;
                })
                .flex(1.0),
                pill_button("Wets [W]", tire_choice == 1, |state: &mut AppState| {
                    state.sim.tire_choice = 1;
                })
                .flex(1.0),
            ))
            .gap(4.px()),
            pill_button_dis(pit_label, can_pit, !can_pit, |state: &mut AppState| {
                let comp = state.sim.tire_choice;
                state.sim.request_pit(comp);
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(5.px(), 6.px()))
        .gap(5.px()),
        hairline_divider(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn track_controls_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let cam_lbl = format!("Camera [C]: {}", state.visual3d.camera_mode.label());
    let tod_h = state.visual3d.time_of_day_hours;
    let tod_hr = tod_h.floor() as u32 % 24;
    let tod_min = ((tod_h.fract()) * 60.0).floor() as u32 % 60;
    let tod_lbl = format!(
        "{:02}:{:02} ({})",
        tod_hr,
        tod_min,
        state.sim.light.label()
    );
    let auto_tod = state.visual3d.auto_time_cycle;
    let wx_lbl = format!("Weather: {}", state.sim.weather_mode.label());
    let show_labels = state.sim.show_labels;
    let show_hud = state.sim.show_hud;
    let auto_drive = state.sim.auto_drive;

    let tod_btn = |lbl: &'static str, hour: f32| {
        pill_button(lbl, (tod_h - hour).abs() < 1.0, move |s: &mut AppState| {
            s.visual3d.time_of_day_hours = hour;
            s.visual3d.auto_time_cycle = false;
        })
        .flex(1.0)
    };

    flex_col((
        section_bar("CAMERA & ENVIRONMENT", None),
        flex_col((
            pill_button(cam_lbl, false, |state: &mut AppState| {
                state.visual3d.camera_mode = state.visual3d.camera_mode.next_driving();
                state.visual3d.reset_camera_drag();
            }),
            flex_row((muted_text("Time of Day"), mono_text(tod_lbl, ACCENT_LIME)))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center),
            slider(0.0, 23.95, f64::from(tod_h), |state: &mut AppState, v| {
                state.visual3d.time_of_day_hours = v as f32;
                state.visual3d.auto_time_cycle = false;
            }),
            flex_row((
                tod_btn("Dawn", 6.2),
                tod_btn("Noon", 12.0),
                tod_btn("Dusk", 17.8),
                tod_btn("Night", 22.0),
            ))
            .gap(4.px()),
            flex_row((
                pill_button(wx_lbl, false, |state: &mut AppState| {
                    let next = state.sim.weather_mode.next();
                    state.sim.set_weather_mode(next);
                })
                .flex(1.0),
                pill_button(
                    if auto_tod {
                        "Auto Sky: ON"
                    } else {
                        "Auto Sky: OFF"
                    },
                    auto_tod,
                    |state: &mut AppState| {
                        state.visual3d.auto_time_cycle = !state.visual3d.auto_time_cycle;
                    },
                )
                .flex(1.0),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(4.px()),
            flex_row((
                checkbox("AI Assist", auto_drive, |state: &mut AppState, v| {
                    state.sim.auto_drive = v;
                }),
                checkbox("Labels", show_labels, |state: &mut AppState, v| {
                    state.sim.show_labels = v;
                }),
                checkbox("HUD", show_hud, |state: &mut AppState, v| {
                    state.sim.show_hud = v;
                }),
            ))
            .gap(10.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(5.px(), 6.px()))
        .gap(5.px()),
        hairline_divider(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn race_desk_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let radio = state.sim.radio_msg.clone();
    let target = state.sim.target_kmh;
    let actual = state.sim.actual_kmh;
    let ruling = state.sim.ruling.clone();

    let leaders_line = if state.sim.leaders.is_empty() {
        "Awaiting Lap 1 sectors".to_string()
    } else {
        state
            .sim
            .leaders
            .iter()
            .take(5)
            .map(|r| format!("L{}:{}", r.lap, display_driver_name(&r.driver)))
            .collect::<Vec<_>>()
            .join(" | ")
    };

    flex_col((
        section_bar("RACE ENGINEER", None),
        flex_col((well_box(
            flex_col((
                prose(radio).text_size(11.5).text_color(TEXT_PRIMARY),
                mono_text(
                    format!("Target {target} km/h | Actual {actual} km/h"),
                    TELEM_OPTIMAL,
                ),
                prose(format!("Steward: {ruling}"))
                    .text_size(10.5)
                    .text_color(TEXT_MUTED),
                mono_text(leaders_line, TEXT_DIM),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(3.px()),
        ),))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(5.px(), 6.px())),
        hairline_divider(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn workshop_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let open = state.open_race_workshop;
    let open_drills = state.open_drills;
    let open_laps = state.open_laps;
    let open_consistency = state.open_consistency;
    let open_season = state.open_season;

    let drill_wet = state.sim.drill_weather_wet;
    let drill_state = state.sim.drill_state.clone();

    let lap_count = state.sim.laps.len();
    let lap_a_label = state
        .sim
        .laps
        .get(state.sim.lap_a)
        .map_or("A: none".to_string(), |l| format!("A: {}", trim_chars(&l.label, 12)));
    let lap_b_label = state
        .sim
        .laps
        .get(state.sim.lap_b)
        .map_or("B: none".to_string(), |l| format!("B: {}", trim_chars(&l.label, 12)));
    let lap_dist = f64::from(state.sim.lap_distance);
    let dart_readout = state.sim.dart_plot.readout.clone();

    let drv_raw = ROSTER
        .get(state.sim.coach_driver)
        .copied()
        .unwrap_or("YOU");
    let drv_name = display_driver_name(drv_raw).to_string();
    let sec_lbl = if state.sim.coach_sector == 0 {
        "All".to_string()
    } else {
        format!("S{}", state.sim.coach_sector)
    };
    let surf_lbl = match state.sim.coach_surface {
        0 => "Dry",
        1 => "Wet",
        _ => "All",
    };
    let coach_text = state.sim.coach_text.clone();

    let standings_rows: Vec<_> = if state.sim.standings.is_empty() {
        vec![muted_text("Finish a Grand Prix to score championship points.")]
            .into_iter()
            .map(|v| Box::new(v) as Box<AnyWidgetView<AppState>>)
            .collect()
    } else {
        state
            .sim
            .standings
            .iter()
            .map(|r| {
                Box::new(mono_text(
                    format!(
                        "P{} {:<11} {:>3} pts ({}W)",
                        r.place,
                        display_driver_name(&r.name),
                        r.points,
                        r.wins
                    ),
                    if r.name == "YOU" {
                        ACCENT_LIME
                    } else {
                        TEXT_PRIMARY
                    },
                )) as Box<AnyWidgetView<AppState>>
            })
            .collect()
    };
    let save_state = state.sim.save_state.clone();

    flex_col((
        collapsible_bar(
            "ENGINEERING WORKSPACE",
            format!("{lap_count} laps"),
            open,
            |s: &mut AppState| s.open_race_workshop = !s.open_race_workshop,
        ),
        open.then(|| {
            flex_col((
                collapsible_bar(
                    "Cornering Drills",
                    if drill_wet { "Wet" } else { "Dry" },
                    open_drills,
                    |s: &mut AppState| s.open_drills = !s.open_drills,
                ),
                open_drills.then(|| {
                    flex_col((
                        flex_row((
                            pill_button(
                                if drill_wet { "Surface: Wet" } else { "Surface: Dry" },
                                drill_wet,
                                |state: &mut AppState| {
                                    state.sim.drill_weather_wet = !state.sim.drill_weather_wet;
                                },
                            )
                            .flex(1.0),
                            primary_button("Run Drill", |state: &mut AppState| {
                                let wet = state.sim.drill_weather_wet;
                                state.sim.start_corner_drill(wet);
                            })
                            .flex(1.0),
                        ))
                        .gap(5.px()),
                        muted_text(drill_state),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .padding(Padding::from_vh(4.px(), 6.px()))
                    .gap(5.px())
                }),
                collapsible_bar(
                    "Lap Comparison",
                    format!("{lap_count} recorded"),
                    open_laps,
                    |state: &mut AppState| {
                        state.open_laps = !state.open_laps;
                        if state.open_laps {
                            state.sim.refresh_dart_plot();
                        }
                    },
                ),
                open_laps.then(|| {
                    flex_col((
                        flex_row((
                            pill_button_dis(lap_a_label, false, lap_count == 0, |state: &mut AppState| {
                                if !state.sim.laps.is_empty() {
                                    state.sim.lap_a = (state.sim.lap_a + 1) % state.sim.laps.len();
                                    state.sim.refresh_dart_plot();
                                }
                            })
                            .flex(1.0),
                            pill_button_dis(lap_b_label, false, lap_count == 0, |state: &mut AppState| {
                                if !state.sim.laps.is_empty() {
                                    state.sim.lap_b = (state.sim.lap_b + 1) % state.sim.laps.len();
                                    state.sim.refresh_dart_plot();
                                }
                            })
                            .flex(1.0),
                        ))
                        .gap(5.px()),
                        sized_box(
                            canvas(|state: &mut AppState, _ctx, scene: &mut Scene, size: Size| {
                                render_lap_plot(&state.sim.dart_plot, scene, size);
                            })
                            .alt_text("Lap telemetry speed comparison chart"),
                        )
                        .height(104.px()),
                        slider(0.0, 100.0, lap_dist, |state: &mut AppState, v| {
                            state.sim.lap_distance = v.round() as i32;
                            state.sim.refresh_dart_plot();
                        })
                        .step(1.0),
                        mono_text(dart_readout, ACCENT_XENON),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .padding(Padding::from_vh(4.px(), 6.px()))
                    .gap(5.px())
                }),
                collapsible_bar(
                    "Consistency Analysis",
                    drv_name.clone(),
                    open_consistency,
                    |state: &mut AppState| {
                        state.open_consistency = !state.open_consistency;
                        if state.open_consistency {
                            state.sim.update_coach();
                        }
                    },
                ),
                open_consistency.then(|| {
                    flex_col((
                        flex_row((
                            pill_button(drv_name, false, |state: &mut AppState| {
                                state.sim.coach_driver =
                                    (state.sim.coach_driver + 1) % ROSTER.len();
                                state.sim.update_coach();
                            })
                            .flex(1.0),
                            pill_button(sec_lbl, false, |state: &mut AppState| {
                                state.sim.coach_sector = (state.sim.coach_sector + 1) % 7;
                                state.sim.update_coach();
                            })
                            .flex(1.0),
                            pill_button(surf_lbl, false, |state: &mut AppState| {
                                state.sim.coach_surface = (state.sim.coach_surface + 1) % 3;
                                state.sim.update_coach();
                            })
                            .flex(1.0),
                        ))
                        .gap(4.px()),
                        muted_text(coach_text),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .padding(Padding::from_vh(4.px(), 6.px()))
                    .gap(5.px())
                }),
                collapsible_bar(
                    "Championship & Save",
                    format!("{} pts", state.sim.standings.len()),
                    open_season,
                    |state: &mut AppState| state.open_season = !state.open_season,
                ),
                open_season.then(|| {
                    flex_col((
                        flex_col(standings_rows)
                            .cross_axis_alignment(CrossAxisAlignment::Start)
                            .gap(3.px()),
                        flex_row((
                            pill_button("Export JSON", false, |state: &mut AppState| {
                                state.export_season_file();
                            })
                            .flex(1.0),
                            pill_button("Import JSON", false, |state: &mut AppState| {
                                state.import_season_file();
                            })
                            .flex(1.0),
                        ))
                        .gap(5.px()),
                        muted_text(save_state),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .padding(Padding::from_vh(4.px(), 6.px()))
                    .gap(5.px())
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .padding(Padding::from_vh(4.px(), 4.px()))
            .gap(4.px())
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

// --- Garage: Catalog / Calibrated Tuning / Direct Showroom ---

#[allow(clippy::too_many_arguments)]
fn tune_calibrated_row(
    title: impl Into<String>,
    readout: impl Into<String>,
    min: f64,
    max: f64,
    step: f64,
    value: f64,
    bipolar_zero: bool,
    apply: impl Fn(&mut GarageSetup, f64) + Send + Sync + Clone + 'static,
) -> Box<AnyWidgetView<AppState>> {
    let title = title.into();
    let readout = readout.into();
    let apply_dec = apply.clone();
    let apply_inc = apply.clone();
    let val_clamped = value.clamp(min, max);

    Box::new(
        flex_col((
            flex_row((
                muted_text(title).flex(1.0),
                flex_row((
                    ghost_button("-", move |state: &mut AppState| {
                        let slot = state.garage_slot.min(ROSTER.len() - 1);
                        let mut setup = state.sim.slot_setup(slot);
                        apply_dec(&mut setup, (val_clamped - step).clamp(min, max));
                        setup.customized = true;
                        state.sim.set_slot_setup(slot, setup);
                    }),
                    sized_box(mono_text(readout, ACCENT_LIME))
                        .padding(Padding::from_vh(2.px(), 6.px()))
                        .background_color(BG_WELL)
                        .border(BORDER_HAIRLINE, 1.px()),
                    ghost_button("+", move |state: &mut AppState| {
                        let slot = state.garage_slot.min(ROSTER.len() - 1);
                        let mut setup = state.sim.slot_setup(slot);
                        apply_inc(&mut setup, (val_clamped + step).clamp(min, max));
                        setup.customized = true;
                        state.sim.set_slot_setup(slot, setup);
                    }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(4.px()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
            sized_box(
                canvas(move |_state: &mut AppState, _ctx, scene: &mut Scene, size: Size| {
                    render_ruler_track_canvas(scene, size, min, max, val_clamped, bipolar_zero);
                })
                .alt_text("Calibrated mechanical tuning ruler scale"),
            )
            .height(14.px()),
            slider(min, max, val_clamped, move |state: &mut AppState, v| {
                let slot = state.garage_slot.min(ROSTER.len() - 1);
                let mut setup = state.sim.slot_setup(slot);
                apply(&mut setup, v);
                setup.customized = true;
                state.sim.set_slot_setup(slot, setup);
            })
            .step(step),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(2.px()),
    )
}

fn garage_catalog_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    const PAGE_SIZE: usize = 16;
    let cat = car_catalog();
    let slot = state.garage_slot.min(ROSTER.len() - 1);
    let filter = state.garage_filter;
    let query = state.garage_query.clone();
    let active_model_id = state.sim.car_models[slot].clone();

    let matches = cat.filter_indices(filter, &query);
    let total_matches = matches.len();
    let total_pages = total_matches.div_ceil(PAGE_SIZE).max(1);
    let page = state.garage_page.min(total_pages - 1);
    let page_start = page * PAGE_SIZE;
    let page_end = (page_start + PAGE_SIZE).min(total_matches);
    let page_indices: Vec<usize> = matches[page_start..page_end].to_vec();

    let filter_count = cat.count_by_game(filter);
    let filter_lbl = format!("{} ({filter_count})", filter.short_label());

    let car_rows: Vec<_> = if page_indices.is_empty() {
        vec![Box::new(muted_text("No matching vehicles found.")) as Box<AnyWidgetView<AppState>>]
    } else {
        page_indices
            .iter()
            .enumerate()
            .map(|(row_i, &idx)| {
                let car = &cat.cars[idx];
                let id = car.id.clone();
                let is_equipped = car.id == active_model_id;
                let (year, model) = clean_catalog_columns(car);
                let row = console_row_button(
                    is_equipped,
                    row_i % 2 == 1,
                    26.0,
                    flex_row((
                        homologation_stamp(&car.game_short),
                        label(trim_chars(&year, 4))
                            .text_size(11.0)
                            .font(mono_font())
                            .weight(if is_equipped {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .color(if is_equipped {
                                ACCENT_LIME_TEXT
                            } else {
                                TEXT_MUTED
                            }),
                        label(trim_chars(&model, 30))
                            .text_size(11.5)
                            .font(ui_font())
                            .weight(if is_equipped {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .color(if is_equipped {
                                ACCENT_LIME_TEXT
                            } else {
                                TEXT_PRIMARY
                            })
                            .flex(1.0),
                        is_equipped
                            .then(|| vector_chevron(ChevronDir::Right, 9.0, ACCENT_LIME_TEXT)),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(6.px()),
                    move |state: &mut AppState| {
                        let target_slot = state.garage_slot.min(ROSTER.len() - 1);
                        state.sim.set_car_model(target_slot, &id);
                    },
                );
                Box::new(row) as Box<AnyWidgetView<AppState>>
            })
            .collect()
    };

    let range_text = if total_matches == 0 {
        "0 matches".to_string()
    } else {
        format!(
            "{}–{} of {} | {}/{}",
            page_start + 1,
            page_end,
            total_matches,
            page + 1,
            total_pages
        )
    };
    let has_query = !query.is_empty();

    flex_col((
        section_bar("VEHICLE CATALOG", Some(format!("{} total", cat.cars.len()))),
        flex_col((
            // Inline class dropdown attached cleanly left of search input (saves ~80px height)
            flex_row((
                button(
                    flex_row((
                        label(filter_lbl)
                            .text_size(10.5)
                            .font(ui_font())
                            .weight(if filter != GameFilter::All {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .color(if filter != GameFilter::All {
                                ACCENT_LIME_TEXT
                            } else {
                                TEXT_PRIMARY
                            }),
                        vector_chevron(
                            ChevronDir::Down,
                            8.0,
                            if filter != GameFilter::All {
                                ACCENT_LIME_TEXT
                            } else {
                                TEXT_MUTED
                            },
                        ),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(4.px()),
                    |state: &mut AppState| {
                        state.garage_filter = state.garage_filter.next();
                        state.garage_page = 0;
                    },
                )
                .padding(Padding::from_vh(4.px(), 7.px()))
                .background_color(if filter != GameFilter::All {
                    ACCENT_LIME
                } else {
                    crate::theme::BG_CONTROL
                })
                .border(
                    if filter != GameFilter::All {
                        ACCENT_LIME
                    } else {
                        BORDER_HAIRLINE
                    },
                    1.px(),
                )
                .corner_radius(1.px()),
                text_input(query, |state: &mut AppState, val| {
                    state.garage_query = val;
                    state.garage_page = 0;
                })
                .placeholder("Search make, model, year…")
                .flex(1.0),
                has_query.then(|| {
                    ghost_button("X", |state: &mut AppState| {
                        state.garage_query.clear();
                        state.garage_page = 0;
                    })
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(4.px()),
            // 3-column flush header strip (STAMP | YEAR | MAKE & MODEL)
            sized_box(
                flex_row((
                    sized_box(
                        label("ORIGIN")
                            .text_size(9.0)
                            .font(ui_font())
                            .weight(FontWeight::BOLD)
                            .color(TEXT_DIM),
                    )
                    .width(42.px()),
                    sized_box(
                        label("YEAR")
                            .text_size(9.0)
                            .font(ui_font())
                            .weight(FontWeight::BOLD)
                            .color(TEXT_DIM),
                    )
                    .width(34.px()),
                    label("MAKE & MODEL")
                        .text_size(9.0)
                        .font(ui_font())
                        .weight(FontWeight::BOLD)
                        .color(TEXT_DIM)
                        .flex(1.0),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(6.px()),
            )
            .padding(Padding::from_vh(2.px(), 8.px()))
            .background_color(BG_ELEVATED)
            .border(BORDER_HAIRLINE, 1.px()),
            flex_col(car_rows)
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(1.px()),
            flex_row((
                muted_text(range_text),
                flex_row((
                    pill_button_dis("< Prev", false, page == 0, |state: &mut AppState| {
                        state.garage_page = state.garage_page.saturating_sub(1);
                    }),
                    pill_button_dis(
                        "Next >",
                        false,
                        page + 1 >= total_pages,
                        |state: &mut AppState| {
                            state.garage_page += 1;
                        },
                    ),
                ))
                .gap(4.px()),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .padding(Padding::from_vh(2.px(), 0.px())),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(5.px(), 6.px()))
        .gap(4.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn tuning_garage_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let slot = state.garage_slot.min(ROSTER.len() - 1);
    let slot_display = display_driver_name(ROSTER[slot]).to_ascii_uppercase();
    let setup = state.sim.slot_setup(slot);
    let gear = state.sim.effective_running_gear_for_slot(slot);
    let susp = gear.effective_suspension();
    let tcs_label = if setup.assists.tcs_clamped() == 0 {
        "TCS: OFF".to_string()
    } else {
        format!("TCS: {}", setup.assists.tcs_clamped())
    };
    let abs_label = format!("ABS: {}", setup.assists.abs_mode.label());
    let asm_label = if setup.assists.asm_enabled {
        "ASM: ON".to_string()
    } else {
        "ASM: OFF".to_string()
    };

    let mut tune_rows: Vec<Box<AnyWidgetView<AppState>>> = Vec::new();
    if gear.is_motorcycle {
        tune_rows.push(Box::new(well_box(muted_text(
            "Chassis spring, alignment, and LSD tuning applies to 4-wheel vehicles.",
        ))));
    } else {
        tune_rows.push(Box::new(section_bar("SUSPENSION & ANTI-ROLL", None)));
        tune_rows.push(tune_calibrated_row(
            "Front Springs",
            format!("{:.1} kN/m ({:.0}%)", susp.front_spring_rate_n_m / 1000.0, setup.front_spring_scale * 100.0),
            0.5,
            2.0,
            0.05,
            setup.front_spring_scale,
            false,
            |s, v| s.front_spring_scale = v,
        ));
        tune_rows.push(tune_calibrated_row(
            "Rear Springs",
            format!("{:.1} kN/m ({:.0}%)", susp.rear_spring_rate_n_m / 1000.0, setup.rear_spring_scale * 100.0),
            0.5,
            2.0,
            0.05,
            setup.rear_spring_scale,
            false,
            |s, v| s.rear_spring_scale = v,
        ));
        tune_rows.push(tune_calibrated_row(
            "Front ARB",
            format!("{:.1} / 7", setup.front_stabilizer),
            0.0,
            7.0,
            0.5,
            setup.front_stabilizer,
            false,
            |s, v| s.front_stabilizer = v,
        ));
        tune_rows.push(tune_calibrated_row(
            "Rear ARB",
            format!("{:.1} / 7", setup.rear_stabilizer),
            0.0,
            7.0,
            0.5,
            setup.rear_stabilizer,
            false,
            |s, v| s.rear_stabilizer = v,
        ));

        tune_rows.push(Box::new(section_bar("WHEEL ALIGNMENT", None)));
        let fmt_camber = |v: f64| {
            if v.abs() < 0.05 {
                "0.0°".to_string()
            } else {
                format!("-{v:.1}°")
            }
        };
        tune_rows.push(tune_calibrated_row(
            "Front Camber",
            fmt_camber(setup.camber_front_deg),
            0.0,
            4.5,
            0.1,
            setup.camber_front_deg,
            false,
            |s, v| s.camber_front_deg = v,
        ));
        tune_rows.push(tune_calibrated_row(
            "Rear Camber",
            fmt_camber(setup.camber_rear_deg),
            0.0,
            4.5,
            0.1,
            setup.camber_rear_deg,
            false,
            |s, v| s.camber_rear_deg = v,
        ));
        tune_rows.push(tune_calibrated_row(
            "Front Toe",
            format!("{:+.2}°", setup.toe_front_deg),
            -0.5,
            0.5,
            0.05,
            setup.toe_front_deg,
            true,
            |s, v| s.toe_front_deg = v,
        ));
        tune_rows.push(tune_calibrated_row(
            "Rear Toe",
            format!("{:+.2}°", setup.toe_rear_deg),
            -0.5,
            0.5,
            0.05,
            setup.toe_rear_deg,
            true,
            |s, v| s.toe_rear_deg = v,
        ));

        tune_rows.push(Box::new(section_bar("DIFFERENTIAL & DRIVETRAIN", None)));
        if gear.front_drive_fraction > 0.05 {
            tune_rows.push(tune_calibrated_row(
                "Front LSD Init",
                format!("{:.0}", setup.lsd_front_initial),
                0.0,
                60.0,
                2.0,
                setup.lsd_front_initial,
                false,
                |s, v| s.lsd_front_initial = v,
            ));
            tune_rows.push(tune_calibrated_row(
                "Front LSD Accel",
                format!("{:.0}", setup.lsd_front_accel),
                0.0,
                60.0,
                2.0,
                setup.lsd_front_accel,
                false,
                |s, v| s.lsd_front_accel = v,
            ));
            tune_rows.push(tune_calibrated_row(
                "Front LSD Decel",
                format!("{:.0}", setup.lsd_front_decel),
                0.0,
                60.0,
                2.0,
                setup.lsd_front_decel,
                false,
                |s, v| s.lsd_front_decel = v,
            ));
        }
        if gear.front_drive_fraction < 0.95 {
            tune_rows.push(tune_calibrated_row(
                "Rear LSD Init",
                format!("{:.0}", setup.lsd_rear_initial),
                0.0,
                60.0,
                2.0,
                setup.lsd_rear_initial,
                false,
                |s, v| s.lsd_rear_initial = v,
            ));
            tune_rows.push(tune_calibrated_row(
                "Rear LSD Accel",
                format!("{:.0}", setup.lsd_rear_accel),
                0.0,
                60.0,
                2.0,
                setup.lsd_rear_accel,
                false,
                |s, v| s.lsd_rear_accel = v,
            ));
            tune_rows.push(tune_calibrated_row(
                "Rear LSD Decel",
                format!("{:.0}", setup.lsd_rear_decel),
                0.0,
                60.0,
                2.0,
                setup.lsd_rear_decel,
                false,
                |s, v| s.lsd_rear_decel = v,
            ));
        }
        if gear.is_awd() {
            let f_pct = setup.awd_front_pct.round() as i32;
            let r_pct = 100 - f_pct;
            tune_rows.push(tune_calibrated_row(
                "AWD Torque Split",
                format!("{f_pct}% F / {r_pct}% R"),
                10.0,
                50.0,
                5.0,
                setup.awd_front_pct,
                false,
                |s, v| s.awd_front_pct = v,
            ));
        }
    }

    flex_col((
        section_bar(format!("HARDWARE ASSISTS | {slot_display}"), None),
        flex_col((
            // 3-Column Hardware Toggle Group (ABS | TCS | ASM) + Reset Stock
            flex_row((
                pill_button(abs_label, setup.assists.abs_mode.label() != "OFF", |state: &mut AppState| {
                    let s = state.garage_slot.min(ROSTER.len() - 1);
                    let mut assists = state.sim.slot_assists[s];
                    assists.abs_mode = assists.abs_mode.next();
                    state.sim.set_slot_assists(s, assists);
                })
                .flex(1.0),
                pill_button(tcs_label, setup.assists.tcs_clamped() > 0, |state: &mut AppState| {
                    let s = state.garage_slot.min(ROSTER.len() - 1);
                    let mut assists = state.sim.slot_assists[s];
                    assists.tcs_level = (assists.tcs_clamped() + 1) % 6;
                    state.sim.set_slot_assists(s, assists);
                })
                .flex(1.0),
                pill_button(asm_label, setup.assists.asm_enabled, |state: &mut AppState| {
                    let s = state.garage_slot.min(ROSTER.len() - 1);
                    let mut assists = state.sim.slot_assists[s];
                    assists.asm_enabled = !assists.asm_enabled;
                    state.sim.set_slot_assists(s, assists);
                })
                .flex(1.0),
            ))
            .gap(4.px()),
            flex_row((
                mono_text(
                    if setup.customized {
                        "SETUP: CUSTOMIZED"
                    } else {
                        "SETUP: FACTORY STOCK"
                    },
                    if setup.customized {
                        ACCENT_LIME
                    } else {
                        TEXT_MUTED
                    },
                ),
                pill_button_dis(
                    "Reset Stock",
                    false,
                    !setup.customized,
                    |state: &mut AppState| {
                        let s = state.garage_slot.min(ROSTER.len() - 1);
                        state.sim.reset_slot_setup(s);
                    },
                ),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center),
            flex_col(tune_rows)
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(6.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(5.px(), 6.px()))
        .gap(6.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn garage_showroom_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let slot = state.garage_slot.min(ROSTER.len() - 1);
    let spec = state.sim.car_model_for(ROSTER[slot]);
    let running_gear = state.sim.effective_running_gear_for_slot(slot);
    let yaw_cur = state.visual3d.orbit_yaw_rad;
    let active_showroom = state.visual3d.showroom_scene_id.clone();

    let preset_btn = |lbl: &'static str, yaw: f32, pitch: f32, dist: f32| {
        let active = (yaw_cur - yaw).abs() < 0.15;
        pill_button(lbl, active, move |state: &mut AppState| {
            state.visual3d.orbit_yaw_rad = yaw;
            state.visual3d.orbit_pitch_rad = pitch;
            state.visual3d.orbit_distance_m = dist;
        })
        .flex(1.0)
    };

    let loc_tile = |lbl: &'static str, sid: Option<&'static str>| {
        let is_active = active_showroom.as_deref() == sid;
        pill_button(lbl, is_active, move |state: &mut AppState| {
            state.visual3d.showroom_scene_id = sid.map(str::to_string);
        })
        .flex(1.0)
    };

    let paint_idx = state.visual3d.slot_paint_index[slot];
    let paint_names = [
        "Stock Factory",
        "Champ White",
        "Midnight Purple",
        "Bayside Blue",
        "Monza Red",
        "Sunburst Yellow",
        "Racing Green",
        "Titanium",
        "Obsidian",
    ];
    let p_lbl = paint_names[paint_idx % paint_names.len()];
    let rim_lbl = state.visual3d.slot_custom_rim[slot]
        .as_deref()
        .unwrap_or("Stock OEM")
        .to_string();
    let wing_lbl = state.visual3d.slot_custom_wing[slot]
        .as_deref()
        .unwrap_or("Stock Aero")
        .to_string();

    let plaque_title = format!(
        "CHASSIS HOMOLOGATION PLAQUE // {}",
        spec.game_short.to_ascii_uppercase()
    );
    let plaque_code = format!(
        "CODE {} | {} | {:.2}x{:.2}m",
        spec.code, spec.vehicle_class, running_gear.length_m, running_gear.width_m
    );
    let plaque_src = running_gear.source.to_string();

    flex_col((
        section_bar("VIEWPORT CAMERA PRESETS", None),
        flex_col((
            muted_text("Drag to orbit. Scroll the stage to zoom."),
            muted_text("Scroll the car banner or swipe sideways to browse."),
            // 4-Button Camera Preset Strip (no orbit/distance sliders)
            flex_row((
                preset_btn("3/4 Front", 0.875, 0.15, 5.8),
                preset_btn("Side Profile", 1.57, 0.14, 5.8),
                preset_btn("Rear", std::f32::consts::PI, 0.20, 5.4),
                preset_btn("Wheel", 1.15, 0.10, 3.2),
            ))
            .gap(4.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(5.px(), 6.px()))
        .gap(5.px()),
        section_bar("BACKDROP LOCATION", None),
        flex_col((
            flex_row((
                loc_tile("Studio", Some(frankenrace_render3d::garage::STUDIO)),
                loc_tile("Track", None),
                loc_tile("Shibuya", Some("ss_shibuya")),
            ))
            .gap(4.px()),
            flex_row((
                loc_tile("Times Sq", Some("ss_times")),
                loc_tile("San Marco", Some("ss_sanmarco")),
                loc_tile("Gion", Some("ss_gion")),
            ))
            .gap(4.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(5.px(), 6.px()))
        .gap(4.px()),
        section_bar("PAINT, WHEELS & AERO", None),
        flex_col((
            flex_row((
                muted_text("Body Paint").flex(1.0),
                pill_button(p_lbl, paint_idx != 0, move |state: &mut AppState| {
                    let s = state.garage_slot.min(3);
                    state.visual3d.slot_paint_index[s] =
                        (state.visual3d.slot_paint_index[s] + 1) % 9;
                })
                .flex(1.6),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
            flex_row((
                muted_text("Wheel Style").flex(1.0),
                pill_button(
                    rim_lbl,
                    state.visual3d.slot_custom_rim[slot].is_some(),
                    move |state: &mut AppState| {
                        let s = state.garage_slot.min(3);
                        state.visual3d.slot_custom_rim[s] =
                            match state.visual3d.slot_custom_rim[s].as_deref() {
                                None => Some("Gold Mesh".into()),
                                Some("Gold Mesh") => Some("Bronze TE37".into()),
                                Some("Bronze TE37") => Some("Gunmetal".into()),
                                _ => None,
                            };
                    },
                )
                .flex(1.6),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
            flex_row((
                muted_text("Rear Wing").flex(1.0),
                pill_button(
                    wing_lbl,
                    state.visual3d.slot_custom_wing[slot].is_some(),
                    move |state: &mut AppState| {
                        let s = state.garage_slot.min(3);
                        state.visual3d.slot_custom_wing[s] =
                            if state.visual3d.slot_custom_wing[s].is_some() {
                                None
                            } else {
                                Some("Carbon GT".into())
                            };
                    },
                )
                .flex(1.6),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Padding::from_vh(5.px(), 6.px()))
        .gap(5.px()),
        // Stamped Metallic Chassis Homologation Plaque at bottom of bay
        sized_box(
            flex_col((
                label(plaque_title)
                    .text_size(9.5)
                    .font(display_font())
                    .weight(FontWeight::BLACK)
                    .color(ACCENT_LIME),
                mono_text(plaque_code, TEXT_PRIMARY),
                prose(plaque_src).text_size(10.0).text_color(TEXT_MUTED),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(3.px()),
        )
        .padding(Padding::all(8.px()))
        .background_color(BG_WELL)
        .border(BORDER_BEVEL_HI, 1.px())
        .corner_radius(1.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(2.px())
}

fn garage_tab(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let sub = state.garage_subtab;
    let sub_body: Box<AnyWidgetView<AppState>> = match sub {
        GarageSubTab::Catalog => Box::new(garage_catalog_section(state)),
        GarageSubTab::Tuning => Box::new(tuning_garage_section(state)),
        GarageSubTab::Showroom => Box::new(garage_showroom_section(state)),
    };

    let route = state.sim.active_route();
    flex_col((
        well_box(
            flex_row((
                circuit_preview(),
                flex_col((
                    mono_text(
                        format!("CURRENT COURSE   {:.2} km", route.length_m / 1000.),
                        TEXT_MUTED,
                    ),
                    body_text(trim_chars(&sanitize_scenario_title(&route.name), 29)),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(4.px())
                .flex(1.),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(10.px()),
        ),
        sized_box(
            flex_row((
                micro_tab_button(
                    "Catalog",
                    sub == GarageSubTab::Catalog,
                    |s: &mut AppState| {
                        s.sim.audio.play_selection();
                        s.garage_subtab = GarageSubTab::Catalog;
                    },
                )
                .flex(1.0),
                micro_tab_button("Tuning", sub == GarageSubTab::Tuning, |s: &mut AppState| {
                    s.sim.audio.play_selection();
                    s.garage_subtab = GarageSubTab::Tuning;
                })
                .flex(1.0),
                micro_tab_button(
                    "Showroom",
                    sub == GarageSubTab::Showroom,
                    |s: &mut AppState| {
                        s.sim.audio.play_selection();
                        s.garage_subtab = GarageSubTab::Showroom;
                    },
                )
                .flex(1.0),
            ))
            .gap(2.px()),
        )
        .padding(Padding::from_vh(3.px(), 4.px()))
        .background_color(BG_WELL)
        .border(BORDER_HAIRLINE, 1.px()),
        sub_body,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(4.px())
}

pub fn pit_wall_rail(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let tab = state.active_tab;
    let muted = state.sim.audio.is_muted();
    let show_hud = state.sim.show_hud;
    let is_overlay = state.is_rail_overlay();
    let rail_w = if is_overlay {
        PIT_WALL_OVERLAY_WIDTH_PX
    } else {
        PIT_WALL_WIDTH_PX
    };
    let portal_w = rail_w - 22.0;
    let rail_bg = if is_overlay { BG_RAIL_OVERLAY } else { BG_RAIL };

    // Hide Race Pit Wall Timing Tower when Pre-Race Starting Grid overlay is open
    // so driver lists never duplicate side-by-side.
    let grid_overlay_visible = !state.sim.is_lab_mode()
        && !state.sim.started
        && !state.sim.ended
        && !state.sim.replay_open;

    let tab_body: Box<AnyWidgetView<AppState>> = match tab {
        PitTab::Lab => Box::new(lab_tab(state)),
        PitTab::Garage => Box::new(garage_tab(state)),
        PitTab::Race => Box::new(
            flex_col((
                (!grid_overlay_visible).then(|| timing_tower_section(state)),
                race_grid_assignment_section(state),
                circuit_selector_section(state),
                conditions_and_pit_section(state),
                track_controls_section(state),
                race_desk_section(state),
                workshop_section(state),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(0.px()),
        ),
    };

    let station = match tab {
        PitTab::Lab => "TEST LAB",
        PitTab::Garage => "GARAGE",
        PitTab::Race => "PIT WALL",
    };
    sized_box(
        flex_col((
            crate::theme::station_header(station, state.presentation.station),
            flex_row((
                mode_tab_button("Lab", tab == PitTab::Lab, |s: &mut AppState| {
                    s.switch_tab(PitTab::Lab);
                })
                .flex(1.0),
                mode_tab_button("Garage", tab == PitTab::Garage, |s: &mut AppState| {
                    s.switch_tab(PitTab::Garage);
                })
                .flex(1.0),
                mode_tab_button("Race", tab == PitTab::Race, |s: &mut AppState| {
                    s.switch_tab(PitTab::Race);
                })
                .flex(1.0),
            ))
            .gap(2.px()),
            portal(sized_box(tab_body).width(portal_w.px()).padding(Padding {
                left: 0.px(),
                right: 10.px(),
                top: 0.px(),
                bottom: 4.px(),
            }))
            .constrain_horizontal(true)
            .must_fill(true)
            .flex(1.0),
            state.back_target().map(|target| {
                let label = match target {
                    PitTab::Lab => "Back to Lab",
                    PitTab::Garage => "Back to Garage",
                    PitTab::Race => "Back to Race",
                };
                crate::theme::keycap_button("ESC", label, false, false, AppState::back)
            }),
            if state.keyboard_captured_by_ui() {
                Box::new(
                    flex_row((
                        ghost_button(if muted { "Unmute" } else { "Mute" }, |s| {
                            s.sim.audio.toggle_mute()
                        })
                        .flex(1.),
                        ghost_button(if show_hud { "Hide HUD" } else { "Show HUD" }, |s| {
                            s.sim.show_hud = !s.sim.show_hud
                        })
                        .flex(1.),
                        ghost_button("Hide wall", |s| s.set_wall(false)).flex(1.),
                    ))
                    .gap(3.px()),
                ) as Box<AnyWidgetView<AppState>>
            } else {
                Box::new(
                    flex_row((
                        crate::theme::keycap_button(
                            "M",
                            if muted { "Unmute" } else { "Mute" },
                            false,
                            false,
                            |s| s.sim.audio.toggle_mute(),
                        )
                        .flex(1.),
                        crate::theme::keycap_button(
                            "H",
                            if show_hud { "Hide HUD" } else { "Show HUD" },
                            false,
                            false,
                            |s| s.sim.show_hud = !s.sim.show_hud,
                        )
                        .flex(1.),
                        crate::theme::keycap_button("TAB", "Hide wall", false, false, |s| {
                            s.set_wall(false)
                        })
                        .flex(1.),
                    ))
                    .gap(3.px()),
                ) as Box<AnyWidgetView<AppState>>
            },
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
    .width(rail_w.px())
    .padding(Padding::all(8.px()))
    .background_color(rail_bg)
    .border(BORDER_HAIRLINE, 1.px())
    .corner_radius(0.px())
}
