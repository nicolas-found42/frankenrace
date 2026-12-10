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
    FlexExt as _, canvas, checkbox, flex_col, flex_row, label, portal, prose, sized_box, slider,
    text_button, text_input,
};
use xilem::{AnyWidgetView, WidgetView};

use crate::state::{AppState, PitTab};
use crate::theme::{
    ACCENT_CYAN, ACCENT_GOLD, ACCENT_GREEN, ACCENT_RED, BG_CARD, BG_RAIL, BORDER_CARD, FLAG_YELLOW,
    TEXT_MUTED, TEXT_PRIMARY, body_text, card_box, mono_text, muted_text, section_heading,
};

fn timing_tower_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let rows: Vec<_> = if state.sim.tower.is_empty() {
        state
            .sim
            .cars
            .iter()
            .map(|c| {
                let comp = if c.compound == 1 { "W" } else { "S" };
                mono_text(
                    format!("P{} {:<4} [{comp}]  L{}", c.rank, c.name, c.lap),
                    if c.is_player { ACCENT_GOLD } else { TEXT_PRIMARY },
                )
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
                mono_text(
                    format!(
                        "P{} {:<4} L{} S{} {:>6.2}s  {gap}",
                        idx + 1,
                        row.driver,
                        row.lap,
                        row.sector,
                        row.duration
                    ),
                    if is_you { ACCENT_GOLD } else { TEXT_PRIMARY },
                )
            })
            .collect()
    };

    card_box(
        flex_col((
            section_heading("TIMING TOWER · SQL"),
            flex_col(rows)
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(3.px()),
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
    let route_line = format!("{} · {}", city_name, active.name);
    let route_meta = format!(
        "{:.2} km · {} · {}% sky",
        active.length_m / 1000.0,
        active.source_badge(),
        (active.sky_clear * 100.0).round() as i32
    );

    let city_btn = |cf: CityFilter| {
        let count = cat.count_by_city(cf);
        let lbl = format!("{} ({count})", cf.short_label());
        text_button(lbl, move |state: &mut AppState| {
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
        .disabled(filter == cf)
        .padding(Padding::from_vh(5.px(), 4.px()))
        .flex(1.0)
    };

    card_box(
        flex_col((
            section_heading(format!("CITY & ROUTE · {} TRACKS", cat.routes.len())),
            body_text(route_line),
            mono_text(route_meta, ACCENT_CYAN),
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
                text_button("Prev Route", |state: &mut AppState| {
                    let f = state.track_city_filter;
                    state.sim.cycle_track(f, -1);
                })
                .flex(1.0),
                text_button("Next Route", |state: &mut AppState| {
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
                flex_col((
                    text_button(
                        if is_free { "Mode: Free Roam" } else { "Mode: Circuit Race" },
                        |state: &mut AppState| {
                            state.sim.free_roam = !state.sim.free_roam;
                        },
                    ),
                    mono_text(format!("Surface: {surf} · {elev:+.1}m"), ACCENT_GOLD),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(4.px())
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn track_controls_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let cam_lbl = format!("3D Cam [C]: {}", state.visual3d.camera_mode.label());
    let tod_h = state.visual3d.time_of_day_hours;
    let tod_hr = tod_h.floor() as u32 % 24;
    let tod_min = ((tod_h.fract()) * 60.0).floor() as u32 % 60;
    let tod_lbl = format!(
        "Time of Day: {:02}:{:02} ({})",
        tod_hr,
        tod_min,
        state.sim.light.label()
    );
    let auto_tod = state.visual3d.auto_time_cycle;
    let wx_lbl = format!("Weather: {}", state.sim.weather_mode.label());
    let show_labels = state.sim.show_labels;
    let show_hud = state.sim.show_hud;
    let auto_drive = state.sim.auto_drive;

    card_box(
        flex_col((
            section_heading("3D CAMERA, TIME OF DAY & WEATHER"),
            text_button(cam_lbl, |state: &mut AppState| {
                state.visual3d.camera_mode = state.visual3d.camera_mode.next_driving();
            }),
            mono_text(tod_lbl, ACCENT_GOLD),
            slider(0.0, 23.95, f64::from(tod_h), |state: &mut AppState, v| {
                state.visual3d.time_of_day_hours = v as f32;
                state.visual3d.auto_time_cycle = false;
            }),
            flex_row((
                text_button("Preset", |state: &mut AppState| {
                    state.sim.light = state.sim.light.next();
                    state.visual3d.sync_light_preset(state.sim.light);
                })
                .flex(1.0),
                checkbox("Auto Clock", auto_tod, |state: &mut AppState, v| {
                    state.visual3d.auto_time_cycle = v;
                }),
            ))
            .gap(8.px()),
            text_button(wx_lbl, |state: &mut AppState| {
                let next = state.sim.weather_mode.next();
                state.sim.set_weather_mode(next);
            }),
            checkbox(
                "AI drives my car (Java/Kotlin)",
                auto_drive,
                |state: &mut AppState, v| {
                    state.sim.auto_drive = v;
                },
            ),
            flex_row((
                checkbox("Labels", show_labels, |state: &mut AppState, v| {
                    state.sim.show_labels = v;
                }),
                checkbox("HUD", show_hud, |state: &mut AppState, v| {
                    state.sim.show_hud = v;
                }),
            ))
            .gap(12.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(6.px()),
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
        let col = if yellow {
            FLAG_YELLOW
        } else if pct > 35 {
            ACCENT_CYAN
        } else {
            TEXT_MUTED
        };
        label(format!("S{}:{}%{}", i + 1, pct, if yellow { "Y" } else { "" }))
            .text_size(10.5)
            .font(crate::theme::mono_font())
            .color(col)
    };
    let sectors_top: Vec<_> = (0..3.min(SECTOR_COUNT)).map(&sector_badge).collect();
    let sectors_bot: Vec<_> = (3..SECTOR_COUNT).map(&sector_badge).collect();

    card_box(
        flex_col((
            section_heading("CONDITIONS & PIT · PY / LUA / C#"),
            flex_row((body_text(weather_now), muted_text(tire_status)))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween),
            flex_row(sectors_top)
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .gap(4.px()),
            flex_row(sectors_bot)
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .gap(4.px()),
            flex_row((
                text_button(
                    if tire_choice == 0 { "[Slicks]" } else { "Slicks" },
                    |state: &mut AppState| {
                        state.sim.tire_choice = 0;
                    },
                )
                .flex(1.0),
                text_button(
                    if tire_choice == 1 { "[Wets]" } else { "Wets" },
                    |state: &mut AppState| {
                        state.sim.tire_choice = 1;
                    },
                )
                .flex(1.0),
            ))
            .gap(5.px()),
            text_button(pit_label, |state: &mut AppState| {
                let comp = state.sim.tire_choice;
                state.sim.request_pit(comp);
            })
            .disabled(!can_pit),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(6.px()),
    )
}

fn race_desk_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let radio = state.sim.radio_msg.clone();
    let target = state.sim.target_kmh;
    let actual = state.sim.actual_kmh;
    let ruling = state.sim.ruling.clone();

    let leaders_line = if state.sim.leaders.is_empty() {
        "Lap leaders: awaiting first lap".to_string()
    } else {
        state
            .sim
            .leaders
            .iter()
            .take(6)
            .map(|r| format!("L{}:{}", r.lap, r.driver))
            .collect::<Vec<_>>()
            .join(" ")
    };

    card_box(
        flex_col((
            section_heading("RACE DESK · RUBY / FORTRAN / PROLOG"),
            prose(format!("Radio: {radio}"))
                .text_size(12.0)
                .text_color(TEXT_PRIMARY),
            prose(format!("Corner target {target} km/h · actual {actual} km/h"))
                .text_size(11.0)
                .text_color(ACCENT_GREEN),
            prose(format!("Steward: {ruling}"))
                .text_size(11.0)
                .text_color(TEXT_MUTED),
            prose(leaders_line)
                .text_size(11.0)
                .text_color(TEXT_MUTED),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn workshop_section(state: &AppState) -> impl WidgetView<AppState> + use<> {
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
        .map_or("A: none".to_string(), |l| format!("A: {}", l.label));
    let lap_b_label = state
        .sim
        .laps
        .get(state.sim.lap_b)
        .map_or("B: none".to_string(), |l| format!("B: {}", l.label));
    let lap_dist = f64::from(state.sim.lap_distance);
    let dart_readout = state.sim.dart_plot.readout.clone();

    let drv_name = ROSTER
        .get(state.sim.coach_driver)
        .copied()
        .unwrap_or("YOU");
    let sec_lbl = if state.sim.coach_sector == 0 {
        "All sectors".to_string()
    } else {
        format!("Sector {}", state.sim.coach_sector)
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
            section_heading("WORKSHOP · BASH / DART / R / F# / VB"),
            // 1. Practice Drills (Bash)
            text_button(
                if open_drills {
                    "v Practice Drills (Bash)"
                } else {
                    "> Practice Drills (Bash)"
                },
                |state: &mut AppState| state.open_drills = !state.open_drills,
            ),
            open_drills.then(|| {
                flex_col((
                    flex_row((
                        text_button(
                            if drill_wet { "Surface: Wet" } else { "Surface: Dry" },
                            |state: &mut AppState| {
                                state.sim.drill_weather_wet = !state.sim.drill_weather_wet;
                            },
                        )
                        .flex(1.0),
                        text_button("Run Drill", |state: &mut AppState| {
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
            // 2. Compare Laps (Dart + Vello Canvas)
            text_button(
                if open_laps {
                    "v Compare Laps (Dart)"
                } else {
                    "> Compare Laps (Dart)"
                },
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
                        text_button(lap_a_label, |state: &mut AppState| {
                            if !state.sim.laps.is_empty() {
                                state.sim.lap_a = (state.sim.lap_a + 1) % state.sim.laps.len();
                                state.sim.refresh_dart_plot();
                            }
                        })
                        .disabled(lap_count == 0)
                        .flex(1.0),
                        text_button(lap_b_label, |state: &mut AppState| {
                            if !state.sim.laps.is_empty() {
                                state.sim.lap_b = (state.sim.lap_b + 1) % state.sim.laps.len();
                                state.sim.refresh_dart_plot();
                            }
                        })
                        .disabled(lap_count == 0)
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
            // 3. Consistency Report (R)
            text_button(
                if open_consistency {
                    "v Consistency Report (R)"
                } else {
                    "> Consistency Report (R)"
                },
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
                        text_button(drv_name, |state: &mut AppState| {
                            state.sim.coach_driver = (state.sim.coach_driver + 1) % ROSTER.len();
                            state.sim.update_coach();
                        })
                        .flex(1.0),
                        text_button(sec_lbl, |state: &mut AppState| {
                            state.sim.coach_sector = (state.sim.coach_sector + 1) % 7;
                            state.sim.update_coach();
                        })
                        .flex(1.0),
                        text_button(surf_lbl, |state: &mut AppState| {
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
            // 4. Championship & Season Save (F# + VB.NET)
            text_button(
                if open_season {
                    "v Championship (F# / VB)"
                } else {
                    "> Championship (F# / VB)"
                },
                |state: &mut AppState| state.open_season = !state.open_season,
            ),
            open_season.then(|| {
                flex_col((
                    flex_col(standings_rows)
                        .cross_axis_alignment(CrossAxisAlignment::Start)
                        .gap(3.px()),
                    flex_row((
                        text_button("Export JSON", |state: &mut AppState| {
                            state.export_season_file();
                        })
                        .flex(1.0),
                        text_button("Import JSON", |state: &mut AppState| {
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
        .gap(6.px()),
    )
}

fn programme_tab(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let active_langs = state
        .sim
        .manifest
        .iter()
        .filter(|e| state.sim.rt.metrics.get(&e.name).copied().unwrap_or(0) > 0)
        .count();
    let total_langs = state.sim.manifest.len();

    let expanded_id = state.expanded_lang_id.clone();
    let expanded_src = state.expanded_lang_source.clone();

    let rows: Vec<_> = state
        .sim
        .manifest
        .iter()
        .map(|entry| {
            let calls = state.sim.rt.metrics.get(&entry.name).copied().unwrap_or(0);
            let id = entry.id.clone();
            let is_open = expanded_id.as_deref() == Some(entry.id.as_str());
            let title = format!("{}  ({calls})", entry.name);
            let job = entry.job.clone();
            let path = entry.path.clone();
            let src_clone = if is_open {
                Some(expanded_src.clone())
            } else {
                None
            };

            sized_box(
                flex_col((
                    text_button(title, move |state: &mut AppState| {
                        state.toggle_language_source(&id);
                    }),
                    muted_text(format!("{job} · {path}")),
                    src_clone.map(|code| {
                        sized_box(prose(code).text_size(10.5).text_color(ACCENT_GREEN))
                            .padding(Padding::all(6.px()))
                            .background_color(BG_RAIL)
                            .border(BORDER_CARD, 1.px())
                            .corner_radius(4.px())
                    }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(3.px()),
            )
            .padding(Padding::all(6.px()))
            .background_color(BG_CARD)
            .border(BORDER_CARD, 1.px())
            .corner_radius(6.px())
        })
        .collect();

    flex_col((
        card_box(
            flex_col((
                section_heading("30-LANGUAGE NATIVE PROGRAMME"),
                body_text(format!(
                    "{active_langs} / {total_langs} languages executed this session · 0 JS / 0 TS"
                )),
                muted_text("Click any language to inspect its live native source file."),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(4.px()),
        ),
        flex_col(rows)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(5.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(8.px())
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
    let status_tag = if setup.customized { "CUSTOM" } else { "STOCK" };
    let status_color = if setup.customized {
        ACCENT_GOLD
    } else {
        TEXT_MUTED
    };

    let mut tune_rows: Vec<Box<AnyWidgetView<AppState>>> = Vec::new();
    if gear.is_motorcycle {
        tune_rows.push(Box::new(muted_text(
            "Chassis spring/LSD tuning applies to 4-wheel cars.",
        )));
    } else {
        tune_rows.push(tune_slider(
            "Front Springs",
            format!("{:.1} kN/m ({:.0}%)", susp.front_spring_rate_n_m / 1000.0, setup.front_spring_scale * 100.0),
            0.5,
            2.0,
            0.05,
            setup.front_spring_scale,
            |s, v| s.front_spring_scale = v,
        ));
        tune_rows.push(tune_slider(
            "Rear Springs",
            format!("{:.1} kN/m ({:.0}%)", susp.rear_spring_rate_n_m / 1000.0, setup.rear_spring_scale * 100.0),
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
                "AWD VCD Split",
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
                section_heading(format!("ASSISTS & TUNING · {slot_name}")),
                mono_text(status_tag, status_color),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center),
            flex_row((
                text_button(abs_label, |state: &mut AppState| {
                    let s = state.garage_slot.min(ROSTER.len() - 1);
                    let mut assists = state.sim.slot_assists[s];
                    assists.abs_mode = assists.abs_mode.next();
                    state.sim.set_slot_assists(s, assists);
                })
                .flex(1.0),
                text_button(tcs_label, |state: &mut AppState| {
                    let s = state.garage_slot.min(ROSTER.len() - 1);
                    let mut assists = state.sim.slot_assists[s];
                    assists.tcs_level = (assists.tcs_clamped() + 1) % 6;
                    state.sim.set_slot_assists(s, assists);
                })
                .flex(1.0),
            ))
            .gap(4.px()),
            flex_row((
                checkbox("ASM Stability", asm_enabled, |state: &mut AppState, val| {
                    let s = state.garage_slot.min(ROSTER.len() - 1);
                    let mut assists = state.sim.slot_assists[s];
                    assists.asm_enabled = val;
                    state.sim.set_slot_assists(s, assists);
                }),
                text_button("Reset Stock", |state: &mut AppState| {
                    let s = state.garage_slot.min(ROSTER.len() - 1);
                    state.sim.reset_slot_setup(s);
                })
                .disabled(!setup.customized),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center),
            flex_col(tune_rows)
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(5.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(6.px()),
    )
}

fn garage_tab(state: &AppState) -> impl WidgetView<AppState> + use<> {
    const PAGE_SIZE: usize = 8;
    let cat = car_catalog();
    let slot = state.garage_slot.min(ROSTER.len() - 1);
    let slot_name = ROSTER[slot];
    let filter = state.garage_filter;
    let query = state.garage_query.clone();
    let active_model_id = state.sim.car_models[slot].clone();
    let active_spec = state.sim.car_model_for(slot_name);

    let matches = cat.filter_indices(filter, &query);
    let total_matches = matches.len();
    let total_pages = total_matches.div_ceil(PAGE_SIZE).max(1);
    let page = state.garage_page.min(total_pages - 1);
    let page_start = page * PAGE_SIZE;
    let page_end = (page_start + PAGE_SIZE).min(total_matches);
    let page_indices: Vec<usize> = matches[page_start..page_end].to_vec();

    let slot_buttons: Vec<_> = ROSTER
        .iter()
        .enumerate()
        .map(|(i, drv)| {
            let lbl = if i == slot {
                format!("[{drv}]")
            } else {
                (*drv).to_string()
            };
            text_button(lbl, move |state: &mut AppState| {
                state.garage_slot = i;
            })
            .disabled(i == slot)
            .flex(1.0)
        })
        .collect();

    let lineup_rows: Vec<_> = ROSTER
        .iter()
        .enumerate()
        .map(|(i, drv)| {
            let spec = state.sim.car_model_for(drv);
            let mut short_name = spec.name.clone();
            if short_name.chars().count() > 26 {
                short_name = short_name.chars().take(25).collect();
                short_name.push('…');
            }
            mono_text(
                format!("{:<4} [{}] {short_name}", drv, spec.game_short),
                if i == slot {
                    ACCENT_GOLD
                } else if i == 0 {
                    ACCENT_CYAN
                } else {
                    TEXT_PRIMARY
                },
            )
        })
        .collect();

    let filter_btn = |gf: GameFilter| {
        let count = cat.count_by_game(gf);
        let lbl = format!("{} ({count})", gf.short_label());
        text_button(lbl, move |state: &mut AppState| {
            state.garage_filter = gf;
            state.garage_page = 0;
        })
        .disabled(filter == gf)
        .flex(1.0)
    };

    let car_rows: Vec<_> = page_indices
        .iter()
        .map(|&idx| {
            let car = &cat.cars[idx];
            let id = car.id.clone();
            let is_equipped = car.id == active_model_id;
            let mut title = car.short_display();
            if title.chars().count() > 38 {
                title = title.chars().take(37).collect();
                title.push('…');
            }
            let lbl = if is_equipped {
                format!("* {title}")
            } else {
                title
            };
            text_button(lbl, move |state: &mut AppState| {
                let target_slot = state.garage_slot.min(ROSTER.len() - 1);
                state.sim.set_car_model(target_slot, &id);
            })
            .disabled(is_equipped)
        })
        .collect();

    let running_gear = state.sim.effective_running_gear_for_slot(slot);
    let preview_title = format!(
        "{} · {} · {}",
        active_spec.name, active_spec.game_short, active_spec.vehicle_class
    );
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
    let orbit_yaw_deg = state.visual3d.orbit_yaw_rad.to_degrees().rem_euclid(360.0);
    let orbit_dist = state.visual3d.orbit_distance_m;
    let mass_label = if running_gear.is_motorcycle {
        format!("{:.0} kg base", running_gear.mass_kg)
    } else {
        format!("{:.0} kg", running_gear.mass_kg)
    };
    let drivetrain = if running_gear.hybrid.is_some() {
        "kW engine · power-split hybrid".to_owned()
    } else if running_gear.cvt.is_some() {
        "kW · CVT".to_owned()
    } else if running_gear.gear_count == 1 {
        "kW · single speed".to_owned()
    } else {
        format!("kW · {} gears", running_gear.gear_count)
    };
    let handling_line = format!("{mass_label} · {:.0} {drivetrain}", running_gear.power_kw);
    let source_line = if running_gear.is_motorcycle {
        format!(
            "{:.0} kg with rider · {}",
            running_gear.operating_mass_kg(),
            running_gear.source,
        )
    } else {
        format!("Vehicle data · {}", running_gear.source)
    };
    let range_text = if total_matches == 0 {
        "0 matching vehicles".to_string()
    } else {
        format!(
            "{}–{} of {} · Page {}/{}",
            page_start + 1,
            page_end,
            total_matches,
            page + 1,
            total_pages
        )
    };
    let has_query = !query.is_empty();
    let active_showroom = state.visual3d.showroom_scene_id.clone();
    let showroom_btn = |lbl: &'static str, sid: Option<&'static str>| {
        let is_active = active_showroom.as_deref() == sid;
        text_button(lbl, move |state: &mut AppState| {
            state.visual3d.showroom_scene_id = sid.map(str::to_string);
        })
        .disabled(is_active)
        .flex(1.0)
    };

    flex_col((
        card_box(
            flex_col((
                section_heading(format!("3D SHOWROOM · {} VEHICLES", cat.cars.len())),
                flex_row(slot_buttons).gap(4.px()),
                body_text(preview_title),
                mono_text(dimensions, TEXT_MUTED),
                mono_text(handling_line, ACCENT_CYAN),
                prose(source_line).text_size(11.0).text_color(TEXT_MUTED),
                mono_text(
                    format!("3D Orbit: {:.0}° · {:.1} m", orbit_yaw_deg, orbit_dist),
                    ACCENT_GOLD,
                ),
                slider(0.0, 360.0, f64::from(orbit_yaw_deg), |state: &mut AppState, v| {
                    state.visual3d.orbit_yaw_rad = (v as f32).to_radians();
                }),
                slider(3.6, 9.0, f64::from(orbit_dist), |state: &mut AppState, v| {
                    state.visual3d.orbit_distance_m = v as f32;
                }),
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
                {
                    let paint_idx = state.visual3d.slot_paint_index[slot];
                    let paint_names = [
                        "Stock",
                        "Champ White",
                        "Midnight Purple",
                        "Bayside Blue",
                        "Monza Red",
                        "Sunburst Yellow",
                        "Racing Green",
                        "Titanium",
                        "Obsidian",
                    ];
                    let p_lbl = format!("Pat0 Paint: {}", paint_names[paint_idx % paint_names.len()]);
                    let rim_lbl = format!(
                        "Rim: {}",
                        state.visual3d.slot_custom_rim[slot]
                            .as_deref()
                            .unwrap_or("Stock")
                    );
                    let wing_lbl = format!(
                        "Wing: {}",
                        state.visual3d.slot_custom_wing[slot]
                            .as_deref()
                            .unwrap_or("Stock")
                    );
                    flex_row((
                        text_button(p_lbl, move |state: &mut AppState| {
                            let s = state.garage_slot.min(3);
                            state.visual3d.slot_paint_index[s] =
                                (state.visual3d.slot_paint_index[s] + 1) % 9;
                        })
                        .flex(1.0),
                        text_button(rim_lbl, move |state: &mut AppState| {
                            let s = state.garage_slot.min(3);
                            state.visual3d.slot_custom_rim[s] = match state.visual3d.slot_custom_rim[s].as_deref() {
                                None => Some("Gold Mesh".into()),
                                Some("Gold Mesh") => Some("Bronze TE37".into()),
                                Some("Bronze TE37") => Some("Gunmetal".into()),
                                _ => None,
                            };
                        })
                        .flex(1.0),
                        text_button(wing_lbl, move |state: &mut AppState| {
                            let s = state.garage_slot.min(3);
                            state.visual3d.slot_custom_wing[s] = if state.visual3d.slot_custom_wing[s].is_some() {
                                None
                            } else {
                                Some("Carbon GT".into())
                            };
                        })
                        .flex(1.0),
                    ))
                    .gap(4.px())
                },
                flex_row((
                    text_button("Shuffle 4", |state: &mut AppState| {
                        let f = state.garage_filter;
                        state.sim.shuffle_grid_models(f);
                    })
                    .flex(1.0),
                    text_button("Prev Car", |state: &mut AppState| {
                        let s = state.garage_slot.min(ROSTER.len() - 1);
                        let f = state.garage_filter;
                        state.sim.cycle_slot_model(s, f, -1);
                    })
                    .flex(1.0),
                    text_button("Next Car", |state: &mut AppState| {
                        let s = state.garage_slot.min(ROSTER.len() - 1);
                        let f = state.garage_filter;
                        state.sim.cycle_slot_model(s, f, 1);
                    })
                    .flex(1.0),
                ))
                .gap(4.px()),
                flex_col(lineup_rows)
                    .cross_axis_alignment(CrossAxisAlignment::Start)
                    .gap(2.px()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(6.px()),
        ),
        tuning_garage_card(state),
        card_box(
            flex_col((
                section_heading("CATALOG FILTER & SEARCH"),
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
                    .placeholder("Search name, year, code (e.g. 787b, r34, cobra)")
                    .flex(1.0),
                    has_query.then(|| {
                        text_button("Clear", |state: &mut AppState| {
                            state.garage_query.clear();
                            state.garage_page = 0;
                        })
                    }),
                ))
                .gap(4.px()),
                flex_row((
                    muted_text(range_text),
                    flex_row((
                        text_button("<", move |state: &mut AppState| {
                            state.garage_page = state.garage_page.saturating_sub(1);
                        })
                        .disabled(page == 0),
                        text_button(">", move |state: &mut AppState| {
                            if state.garage_page + 1 < total_pages {
                                state.garage_page += 1;
                            }
                        })
                        .disabled(page + 1 >= total_pages),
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
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(8.px())
}

pub fn pit_wall_rail(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let tab = state.active_tab;
    let session_name = state.sim.session.name().to_string();
    let muted = state.sim.audio.is_muted();

    let tab_body: Box<AnyWidgetView<AppState>> = match tab {
        PitTab::Timing => Box::new(
            flex_col((
                circuit_selector_card(state),
                timing_tower_card(state),
                track_controls_card(state),
                conditions_and_pit_card(state),
                race_desk_card(state),
                workshop_section(state),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(8.px()),
        ),
        PitTab::Garage => Box::new(garage_tab(state)),
        PitTab::Programme => Box::new(programme_tab(state)),
    };

    sized_box(
        flex_col((
            // Header
            flex_row((
                label("FRANKENRACE 3D")
                    .text_size(15.0)
                    .weight(FontWeight::BLACK)
                    .color(TEXT_PRIMARY),
                flex_row((
                    label(session_name)
                        .text_size(11.0)
                        .weight(FontWeight::BOLD)
                        .color(ACCENT_GOLD),
                    text_button("Hide", |state: &mut AppState| {
                        state.pit_wall_open = false;
                    }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(6.px()),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center),
            // Tab bar
            flex_row((
                text_button("Timing", |state: &mut AppState| {
                    state.active_tab = PitTab::Timing;
                })
                .disabled(tab == PitTab::Timing)
                .flex(1.0),
                text_button("Garage", |state: &mut AppState| {
                    state.active_tab = PitTab::Garage;
                })
                .disabled(tab == PitTab::Garage)
                .flex(1.0),
                text_button("30 Langs", |state: &mut AppState| {
                    state.active_tab = PitTab::Programme;
                })
                .disabled(tab == PitTab::Programme)
                .flex(1.0),
            ))
            .gap(5.px()),
            // Scrollable pit wall content
            portal(
                sized_box(tab_body)
                    .width(326.px())
                    .padding(Padding {
                        left: 0.px(),
                        right: 14.px(),
                        top: 0.px(),
                        bottom: 0.px(),
                    }),
            )
            .constrain_horizontal(true)
            .must_fill(true)
            .flex(1.0),
            // Footer controls
            flex_row((
                text_button(
                    if muted { "Sound: OFF" } else { "Sound: ON" },
                    |state: &mut AppState| {
                        state.sim.audio.toggle_mute();
                    },
                )
                .flex(1.0),
                text_button("Restart", |state: &mut AppState| {
                    state.sim.reset_race();
                    state.sim.start_from_grid();
                })
                .flex(1.0),
            ))
            .gap(6.px()),
            muted_text(if muted {
                "Zig DSP Synth · Muted [M]"
            } else {
                "Zig DSP Synth · Active [M]"
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(8.px()),
    )
    .width(348.px())
    .padding(Padding::all(10.px()))
    .background_color(BG_RAIL)
    .border(BORDER_CARD, 1.px())
}

#[allow(dead_code)]
fn _keep_accent_red() -> masonry::peniko::Color {
    ACCENT_RED
}
