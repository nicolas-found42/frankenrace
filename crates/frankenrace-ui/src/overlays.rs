use frankenrace_render::format::{
    ACCENT_AMBER, ACCENT_AMBER_BORDER, ACCENT_AMBER_SOFT, ACCENT_AMBER_TEXT, ACCENT_XENON,
    BG_ELEVATED, BG_ROW_ALT, BG_ROW_EVEN, BORDER_HAIRLINE, TELEM_OPTIMAL, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY, clean_car_title, display_driver_name,
};
use frankenrace_sim::ROSTER;
use masonry::layout::AsUnit;
use masonry::parley::FontWeight;
use masonry::peniko::Color;
use masonry::properties::Padding;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use xilem::style::Style as _;
use xilem::view::{
    FlexExt as _, flex_col, flex_row, label, prose, sized_box, slider, text_input,
};
use xilem::WidgetView;

use crate::state::{AppState, PitTab};
use crate::theme::{
    ChevronDir, chamfered_plate, chevron_button, display_font, hairline_divider,
    homologation_stamp, mono_font, pill_button, pill_button_dis, primary_button,
    spec_hairline_strip, status_badge, ui_font, well_box,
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

/// Top-of-viewport GT4 / Forza 2 Dealership Banner displayed strictly in Garage mode.
pub fn dealership_banner_overlay(state: &AppState) -> Option<impl WidgetView<AppState> + use<>> {
    if state.active_tab != PitTab::Garage {
        return None;
    }
    let slot = state.garage_slot.min(ROSTER.len() - 1);
    let drv = display_driver_name(ROSTER[slot]);
    let spec = state.sim.car_model_for(ROSTER[slot]);
    let gear = state.sim.effective_running_gear_for_slot(slot);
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
    let spec_items = vec![
        format!("{:.0} kW", gear.power_kw),
        format!("{:.0} kg", gear.operating_mass_kg()),
        layout_str.to_string(),
        trans_str,
    ];
    let banner_w = if state.is_rail_overlay() && state.pit_wall_open {
        560.0
    } else {
        610.0
    };

    Some(
        sized_box(chamfered_plate(
            12.0,
            true,
            flex_row((
                flex_col((
                    flex_row((
                        homologation_stamp(&spec.game_short),
                        label(trim_chars(&clean_car_title(spec), 30))
                            .text_size(16.0)
                            .font(display_font())
                            .weight(FontWeight::BLACK)
                            .color(TEXT_PRIMARY),
                        (slot > 0).then(|| {
                            status_badge(
                                drv.to_ascii_uppercase(),
                                BG_ELEVATED,
                                BORDER_HAIRLINE,
                                ACCENT_AMBER,
                            )
                        }),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(8.px()),
                    spec_hairline_strip(&spec_items),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(3.px())
                .flex(1.0),
                flex_row((
                    chevron_button(ChevronDir::Left, false, |s: &mut AppState| {
                        let slot = s.garage_slot.min(ROSTER.len() - 1);
                        let f = s.garage_filter;
                        s.sim.cycle_slot_model(slot, f, -1);
                    }),
                    chevron_button(ChevronDir::Right, false, |s: &mut AppState| {
                        let slot = s.garage_slot.min(ROSTER.len() - 1);
                        let f = s.garage_filter;
                        s.sim.cycle_slot_model(slot, f, 1);
                    }),
                    primary_button("Test in Lab", |s: &mut AppState| {
                        s.switch_tab(PitTab::Lab);
                    }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(5.px()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .padding(Padding::from_vh(7.px(), 14.px()))
            .gap(10.px()),
        ))
        .dims((banner_w.px(), 56.px())),
    )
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
    let session_title = state.sim.session.name().to_ascii_uppercase();
    let route = state.sim.active_route();
    let meta_note = format!(
        "{} | {} lap{} | {} cars",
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
            let gear = state.sim.effective_running_gear(drv);
            let kw_per_t = gear.power_kw / (gear.operating_mass_kg().max(1.0) / 1000.0);
            let is_you = drv == "YOU";
            let driver_display = display_driver_name(drv).to_string();

            let (pos_bg, pos_fg) = match i {
                0 => (ACCENT_AMBER, ACCENT_AMBER_TEXT),
                1 => (Color::from_rgb8(0xd0, 0xd5, 0xdd), ACCENT_AMBER_TEXT),
                2 => (Color::from_rgb8(0xcd, 0x7f, 0x32), ACCENT_AMBER_TEXT),
                _ => (BG_ELEVATED, TEXT_PRIMARY),
            };
            let row_bg = if i % 2 == 1 { BG_ROW_ALT } else { BG_ROW_EVEN };
            let row_border = if is_you {
                TEXT_PRIMARY
            } else {
                BORDER_HAIRLINE
            };

            sized_box(
                flex_row((
                    sized_box(
                        flex_row((label(format!("P{}", i + 1))
                            .text_size(11.5)
                            .font(display_font())
                            .weight(FontWeight::BLACK)
                            .color(pos_fg),))
                        .main_axis_alignment(MainAxisAlignment::Center)
                        .cross_axis_alignment(CrossAxisAlignment::Center),
                    )
                    .dims((28.px(), 22.px()))
                    .background_color(pos_bg)
                    .corner_radius(0.px()),
                    homologation_stamp(&spec.game_short),
                    label(format!("{:<11}", driver_display))
                        .text_size(12.0)
                        .font(ui_font())
                        .weight(if is_you {
                            FontWeight::EXTRA_BOLD
                        } else {
                            FontWeight::SEMI_BOLD
                        })
                        .color(if is_you { ACCENT_AMBER } else { TEXT_PRIMARY }),
                    label(trim_chars(&clean_car_title(spec), 24))
                        .text_size(12.0)
                        .font(ui_font())
                        .weight(FontWeight::MEDIUM)
                        .color(TEXT_SECONDARY)
                        .flex(1.0),
                    label(format!("{kw_per_t:>3.0} kW/t"))
                        .text_size(11.0)
                        .font(mono_font())
                        .weight(FontWeight::BOLD)
                        .color(if is_you { ACCENT_XENON } else { TEXT_MUTED }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(8.px()),
            )
            .height(30.px())
            .padding(Padding::from_vh(3.px(), 8.px()))
            .background_color(row_bg)
            .border(row_border, 1.px())
            .corner_radius(0.px())
        })
        .collect();

    let start_label = format!("Start {}", state.sim.session.name());

    Some(
        sized_box(chamfered_plate(
            14.0,
            true,
            flex_col((
                flex_row((
                    label(session_title)
                        .text_size(24.0)
                        .font(display_font())
                        .weight(FontWeight::BLACK)
                        .color(TEXT_PRIMARY),
                    label(meta_note)
                        .text_size(11.5)
                        .font(mono_font())
                        .color(ACCENT_AMBER),
                ))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center),
                hairline_divider(),
                flex_col(grid_rows)
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(3.px()),
                flex_row((
                    primary_button(start_label, |state: &mut AppState| {
                        state.sim.start_from_grid();
                    })
                    .flex(1.5),
                    pill_button("Full Weekend", false, |state: &mut AppState| {
                        state.sim.start_weekend();
                    })
                    .flex(1.0),
                    pill_button("Shuffle Grid", false, |state: &mut AppState| {
                        let f = state.garage_filter;
                        state.sim.shuffle_grid_models(f);
                    })
                    .flex(1.0),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(6.px()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .padding(Padding::all(18.px()))
            .gap(10.px()),
        ))
        .dims((532.px(), 262.px())),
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
    let session_title = format!("{} CLASSIFICATION", state.sim.session.name()).to_ascii_uppercase();
    let printout = state.sim.printout.clone();
    let next_label = state.sim.session.next_label().to_string();
    let replay_ready = state.sim.replay_available;
    let clip_note = state.sim.replay_clip_note.clone();

    Some(
        sized_box(chamfered_plate(
            14.0,
            true,
            flex_col((
                label(session_title)
                    .text_size(22.0)
                    .font(display_font())
                    .weight(FontWeight::BLACK)
                    .color(ACCENT_AMBER),
                hairline_divider(),
                well_box(
                    prose(printout)
                        .text_size(11.5)
                        .text_color(TELEM_OPTIMAL),
                ),
                (!clip_note.is_empty()).then(|| {
                    status_badge(
                        format!("Highlight: {}", trim_chars(&clip_note, 42)),
                        ACCENT_AMBER_SOFT,
                        ACCENT_AMBER_BORDER,
                        ACCENT_AMBER,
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
            .padding(Padding::all(18.px()))
            .gap(10.px()),
        ))
        .dims((520.px(), 400.px())),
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
            "[{}/{}] {:.1}s | {}",
            idx + 1,
            hits_count,
            f64::from(ev.ms) / 1000.0,
            ev.text
        )
    };

    Some(
        sized_box(chamfered_plate(
            10.0,
            true,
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
                    .placeholder("Search race events (e.g. pit lap:1)")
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
                        .color(ACCENT_AMBER),
                    (!clip_note.is_empty()).then(|| {
                        label(format!("Clip: {clip_note}"))
                            .text_size(11.0)
                            .font(ui_font())
                            .color(ACCENT_XENON)
                    }),
                ))
                .gap(12.px()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .padding(Padding::all(10.px()))
            .gap(6.px()),
        ))
        .dims((640.px(), 126.px())),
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
        assert!(dealership_banner_overlay(&state).is_none());

        state.switch_tab(PitTab::Garage);
        assert!(
            grid_sheet_overlay(&state).is_none(),
            "Starting Grid must never occlude 3D Garage Showroom"
        );
        assert!(
            dealership_banner_overlay(&state).is_some(),
            "Garage mode mounts top-of-viewport Dealership Banner"
        );

        state.sim.ended = true;
        assert!(result_sheet_overlay(&state).is_none());

        state.sim.replay_open = true;
        assert!(replay_controls_overlay(&state).is_none());
    }
}
