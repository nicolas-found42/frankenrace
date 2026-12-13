//! Experimental Xilem 0.5 + Masonry 0.5 desktop UI for Frankenrace.

pub mod lab_panel;
pub mod overlays;
pub mod pit_wall;
pub mod state;
pub mod theme;

use std::time::Duration;

use frankenrace_render::{HudMode, HudRenderOptions, render_hud_overlay_with_options};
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
use xilem::{AnyWidgetView, WidgetView};

use crate::lab_panel::lab_bottom_bar;
use crate::overlays::{
    dealership_banner_overlay, grid_sheet_overlay, replay_controls_overlay, result_sheet_overlay,
};
use crate::pit_wall::pit_wall_rail;
use crate::theme::{ACCENT_LIME, ChevronDir, chamfered_plate, display_font, vector_chevron};

pub use state::{
    AppState, GarageSubTab, KeyCommand, LAB_DOCK_HEIGHT_PX, LabScenarioFilter,
    PIT_WALL_OVERLAY_BREAKPOINT_PX, PIT_WALL_OVERLAY_WIDTH_PX, PIT_WALL_WIDTH_PX, PitTab,
    SharedControl, scale_camera_stick,
};

pub fn app_view(state: &mut AppState) -> impl WidgetView<AppState> + use<> {
    let grid = grid_sheet_overlay(state);
    let result = result_sheet_overlay(state);
    let replay_bar = replay_controls_overlay(state);
    let dealership_banner = dealership_banner_overlay(state);
    let pit_wall_open = state.pit_wall_open;
    let is_overlay_rail = state.is_rail_overlay();
    let reserved = if is_overlay_rail && pit_wall_open {
        PIT_WALL_OVERLAY_WIDTH_PX
    } else {
        0.
    };
    let inset = Padding {
        left: 0.px(),
        top: 0.px(),
        right: reserved.px(),
        bottom: 0.px(),
    };
    let active_tab = state.active_tab;
    let drawer_label = if state.keyboard_captured_by_ui() {
        "PIT WALL"
    } else {
        "PIT WALL [TAB]"
    };

    let drawer_pill_top = if active_tab == PitTab::Garage {
        126.px()
    } else {
        118.px()
    };

    let drawer_pill = (!pit_wall_open).then(|| {
        sized_box(
            sized_box(chamfered_plate(
                8.0,
                true,
                button(
                    flex_row((
                        vector_chevron(ChevronDir::Left, 9.0, ACCENT_LIME),
                        label(drawer_label)
                            .text_size(11.0)
                            .font(display_font())
                            .weight(FontWeight::BOLD)
                            .color(ACCENT_LIME),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(5.px()),
                    |state: &mut AppState| {
                        state.pit_wall_open = true;
                    },
                )
                .padding(Padding::from_vh(4.px(), 10.px()))
                .background_color(masonry::peniko::Color::TRANSPARENT)
                .border(masonry::peniko::Color::TRANSPARENT, 0.px())
                .corner_radius(0.px()),
            ))
            .dims((142.px(), 28.px())),
        )
        .padding(Padding {
            left: 0.px(),
            right: 18.px(),
            top: drawer_pill_top,
            bottom: 0.px(),
        })
        .alignment(UnitPoint::TOP_RIGHT)
    });

    let race_stage = zstack((
        canvas(move |state: &mut AppState, ctx, scene: &mut Scene, size: Size| {
            state.viewport = (size.width, size.height);
            let mode = match state.active_tab {
                PitTab::Lab => HudMode::Lab,
                PitTab::Garage => HudMode::Garage,
                PitTab::Race => HudMode::Race,
            };
            let opts = HudRenderOptions {
                mode,
                hide_tach_cluster: state.active_tab == PitTab::Lab && state.lab_open_telemetry,
                pit_wall_open: state.pit_wall_open,
                right_inset: if is_overlay_rail && state.pit_wall_open {
                    crate::state::PIT_WALL_OVERLAY_WIDTH_PX
                } else {
                    0.0
                },
            };
            let (font_cx, layout_cx) = ctx.text_contexts();
            render_hud_overlay_with_options(
                &mut state.sim,
                &mut state.resources,
                font_cx,
                layout_cx,
                scene,
                size,
                opts,
            );
        })
        .alt_text("Frankenrace 3D Metal viewport & Vello HUD"),
        dealership_banner.map(|b| {
            sized_box(b)
                .padding(Padding {
                    left: 16.px(),
                    right: (16. + reserved).px(),
                    top: 14.px(),
                    bottom: 0.px(),
                })
                .alignment(UnitPoint::TOP)
        }),
        drawer_pill,
        grid.map(|sheet| sized_box(sheet).padding(inset)),
        result.map(|sheet| sized_box(sheet).padding(inset)),
        replay_bar.map(|bar| sized_box(bar).padding(inset).alignment(UnitPoint::BOTTOM)),
    ));

    let bottom_bar = state.sim.is_lab_mode().then(|| lab_bottom_bar(state));
    let left_stage = flex_col((race_stage.flex(1.0), bottom_bar))
        .cross_axis_alignment(CrossAxisAlignment::Stretch);

    let rail = pit_wall_open.then(|| pit_wall_rail(state));

    // At widths < 1280px, render the Pit Wall as a 340px translucent slide-over overlay
    // anchored to the right edge so the 3D car camera framing never shifts or gets crushed.
    let root_layout: Box<AnyWidgetView<AppState>> = if is_overlay_rail {
        let overlay_rail = rail.map(|r| r.alignment(UnitPoint::RIGHT));
        Box::new(zstack((left_stage, overlay_rail)))
    } else {
        Box::new(
            xilem::view::flex_row((left_stage.flex(1.0), rail))
                .cross_axis_alignment(CrossAxisAlignment::Stretch),
        )
    };

    fork(
        root_layout,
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
