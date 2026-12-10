//! Experimental Xilem 0.5 + Masonry 0.5 desktop UI for Frankenrace.

pub mod lab_panel;
pub mod overlays;
pub mod pit_wall;
pub mod state;
pub mod theme;

use std::time::Duration;

use frankenrace_render::render_hud_overlay;
use masonry::imaging::record::Scene;
use masonry::kurbo::Size;
use masonry::layout::{AsUnit, UnitPoint};
use masonry::parley::FontWeight;
use masonry::properties::Padding;
use masonry::properties::types::CrossAxisAlignment;
use xilem::core::fork;
use xilem::style::Style as _;
use xilem::tokio::time;
use xilem::view::{
    FlexExt as _, ZStackExt as _, button, canvas, flex_col, flex_row, label, sized_box, task_raw,
    zstack,
};
use xilem::WidgetView;

use crate::lab_panel::lab_bottom_bar;
use crate::overlays::{grid_sheet_overlay, replay_controls_overlay, result_sheet_overlay};
use crate::pit_wall::pit_wall_rail;
use crate::theme::{ACCENT_CYAN_BORDER, BG_OVERLAY, TEXT_PRIMARY, mono_font};

pub use state::{
    AppState, GarageSubTab, KeyCommand, LAB_DOCK_HEIGHT_PX, LabScenarioFilter, PIT_WALL_WIDTH_PX,
    PitTab, SharedControl,
};

pub fn app_view(state: &mut AppState) -> impl WidgetView<AppState> + use<> {
    let grid = grid_sheet_overlay(state);
    let result = result_sheet_overlay(state);
    let replay_bar = replay_controls_overlay(state);
    let pit_wall_open = state.pit_wall_open;

    let drawer_pill = (!pit_wall_open).then(|| {
        sized_box(
            sized_box(
                button(
                    label("● Studio [Tab]")
                        .text_size(11.5)
                        .font(mono_font())
                        .weight(FontWeight::BOLD)
                        .color(TEXT_PRIMARY),
                    |state: &mut AppState| {
                        state.pit_wall_open = true;
                    },
                )
                .padding(Padding::from_vh(5.px(), 10.px()))
                .background_color(BG_OVERLAY)
                .border(ACCENT_CYAN_BORDER, 1.px())
                .corner_radius(7.px()),
            )
            .dims((132.px(), 30.px())),
        )
        .padding(Padding {
            left: 0.px(),
            right: 18.px(),
            top: 118.px(),
            bottom: 0.px(),
        })
        .alignment(UnitPoint::TOP_RIGHT)
    });

    let race_stage = zstack((
        canvas(|state: &mut AppState, ctx, scene: &mut Scene, size: Size| {
            state.viewport = (size.width, size.height);
            let (font_cx, layout_cx) = ctx.text_contexts();
            render_hud_overlay(
                &mut state.sim,
                &mut state.resources,
                font_cx,
                layout_cx,
                scene,
                size,
            );
        })
        .alt_text("Frankenrace 3D Metal viewport & Vello HUD"),
        drawer_pill,
        grid,
        result,
        replay_bar.map(|bar| bar.alignment(UnitPoint::BOTTOM)),
    ));

    let bottom_bar = state.sim.is_lab_mode().then(|| lab_bottom_bar(state));
    let left_stage = flex_col((race_stage.flex(1.0), bottom_bar))
        .cross_axis_alignment(CrossAxisAlignment::Stretch);

    let rail = pit_wall_open.then(|| pit_wall_rail(state));

    // NOTE: No opaque `.background_color(BG_ROOT)` here so the full-bleed Metal 3D scene
    // renders cleanly behind the transparent Vello HUD while `pit_wall_rail` stays opaque!
    let layout = flex_row((left_stage.flex(1.0), rail))
        .cross_axis_alignment(CrossAxisAlignment::Stretch);

    fork(
        layout,
        task_raw(
            |proxy, state: &mut AppState| {
                let in_flight = std::sync::Arc::clone(&state.tick_in_flight);
                async move {
                    let mut ticker = time::interval(Duration::from_millis(16));
                    ticker.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
                    loop {
                        ticker.tick().await;
                        if in_flight
                            .compare_exchange(
                                false,
                                true,
                                std::sync::atomic::Ordering::AcqRel,
                                std::sync::atomic::Ordering::Acquire,
                            )
                            .is_ok()
                            && proxy.message(()).is_err()
                        {
                            in_flight.store(false, std::sync::atomic::Ordering::Release);
                            break;
                        }
                    }
                }
            },
            |state: &mut AppState, ()| {
                state.tick_frame();
                state
                    .tick_in_flight
                    .store(false, std::sync::atomic::Ordering::Release);
            },
        ),
    )
}
