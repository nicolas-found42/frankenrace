use masonry::layout::AsUnit;
use masonry::parley::FontWeight;
use masonry::properties::Padding;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use xilem::style::Style as _;
use xilem::view::{
    FlexExt as _, flex_col, flex_row, label, prose, sized_box, slider, text_button, text_input,
};
use xilem::WidgetView;

use crate::state::AppState;
use crate::theme::{
    ACCENT_CYAN, ACCENT_GOLD, ACCENT_GREEN, BG_CARD, BG_OVERLAY, BORDER_ACCENT, BORDER_CARD,
    TEXT_MUTED, TEXT_PRIMARY, mono_font,
};

pub fn grid_sheet_overlay(state: &AppState) -> Option<impl WidgetView<AppState> + use<>> {
    if state.sim.is_lab_mode() || state.sim.started || state.sim.ended || state.sim.replay_open {
        return None;
    }
    let session_title = state.sim.session.name().to_string();
    let laps_note = format!(
        "{} lap{} · 30 native languages · Vello GPU renderer",
        state.sim.total_laps,
        if state.sim.total_laps == 1 { "" } else { "s" }
    );
    let grid_rows: Vec<_> = state
        .sim
        .grid
        .iter()
        .enumerate()
        .map(|(i, drv)| {
            let spec = state.sim.car_model_for(drv);
            let mut car_name = spec.name.clone();
            if car_name.chars().count() > 28 {
                car_name = car_name.chars().take(27).collect();
                car_name.push('…');
            }
            let color = if drv == "YOU" { ACCENT_GOLD } else { TEXT_PRIMARY };
            label(format!("P{}  {:<4} · [{}] {car_name}", i + 1, drv, spec.game_short))
                .text_size(12.5)
                .font(mono_font())
                .weight(FontWeight::BOLD)
                .color(color)
        })
        .collect();

    let start_label = format!("Start {session_title}");

    Some(
        sized_box(
            flex_col((
                label("STARTING GRID")
                    .text_size(11.0)
                    .weight(FontWeight::BOLD)
                    .color(ACCENT_CYAN),
                label(session_title)
                    .text_size(24.0)
                    .weight(FontWeight::BLACK)
                    .color(TEXT_PRIMARY),
                label(laps_note).text_size(12.0).color(TEXT_MUTED),
                sized_box(
                    flex_col(grid_rows)
                        .cross_axis_alignment(CrossAxisAlignment::Start)
                        .gap(4.px()),
                )
                .padding(Padding::all(10.px()))
                .background_color(BG_CARD)
                .border(BORDER_CARD, 1.px())
                .corner_radius(6.px()),
                flex_row((
                    text_button(start_label, |state: &mut AppState| {
                        state.sim.start_from_grid();
                    }),
                    text_button("Run Full Weekend", |state: &mut AppState| {
                        state.sim.start_weekend();
                    }),
                    text_button("Shuffle Cars", |state: &mut AppState| {
                        let f = state.garage_filter;
                        state.sim.shuffle_grid_models(f);
                    }),
                ))
                .main_axis_alignment(MainAxisAlignment::Center)
                .gap(8.px()),
                label("WASD / Arrows drive · Space drift · P pit · M mute · R restart")
                    .text_size(11.0)
                    .color(TEXT_MUTED),
                #[cfg(target_os = "macos")]
                label("Gamepad · Left stick steer · LT brake · RT throttle")
                    .text_size(11.0)
                    .color(TEXT_MUTED),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(10.px()),
        )
        .dims((490.px(), 356.px()))
        .padding(Padding::all(20.px()))
        .background_color(BG_OVERLAY)
        .border(BORDER_ACCENT, 1.5.px())
        .corner_radius(12.px()),
    )
}

pub fn result_sheet_overlay(state: &AppState) -> Option<impl WidgetView<AppState> + use<>> {
    if state.sim.is_lab_mode() || !state.sim.ended || state.sim.replay_open {
        return None;
    }
    let session_title = format!("{} — OFFICIAL CLASSIFICATION", state.sim.session.name());
    let printout = state.sim.printout.clone();
    let next_label = state.sim.session.next_label().to_string();
    let replay_ready = state.sim.replay_available;
    let clip_note = state.sim.replay_clip_note.clone();

    Some(
        sized_box(
            flex_col((
                label("COBOL TIMING SHEET")
                    .text_size(11.0)
                    .weight(FontWeight::BOLD)
                    .color(ACCENT_GOLD),
                label(session_title)
                    .text_size(18.0)
                    .weight(FontWeight::BLACK)
                    .color(TEXT_PRIMARY),
                sized_box(
                    prose(printout)
                        .text_size(11.5)
                        .text_color(ACCENT_GREEN),
                )
                .padding(Padding::all(12.px()))
                .background_color(BG_CARD)
                .border(BORDER_CARD, 1.px())
                .corner_radius(6.px()),
                (!clip_note.is_empty()).then(|| {
                    label(format!("Scala Highlight: {clip_note}"))
                        .text_size(11.5)
                        .color(ACCENT_CYAN)
                }),
                flex_row((
                    replay_ready.then(|| {
                        text_button("Watch Replay", |state: &mut AppState| {
                            state.sim.open_replay();
                        })
                    }),
                    text_button(next_label, |state: &mut AppState| {
                        state.sim.advance_next_session();
                    }),
                    text_button("Full Weekend", |state: &mut AppState| {
                        state.sim.start_weekend();
                    }),
                ))
                .main_axis_alignment(MainAxisAlignment::Center)
                .gap(8.px()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(10.px()),
        )
        .dims((520.px(), 410.px()))
        .padding(Padding::all(20.px()))
        .background_color(BG_OVERLAY)
        .border(BORDER_ACCENT, 1.5.px())
        .corner_radius(12.px()),
    )
}

pub fn replay_controls_overlay(state: &AppState) -> Option<impl WidgetView<AppState> + use<>> {
    if state.sim.is_lab_mode() || !state.sim.replay_open {
        return None;
    }
    let duration = f64::from(state.sim.replay_duration_ms.max(1));
    let playhead = state.sim.replay_playhead_ms.clamp(0.0, duration);
    let play_label = if state.sim.replay_running {
        "Pause"
    } else {
        "Play"
    };
    let has_clip = state.sim.replay_clip.is_some();
    let clip_note = state.sim.replay_clip_note.clone();
    let query = state.sim.diary_query.clone();
    let hits_count = state.sim.diary_hits.len();
    let hit_preview = if hits_count == 0 {
        "No matching events".to_string()
    } else {
        let idx = state.selected_diary_hit.min(hits_count - 1);
        let ev = &state.sim.diary_hits[idx];
        format!(
            "[{}/{}] {:.1}s · {}",
            idx + 1,
            hits_count,
            f64::from(ev.ms) / 1000.0,
            ev.text
        )
    };

    Some(
        sized_box(
            flex_col((
                flex_row((
                    text_button(play_label, |state: &mut AppState| {
                        if state.sim.replay_playhead_ms >= f64::from(state.sim.replay_duration_ms) {
                            state.sim.replay_playhead_ms = 0.0;
                        }
                        state.sim.replay_clip_end = None;
                        state.sim.replay_running = !state.sim.replay_running;
                    }),
                    has_clip.then(|| {
                        text_button("Scala Highlight", |state: &mut AppState| {
                            state.sim.play_replay_highlight();
                        })
                    }),
                    slider(0.0, duration, playhead, |state: &mut AppState, v| {
                        state.sim.seek_replay(v);
                    })
                    .flex(1.0),
                    text_button("Close", |state: &mut AppState| {
                        state.sim.close_replay();
                    }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(8.px()),
                flex_row((
                    text_input(query, |state: &mut AppState, val| {
                        state.sim.diary_query = val;
                        state.selected_diary_hit = 0;
                        state.sim.refresh_diary_search();
                    })
                    .placeholder("Perl diary filter (e.g. NOVA pit lap:1)")
                    .flex(1.0),
                    text_button("Next Hit", |state: &mut AppState| {
                        if !state.sim.diary_hits.is_empty() {
                            state.selected_diary_hit =
                                (state.selected_diary_hit + 1) % state.sim.diary_hits.len();
                            let ms = state.sim.diary_hits[state.selected_diary_hit].ms;
                            state.sim.seek_replay(f64::from(ms));
                        }
                    })
                    .disabled(hits_count == 0),
                    text_button("Jump", |state: &mut AppState| {
                        if !state.sim.diary_hits.is_empty() {
                            let idx = state.selected_diary_hit.min(state.sim.diary_hits.len() - 1);
                            let ms = state.sim.diary_hits[idx].ms;
                            state.sim.seek_replay(f64::from(ms));
                        }
                    })
                    .disabled(hits_count == 0),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(6.px()),
                flex_row((
                    label(hit_preview)
                        .text_size(11.0)
                        .font(mono_font())
                        .color(ACCENT_GOLD),
                    (!clip_note.is_empty()).then(|| {
                        label(format!("Clip: {clip_note}"))
                            .text_size(11.0)
                            .color(ACCENT_CYAN)
                    }),
                ))
                .gap(12.px()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(6.px()),
        )
        .dims((640.px(), 132.px()))
        .padding(Padding::all(10.px()))
        .background_color(BG_OVERLAY)
        .border(BORDER_ACCENT, 1.px())
        .corner_radius(10.px()),
    )
}
