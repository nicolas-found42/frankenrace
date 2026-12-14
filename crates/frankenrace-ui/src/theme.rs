use frankenrace_render::format::{
    LIVERY, draw_chamfered_plate, draw_race_mark, homologation_colors, stripe,
};
use masonry::core::{DefaultProperties, PropertySet, PropertyStack, Selector};
use masonry::imaging::Painter;
use masonry::imaging::record::Scene;
use masonry::kurbo::{BezPath, Rect, Size, Stroke};
use masonry::layout::AsUnit;
use masonry::parley::{FontFamily, FontFamilyName, FontWeight, GenericFamily};
use masonry::peniko::Color;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use masonry::properties::{
    Background, BorderColor, BorderWidth, CaretColor, CheckmarkColor, CheckmarkStrokeWidth,
    Collapsible, ContentColor, CornerRadius, Padding, PlaceholderColor, SelectionColor, ThumbColor,
    ThumbRadius, TrackColor, TrackThickness,
};
use masonry::theme::default_property_set;
use masonry::widgets::{Button, Checkbox, Label, ScrollBar, Slider, Switch, TextInput};
use xilem::style::Style as _;
use xilem::view::{
    FlexExt as _, button, canvas, flex_col, flex_row, label, sized_box, zstack,
};
use xilem::{AnyWidgetView, WidgetView};

use crate::state::AppState;

// Re-export spec color tokens from `frankenrace_render::format`
pub use frankenrace_render::format::{
    ACCENT_LIME, ACCENT_LIME_BORDER, ACCENT_LIME_SOFT, ACCENT_LIME_TEXT, ACCENT_XENON, BG_CONTROL,
    BG_CONTROL_ACTIVE, BG_CONTROL_DISABLED, BG_CONTROL_HOVER, BG_ELEVATED, BG_PLATE,
    BG_PLATE_OPAQUE, BG_ROW_ALT, BG_ROW_EVEN, BG_WELL, BORDER_BEVEL_HI, BORDER_BEVEL_LO,
    BORDER_HAIRLINE, TELEM_COLD, TELEM_OPTIMAL, TELEM_PURPLE, TELEM_REDLINE, TELEM_REDLINE_BORDER,
    TELEM_REDLINE_SOFT, TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

pub const BG_ROOT: Color = BG_WELL;
pub const BG_RAIL: Color = Color::from_rgba8(12, 16, 34, 248);
pub const BG_RAIL_OVERLAY: Color = Color::from_rgba8(12, 16, 34, 241);
pub const BG_OVERLAY: Color = Color::from_rgba8(10, 13, 29, 244);

// Three-Tier Font Stack (Tier 1: Display, Tier 2: UI Controls, Tier 3: Digital VFD Mono)
pub fn display_font() -> FontFamily<'static> {
    FontFamily::Source("Barlow Condensed, sans-serif".into())
}

pub fn ui_font() -> FontFamily<'static> {
    FontFamily::Single(FontFamilyName::Generic(GenericFamily::SansSerif))
}

pub fn mono_font() -> FontFamily<'static> {
    FontFamily::Source("Menlo, monospace".into())
}

/// Tree-wide Masonry `DefaultProperties` for the mid-2000s machined console UI.
///
/// Enforces hard 0–2px industrial corners, recessed dark wells, subtle hairlines,
/// lime slider tracks and focus highlights, and auto-collapsing scrollbars.
pub fn frankenrace_property_set() -> DefaultProperties {
    let mut properties = default_property_set();

    properties.insert::<ScrollBar, _>(Collapsible(true));

    // Machined square/2px industrial buttons (never pure-black disabled)
    properties.insert::<Button, _>(Padding::from_vh(4.px(), 8.px()));
    properties.insert::<Button, _>(CornerRadius { radius: 2.px() });
    properties.insert::<Button, _>(BorderWidth { width: 1.px() });
    properties.insert::<Button, _>(Background::Color(BG_CONTROL));
    properties.insert::<Button, _>(BorderColor {
        color: BORDER_HAIRLINE,
    });
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::new().with_hovered(true),
            PropertySet::new()
                .with(Background::Color(BG_CONTROL_HOVER))
                .with(BorderColor {
                    color: BORDER_BEVEL_HI,
                }),
        );
        stack.push_layer(
            Selector::new().with_focused(true),
            BorderColor { color: ACCENT_LIME },
        );
        stack.push_layer(
            Selector::new().with_active(true),
            Background::Color(BG_CONTROL_ACTIVE),
        );
        stack.push_layer(
            Selector::new().with_disabled(true),
            PropertySet::new()
                .with(Background::Color(BG_CONTROL_DISABLED))
                .with(BorderColor {
                    color: BORDER_HAIRLINE,
                }),
        );
        properties.insert_stack::<Button>(stack);
    }

    // Recessed input wells (dark, 1px hairline, lime caret & focus)
    properties.insert::<TextInput, _>(Padding::from_vh(5.px(), 8.px()));
    properties.insert::<TextInput, _>(CornerRadius { radius: 1.px() });
    properties.insert::<TextInput, _>(BorderWidth { width: 1.px() });
    properties.insert::<TextInput, _>(BorderColor {
        color: BORDER_HAIRLINE,
    });
    properties.insert::<TextInput, _>(PlaceholderColor::new(TEXT_DIM));
    properties.insert::<TextInput, _>(CaretColor { color: ACCENT_LIME });
    properties.insert::<TextInput, _>(SelectionColor {
        color: ACCENT_LIME_SOFT,
    });
    properties.insert::<TextInput, _>(Background::Color(BG_WELL));
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::classes(&["#unfocused"]),
            SelectionColor { color: BG_CONTROL },
        );
        stack.push_layer(
            Selector::new().with_focused(true),
            BorderColor { color: ACCENT_LIME },
        );
        stack.push_layer(
            Selector::new().with_disabled(true),
            Background::Color(BG_CONTROL_DISABLED),
        );
        properties.insert_stack::<TextInput>(stack);
    }

    // Precision sliders: flat ruler-like track + sharp lime marker thumb
    properties.insert::<Slider, _>(TrackThickness(3.px()));
    properties.insert::<Slider, _>(TrackColor {
        active: ACCENT_LIME,
        inactive: BORDER_HAIRLINE,
    });
    properties.insert::<Slider, _>(ThumbColor(ACCENT_LIME));
    properties.insert::<Slider, _>(ThumbRadius(4.5.px()));
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::new().with_hovered(true),
            ThumbColor(ACCENT_XENON),
        );
        properties.insert_stack::<Slider>(stack);
    }

    // Industrial 1px-square checkboxes
    properties.insert::<Checkbox, _>(CornerRadius { radius: 1.px() });
    properties.insert::<Checkbox, _>(BorderWidth { width: 1.px() });
    properties.insert::<Checkbox, _>(Background::Color(BG_WELL));
    properties.insert::<Checkbox, _>(BorderColor {
        color: BORDER_BEVEL_HI,
    });
    properties.insert::<Checkbox, _>(CheckmarkStrokeWidth { width: 2.0 });
    properties.insert::<Checkbox, _>(CheckmarkColor { color: ACCENT_LIME });
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::new().with_hovered(true),
            BorderColor { color: ACCENT_LIME },
        );
        stack.push_layer(
            Selector::new().with_focused(true),
            BorderColor { color: ACCENT_LIME },
        );
        stack.push_layer(
            Selector::new().with_active(true),
            Background::Color(BG_CONTROL),
        );
        stack.push_layer(
            Selector::new().with_disabled(true),
            PropertySet::new()
                .with(Background::Color(BG_CONTROL_DISABLED))
                .with(CheckmarkColor { color: TEXT_DIM }),
        );
        properties.insert_stack::<Checkbox>(stack);
    }

    properties.insert::<Switch, _>(Background::Color(BG_CONTROL));
    properties.insert::<Switch, _>(BorderColor {
        color: BORDER_HAIRLINE,
    });
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::classes(&["#toggled"]),
            Background::Color(ACCENT_LIME),
        );
        stack.push_layer(
            Selector::new().with_disabled(true),
            Background::Color(BG_CONTROL_DISABLED),
        );
        properties.insert_stack::<Switch>(stack);
    }

    properties.insert::<Label, _>(ContentColor::new(TEXT_PRIMARY));
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::new().with_disabled(true),
            ContentColor::new(TEXT_DIM),
        );
        properties.insert_stack::<Label>(stack);
    }

    properties
}

/// The same race number plate marks the selected garage slot and the on-track position.
pub fn garage_plate(slot: usize) -> impl WidgetView<AppState> {
    sized_box(
        canvas(move |_, _, scene: &mut Scene, size: Size| {
            let mut painter = Painter::new(scene);
            let value = format!("{:02}", slot + 1);
            painter
                .fill(
                    stripe(Rect::new(0., 0., size.width, size.height), 14.),
                    LIVERY,
                )
                .draw();
            for i in 0..3 {
                let x = 7. + f64::from(i) * 11.;
                painter
                    .fill(stripe(Rect::new(x, 49., x + 15., 61.), 6.), ACCENT_LIME)
                    .draw();
            }
            frankenrace_render::lettering::lettering(
                &mut painter,
                &value,
                16.,
                8.,
                34.,
                Color::WHITE,
            );
        })
        .alt_text(format!("Garage slot {}", slot + 1)),
    )
    .dims((94.px(), 64.px()))
}

pub fn race_mark() -> impl WidgetView<AppState> {
    sized_box(
        canvas(|_, _, scene: &mut Scene, _| {
            draw_race_mark(&mut Painter::new(scene), 0., 0., 17.);
        })
        .alt_text("Frankenrace monogram"),
    )
    .dims((30.px(), 17.px()))
}

/// Masthead for the active station. Keep the utility shortcuts outside this primary layer.
pub fn station_header(name: &'static str, position: f64) -> impl WidgetView<AppState> {
    sized_box(zstack((
        canvas(move |_, _, scene: &mut Scene, size: Size| {
            let mut painter = Painter::new(scene);
            let w = size.width;
            let h = size.height;
            painter.fill(Rect::new(0., 0., w, h), LIVERY).draw();
            painter
                .fill(
                    stripe(Rect::new(w - 106., 0., w + 24., h), 24.),
                    BG_PLATE_OPAQUE,
                )
                .draw();
            // Flag checks lead into the short station name.
            for row in 0..4 {
                for col in 0..4 {
                    if (row + col) % 2 == 0 {
                        let y = f64::from(row) * h / 4.;
                        let x = w - 117. + f64::from(col) * 12. - y * 0.4;
                        painter
                            .fill(
                                stripe(Rect::new(x, y, x + 12. + h / 10., y + h / 4.), h / 10.),
                                Color::WHITE.with_alpha(0.26),
                            )
                            .draw();
                    }
                }
            }
            let x = position * w / 3.;
            painter
                .fill(stripe(Rect::new(x, h - 4., x + w / 3., h), 2.), ACCENT_LIME)
                .draw();
            draw_race_mark(&mut painter, 9., (h - 22.) / 2., 22.);
            frankenrace_render::lettering::lettering(
                &mut painter,
                "FRANKENRACE",
                53.,
                (h - 15.) / 2.,
                15.,
                Color::WHITE,
            );
        })
        .alt_text("Frankenrace"),
        flex_row((
            label(""),
            label(name)
                .text_size(14.)
                .weight(FontWeight::BLACK)
                .font(display_font())
                .color(ACCENT_LIME),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .padding(Padding {
            left: 52.px(),
            right: 12.px(),
            top: 0.px(),
            bottom: 0.px(),
        }),
    )))
    .height(52.px())
}

/// Compare the field on one common scale. Selecting a driver changes the garage subject.
pub fn grid_comparison(state: &AppState) -> impl WidgetView<AppState> + use<> {
    use frankenrace_render::format::{clean_car_title, display_driver_name};
    use frankenrace_sim::ROSTER;
    let ratios = std::array::from_fn::<_, { ROSTER.len() }, _>(|i| {
        let gear = state.sim.effective_running_gear_for_slot(i);
        gear.power_kw * 1000. / gear.operating_mass_kg().max(1.)
    });
    let peak = ratios.iter().copied().fold(1., f64::max);
    let items: Vec<_> = ROSTER
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let active = i == state.garage_slot;
            let ink = if active { ACCENT_LIME } else { TEXT_SECONDARY };
            let ratio = ratios[i];
            let mut car = clean_car_title(state.sim.car_model_for(name));
            if car.chars().count() > 21 {
                car = car.chars().take(20).collect();
                car.push('…');
            }
            let driver = display_driver_name(name);
            let surname = driver.split_once(". ").map_or(driver, |(_, s)| s);
            button(
                flex_col((
                    flex_row((
                        label(surname.to_ascii_uppercase())
                            .font(display_font())
                            .weight(FontWeight::BLACK)
                            .text_size(14.)
                            .color(ink),
                        label(format!("{ratio:.0} kW/t"))
                            .font(mono_font())
                            .weight(FontWeight::BOLD)
                            .text_size(12.)
                            .color(ink),
                    ))
                    .main_axis_alignment(MainAxisAlignment::SpaceBetween),
                    label(car)
                        .font(ui_font())
                        .text_size(12.)
                        .color(TEXT_PRIMARY),
                    sized_box(
                        canvas(move |_, _, scene: &mut Scene, size: Size| {
                            let mut painter = Painter::new(scene);
                            let bar = |amount| {
                                stripe(Rect::new(0., 0., amount * size.width, size.height), 3.)
                            };
                            painter.fill(bar(1.), BORDER_HAIRLINE).draw();
                            painter
                                .fill(
                                    bar(ratio / peak),
                                    if active { ACCENT_LIME } else { TEXT_MUTED },
                                )
                                .draw();
                        })
                        .alt_text("Power to weight relative to the field"),
                    )
                    .height(5.px()),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(5.px()),
                move |s: &mut AppState| {
                    if s.garage_slot != i {
                        s.sim.audio.play_selection();
                        s.garage_slot = i;
                        s.garage_page = 0;
                        s.visual3d.snap_interpolation();
                    }
                },
            )
            .background_color(if active { LIVERY } else { BG_PLATE })
            .padding(Padding::from_vh(8.px(), 10.px()))
            .border(if active { ACCENT_LIME } else { BORDER_HAIRLINE }, 1.px())
            .corner_radius(0.px())
            .flex(1.)
        })
        .collect();
    sized_box(flex_row(items).gap(5.px())).dims((824.px(), 68.px()))
}

/// The scale expands in steps for vehicles above 250 kW/t.
pub fn power_scale(kw: f64, mass_kg: f64) -> impl WidgetView<AppState> + use<> {
    let ratio = kw * 1000. / mass_kg.max(1.);
    let limit = (ratio / 250.).ceil().max(1.) * 250.;
    flex_col((
        flex_row((
            label(format!("{ratio:.0} kW/t"))
                .font(mono_font())
                .text_size(11.)
                .weight(FontWeight::BOLD)
                .color(TEXT_SECONDARY),
            label(format!("0 – {limit:.0} kW/t"))
                .font(mono_font())
                .text_size(10.)
                .color(TEXT_MUTED),
        ))
        .main_axis_alignment(MainAxisAlignment::SpaceBetween),
        sized_box(
            canvas(move |_, _, scene: &mut Scene, size: Size| {
                let mut painter = Painter::new(scene);
                let step = (size.width - 3.) / 24.;
                for i in 0..24 {
                    let x = f64::from(i) * step;
                    let band = stripe(Rect::new(x, 0., x + step + 1., size.height), 3.);
                    painter
                        .fill(
                            band,
                            if f64::from(i) < (ratio / limit * 24.).round() {
                                ACCENT_LIME
                            } else {
                                BORDER_HAIRLINE
                            },
                        )
                        .draw();
                }
            })
            .alt_text("Power to weight ratio"),
        )
        .height(6.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(3.px())
}

pub fn section_bar(
    title: impl Into<String>,
    right_note: Option<String>,
) -> impl WidgetView<AppState> {
    let right_view = right_note.map(|txt| {
        label(txt)
            .text_size(10.0)
            .font(mono_font())
            .color(TEXT_MUTED)
    });
    sized_box(zstack((
        canvas(|_, _, scene: &mut Scene, size: Size| {
            let mut painter = Painter::new(scene);
            painter
                .fill(
                    stripe(Rect::new(0., 0., size.width, size.height), 7.),
                    BG_ELEVATED,
                )
                .draw();
            for i in 0..2 {
                let left = f64::from(i) * 5.;
                painter
                    .fill(
                        stripe(Rect::new(left, 0., left + 10., size.height), 7.),
                        LIVERY,
                    )
                    .draw();
            }
        })
        .alt_text(""),
        flex_row((
            label(title.into().to_ascii_uppercase())
                .text_size(13.)
                .font(display_font())
                .weight(FontWeight::EXTRA_BOLD)
                .color(TEXT_PRIMARY),
            right_view,
        ))
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .padding(Padding::from_vh(0.px(), 16.px())),
    )))
    .height(28.px())
}

pub fn hairline_divider() -> impl WidgetView<AppState> {
    sized_box(label(""))
        .height(1.px())
        .background_color(BORDER_HAIRLINE)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChevronDir {
    Left,
    Right,
    Down,
}

/// Crisp geometric Vello vector chevron/triangle (never falls back to missing-glyph tofu boxes).
pub fn vector_chevron(
    dir: ChevronDir,
    size_px: f64,
    color: Color,
) -> impl WidgetView<AppState> + use<> {
    sized_box(
        canvas(move |_state: &mut AppState, _ctx, scene: &mut Scene, size: Size| {
            let mut painter = Painter::new(scene);
            let cx = size.width * 0.5;
            let cy = size.height * 0.5;
            let r = (size.width.min(size.height) * 0.34).max(2.0);
            let mut p = BezPath::new();
            match dir {
                ChevronDir::Right => {
                    p.move_to((cx - r * 0.55, cy - r * 0.85));
                    p.line_to((cx + r * 0.65, cy));
                    p.line_to((cx - r * 0.55, cy + r * 0.85));
                    p.close_path();
                }
                ChevronDir::Left => {
                    p.move_to((cx + r * 0.55, cy - r * 0.85));
                    p.line_to((cx - r * 0.65, cy));
                    p.line_to((cx + r * 0.55, cy + r * 0.85));
                    p.close_path();
                }
                ChevronDir::Down => {
                    p.move_to((cx - r * 0.85, cy - r * 0.45));
                    p.line_to((cx + r * 0.85, cy - r * 0.45));
                    p.line_to((cx, cy + r * 0.65));
                    p.close_path();
                }
            }
            painter.fill(&p, color).draw();
            let _ = Stroke::new(1.0);
        })
        .alt_text("Directional vector chevron"),
    )
    .dims((size_px.px(), size_px.px()))
}

/// Compact square/rectangular icon button containing a crisp geometric vector chevron.
pub fn chevron_button(
    dir: ChevronDir,
    disabled: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let fg = if disabled { TEXT_DIM } else { TEXT_PRIMARY };
    button(vector_chevron(dir, 11.0, fg), on_click)
        .disabled(disabled)
        .padding(Padding::from_vh(4.px(), 6.px()))
        .background_color(if disabled {
            BG_CONTROL_DISABLED
        } else {
            BG_CONTROL
        })
        .border(BORDER_HAIRLINE, 1.px())
        .corner_radius(1.px())
}

/// Rectangular 2px-radius 42px metallic donor homologation decal (`GT4`, `GT1`, `MC3`, `MCLA`, `FR2`).
pub fn homologation_stamp(game_short: &str) -> impl WidgetView<AppState> {
    let code = game_short.trim().to_ascii_uppercase();
    let (bg, border, fg) = homologation_colors(&code);
    sized_box(
        flex_row((label(code)
            .text_size(9.5)
            .font(ui_font())
            .weight(FontWeight::EXTRA_BOLD)
            .color(fg),))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center),
    )
    .dims((42.px(), 18.px()))
    .background_color(bg)
    .border(border, 1.px())
    .corner_radius(2.px())
}

pub fn body_text(text: impl Into<String>) -> impl WidgetView<AppState> {
    label(text.into())
        .text_size(12.5)
        .font(ui_font())
        .weight(FontWeight::MEDIUM)
        .color(TEXT_PRIMARY)
}

pub fn muted_text(text: impl Into<String>) -> impl WidgetView<AppState> {
    label(text.into())
        .text_size(11.0)
        .font(ui_font())
        .color(TEXT_MUTED)
}

pub fn mono_text(text: impl Into<String>, color: Color) -> impl WidgetView<AppState> {
    label(text.into())
        .text_size(11.0)
        .font(mono_font())
        .color(color)
}

/// Hard-edged 2px industrial telemetry badge (no oversized rounded pills).
pub fn status_badge(
    text: impl Into<String>,
    bg: Color,
    border: Color,
    fg: Color,
) -> impl WidgetView<AppState> {
    sized_box(
        label(text.into())
            .text_size(9.5)
            .font(mono_font())
            .weight(FontWeight::BOLD)
            .color(fg),
    )
    .padding(Padding::from_vh(2.px(), 5.px()))
    .background_color(bg)
    .border(border, 1.px())
    .corner_radius(1.px())
}

/// Recessed well container (dark, 0px corners, 1px hairline).
pub fn well_box<V: WidgetView<AppState>>(child: V) -> impl WidgetView<AppState> {
    sized_box(child)
        .padding(Padding::all(6.px()))
        .background_color(BG_WELL)
        .border(BORDER_HAIRLINE, 1.px())
        .corner_radius(0.px())
}

/// Flush 45° chamfered smoked-asphalt plate backed by Vello CRT scanlines & 1px directional bevels.
pub fn chamfered_plate<V: WidgetView<AppState> + 'static>(
    cut: f64,
    with_scanlines: bool,
    child: V,
) -> impl WidgetView<AppState> {
    zstack((
        canvas(
            move |_state: &mut AppState, _ctx, scene: &mut Scene, size: Size| {
                let mut painter = Painter::new(scene);
                draw_chamfered_plate(
                    &mut painter,
                    0.5,
                    0.5,
                    (size.width - 1.0).max(1.0),
                    (size.height - 1.0).max(1.0),
                    cut,
                    BG_PLATE,
                    BORDER_BEVEL_HI,
                    BORDER_BEVEL_LO,
                    with_scanlines,
                );
            },
        )
        .alt_text("Chamfered smoked-asphalt console plate"),
        child,
    ))
}

/// Horizontal hairline-separated spec strip (`252 kW | 1,570 kg | RWD | 6MT`), zero middle dots.
pub fn spec_hairline_strip(items: &[String]) -> impl WidgetView<AppState> + use<> {
    let mut children: Vec<Box<AnyWidgetView<AppState>>> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            children.push(Box::new(
                sized_box(label(""))
                    .dims((1.px(), 11.px()))
                    .background_color(BORDER_HAIRLINE),
            ));
        }
        children.push(Box::new(
            label(item.clone())
                .text_size(11.5)
                .font(mono_font())
                .weight(FontWeight::BOLD)
                .color(TEXT_SECONDARY),
        ));
    }
    flex_row(children)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(6.px())
}

/// Borderless VFD digital readout column used inside a unified 4-col strip.
pub fn vfd_cell(
    title: impl Into<String>,
    value: impl Into<String>,
    value_color: Color,
) -> impl WidgetView<AppState> {
    flex_col((
        label(title.into())
            .text_size(9.0)
            .font(ui_font())
            .weight(FontWeight::BOLD)
            .color(TEXT_MUTED),
        label(value.into())
            .text_size(14.5)
            .font(mono_font())
            .weight(FontWeight::BOLD)
            .color(value_color),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(1.px())
}

/// A filled selection remains visible across alternating rows.
pub fn console_row_button<V: WidgetView<AppState> + 'static>(
    active: bool,
    alt_stripe: bool,
    height_px: f64,
    content: V,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let bg = if active {
        ACCENT_LIME
    } else if alt_stripe {
        BG_ROW_ALT
    } else {
        BG_ROW_EVEN
    };
    let border = if active {
        ACCENT_LIME
    } else {
        Color::TRANSPARENT
    };
    sized_box(
        button(content, on_click)
            .padding(Padding::from_vh(2.px(), 8.px()))
            .background_color(bg)
            .border(border, 1.px())
            .corner_radius(0.px()),
    )
    .height(height_px.px())
}

pub fn mode_tab_button(
    title: impl Into<String>,
    active: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    sized_box(zstack((
        canvas(move |_, _, scene: &mut Scene, size: Size| {
            let mut painter = Painter::new(scene);
            let plate = stripe(Rect::new(0., 0., size.width, size.height), 8.);
            painter
                .fill(plate, if active { LIVERY } else { BG_ROW_ALT })
                .draw();
            if active {
                for i in 0..2 {
                    let right = size.width - 7. - f64::from(i) * 5.;
                    painter
                        .fill(
                            stripe(Rect::new(right - 8., 3., right, size.height - 3.), 5.),
                            Color::WHITE.with_alpha(0.28),
                        )
                        .draw();
                }
            }
        })
        .alt_text("Station tab"),
        button(
            label(title.into().to_ascii_uppercase())
                .text_size(15.)
                .font(display_font())
                .weight(FontWeight::BLACK)
                .color(if active { Color::WHITE } else { TEXT_MUTED }),
            on_click,
        )
        .background_color(Color::TRANSPARENT)
        .border(Color::TRANSPARENT, 0.px())
        .corner_radius(0.px()),
    )))
    .height(37.px())
}

/// Compact underlined micro-tab (`All | Susp | Handle | Accel | Spots` or Garage sub-tabs).
pub fn micro_tab_button(
    title: impl Into<String>,
    active: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let fg = if active { BG_WELL } else { TEXT_SECONDARY };
    let bar_col = if active {
        ACCENT_LIME
    } else {
        Color::TRANSPARENT
    };
    flex_col((
        button(
            label(title.into())
                .text_size(11.5)
                .font(ui_font())
                .weight(if active {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .color(fg),
            on_click,
        )
        .padding(Padding::from_vh(3.px(), 4.px()))
        .background_color(if active {
            ACCENT_LIME
        } else {
            Color::TRANSPARENT
        })
        .border(Color::TRANSPARENT, 0.px())
        .corner_radius(0.px()),
        sized_box(label(""))
            .height(2.px())
            .background_color(bar_col),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(0.px())
}

/// Recessed machined button with clean 1px bevel (`0px–2px` industrial corners).
pub fn console_button(
    title: impl Into<String>,
    active: bool,
    disabled: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let fg = if disabled {
        TEXT_DIM
    } else if active {
        ACCENT_LIME_TEXT
    } else {
        TEXT_PRIMARY
    };
    let bg = if disabled {
        BG_CONTROL_DISABLED
    } else if active {
        ACCENT_LIME
    } else {
        BG_CONTROL
    };
    let border = if active { ACCENT_LIME } else { BORDER_HAIRLINE };
    button(
        label(title.into())
            .text_size(11.5)
            .font(ui_font())
            .weight(if active {
                FontWeight::BOLD
            } else {
                FontWeight::MEDIUM
            })
            .color(fg),
        on_click,
    )
    .disabled(disabled)
    .padding(Padding::from_vh(4.px(), 7.px()))
    .background_color(bg)
    .border(border, 1.px())
    .corner_radius(1.px())
}

pub fn pill_button(
    title: impl Into<String>,
    active: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    console_button(title, active, false, on_click)
}

pub fn pill_button_dis(
    title: impl Into<String>,
    active: bool,
    disabled: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    console_button(title, active, disabled, on_click)
}

pub fn primary_button(
    title: impl Into<String>,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    button(
        label(title.into().to_ascii_uppercase())
            .text_size(13.0)
            .font(display_font())
            .weight(FontWeight::BLACK)
            .color(ACCENT_LIME_TEXT),
        on_click,
    )
    .padding(Padding::from_vh(5.px(), 10.px()))
    .background_color(ACCENT_LIME)
    .border(ACCENT_XENON, 1.px())
    .corner_radius(1.px())
}

/// Recording toggle CTA with crimson live state vs recessed gunmetal armed state.
pub fn record_button(
    recording: bool,
    title: impl Into<String>,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let (bg, border, fg) = if recording {
        (TELEM_REDLINE, ACCENT_XENON, Color::WHITE)
    } else {
        (TELEM_REDLINE_SOFT, TELEM_REDLINE_BORDER, TELEM_REDLINE)
    };
    button(
        label(title.into())
            .text_size(11.5)
            .font(ui_font())
            .weight(FontWeight::EXTRA_BOLD)
            .color(fg),
        on_click,
    )
    .padding(Padding::from_vh(4.px(), 8.px()))
    .background_color(bg)
    .border(border, 1.px())
    .corner_radius(1.px())
}

/// Quiet utility square/micro button (`[-]`, `[+]`, `Clear`, header icons).
pub fn ghost_button(
    title: impl Into<String>,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    button(
        label(title.into())
            .text_size(11.5)
            .font(ui_font())
            .weight(FontWeight::MEDIUM)
            .color(TEXT_SECONDARY),
        on_click,
    )
    .padding(Padding::from_vh(3.px(), 7.px()))
    .background_color(BG_WELL)
    .border(BORDER_HAIRLINE, 1.px())
    .corner_radius(1.px())
}

pub fn collapsible_bar(
    title: impl Into<String>,
    summary: impl Into<String>,
    open: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let title_str = title.into().to_ascii_uppercase();
    let summary_str = summary.into();
    let chevron_dir = if open {
        ChevronDir::Down
    } else {
        ChevronDir::Right
    };
    let chevron_col = if open { ACCENT_LIME } else { TEXT_MUTED };
    sized_box(
        flex_row((button(
            flex_row((
                flex_row((
                    vector_chevron(chevron_dir, 9.0, chevron_col),
                    label(title_str)
                        .text_size(11.5)
                        .font(ui_font())
                        .weight(FontWeight::BOLD)
                        .color(if open { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(5.px()),
                label(summary_str)
                    .text_size(10.)
                    .font(mono_font())
                    .color(if open { ACCENT_LIME } else { TEXT_MUTED }),
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center),
            on_click,
        )
        .padding(Padding::from_vh(3.px(), 8.px()))
        .background_color(if open { BG_ELEVATED } else { BG_PLATE_OPAQUE })
        .border(Color::TRANSPARENT, 0.px())
        .corner_radius(0.px())
        .flex(1.0),))
        .cross_axis_alignment(CrossAxisAlignment::Center),
    )
    .height(28.px())
    .border(BORDER_HAIRLINE, 1.px())
    .corner_radius(0.px())
}

/// Transport button with dark beveled keycap badge + crisp label.
pub fn keycap_button(
    key: &'static str,
    title: impl Into<String>,
    active: bool,
    disabled: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let fg = if disabled {
        TEXT_DIM
    } else if active {
        ACCENT_LIME_TEXT
    } else {
        TEXT_PRIMARY
    };
    let bg = if active {
        ACCENT_LIME
    } else if disabled {
        BG_CONTROL_DISABLED
    } else {
        BG_WELL
    };
    let border = if active { ACCENT_LIME } else { BORDER_HAIRLINE };
    button(
        flex_row((
            sized_box(
                label(key)
                    .text_size(9.0)
                    .font(mono_font())
                    .weight(FontWeight::BOLD)
                    .color(if disabled { TEXT_DIM } else { ACCENT_LIME }),
            )
            .padding(Padding::from_vh(1.px(), 4.px()))
            .background_color(BG_WELL)
            .border(BORDER_BEVEL_HI, 1.px())
            .corner_radius(1.px()),
            label(title.into())
                .text_size(11.5)
                .font(ui_font())
                .weight(if active {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .color(fg),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(5.px()),
        on_click,
    )
    .disabled(disabled)
    .padding(Padding::from_vh(3.px(), 6.px()))
    .background_color(bg)
    .border(border, 1.px())
    .corner_radius(1.px())
}
