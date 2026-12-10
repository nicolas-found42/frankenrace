use frankenrace_render::render_lap_plot;
use frankenrace_sim::{
    CityFilter, GameFilter, GarageSetup, ROSTER, SECTOR_COUNT, car_catalog, track_catalog,
};
use masonry::imaging::record::Scene;
use masonry::kurbo::Size;
use masonry::layout::AsUnit;
use masonry::parley::FontWeight;
use masonry::properties::Padding;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use xilem::style::Style as _;
use xilem::view::{
    FlexExt as _, button, canvas, checkbox, flex_col, flex_row, label, portal, prose, sized_box,
    slider, text_input,
};
use xilem::{AnyWidgetView, WidgetView};

use crate::lab_panel::lab_tab;
use crate::state::{AppState, GarageSubTab, PIT_WALL_WIDTH_PX, PitTab};
use crate::theme::{
    ACCENT_CYAN, ACCENT_CYAN_BORDER, ACCENT_CYAN_SOFT, ACCENT_GOLD, ACCENT_GOLD_BORDER,
    ACCENT_GOLD_SOFT, ACCENT_GREEN, BG_RAIL, BG_WELL, BORDER_CARD, BORDER_SUBTLE, FLAG_YELLOW,
    TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, body_text, card_box, collapsible_bar,
    ghost_button, metric_tile, mono_font, mono_text, muted_text, pill_button, pill_button_dis,
    primary_button, section_heading, status_badge, tab_button, well_box,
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

fn timing_tower_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let rows: Vec<_> = if state.sim.tower.is_empty() {
        state
            .sim
            .cars
            .iter()
            .map(|c| {
                let comp = if c.compound == 1 { "W" } else { "S" };
                let pos_col = match c.rank {
                    1 => ACCENT_GOLD,
                    2 => TEXT_PRIMARY,
                    3 => FLAG_YELLOW,
                    _ => TEXT_MUTED,
                };
                flex_row((
                    label(format!("P{}", c.rank))
                        .text_size(11.0)
                        .font(mono_font())
                        .weight(FontWeight::BLACK)
                        .color(pos_col),
                    label(format!("{:<4}", c.name))
                        .text_size(11.0)
                        .font(mono_font())
                        .weight(FontWeight::BOLD)
                        .color(if c.is_player {
                            ACCENT_CYAN
                        } else {
                            TEXT_PRIMARY
                        })
                        .flex(1.0),
                    mono_text(format!("[{comp}] · L{}", c.lap), TEXT_MUTED),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(6.px())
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
                    0 => ACCENT_GOLD,
                    1 => TEXT_PRIMARY,
                    2 => FLAG_YELLOW,
                    _ => TEXT_MUTED,
                };
                flex_row((
                    label(format!("P{}", idx + 1))
                        .text_size(11.0)
                        .font(mono_font())
                        .weight(FontWeight::BLACK)
                        .color(pos_col),
                    label(format!("{:<4}", row.driver))
                        .text_size(11.0)
                        .font(mono_font())
                        .weight(FontWeight::BOLD)
                        .color(if is_you { ACCENT_CYAN } else { TEXT_PRIMARY })
                        .flex(1.0),
                    mono_text(
                        format!("L{} S{} · {:>5.1}s · {gap}", row.lap, row.sector, row.duration),
                        if is_you { ACCENT_GOLD } else { TEXT_MUTED },
                    ),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(6.px())
            })
            .collect()
    };

    card_box(
        flex_col((
            flex_row((
                section_heading("TIMING TOWER"),
                status_badge(
                    format!("{} CARS", state.sim.cars.len()),
                    BG_WELL,
                    BORDER_SUBTLE,
                    TEXT_MUTED,
                ),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center),
            well_box(
                flex_col(rows)
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(4.px()),
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(6.px()),
    )
}

fn circuit_selector_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let cat = track_catalog();
    let active = state.sim.active_route();
    let filter = state.track_city_filter;
    let city_name = state
        .sim
        .active_city()
        .map_or("Classic Circuit", |c| c.name.as_str());
    let route_line = trim_chars(&format!("{} · {}", city_name, active.name), 34);
    let route_meta = format!(
        "{:.2} km · {} · {}% sky",
        active.length_m / 1000.0,
        active.source_badge(),
        (active.sky_clear * 100.0).round() as i32
    );

    let city_btn = |cf: CityFilter| {
        let count = cat.count_by_city(cf);
        let lbl = format!("{} ({count})", cf.short_label());
        pill_button(lbl, filter == cf, move |state: &mut AppState| {
            state.track_city_filter = cf;
            if let Some(slug) = cf.slug()
                && state.sim.active_route().city_id != slug
            {
                let cat_now = track_catalog();
                let matches = cat_now.filter_routes(cf);
                if let Some(&first_idx) = matches.first() {
                    let id = cat_now.routes[first_idx].id.clone();
                    state.sim.set_track(&id);
                }
            }
        })
        .flex(1.0)
    };

    card_box(
        flex_col((
            flex_row((
                section_heading("CIRCUIT & EVENT"),
                mono_text(format!("{} tracks", cat.routes.len()), TEXT_MUTED),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center),
            well_box(
                flex_col((
                    body_text(route_line),
                    mono_text(route_meta, ACCENT_CYAN),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(2.px()),
            ),
            flex_row((
                city_btn(CityFilter::All),
                city_btn(CityFilter::SanDiego),
                city_btn(CityFilter::Atlanta),
            ))
            .gap(4.px()),
            flex_row((
                city_btn(CityFilter::Detroit),
                city_btn(CityFilter::Tokyo),
                city_btn(CityFilter::Gt4),
                city_btn(CityFilter::Dijon),
            ))
            .gap(4.px()),
            flex_row((
                pill_button("‹ Prev Route", false, |state: &mut AppState| {
                    let f = state.track_city_filter;
                    state.sim.cycle_track(f, -1);
                })
                .flex(1.0),
                pill_button("Next Route ›", false, |state: &mut AppState| {
                    let f = state.track_city_filter;
                    state.sim.cycle_track(f, 1);
                })
                .flex(1.0),
            ))
            .gap(5.px()),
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
                    mono_text(format!("{surf} · {elev:+.1}m"), ACCENT_GOLD),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(6.px())
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn track_controls_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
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

    card_box(
        flex_col((
            section_heading("CAMERA & ENVIRONMENT"),
            pill_button(cam_lbl, false, |state: &mut AppState| {
                state.visual3d.camera_mode = state.visual3d.camera_mode.next_driving();
                state.visual3d.reset_camera_drag();
            }),
            flex_row((
                muted_text("Time of Day"),
                mono_text(tod_lbl, ACCENT_GOLD),
            ))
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
                checkbox("Auto Sky", auto_tod, |state: &mut AppState, v| {
                    state.visual3d.auto_time_cycle = v;
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(6.px()),
            checkbox("AI Driver Assist", auto_drive, |state: &mut AppState, v| {
                state.sim.auto_drive = v;
            }),
            flex_row((
                checkbox("Car Labels", show_labels, |state: &mut AppState, v| {
                    state.sim.show_labels = v;
                }),
                checkbox("Viewport HUD", show_hud, |state: &mut AppState, v| {
                    state.sim.show_hud = v;
                }),
            ))
            .gap(12.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn conditions_and_pit_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let weather_now = state.sim.weather_label.clone();
    let tire_status = state.sim.tire_status.clone();
    let pit_label = state.sim.pit_call_label.clone();
    let can_pit = state.sim.can_request_pit();
    let tire_choice = state.sim.tire_choice;

    let sector_badge = |i: usize| {
        let pct = (state.sim.water[i] * 100.0).round() as i32;
        let yellow = state.sim.flags[i] != 0;
        let (bg, border, fg) = if yellow {
            (ACCENT_GOLD_SOFT, ACCENT_GOLD_BORDER, FLAG_YELLOW)
        } else if pct > 35 {
            (ACCENT_CYAN_SOFT, ACCENT_CYAN_BORDER, ACCENT_CYAN)
        } else {
            (BG_WELL, BORDER_SUBTLE, TEXT_MUTED)
        };
        status_badge(
            format!("S{}:{}%{}", i + 1, pct, if yellow { "!" } else { "" }),
            bg,
            border,
            fg,
        )
    };
    let sectors_top: Vec<_> = (0..3.min(SECTOR_COUNT)).map(&sector_badge).collect();
    let sectors_bot: Vec<_> = (3..SECTOR_COUNT).map(&sector_badge).collect();

    card_box(
        flex_col((
            section_heading("TIRE STRATEGY & PIT"),
            flex_row((body_text(weather_now), mono_text(tire_status, ACCENT_CYAN)))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center),
            flex_row(sectors_top)
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .gap(4.px()),
            flex_row(sectors_bot)
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .gap(4.px()),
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
            .gap(5.px()),
            pill_button_dis(pit_label, can_pit, !can_pit, |state: &mut AppState| {
                let comp = state.sim.tire_choice;
                state.sim.request_pit(comp);
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn race_desk_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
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
            .map(|r| format!("L{}:{}", r.lap, r.driver))
            .collect::<Vec<_>>()
            .join(" · ")
    };

    card_box(
        flex_col((
            section_heading("RACE ENGINEER"),
            well_box(
                flex_col((
                    prose(radio).text_size(11.5).text_color(TEXT_PRIMARY),
                    mono_text(
                        format!("Target {target} km/h · Actual {actual} km/h"),
                        ACCENT_GREEN,
                    ),
                    prose(format!("Steward: {ruling}"))
                        .text_size(10.5)
                        .text_color(TEXT_MUTED),
                    mono_text(leaders_line, TEXT_DIM),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(3.px()),
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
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

    let drv_name = ROSTER
        .get(state.sim.coach_driver)
        .copied()
        .unwrap_or("YOU");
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
                    format!("{} {:<4} {:>3} pts ({}W)", r.place, r.name, r.points, r.wins),
                    if r.name == "YOU" { ACCENT_GOLD } else { TEXT_PRIMARY },
                )) as Box<AnyWidgetView<AppState>>
            })
            .collect()
    };
    let save_state = state.sim.save_state.clone();

    card_box(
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
                            .gap(6.px()),
                            muted_text(drill_state),
                        ))
                        .cross_axis_alignment(CrossAxisAlignment::Stretch)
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
                            mono_text(dart_readout, ACCENT_CYAN),
                        ))
                        .cross_axis_alignment(CrossAxisAlignment::Stretch)
                        .gap(5.px())
                    }),
                    collapsible_bar(
                        "Consistency Analysis",
                        drv_name,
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
                        .gap(5.px())
                    }),
                    collapsible_bar(
                        "Championship & Save",
                        format!("{} pts entries", state.sim.standings.len()),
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
                            .gap(6.px()),
                            muted_text(save_state),
                        ))
                        .cross_axis_alignment(CrossAxisAlignment::Stretch)
                        .gap(5.px())
                    }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(5.px())
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(6.px()),
    )
}

fn tune_slider(
    title: impl Into<String>,
    readout: impl Into<String>,
    min: f64,
    max: f64,
    step: f64,
    value: f64,
    apply: impl Fn(&mut GarageSetup, f64) + Send + Sync + 'static,
) -> Box<AnyWidgetView<AppState>> {
    let title = title.into();
    let readout = readout.into();
    Box::new(
        flex_col((
            flex_row((muted_text(title), mono_text(readout, ACCENT_CYAN)))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center),
            slider(min, max, value.clamp(min, max), move |state: &mut AppState, v| {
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

fn garage_hero_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let slot = state.garage_slot.min(ROSTER.len() - 1);
    let active_spec = state.sim.car_model_for(ROSTER[slot]);
    let setup = state.sim.slot_setup(slot);
    let running_gear = state.sim.effective_running_gear_for_slot(slot);

    let slot_buttons: Vec<_> = ROSTER
        .iter()
        .enumerate()
        .map(|(i, drv)| {
            pill_button(*drv, i == slot, move |s: &mut AppState| {
                s.garage_slot = i;
            })
            .flex(1.0)
        })
        .collect();

    let dimensions = match running_gear.height_m {
        Some(height) => format!(
            "{:.2} m L × {:.2} m W × {:.2} m H",
            running_gear.length_m, running_gear.width_m, height
        ),
        None => format!(
            "{:.2} m L × {:.2} m W",
            running_gear.length_m, running_gear.width_m
        ),
    };
    let layout_str = if running_gear.is_motorcycle {
        format!("Moto · {}G", running_gear.gear_count)
    } else if running_gear.hybrid.is_some() {
        "Hybrid".to_string()
    } else if running_gear.cvt.is_some() {
        "CVT".to_string()
    } else if running_gear.is_awd() {
        format!("AWD · {}G", running_gear.gear_count)
    } else if running_gear.front_drive_fraction > 0.55 {
        format!("FWD · {}G", running_gear.gear_count)
    } else {
        format!("RWD · {}G", running_gear.gear_count)
    };

    card_box(
        flex_col((
            flex_row((
                flex_row((
                    status_badge(
                        active_spec.game_short.clone(),
                        ACCENT_CYAN_SOFT,
                        ACCENT_CYAN_BORDER,
                        ACCENT_CYAN,
                    ),
                    status_badge(
                        trim_chars(&active_spec.vehicle_class.to_uppercase(), 14),
                        BG_WELL,
                        BORDER_SUBTLE,
                        TEXT_SECONDARY,
                    ),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(4.px()),
                status_badge(
                    if setup.customized { "CUSTOM" } else { "STOCK" },
                    if setup.customized {
                        ACCENT_GOLD_SOFT
                    } else {
                        BG_WELL
                    },
                    if setup.customized {
                        ACCENT_GOLD_BORDER
                    } else {
                        BORDER_SUBTLE
                    },
                    if setup.customized {
                        ACCENT_GOLD
                    } else {
                        TEXT_DIM
                    },
                ),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center),
            flex_row(slot_buttons).gap(4.px()),
            label(trim_chars(&active_spec.name, 30))
                .text_size(14.0)
                .weight(FontWeight::BOLD)
                .color(TEXT_PRIMARY),
            flex_row((
                metric_tile("POWER", format!("{:.0} kW", running_gear.power_kw), ACCENT_CYAN)
                    .flex(1.0),
                metric_tile(
                    "MASS",
                    format!("{:.0} kg", running_gear.operating_mass_kg()),
                    ACCENT_GOLD,
                )
                .flex(1.0),
                metric_tile("LAYOUT", layout_str, ACCENT_GREEN).flex(1.0),
            ))
            .gap(4.px()),
            mono_text(dimensions, TEXT_MUTED),
            flex_row((
                pill_button("‹ Prev", false, |state: &mut AppState| {
                    let s = state.garage_slot.min(ROSTER.len() - 1);
                    let f = state.garage_filter;
                    state.sim.cycle_slot_model(s, f, -1);
                })
                .flex(1.0),
                pill_button("Next ›", false, |state: &mut AppState| {
                    let s = state.garage_slot.min(ROSTER.len() - 1);
                    let f = state.garage_filter;
                    state.sim.cycle_slot_model(s, f, 1);
                })
                .flex(1.0),
                pill_button("Shuffle", false, |state: &mut AppState| {
                    let f = state.garage_filter;
                    state.sim.shuffle_grid_models(f);
                })
                .flex(1.0),
                primary_button("Test in Lab →", |state: &mut AppState| {
                    state.switch_tab(PitTab::Lab);
                }),
            ))
            .gap(4.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn garage_catalog_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    const PAGE_SIZE: usize = 9;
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

    let filter_btn = |gf: GameFilter| {
        let count = cat.count_by_game(gf);
        let lbl = format!("{} ({count})", gf.short_label());
        pill_button(lbl, filter == gf, move |state: &mut AppState| {
            state.garage_filter = gf;
            state.garage_page = 0;
        })
        .flex(1.0)
    };

    let car_rows: Vec<_> = if page_indices.is_empty() {
        vec![Box::new(muted_text("No matching vehicles found.")) as Box<AnyWidgetView<AppState>>]
    } else {
        page_indices
            .iter()
            .map(|&idx| {
                let car = &cat.cars[idx];
                let id = car.id.clone();
                let is_equipped = car.id == active_model_id;
                let badge = car.game_short.clone();
                let title = trim_chars(&car.short_display(), 32);
                let row = button(
                    flex_row((
                        label(if is_equipped { "▶" } else { badge.as_str() })
                            .text_size(9.5)
                            .font(mono_font())
                            .weight(FontWeight::BOLD)
                            .color(if is_equipped { ACCENT_CYAN } else { TEXT_DIM }),
                        label(title)
                            .text_size(11.5)
                            .weight(if is_equipped {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .color(if is_equipped {
                                TEXT_PRIMARY
                            } else {
                                TEXT_SECONDARY
                            })
                            .flex(1.0),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(6.px()),
                    move |state: &mut AppState| {
                        let target_slot = state.garage_slot.min(ROSTER.len() - 1);
                        state.sim.set_car_model(target_slot, &id);
                    },
                )
                .padding(Padding::from_vh(5.px(), 8.px()))
                .background_color(if is_equipped {
                    ACCENT_CYAN_SOFT
                } else {
                    BG_WELL
                })
                .border(
                    if is_equipped {
                        ACCENT_CYAN_BORDER
                    } else {
                        BORDER_SUBTLE
                    },
                    1.px(),
                )
                .corner_radius(5.px());
                Box::new(row) as Box<AnyWidgetView<AppState>>
            })
            .collect()
    };

    let lineup_rows: Vec<_> = ROSTER
        .iter()
        .enumerate()
        .map(|(i, drv)| {
            let spec = state.sim.car_model_for(drv);
            mono_text(
                format!("{:<4} [{}] {}", drv, spec.game_short, trim_chars(&spec.name, 22)),
                if i == slot {
                    ACCENT_GOLD
                } else if i == 0 {
                    ACCENT_CYAN
                } else {
                    TEXT_MUTED
                },
            )
        })
        .collect();

    let range_text = if total_matches == 0 {
        "0 matching vehicles".to_string()
    } else {
        format!(
            "{}–{} of {} · {}/{}",
            page_start + 1,
            page_end,
            total_matches,
            page + 1,
            total_pages
        )
    };
    let has_query = !query.is_empty();

    flex_col((
        card_box(
            flex_col((
                flex_row((
                    section_heading("VEHICLE CATALOG"),
                    mono_text(format!("{} total", cat.cars.len()), TEXT_MUTED),
                ))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center),
                flex_row((
                    filter_btn(GameFilter::All),
                    filter_btn(GameFilter::GranTurismo4),
                    filter_btn(GameFilter::GranTurismo),
                ))
                .gap(4.px()),
                flex_row((
                    filter_btn(GameFilter::MidnightClub3),
                    filter_btn(GameFilter::MidnightClubLA),
                    filter_btn(GameFilter::FordRacing2),
                ))
                .gap(4.px()),
                flex_row((
                    text_input(query, |state: &mut AppState, val| {
                        state.garage_query = val;
                        state.garage_page = 0;
                    })
                    .placeholder("Search car, year, code (e.g. m3, r34, 787b)…")
                    .flex(1.0),
                    has_query.then(|| {
                        ghost_button("Clear", |state: &mut AppState| {
                            state.garage_query.clear();
                            state.garage_page = 0;
                        })
                    }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(4.px()),
                flex_row((
                    muted_text(range_text),
                    flex_row((
                        pill_button_dis("<", false, page == 0, |state: &mut AppState| {
                            state.garage_page = state.garage_page.saturating_sub(1);
                        }),
                        pill_button_dis(
                            ">",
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
                .cross_axis_alignment(CrossAxisAlignment::Center),
                flex_col(car_rows)
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(3.px()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(6.px()),
        ),
        card_box(
            flex_col((
                section_heading("GRID LINEUP"),
                well_box(
                    flex_col(lineup_rows)
                        .cross_axis_alignment(CrossAxisAlignment::Start)
                        .gap(3.px()),
                ),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(5.px()),
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(8.px())
}

fn tuning_garage_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let slot = state.garage_slot.min(ROSTER.len() - 1);
    let slot_name = ROSTER[slot];
    let setup = state.sim.slot_setup(slot);
    let gear = state.sim.effective_running_gear_for_slot(slot);
    let susp = gear.effective_suspension();
    let tcs_label = if setup.assists.tcs_clamped() == 0 {
        "TCS: OFF".to_string()
    } else {
        format!("TCS: {}", setup.assists.tcs_clamped())
    };
    let abs_label = format!("ABS: {}", setup.assists.abs_mode.label());
    let asm_enabled = setup.assists.asm_enabled;

    let mut tune_rows: Vec<Box<AnyWidgetView<AppState>>> = Vec::new();
    if gear.is_motorcycle {
        tune_rows.push(Box::new(well_box(muted_text(
            "Chassis spring, alignment, and LSD tuning applies to 4-wheel vehicles.",
        ))));
    } else {
        tune_rows.push(Box::new(section_heading("SUSPENSION & ANTI-ROLL")));
        tune_rows.push(tune_slider(
            "Front Springs",
            format!(
                "{:.1} kN/m ({:.0}%)",
                susp.front_spring_rate_n_m / 1000.0,
                setup.front_spring_scale * 100.0
            ),
            0.5,
            2.0,
            0.05,
            setup.front_spring_scale,
            |s, v| s.front_spring_scale = v,
        ));
        tune_rows.push(tune_slider(
            "Rear Springs",
            format!(
                "{:.1} kN/m ({:.0}%)",
                susp.rear_spring_rate_n_m / 1000.0,
                setup.rear_spring_scale * 100.0
            ),
            0.5,
            2.0,
            0.05,
            setup.rear_spring_scale,
            |s, v| s.rear_spring_scale = v,
        ));
        tune_rows.push(tune_slider(
            "Front ARB",
            format!("{:.1} / 7", setup.front_stabilizer),
            0.0,
            7.0,
            0.5,
            setup.front_stabilizer,
            |s, v| s.front_stabilizer = v,
        ));
        tune_rows.push(tune_slider(
            "Rear ARB",
            format!("{:.1} / 7", setup.rear_stabilizer),
            0.0,
            7.0,
            0.5,
            setup.rear_stabilizer,
            |s, v| s.rear_stabilizer = v,
        ));

        tune_rows.push(Box::new(section_heading("WHEEL ALIGNMENT")));
        tune_rows.push(tune_slider(
            "Front Camber",
            format!("-{:.1}°", setup.camber_front_deg),
            0.0,
            4.5,
            0.1,
            setup.camber_front_deg,
            |s, v| s.camber_front_deg = v,
        ));
        tune_rows.push(tune_slider(
            "Rear Camber",
            format!("-{:.1}°", setup.camber_rear_deg),
            0.0,
            4.5,
            0.1,
            setup.camber_rear_deg,
            |s, v| s.camber_rear_deg = v,
        ));
        tune_rows.push(tune_slider(
            "Front Toe",
            format!("{:+.2}°", setup.toe_front_deg),
            -0.5,
            0.5,
            0.05,
            setup.toe_front_deg,
            |s, v| s.toe_front_deg = v,
        ));
        tune_rows.push(tune_slider(
            "Rear Toe",
            format!("{:+.2}°", setup.toe_rear_deg),
            -0.5,
            0.5,
            0.05,
            setup.toe_rear_deg,
            |s, v| s.toe_rear_deg = v,
        ));

        tune_rows.push(Box::new(section_heading("DIFFERENTIAL & DRIVETRAIN")));
        if gear.front_drive_fraction > 0.05 {
            tune_rows.push(tune_slider(
                "Front LSD Init",
                format!("{:.0}", setup.lsd_front_initial),
                0.0,
                60.0,
                2.0,
                setup.lsd_front_initial,
                |s, v| s.lsd_front_initial = v,
            ));
            tune_rows.push(tune_slider(
                "Front LSD Accel",
                format!("{:.0}", setup.lsd_front_accel),
                0.0,
                60.0,
                2.0,
                setup.lsd_front_accel,
                |s, v| s.lsd_front_accel = v,
            ));
            tune_rows.push(tune_slider(
                "Front LSD Decel",
                format!("{:.0}", setup.lsd_front_decel),
                0.0,
                60.0,
                2.0,
                setup.lsd_front_decel,
                |s, v| s.lsd_front_decel = v,
            ));
        }
        if gear.front_drive_fraction < 0.95 {
            tune_rows.push(tune_slider(
                "Rear LSD Init",
                format!("{:.0}", setup.lsd_rear_initial),
                0.0,
                60.0,
                2.0,
                setup.lsd_rear_initial,
                |s, v| s.lsd_rear_initial = v,
            ));
            tune_rows.push(tune_slider(
                "Rear LSD Accel",
                format!("{:.0}", setup.lsd_rear_accel),
                0.0,
                60.0,
                2.0,
                setup.lsd_rear_accel,
                |s, v| s.lsd_rear_accel = v,
            ));
            tune_rows.push(tune_slider(
                "Rear LSD Decel",
                format!("{:.0}", setup.lsd_rear_decel),
                0.0,
                60.0,
                2.0,
                setup.lsd_rear_decel,
                |s, v| s.lsd_rear_decel = v,
            ));
        }
        if gear.is_awd() {
            let f_pct = setup.awd_front_pct.round() as i32;
            let r_pct = 100 - f_pct;
            tune_rows.push(tune_slider(
                "AWD Torque Split",
                format!("{f_pct}% F / {r_pct}% R"),
                10.0,
                50.0,
                5.0,
                setup.awd_front_pct,
                |s, v| s.awd_front_pct = v,
            ));
        }
    }

    card_box(
        flex_col((
            flex_row((
                section_heading(format!("ASSISTS & SETUP · {slot_name}")),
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
            ))
            .gap(5.px()),
            checkbox("ASM Stability Control", asm_enabled, |state: &mut AppState, val| {
                let s = state.garage_slot.min(ROSTER.len() - 1);
                let mut assists = state.sim.slot_assists[s];
                assists.asm_enabled = val;
                state.sim.set_slot_assists(s, assists);
            }),
            flex_col(tune_rows)
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(5.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(6.px()),
    )
}

fn garage_showroom_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let slot = state.garage_slot.min(ROSTER.len() - 1);
    let running_gear = state.sim.effective_running_gear_for_slot(slot);
    let orbit_yaw_deg = state.visual3d.orbit_yaw_rad.to_degrees().rem_euclid(360.0);
    let orbit_dist = state.visual3d.orbit_distance_m;
    let active_showroom = state.visual3d.showroom_scene_id.clone();

    let showroom_btn = |lbl: &'static str, sid: Option<&'static str>| {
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

    flex_col((
        card_box(
            flex_col((
                flex_row((
                    section_heading("SHOWROOM STAGING"),
                    ghost_button("Reset Orbit", |s: &mut AppState| {
                        s.visual3d.orbit_yaw_rad = 0.56;
                        s.visual3d.orbit_distance_m = 5.8;
                    }),
                ))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center),
                flex_row((
                    muted_text("Orbit Angle"),
                    mono_text(format!("{orbit_yaw_deg:.0}°"), ACCENT_GOLD),
                ))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center),
                slider(0.0, 360.0, f64::from(orbit_yaw_deg), |state: &mut AppState, v| {
                    state.visual3d.orbit_yaw_rad = (v as f32).to_radians();
                }),
                flex_row((
                    muted_text("Camera Distance"),
                    mono_text(format!("{orbit_dist:.1} m"), ACCENT_CYAN),
                ))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center),
                slider(3.6, 9.0, f64::from(orbit_dist), |state: &mut AppState, v| {
                    state.visual3d.orbit_distance_m = v as f32;
                }),
                section_heading("BACKDROP LOCATION"),
                flex_row((
                    showroom_btn("Track", None),
                    showroom_btn("Shibuya", Some("ss_shibuya")),
                    showroom_btn("Times Sq", Some("ss_times")),
                ))
                .gap(4.px()),
                flex_row((
                    showroom_btn("San Marco", Some("ss_sanmarco")),
                    showroom_btn("Gion", Some("ss_gion")),
                ))
                .gap(4.px()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(6.px()),
        ),
        card_box(
            flex_col((
                section_heading("PAINT, WHEELS & AERO"),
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
                well_box(
                    prose(format!("Source: {}", running_gear.source))
                        .text_size(10.5)
                        .text_color(TEXT_MUTED),
                ),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(6.px()),
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(8.px())
}

fn garage_tab(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let sub = state.garage_subtab;
    let sub_body: Box<AnyWidgetView<AppState>> = match sub {
        GarageSubTab::Catalog => Box::new(garage_catalog_card(state)),
        GarageSubTab::Tuning => Box::new(tuning_garage_card(state)),
        GarageSubTab::Showroom => Box::new(garage_showroom_card(state)),
    };

    flex_col((
        garage_hero_card(state),
        sized_box(
            flex_row((
                tab_button("Catalog", sub == GarageSubTab::Catalog, |s: &mut AppState| {
                    s.garage_subtab = GarageSubTab::Catalog;
                })
                .flex(1.0),
                tab_button("Tuning", sub == GarageSubTab::Tuning, |s: &mut AppState| {
                    s.garage_subtab = GarageSubTab::Tuning;
                })
                .flex(1.0),
                tab_button("Showroom", sub == GarageSubTab::Showroom, |s: &mut AppState| {
                    s.garage_subtab = GarageSubTab::Showroom;
                })
                .flex(1.0),
            ))
            .gap(4.px()),
        )
        .padding(Padding::all(3.px()))
        .background_color(BG_WELL)
        .border(BORDER_SUBTLE, 1.px())
        .corner_radius(7.px()),
        sub_body,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(8.px())
}

pub fn pit_wall_rail(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let tab = state.active_tab;
    let mode_badge = if state.sim.is_lab_mode() && tab == PitTab::Lab {
        ("LAB", ACCENT_CYAN_SOFT, ACCENT_CYAN_BORDER, ACCENT_CYAN)
    } else if tab == PitTab::Garage {
        ("GARAGE", ACCENT_GOLD_SOFT, ACCENT_GOLD_BORDER, ACCENT_GOLD)
    } else {
        ("RACE", ACCENT_CYAN_SOFT, ACCENT_CYAN_BORDER, ACCENT_GOLD)
    };
    let muted = state.sim.audio.is_muted();
    let show_hud = state.sim.show_hud;

    let tab_body: Box<AnyWidgetView<AppState>> = match tab {
        PitTab::Lab => Box::new(lab_tab(state)),
        PitTab::Garage => Box::new(garage_tab(state)),
        PitTab::Race => Box::new(
            flex_col((
                timing_tower_card(state),
                circuit_selector_card(state),
                conditions_and_pit_card(state),
                track_controls_card(state),
                race_desk_card(state),
                workshop_section(state),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(8.px()),
        ),
    };

    sized_box(
        flex_col((
            // Studio Header
            flex_row((
                flex_row((
                    label("FRANKENRACE")
                        .text_size(14.0)
                        .weight(FontWeight::BLACK)
                        .color(TEXT_PRIMARY),
                    status_badge(mode_badge.0, mode_badge.1, mode_badge.2, mode_badge.3),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(7.px()),
                ghost_button("Hide", |state: &mut AppState| {
                    state.pit_wall_open = false;
                }),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center),
            // Recessed Segmented Navigation Bar
            sized_box(
                flex_row((
                    tab_button("Lab", tab == PitTab::Lab, |state: &mut AppState| {
                        state.switch_tab(PitTab::Lab);
                    })
                    .flex(1.0),
                    tab_button("Garage", tab == PitTab::Garage, |state: &mut AppState| {
                        state.switch_tab(PitTab::Garage);
                    })
                    .flex(1.0),
                    tab_button("Race", tab == PitTab::Race, |state: &mut AppState| {
                        state.switch_tab(PitTab::Race);
                    })
                    .flex(1.0),
                ))
                .gap(4.px()),
            )
            .padding(Padding::all(3.px()))
            .background_color(BG_WELL)
            .border(BORDER_SUBTLE, 1.px())
            .corner_radius(7.px()),
            // Scrollable Studio Content
            portal(
                sized_box(tab_body)
                    .width(346.px())
                    .padding(Padding {
                        left: 0.px(),
                        right: 12.px(),
                        top: 0.px(),
                        bottom: 4.px(),
                    }),
            )
            .constrain_horizontal(true)
            .must_fill(true)
            .flex(1.0),
            // Slim Footer Utility Bar
            flex_row((
                pill_button(
                    if muted { "Audio: OFF" } else { "Audio: ON" },
                    !muted,
                    |state: &mut AppState| {
                        state.sim.audio.toggle_mute();
                    },
                )
                .flex(1.0),
                pill_button(
                    if show_hud { "HUD: ON" } else { "HUD: OFF" },
                    show_hud,
                    |state: &mut AppState| {
                        state.sim.show_hud = !state.sim.show_hud;
                    },
                )
                .flex(1.0),
                pill_button("Reset [R]", false, |state: &mut AppState| {
                    if state.sim.is_lab_mode() {
                        state.sim.reset_active_lab_item();
                    } else {
                        state.sim.reset_race();
                        state.sim.start_from_grid();
                    }
                    state.visual3d.snap_interpolation();
                })
                .flex(1.0),
            ))
            .gap(5.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(8.px()),
    )
    .width(PIT_WALL_WIDTH_PX.px())
    .padding(Padding::all(10.px()))
    .background_color(BG_RAIL)
    .border(BORDER_CARD, 1.px())
}
