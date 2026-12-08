use frankenrace_render::render_lap_plot;
use frankenrace_sim::{ROSTER, SECTOR_COUNT};
use masonry::imaging::record::Scene;
use masonry::kurbo::Size;
use masonry::layout::AsUnit;
use masonry::parley::FontWeight;
use masonry::properties::Padding;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use xilem::style::Style as _;
use xilem::view::{
    FlexExt as _, canvas, checkbox, flex_col, flex_row, label, portal, prose, sized_box, slider,
    text_button,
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

fn track_controls_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let cam_lbl = format!("Camera: {}", state.sim.camera.label());
    let light_lbl = format!("Light: {}", state.sim.light.label());
    let wx_lbl = format!("Weather: {}", state.sim.weather_mode.label());
    let show_labels = state.sim.show_labels;
    let show_hud = state.sim.show_hud;
    let auto_drive = state.sim.auto_drive;

    card_box(
        flex_col((
            section_heading("TRACK VIEW & CONTROLS"),
            text_button(cam_lbl, |state: &mut AppState| {
                state.sim.camera = state.sim.camera.next();
                state.sim.pursuit_angle = None;
            }),
            flex_row((
                text_button(light_lbl, |state: &mut AppState| {
                    state.sim.light = state.sim.light.next();
                })
                .flex(1.0),
                text_button(wx_lbl, |state: &mut AppState| {
                    let next = state.sim.weather_mode.next();
                    state.sim.set_weather_mode(next);
                })
                .flex(1.0),
            ))
            .gap(6.px()),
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

    let sectors: Vec<_> = (0..SECTOR_COUNT)
        .map(|i| {
            let pct = (state.sim.water[i] * 100.0).round() as i32;
            let yellow = state.sim.flags[i] != 0;
            let col = if yellow {
                FLAG_YELLOW
            } else if pct > 35 {
                ACCENT_CYAN
            } else {
                TEXT_MUTED
            };
            mono_text(
                format!("S{}:{}%{}", i + 1, pct, if yellow { "Y" } else { "" }),
                col,
            )
        })
        .collect();

    card_box(
        flex_col((
            section_heading("CONDITIONS & PIT WALL · PYTHON / LUA / C#"),
            flex_row((body_text(weather_now), muted_text(tire_status)))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween),
            flex_row(sectors)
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
                text_button(pit_label, |state: &mut AppState| {
                    let comp = state.sim.tire_choice;
                    state.sim.request_pit(comp);
                })
                .disabled(!can_pit)
                .flex(1.4),
            ))
            .gap(5.px()),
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
            body_text(format!("Radio: {radio}")),
            mono_text(
                format!("Corner target {target} km/h · actual {actual} km/h"),
                ACCENT_GREEN,
            ),
            muted_text(format!("Steward: {ruling}")),
            mono_text(leaders_line, TEXT_MUTED),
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
            section_heading("WORKSHOP · BASH / DART / R / F# / VB.NET"),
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
                    "v Compare Laps (Dart + Vello)"
                } else {
                    "> Compare Laps (Dart + Vello)"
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
                    "v Championship & Save (F# / VB)"
                } else {
                    "> Championship & Save (F# / VB)"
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

pub fn pit_wall_rail(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let tab = state.active_tab;
    let session_name = state.sim.session.name().to_string();
    let muted = state.sim.audio.is_muted();

    let tab_body: Box<AnyWidgetView<AppState>> = match tab {
        PitTab::Timing => Box::new(
            flex_col((
                timing_tower_card(state),
                track_controls_card(state),
                conditions_and_pit_card(state),
                race_desk_card(state),
                workshop_section(state),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(8.px()),
        ),
        PitTab::Programme => Box::new(programme_tab(state)),
    };

    sized_box(
        flex_col((
            // Header
            flex_row((
                label("FRANKENRACE")
                    .text_size(16.0)
                    .weight(FontWeight::BLACK)
                    .color(TEXT_PRIMARY),
                label(session_name)
                    .text_size(11.0)
                    .weight(FontWeight::BOLD)
                    .color(ACCENT_GOLD),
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
                text_button("Programme (30)", |state: &mut AppState| {
                    state.active_tab = PitTab::Programme;
                })
                .disabled(tab == PitTab::Programme)
                .flex(1.0),
            ))
            .gap(6.px()),
            // Scrollable pit wall content
            portal(tab_body)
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
    .width(308.px())
    .padding(Padding::all(10.px()))
    .background_color(BG_RAIL)
    .border(BORDER_CARD, 1.px())
}

#[allow(dead_code)]
fn _keep_accent_red() -> masonry::peniko::Color {
    ACCENT_RED
}
