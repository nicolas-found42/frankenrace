use frankenrace_sim::{
    CityFilter, KMH_PER_UNIT, all_scenarios, track_catalog,
};
use masonry::imaging::Painter;
use masonry::imaging::record::Scene;
use masonry::kurbo::{BezPath, Line, Rect, RoundedRect, Size, Stroke};
use masonry::layout::AsUnit;
use masonry::properties::Padding;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use xilem::style::Style as _;
use xilem::view::{
    FlexExt as _, ObjectFit, canvas, flex_col, flex_row, image, sized_box, text_button,
};
use xilem::WidgetView;

use crate::state::AppState;
use crate::theme::{
    ACCENT_CYAN, ACCENT_GOLD, ACCENT_GREEN, ACCENT_RED, BG_RAIL, BORDER_CARD, FLAG_YELLOW,
    TEXT_MUTED, TEXT_PRIMARY, body_text, card_box, mono_text, muted_text, section_heading,
};

fn render_lab_rolling_plot(history: &[[f64; 4]], scene: &mut Scene, size: Size) {
    let w = size.width.max(1.0);
    let h = size.height.max(1.0);
    let mut painter = Painter::new(scene);

    let bg = RoundedRect::new(0.0, 0.0, w, h, 6.0);
    painter
        .fill(bg, masonry::peniko::Color::from_rgb8(0x0d, 0x11, 0x18))
        .draw();
    painter
        .stroke(
            bg,
            &Stroke::new(1.0),
            masonry::peniko::Color::from_rgba8(255, 255, 255, 26),
        )
        .draw();

    // Zero center line + quarter grid
    for frac in [0.25, 0.5, 0.75] {
        let y = h * frac;
        let alpha = if (frac - 0.5).abs() < 0.01 { 40 } else { 18 };
        painter
            .stroke(
                Line::new((0.0, y), (w, y)),
                &Stroke::new(1.0),
                masonry::peniko::Color::from_rgba8(255, 255, 255, alpha),
            )
            .draw();
    }

    if history.len() < 2 {
        return;
    }

    let t_end = history.last().map_or(0.0, |p| p[0]);
    let t_start = (t_end - 10.0).max(history.first().map_or(0.0, |p| p[0]));
    let span = (t_end - t_start).max(0.5);

    painter.with_fill_clip(Rect::new(0.0, 0.0, w, h), |painter| {
        let channels = [
            (1usize, 2.0_f64, ACCENT_CYAN),  // ay_g (+/-2g)
            (2usize, 2.5_f64, ACCENT_GOLD),  // yaw_rate_rad_s (+/-2.5 rad/s)
            (3usize, 0.7_f64, ACCENT_GREEN), // steer_rad (+/-0.7 rad)
        ];
        for (idx, scale, col) in channels {
            let mut path = BezPath::new();
            let mut started = false;
            for pt in history.iter().step_by(2) {
                if pt[0] < t_start {
                    continue;
                }
                let nx = ((pt[0] - t_start) / span).clamp(0.0, 1.0);
                let ny = (0.5 - (pt[idx] / scale) * 0.45).clamp(0.03, 0.97);
                let px = nx * w;
                let py = ny * h;
                if !started {
                    path.move_to((px, py));
                    started = true;
                } else {
                    path.line_to((px, py));
                }
            }
            if started {
                painter.stroke(&path, &Stroke::new(1.6), col).draw();
            }
        }
    });
}

fn capture_and_clock_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let recording = state.sim.lab_recorder.is_some();
    let paused = state.sim.lab.paused;
    let scale = state.sim.lab.time_scale();
    let tick = state.sim.lab.sim_tick;
    let rec_stats = state.sim.lab_recorder.as_ref().map(|r| {
        (
            r.tick_count,
            r.event_count,
            r.marker_count,
            r.session_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("session")
                .to_string(),
        )
    });
    let drops = state
        .capture_encoder
        .as_ref()
        .and_then(|e| e.lock().ok().map(|g| g.dropped_count()))
        .unwrap_or(0);
    let rec_label = if recording {
        "● Stop Rec [1]"
    } else {
        "Record Run [1]"
    };
    let status = state.lab_status_msg.clone();

    card_box(
        flex_col((
            section_heading("CAPTURE & FIXED CLOCK · 120 HZ"),
            flex_row((
                text_button(rec_label, |state: &mut AppState| {
                    state.toggle_lab_recording();
                })
                .flex(1.0),
                text_button("Marker [2]", |state: &mut AppState| {
                    state.trigger_lab_marker();
                })
                .disabled(!recording)
                .flex(1.0),
            ))
            .gap(6.px()),
            flex_row((
                text_button(
                    if paused { "Resume [4]" } else { "Pause [4]" },
                    |state: &mut AppState| {
                        state.sim.lab.paused = !state.sim.lab.paused;
                    },
                )
                .flex(1.0),
                text_button("Step [5]", |state: &mut AppState| {
                    state.sim.lab.paused = true;
                    state.sim.lab.step_once = true;
                })
                .flex(1.0),
            ))
            .gap(6.px()),
            flex_row((
                text_button(format!("Speed {scale}x [6]"), |state: &mut AppState| {
                    let s = state.sim.lab.cycle_time_scale();
                    state.lab_status_msg = Some(format!("Lab time scale: {s}x"));
                })
                .flex(1.0),
                text_button("Reset [3]", |state: &mut AppState| {
                    state.sim.reset_active_lab_item();
                    state.visual3d.snap_interpolation();
                })
                .flex(1.0),
            ))
            .gap(6.px()),
            if let Some((ticks, events, markers, name)) = rec_stats {
                mono_text(
                    format!("REC {name}\nT#{tick} ({ticks} rec) · {events} ev · {markers} m · drop {drops}"),
                    ACCENT_RED,
                )
            } else {
                mono_text(format!("IDLE · T#{tick} · t={:.2}s", state.sim.race_time), TEXT_MUTED)
            },
            status.map(|msg| muted_text(msg)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn map_and_traffic_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let cat = track_catalog();
    let route = state.sim.active_route();
    let ai_count = state.sim.lab.ai_count;
    let traffic_mode = state.sim.lab.traffic_mode;
    let filter = state.track_city_filter;

    let city_btn = |cf: CityFilter| {
        let lbl = cf.short_label().to_string();
        text_button(lbl, move |state: &mut AppState| {
            state.track_city_filter = cf;
            if let Some(slug) = cf.slug()
                && state.sim.active_route().city_id != slug
            {
                let cat_now = track_catalog();
                if let Some(&idx) = cat_now.filter_routes(cf).first() {
                    let id = cat_now.routes[idx].id.clone();
                    state.sim.set_track(&id);
                }
            }
        })
        .disabled(filter == cf)
        .padding(Padding::from_vh(4.px(), 4.px()))
        .flex(1.0)
    };

    let ai_btn = |n: usize| {
        text_button(format!("{n}"), move |state: &mut AppState| {
            let mode = state.sim.lab.traffic_mode;
            state.sim.set_lab_ai_count(n, mode);
        })
        .disabled(ai_count == n)
        .flex(1.0)
    };

    card_box(
        flex_col((
            section_heading(format!("MAP & TRAFFIC · {} TRACKS", cat.routes.len())),
            body_text(format!("{} · {}", route.city_id, route.name)),
            flex_row((
                city_btn(CityFilter::All),
                city_btn(CityFilter::SanDiego),
                city_btn(CityFilter::ProvingGround),
                city_btn(CityFilter::Dijon),
                city_btn(CityFilter::Gt4),
            ))
            .gap(4.px()),
            flex_row((
                text_button("Prev Map", |state: &mut AppState| {
                    let f = state.track_city_filter;
                    state.sim.cycle_track(f, -1);
                })
                .flex(1.0),
                text_button("Next Map", |state: &mut AppState| {
                    let f = state.track_city_filter;
                    state.sim.cycle_track(f, 1);
                })
                .flex(1.0),
            ))
            .gap(6.px()),
            flex_row((
                muted_text("Cars:"),
                ai_btn(0),
                ai_btn(1),
                ai_btn(2),
                ai_btn(3),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(4.px()),
            text_button(
                format!("Traffic Mode: {}", traffic_mode.label()),
                |state: &mut AppState| {
                    let next = state.sim.lab.traffic_mode.toggle();
                    let count = state.sim.lab.ai_count;
                    state.sim.set_lab_ai_count(count, next);
                },
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

fn scenarios_and_spots_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let active_scen = state.sim.lab.active_scenario_id.clone();
    let active_spot = state.sim.lab.active_spot_id.clone();
    let max_milestone = if track_catalog().route_by_id("proving-ground/flat_pad").is_some() {
        2
    } else {
        1
    };
    let scenarios: Vec<_> = all_scenarios()
        .into_iter()
        .filter(|s| s.milestone <= max_milestone)
        .collect();

    let scen_rows: Vec<_> = scenarios
        .iter()
        .map(|s| {
            let id = s.id.to_string();
            let is_active = active_scen.as_deref() == Some(s.id);
            let title = if is_active {
                format!("▶ {}", s.name)
            } else {
                s.name.to_string()
            };
            text_button(title, move |state: &mut AppState| {
                state.sim.start_lab_scenario(&id);
                state.visual3d.snap_interpolation();
            })
            .disabled(is_active)
        })
        .collect();

    let spot_rows: Vec<_> = state
        .sim
        .spots
        .iter()
        .map(|sp| {
            let id = sp.id.clone();
            let is_active = active_spot.as_deref() == Some(sp.id.as_str());
            let title = if is_active {
                format!("★ {}", sp.name)
            } else {
                sp.name.clone()
            };
            text_button(title, move |state: &mut AppState| {
                state.sim.start_lab_spot(&id);
                state.visual3d.snap_interpolation();
            })
            .disabled(is_active)
        })
        .collect();

    let runner = &state.sim.scenario_runner;
    let phase_info = runner
        .active
        .as_ref()
        .map(|spec| {
            format!(
                "{} · phase={} · t={:.2}s{}",
                spec.name,
                runner.phase,
                runner.elapsed_s,
                if runner.human_took_over { " (MANUAL)" } else { "" }
            )
        })
        .unwrap_or_else(|| "Free Roam (press a scenario or spot)".to_string());

    card_box(
        flex_col((
            section_heading(format!(
                "SCENARIOS ({}) & SPOTS ({})",
                scenarios.len(),
                state.sim.spots.len()
            )),
            mono_text(phase_info, ACCENT_GOLD),
            flex_row((
                text_button("Prev [Sh+8]", |state: &mut AppState| {
                    state.sim.cycle_lab_item(-1);
                    state.visual3d.snap_interpolation();
                })
                .flex(1.0),
                text_button("Next [8]", |state: &mut AppState| {
                    state.sim.cycle_lab_item(1);
                    state.visual3d.snap_interpolation();
                })
                .flex(1.0),
                text_button("Save Spot [7]", |state: &mut AppState| {
                    if let Ok(sp) = state.sim.bookmark_current_spot() {
                        state.lab_status_msg = Some(format!("Saved spot: {}", sp.id));
                    }
                })
                .flex(1.0),
            ))
            .gap(4.px()),
            muted_text("Scripted Tests:"),
            flex_col(scen_rows)
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(3.px()),
            muted_text("Static Obstacle Spots:"),
            flex_col(spot_rows)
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
    let temps = format!(
        "T° {:.0}/{:.0}/{:.0}/{:.0}C",
        d.wheels[0].temp_c, d.wheels[1].temp_c, d.wheels[2].temp_c, d.wheels[3].temp_c
    );
    let susp = format!(
        "Susp {:.3}/{:.3}/{:.3}/{:.3}m",
        d.wheels[0].susp_travel_m,
        d.wheels[1].susp_travel_m,
        d.wheels[2].susp_travel_m,
        d.wheels[3].susp_travel_m
    );
    let slip = format!(
        "Slip F {:.3} R {:.3} · Yaw {:.2} r/s",
        d.front_slip_rad, d.rear_slip_rad, car.ang_vel
    );
    let vis_vs = state.sim.lab.last_vis_phys;

    card_box(
        flex_col((
            section_heading("LIVE 120 HZ TELEMETRY"),
            mono_text(
                format!(
                    "{:.1} km/h · G{} {:.0} RPM · {}",
                    speed_kmh, d.gear, d.rpm, car.surface_name
                ),
                TEXT_PRIMARY,
            ),
            mono_text(
                format!("ax {ax_g:+.2}g  ay {ay_g:+.2}g · Δroll {:+.3}rad", vis_vs.roll_delta_rad),
                ACCENT_CYAN,
            ),
            mono_text(slip, TEXT_MUTED),
            mono_text(temps, ACCENT_GREEN),
            mono_text(susp, TEXT_MUTED),
            muted_text("10 s Rolling: ay (cyan) · yaw (gold) · steer (green)"),
            sized_box(
                canvas(|state: &mut AppState, _ctx, scene: &mut Scene, size: Size| {
                    render_lab_rolling_plot(&state.sim.lab.rolling_history, scene, size);
                })
                .alt_text("10 second Physics Lab rolling plot"),
            )
            .height(92.px()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(4.px()),
    )
}

fn quick_inspector_card(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let qi = &state.quick_inspector;
    let report_err = state.sim.lab.last_report_error.clone();
    let session_label = qi
        .session_dir
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .map(str::to_string)
        .or_else(|| state.sim.lab.last_session_dir.clone())
        .unwrap_or_else(|| "No session loaded yet".to_string());

    let ev_count = qi.events.len();
    let frame_count = qi.frame_paths.len();
    let ev_summary = if let Some(ev) = qi.events.get(qi.selected_event_idx) {
        format!(
            "Ev {}/{}: {} @ T#{} ({:.2}s) sev={:.2}",
            qi.selected_event_idx + 1,
            ev_count,
            ev.kind,
            ev.tick_start,
            ev.t_start_s,
            ev.severity
        )
    } else {
        "0 events recorded".to_string()
    };
    let frame_summary = if let Some(p) = qi.frame_paths.get(qi.selected_frame_idx) {
        format!(
            "Frame {}/{}: {}",
            qi.selected_frame_idx + 1,
            frame_count,
            p.file_name().and_then(|s| s.to_str()).unwrap_or("frame.jpg")
        )
    } else {
        "No JPG keyframes".to_string()
    };
    let brush = qi.decoded_frame.clone();
    let telem = qi.telemetry_line.clone();

    card_box(
        flex_col((
            section_heading("QUICK INSPECTOR · REVIEW LAST RUN"),
            mono_text(session_label, ACCENT_GOLD),
            report_err.map(|e| {
                sized_box(mono_text(format!("Report error: {e}"), ACCENT_RED))
                    .padding(Padding::all(4.px()))
                    .background_color(BG_RAIL)
                    .border(ACCENT_RED, 1.px())
                    .corner_radius(4.px())
            }),
            text_button("Load Latest Session", |state: &mut AppState| {
                if !state.quick_inspector.load_latest_from_disk() {
                    state.lab_status_msg = Some("No saved recordings found".to_string());
                }
            }),
            flex_row((
                text_button("Prev Ev", |state: &mut AppState| {
                    let cur = state.quick_inspector.selected_event_idx;
                    if cur > 0 {
                        state.quick_inspector.select_event(cur - 1);
                    }
                })
                .disabled(qi.selected_event_idx == 0)
                .flex(1.0),
                text_button("Next Ev", |state: &mut AppState| {
                    let cur = state.quick_inspector.selected_event_idx;
                    if cur + 1 < state.quick_inspector.events.len() {
                        state.quick_inspector.select_event(cur + 1);
                    }
                })
                .disabled(qi.selected_event_idx + 1 >= ev_count)
                .flex(1.0),
            ))
            .gap(6.px()),
            mono_text(ev_summary, FLAG_YELLOW),
            flex_row((
                text_button("< Frame", |state: &mut AppState| {
                    let cur = state.quick_inspector.selected_frame_idx;
                    if cur > 0 {
                        state.quick_inspector.select_frame(cur - 1);
                    }
                })
                .disabled(qi.selected_frame_idx == 0)
                .flex(1.0),
                text_button("Frame >", |state: &mut AppState| {
                    let cur = state.quick_inspector.selected_frame_idx;
                    if cur + 1 < state.quick_inspector.frame_paths.len() {
                        state.quick_inspector.select_frame(cur + 1);
                    }
                })
                .disabled(qi.selected_frame_idx + 1 >= frame_count)
                .flex(1.0),
            ))
            .gap(6.px()),
            muted_text(frame_summary),
            brush.map(|img_brush| {
                sized_box(image(img_brush).fit(ObjectFit::Contain))
                    .height(145.px())
                    .background_color(BG_RAIL)
                    .border(BORDER_CARD, 1.px())
                    .corner_radius(6.px())
            }),
            (!telem.is_empty()).then(|| mono_text(telem, ACCENT_CYAN)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(5.px()),
    )
}

pub fn lab_tab(state: &AppState) -> impl WidgetView<AppState> + use<> {
    flex_col((
        capture_and_clock_card(state),
        live_telemetry_card(state),
        quick_inspector_card(state),
        map_and_traffic_card(state),
        scenarios_and_spots_card(state),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(8.px())
}

pub fn lab_bottom_bar(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let rec = state.sim.lab_recorder.is_some();
    let paused = state.sim.lab.paused;
    let scale = state.sim.lab.time_scale();

    sized_box(
        flex_row((
            text_button(if rec { "[1] Stop ●" } else { "[1] Rec" }, |s: &mut AppState| {
                s.toggle_lab_recording();
            })
            .flex(1.0),
            text_button("[2] Marker", |s: &mut AppState| {
                s.trigger_lab_marker();
            })
            .disabled(!rec)
            .flex(1.0),
            text_button("[3] Reset", |s: &mut AppState| {
                s.sim.reset_active_lab_item();
                s.visual3d.snap_interpolation();
            })
            .flex(1.0),
            text_button(
                if paused { "[4] Play" } else { "[4] Pause" },
                |s: &mut AppState| {
                    s.sim.lab.paused = !s.sim.lab.paused;
                },
            )
            .flex(1.0),
            text_button("[5] Step", |s: &mut AppState| {
                s.sim.lab.paused = true;
                s.sim.lab.step_once = true;
            })
            .flex(1.0),
            text_button(format!("[6] {scale}x"), |s: &mut AppState| {
                s.sim.lab.cycle_time_scale();
            })
            .flex(1.0),
            text_button("[7] Spot", |s: &mut AppState| {
                let _ = s.sim.bookmark_current_spot();
            })
            .flex(1.0),
            text_button("[8] Next", |s: &mut AppState| {
                s.sim.cycle_lab_item(1);
                s.visual3d.snap_interpolation();
            })
            .flex(1.0),
        ))
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(4.px()),
    )
    .height(34.px())
    .padding(Padding::from_vh(3.px(), 8.px()))
    .background_color(BG_RAIL)
    .border(BORDER_CARD, 1.px())
}
