use frankenrace_render::format::{draw_chamfered_plate, homologation_colors};
use masonry::core::{DefaultProperties, PropertySet, PropertyStack, Selector};
use masonry::imaging::Painter;
use masonry::imaging::record::Scene;
use masonry::kurbo::{BezPath, Size, Stroke};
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
    ACCENT_AMBER, ACCENT_AMBER_BORDER, ACCENT_AMBER_SOFT, ACCENT_AMBER_TEXT, ACCENT_XENON,
    BG_CONTROL, BG_CONTROL_ACTIVE, BG_CONTROL_DISABLED, BG_CONTROL_HOVER, BG_ELEVATED, BG_PLATE,
    BG_PLATE_OPAQUE, BG_ROW_ALT, BG_ROW_EVEN, BG_WELL, BORDER_BEVEL_HI, BORDER_BEVEL_LO,
    BORDER_HAIRLINE, TELEM_COLD, TELEM_OPTIMAL, TELEM_PURPLE, TELEM_REDLINE, TELEM_REDLINE_BORDER,
    TELEM_REDLINE_SOFT, TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

// Semantic color aliases (zero cyan; mapped cleanly to amber / xenon / telemetry tokens)
pub const BG_ROOT: Color = BG_WELL;
pub const BG_RAIL: Color = Color::from_rgba8(20, 22, 26, 240);
pub const BG_RAIL_OVERLAY: Color = Color::from_rgba8(20, 22, 26, 228); // <1280px translucent drawer
pub const BG_OVERLAY: Color = Color::from_rgba8(14, 16, 20, 244);

// Three-Tier Font Stack (Tier 1: Display, Tier 2: UI Controls, Tier 3: Digital VFD Mono)
pub fn display_font() -> FontFamily<'static> {
    FontFamily::Source("Barlow Condensed, sans-serif".into())
}

pub fn ui_font() -> FontFamily<'static> {
    FontFamily::Single(FontFamilyName::Generic(GenericFamily::SansSerif))
}

pub fn mono_font() -> FontFamily<'static> {
    FontFamily::Single(FontFamilyName::Generic(GenericFamily::Monospace))
}

/// Tree-wide Masonry `DefaultProperties` for the mid-2000s machined console UI.
///
/// Enforces hard 0–2px industrial corners, recessed `#0A0B0D` wells, subtle hairlines,
/// halogen-amber slider tracks and focus highlights, and auto-collapsing scrollbars.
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
            BorderColor {
                color: ACCENT_AMBER,
            },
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

    // Recessed input wells (`#0A0B0D`, 1px hairline, amber caret & focus)
    properties.insert::<TextInput, _>(Padding::from_vh(5.px(), 8.px()));
    properties.insert::<TextInput, _>(CornerRadius { radius: 1.px() });
    properties.insert::<TextInput, _>(BorderWidth { width: 1.px() });
    properties.insert::<TextInput, _>(BorderColor {
        color: BORDER_HAIRLINE,
    });
    properties.insert::<TextInput, _>(PlaceholderColor::new(TEXT_DIM));
    properties.insert::<TextInput, _>(CaretColor {
        color: ACCENT_AMBER,
    });
    properties.insert::<TextInput, _>(SelectionColor {
        color: ACCENT_AMBER_SOFT,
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
            BorderColor {
                color: ACCENT_AMBER,
            },
        );
        stack.push_layer(
            Selector::new().with_disabled(true),
            Background::Color(BG_CONTROL_DISABLED),
        );
        properties.insert_stack::<TextInput>(stack);
    }

    // Precision sliders: flat ruler-like track + sharp halogen-amber marker thumb
    properties.insert::<Slider, _>(TrackThickness(3.px()));
    properties.insert::<Slider, _>(TrackColor {
        active: ACCENT_AMBER,
        inactive: BORDER_HAIRLINE,
    });
    properties.insert::<Slider, _>(ThumbColor(ACCENT_AMBER));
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
    properties.insert::<Checkbox, _>(CheckmarkColor {
        color: ACCENT_AMBER,
    });
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::new().with_hovered(true),
            BorderColor {
                color: ACCENT_AMBER,
            },
        );
        stack.push_layer(
            Selector::new().with_focused(true),
            BorderColor {
                color: ACCENT_AMBER,
            },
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
            Background::Color(ACCENT_AMBER),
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

/// Full-width 24px gunmetal section bar (`#1F2229`, 3px left amber stripe, uppercase bold label).
/// Replaces nested rounded cards across the Pit Wall rail.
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
    sized_box(
        flex_row((
            sized_box(label(""))
                .width(3.px())
                .height(24.px())
                .background_color(ACCENT_AMBER),
            flex_row((
                label(title.into().to_ascii_uppercase())
                    .text_size(11.0)
                    .font(ui_font())
                    .weight(FontWeight::BOLD)
                    .color(TEXT_PRIMARY),
                right_view,
            ))
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .padding(Padding::from_vh(0.px(), 8.px()))
            .flex(1.0),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center),
    )
    .height(24.px())
    .background_color(BG_ELEVATED)
    .border(BORDER_HAIRLINE, 1.px())
    .corner_radius(0.px())
}

/// 1px flush horizontal section divider (`#2C3038`).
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

/// Recessed well container (`#0A0B0D`, 0px corners, 1px hairline).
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
                .text_size(10.5)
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

/// Flush 26px/28px striped list row; active state fills solid Halogen Amber (`#FFB000`) with `#0B0C0E` text.
pub fn console_row_button<V: WidgetView<AppState> + 'static>(
    active: bool,
    alt_stripe: bool,
    height_px: f64,
    content: V,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let bg = if active {
        ACCENT_AMBER
    } else if alt_stripe {
        BG_ROW_ALT
    } else {
        BG_ROW_EVEN
    };
    let border = if active {
        ACCENT_AMBER
    } else {
        BORDER_HAIRLINE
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

/// Top-level `LAB | GARAGE | RACE` 36px metallic tab with solid 3px amber underline when active.
pub fn mode_tab_button(
    title: impl Into<String>,
    active: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let title_str = title.into().to_ascii_uppercase();
    let fg = if active { TEXT_PRIMARY } else { TEXT_MUTED };
    let bg = if active { BG_ELEVATED } else { BG_WELL };
    let bar_col = if active {
        ACCENT_AMBER
    } else {
        BORDER_HAIRLINE
    };
    sized_box(
        flex_col((
            button(
                label(title_str)
                    .text_size(11.5)
                    .font(display_font())
                    .weight(FontWeight::BOLD)
                    .color(fg),
                on_click,
            )
            .padding(Padding::from_vh(4.px(), 6.px()))
            .background_color(bg)
            .border(Color::TRANSPARENT, 0.px())
            .corner_radius(0.px())
            .flex(1.0),
            sized_box(label(""))
                .height(3.px())
                .background_color(bar_col),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(0.px()),
    )
    .height(36.px())
}

/// Compact underlined micro-tab (`All | Susp | Handle | Accel | Spots` or Garage sub-tabs).
pub fn micro_tab_button(
    title: impl Into<String>,
    active: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let fg = if active { ACCENT_AMBER } else { TEXT_MUTED };
    let bar_col = if active {
        ACCENT_AMBER
    } else {
        Color::TRANSPARENT
    };
    flex_col((
        button(
            label(title.into())
                .text_size(10.5)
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
        .background_color(if active { BG_ELEVATED } else { Color::TRANSPARENT })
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
        ACCENT_AMBER_TEXT
    } else {
        TEXT_PRIMARY
    };
    let bg = if disabled {
        BG_CONTROL_DISABLED
    } else if active {
        ACCENT_AMBER
    } else {
        BG_CONTROL
    };
    let border = if active {
        ACCENT_AMBER
    } else {
        BORDER_HAIRLINE
    };
    button(
        label(title.into())
            .text_size(10.5)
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

/// Solid Halogen Amber primary CTA (`#FFB000` fill, `#0A0B0D` bold uppercase text).
pub fn primary_button(
    title: impl Into<String>,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    button(
        label(title.into().to_ascii_uppercase())
            .text_size(11.0)
            .font(display_font())
            .weight(FontWeight::BLACK)
            .color(ACCENT_AMBER_TEXT),
        on_click,
    )
    .padding(Padding::from_vh(5.px(), 10.px()))
    .background_color(ACCENT_AMBER)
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
            .text_size(10.5)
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
            .text_size(10.5)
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

/// Full-width 24px gunmetal disclosure bar (geometric vector chevron + 3px amber left stripe).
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
    let chevron_col = if open { ACCENT_AMBER } else { TEXT_MUTED };
    sized_box(
        flex_row((
            sized_box(label(""))
                .width(3.px())
                .height(24.px())
                .background_color(if open {
                    ACCENT_AMBER
                } else {
                    BORDER_HAIRLINE
                }),
            button(
                flex_row((
                    flex_row((
                        vector_chevron(chevron_dir, 9.0, chevron_col),
                        label(title_str)
                            .text_size(10.5)
                            .font(ui_font())
                            .weight(FontWeight::BOLD)
                            .color(if open { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(5.px()),
                    label(summary_str)
                        .text_size(10.0)
                        .font(mono_font())
                        .color(if open { ACCENT_AMBER } else { TEXT_MUTED }),
                ))
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center),
                on_click,
            )
            .padding(Padding::from_vh(3.px(), 8.px()))
            .background_color(if open { BG_ELEVATED } else { BG_PLATE_OPAQUE })
            .border(Color::TRANSPARENT, 0.px())
            .corner_radius(0.px())
            .flex(1.0),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center),
    )
    .height(24.px())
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
        ACCENT_AMBER_TEXT
    } else {
        TEXT_PRIMARY
    };
    let bg = if active {
        ACCENT_AMBER
    } else if disabled {
        BG_CONTROL_DISABLED
    } else {
        BG_CONTROL
    };
    let border = if active {
        ACCENT_AMBER
    } else {
        BORDER_HAIRLINE
    };
    button(
        flex_row((
            sized_box(
                label(key)
                    .text_size(9.0)
                    .font(mono_font())
                    .weight(FontWeight::BOLD)
                    .color(if disabled { TEXT_DIM } else { ACCENT_AMBER }),
            )
            .padding(Padding::from_vh(1.px(), 4.px()))
            .background_color(BG_WELL)
            .border(BORDER_BEVEL_HI, 1.px())
            .corner_radius(1.px()),
            label(title.into())
                .text_size(10.5)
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
