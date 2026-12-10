use masonry::layout::AsUnit;
use masonry::parley::FontWeight;
use masonry::properties::Padding;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use xilem::style::Style as _;
use xilem::view::{
    FlexExt as _, flex_col, flex_row, label, prose, sized_box, slider, text_input,
};
use xilem::WidgetView;

use crate::state::{AppState, PitTab};
use crate::theme::{
    ACCENT_CYAN, ACCENT_GOLD, ACCENT_GOLD_BORDER, ACCENT_GOLD_SOFT, ACCENT_GREEN, BG_OVERLAY,
    BG_WELL, BORDER_ACCENT, BORDER_SUBTLE, FLAG_YELLOW, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
    mono_font, pill_button, pill_button_dis, primary_button, status_badge, well_box,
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

pub fn grid_sheet_overlay(state: &AppState) -> Option<impl WidgetView<AppState> + use<>> {
    if state.sim.is_lab_mode()
        || state.active_tab == PitTab::Garage
        || state.sim.started
        || state.sim.ended
        || state.sim.replay_open
    {
        return None;
    }
    let session_title = state.sim.session.name().to_string();
    let route = state.sim.active_route();
    let laps_note = format!(
        "{} · {} lap{} · {} cars",
        route.name,
        state.sim.total_laps,
        if state.sim.total_laps == 1 { "" } else { "s" },
        state.sim.grid.len()
    );
    let grid_rows: Vec<_> = state
        .sim
        .grid
        .iter()
        .enumerate()
        .map(|(i, drv)| {
            let spec = state.sim.car_model_for(drv);
            let is_you = drv == "YOU";
            let pos_col = match i {
                0 => ACCENT_GOLD,
                1 => TEXT_PRIMARY,
                2 => FLAG_YELLOW,
                _ => TEXT_MUTED,
            };
            flex_row((
                label(format!("P{}", i + 1))
                    .text_size(12.0)
                    .font(mono_font())
                    .weight(FontWeight::BLACK)
                    .color(pos_col),
                label(format!("{:<4}", drv))
                    .text_size(12.0)
                    .font(mono_font())
                    .weight(FontWeight::BOLD)
                    .color(if is_you { ACCENT_CYAN } else { TEXT_PRIMARY }),
                label(format!("[{}] {}", spec.game_short, trim_chars(&spec.name, 26)))
                    .text_size(12.0)
                    .font(mono_font())
                    .color(if is_you {
                        ACCENT_GOLD
                    } else {
                        TEXT_SECONDARY
                    })
                    .flex(1.0),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(8.px())
        })
        .collect();

    let start_label = format!("Start {session_title}");

    Some(
        sized_box(
            flex_col((
                flex_row((
                    label("STARTING GRID")
                        .text_size(10.5)
                        .weight(FontWeight::EXTRA_BOLD)
                        .color(ACCENT_CYAN),
                    status_badge(
                        format!("{} CARS", state.sim.grid.len()),
                        BG_WELL,
                        BORDER_SUBTLE,
                        TEXT_MUTED,
                    ),
                ))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center),
                label(session_title)
                    .text_size(24.0)
                    .weight(FontWeight::BLACK)
                    .color(TEXT_PRIMARY),
                label(laps_note).text_size(12.0).color(TEXT_MUTED),
                well_box(
                    flex_col(grid_rows)
                        .cross_axis_alignment(CrossAxisAlignment::Stretch)
                        .gap(5.px()),
                ),
                flex_row((
                    primary_button(start_label, |state: &mut AppState| {
                        state.sim.start_from_grid();
                    }),
                    pill_button("Run Full Weekend", false, |state: &mut AppState| {
                        state.sim.start_weekend();
                    }),
                    pill_button("Shuffle Cars", false, |state: &mut AppState| {
                        let f = state.garage_filter;
                        state.sim.shuffle_grid_models(f);
                    }),
                ))
                .main_axis_alignment(MainAxisAlignment::Center)
                .gap(8.px()),
                label("WASD / Arrows drive · Space handbrake · P pit · M mute · R restart")
                    .text_size(10.5)
                    .color(TEXT_MUTED),
                #[cfg(target_os = "macos")]
                label("Gamepad / Wheel · Left stick steer · LT brake · RT throttle")
                    .text_size(10.5)
                    .color(TEXT_MUTED),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(9.px()),
        )
        .dims((496.px(), 356.px()))
        .padding(Padding::all(20.px()))
        .background_color(BG_OVERLAY)
        .border(BORDER_ACCENT, 1.5.px())
        .corner_radius(12.px()),
    )
}

pub fn result_sheet_overlay(state: &AppState) -> Option<impl WidgetView<AppState> + use<>> {
    if state.sim.is_lab_mode()
        || state.active_tab == PitTab::Garage
        || !state.sim.ended
        || state.sim.replay_open
    {
        return None;
    }
    let session_title = format!("{} — CLASSIFICATION", state.sim.session.name());
    let printout = state.sim.printout.clone();
    let next_label = state.sim.session.next_label().to_string();
    let replay_ready = state.sim.replay_available;
    let clip_note = state.sim.replay_clip_note.clone();

    Some(
        sized_box(
            flex_col((
                label("RACE CONTROL · TIMING SHEET")
                    .text_size(10.5)
                    .weight(FontWeight::EXTRA_BOLD)
                    .color(ACCENT_GOLD),
                label(session_title)
                    .text_size(18.0)
                    .weight(FontWeight::BLACK)
                    .color(TEXT_PRIMARY),
                well_box(
                    prose(printout)
                        .text_size(11.5)
                        .text_color(ACCENT_GREEN),
                ),
                (!clip_note.is_empty()).then(|| {
                    status_badge(
                        format!("Highlight: {}", trim_chars(&clip_note, 42)),
                        ACCENT_GOLD_SOFT,
                        ACCENT_GOLD_BORDER,
                        ACCENT_GOLD,
                    )
                }),
                flex_row((
                    replay_ready.then(|| {
                        pill_button("Watch Replay", false, |state: &mut AppState| {
                            state.sim.open_replay();
                        })
                    }),
                    primary_button(next_label, |state: &mut AppState| {
                        state.sim.advance_next_session();
                    }),
                    pill_button("Full Weekend", false, |state: &mut AppState| {
                        state.sim.start_weekend();
                    }),
                ))
                .main_axis_alignment(MainAxisAlignment::Center)
                .gap(8.px()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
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
    if state.sim.is_lab_mode() || state.active_tab == PitTab::Garage || !state.sim.replay_open {
        return None;
    }
    let duration = f64::from(state.sim.replay_duration_ms.max(1));
    let playhead = state.sim.replay_playhead_ms.clamp(0.0, duration);
    let playing = state.sim.replay_running;
    let play_label = if playing { "Pause" } else { "Play" };
    let has_clip = state.sim.replay_clip.is_some();
    let clip_note = state.sim.replay_clip_note.clone();
    let query = state.sim.diary_query.clone();
    let hits_count = state.sim.diary_hits.len();
    let hit_preview = if hits_count == 0 {
        "No matching race events".to_string()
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
                    pill_button(play_label, playing, |state: &mut AppState| {
                        if state.sim.replay_playhead_ms >= f64::from(state.sim.replay_duration_ms) {
                            state.sim.replay_playhead_ms = 0.0;
                        }
                        state.sim.replay_clip_end = None;
                        state.sim.replay_running = !state.sim.replay_running;
                    }),
                    has_clip.then(|| {
                        pill_button("Highlight Clip", false, |state: &mut AppState| {
                            state.sim.play_replay_highlight();
                        })
                    }),
                    slider(0.0, duration, playhead, |state: &mut AppState, v| {
                        state.sim.seek_replay(v);
                    })
                    .flex(1.0),
                    pill_button("Close", false, |state: &mut AppState| {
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
                    .placeholder("Search race events (e.g. NOVA pit lap:1)")
                    .flex(1.0),
                    pill_button_dis("Next Hit", false, hits_count == 0, |state: &mut AppState| {
                        if !state.sim.diary_hits.is_empty() {
                            state.selected_diary_hit =
                                (state.selected_diary_hit + 1) % state.sim.diary_hits.len();
                            let ms = state.sim.diary_hits[state.selected_diary_hit].ms;
                            state.sim.seek_replay(f64::from(ms));
                        }
                    }),
                    pill_button_dis("Jump", false, hits_count == 0, |state: &mut AppState| {
                        if !state.sim.diary_hits.is_empty() {
                            let idx = state.selected_diary_hit.min(state.sim.diary_hits.len() - 1);
                            let ms = state.sim.diary_hits[idx].ms;
                            state.sim.seek_replay(f64::from(ms));
                        }
                    }),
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

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::state::SharedControl;

    #[test]
    fn race_overlays_remain_suppressed_in_garage_showroom() {
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let mut state = AppState::new(true, control).expect("AppState");
        assert_eq!(state.active_tab, PitTab::Race);
        assert!(
            grid_sheet_overlay(&state).is_some(),
            "Pre-start Race tab shows Starting Grid overlay"
        );

        state.switch_tab(PitTab::Garage);
        assert!(
            grid_sheet_overlay(&state).is_none(),
            "Starting Grid must never occlude 3D Garage Showroom"
        );

        state.sim.ended = true;
        assert!(result_sheet_overlay(&state).is_none());

        state.sim.replay_open = true;
        assert!(replay_controls_overlay(&state).is_none());
    }
}
