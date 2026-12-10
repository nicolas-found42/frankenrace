use masonry::core::{DefaultProperties, PropertySet, PropertyStack, Selector};
use masonry::layout::AsUnit;
use masonry::parley::{FontFamily, FontFamilyName, FontWeight, GenericFamily};
use masonry::peniko::Color;
use masonry::properties::types::MainAxisAlignment;
use masonry::properties::{
    Background, BorderColor, BorderWidth, CaretColor, CheckmarkColor, CheckmarkStrokeWidth,
    Collapsible, ContentColor, CornerRadius, Padding, PlaceholderColor, SelectionColor, ThumbColor,
    ThumbRadius, TrackColor, TrackThickness,
};
use masonry::theme::default_property_set;
use masonry::widgets::{Button, Checkbox, Label, ScrollBar, Slider, Switch, TextInput};
use xilem::style::Style as _;
use xilem::view::{button, flex_col, flex_row, label, sized_box};
use xilem::WidgetView;

use crate::state::AppState;

// Core Obsidian Motorsport Studio Palette
pub const BG_ROOT: Color = Color::from_rgb8(0x09, 0x0c, 0x12);
pub const BG_RAIL: Color = Color::from_rgb8(0x0e, 0x13, 0x1c);
pub const BG_CARD: Color = Color::from_rgb8(0x13, 0x19, 0x26);
pub const BG_CARD_ELEVATED: Color = Color::from_rgb8(0x17, 0x1f, 0x2f);
pub const BG_WELL: Color = Color::from_rgb8(0x09, 0x0d, 0x14);
pub const BG_CONTROL: Color = Color::from_rgb8(0x1a, 0x23, 0x34);
pub const BG_CONTROL_HOVER: Color = Color::from_rgb8(0x22, 0x2d, 0x42);
pub const BG_CONTROL_ACTIVE: Color = Color::from_rgb8(0x2a, 0x37, 0x52);
pub const BG_CONTROL_DISABLED: Color = Color::from_rgb8(0x10, 0x15, 0x1f);
pub const BG_OVERLAY: Color = Color::from_rgba8(10, 14, 21, 240);

pub const BORDER_SUBTLE: Color = Color::from_rgba8(255, 255, 255, 18);
pub const BORDER_CARD: Color = Color::from_rgba8(255, 255, 255, 28);
pub const BORDER_STRONG: Color = Color::from_rgba8(255, 255, 255, 58);
pub const BORDER_ACCENT: Color = Color::from_rgba8(0, 212, 255, 120);

pub const TEXT_PRIMARY: Color = Color::from_rgb8(0xf1, 0xf5, 0xf9);
pub const TEXT_SECONDARY: Color = Color::from_rgb8(0xcb, 0xd5, 0xe1);
pub const TEXT_MUTED: Color = Color::from_rgb8(0x94, 0xa3, 0xb8);
pub const TEXT_DIM: Color = Color::from_rgb8(0x64, 0x74, 0x8b);

pub const ACCENT_CYAN: Color = Color::from_rgb8(0x00, 0xd4, 0xff);
pub const ACCENT_CYAN_SOFT: Color = Color::from_rgba8(0, 212, 255, 26);
pub const ACCENT_CYAN_BRIGHT: Color = Color::from_rgba8(0, 212, 255, 44);
pub const ACCENT_CYAN_BORDER: Color = Color::from_rgba8(0, 212, 255, 145);

pub const ACCENT_GOLD: Color = Color::from_rgb8(0xf5, 0xc4, 0x51);
pub const ACCENT_GOLD_SOFT: Color = Color::from_rgba8(245, 196, 81, 28);
pub const ACCENT_GOLD_BORDER: Color = Color::from_rgba8(245, 196, 81, 130);

pub const ACCENT_GREEN: Color = Color::from_rgb8(0x38, 0xef, 0x7d);
pub const ACCENT_GREEN_SOFT: Color = Color::from_rgba8(56, 239, 125, 26);
pub const ACCENT_GREEN_BORDER: Color = Color::from_rgba8(56, 239, 125, 120);

pub const ACCENT_RED: Color = Color::from_rgb8(0xff, 0x4d, 0x6d);
pub const ACCENT_RED_SOLID: Color = Color::from_rgb8(0xdc, 0x26, 0x26);
pub const ACCENT_RED_SOFT: Color = Color::from_rgba8(239, 68, 68, 34);
pub const ACCENT_RED_BORDER: Color = Color::from_rgba8(239, 68, 68, 150);

pub const FLAG_YELLOW: Color = Color::from_rgb8(0xfb, 0xbf, 0x24);

pub fn mono_font() -> FontFamily<'static> {
    FontFamily::Single(FontFamilyName::Generic(GenericFamily::Monospace))
}

/// Tree-wide Masonry `DefaultProperties` tuned for the obsidian motorsport studio UI.
///
/// Replaces Masonry's pure-black disabled buttons, generic dark-grey inputs,
/// and constantly-visible white scrollbar with subtle dark-glass studio defaults.
pub fn frankenrace_property_set() -> DefaultProperties {
    let mut properties = default_property_set();

    // Auto-collapse scrollbars at rest so a bright bar doesn't bisect the dark cockpit.
    properties.insert::<ScrollBar, _>(Collapsible(true));

    // Refined studio buttons (obsidian slate, crisp hairline borders, non-black disabled).
    properties.insert::<Button, _>(Padding::from_vh(5.px(), 9.px()));
    properties.insert::<Button, _>(CornerRadius { radius: 6.px() });
    properties.insert::<Button, _>(BorderWidth { width: 1.px() });
    properties.insert::<Button, _>(Background::Color(BG_CONTROL));
    properties.insert::<Button, _>(BorderColor { color: BORDER_CARD });
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::new().with_hovered(true),
            PropertySet::new()
                .with(Background::Color(BG_CONTROL_HOVER))
                .with(BorderColor {
                    color: BORDER_STRONG,
                }),
        );
        stack.push_layer(
            Selector::new().with_focused(true),
            BorderColor { color: ACCENT_CYAN },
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
                    color: BORDER_SUBTLE,
                }),
        );
        properties.insert_stack::<Button>(stack);
    }

    // Recessed dark text inputs with cyan focus highlight.
    properties.insert::<TextInput, _>(Padding::from_vh(6.px(), 10.px()));
    properties.insert::<TextInput, _>(CornerRadius { radius: 6.px() });
    properties.insert::<TextInput, _>(BorderWidth { width: 1.px() });
    properties.insert::<TextInput, _>(BorderColor { color: BORDER_CARD });
    properties.insert::<TextInput, _>(PlaceholderColor::new(TEXT_DIM));
    properties.insert::<TextInput, _>(CaretColor {
        color: ACCENT_CYAN,
    });
    properties.insert::<TextInput, _>(SelectionColor {
        color: ACCENT_CYAN_BRIGHT,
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
            BorderColor { color: ACCENT_CYAN },
        );
        stack.push_layer(
            Selector::new().with_disabled(true),
            Background::Color(BG_CONTROL_DISABLED),
        );
        properties.insert_stack::<TextInput>(stack);
    }

    // Sliders: cyan precision track + clean light thumb.
    properties.insert::<Slider, _>(TrackThickness(4.px()));
    properties.insert::<Slider, _>(TrackColor {
        active: ACCENT_CYAN,
        inactive: BG_CONTROL,
    });
    properties.insert::<Slider, _>(ThumbColor(TEXT_PRIMARY));
    properties.insert::<Slider, _>(ThumbRadius(6.5.px()));
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::new().with_hovered(true),
            ThumbColor(ACCENT_CYAN),
        );
        properties.insert_stack::<Slider>(stack);
    }

    // Checkboxes & switches
    properties.insert::<Checkbox, _>(CornerRadius { radius: 4.px() });
    properties.insert::<Checkbox, _>(BorderWidth { width: 1.px() });
    properties.insert::<Checkbox, _>(Background::Color(BG_WELL));
    properties.insert::<Checkbox, _>(BorderColor {
        color: BORDER_STRONG,
    });
    properties.insert::<Checkbox, _>(CheckmarkStrokeWidth { width: 2.0 });
    properties.insert::<Checkbox, _>(CheckmarkColor { color: ACCENT_CYAN });
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::new().with_hovered(true),
            BorderColor { color: ACCENT_CYAN },
        );
        stack.push_layer(
            Selector::new().with_focused(true),
            BorderColor { color: ACCENT_CYAN },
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
    properties.insert::<Switch, _>(BorderColor { color: BORDER_CARD });
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::classes(&["#toggled"]),
            Background::Color(ACCENT_CYAN),
        );
        stack.push_layer(
            Selector::new().with_disabled(true),
            Background::Color(BG_CONTROL_DISABLED),
        );
        properties.insert_stack::<Switch>(stack);
    }

    // Readable disabled label color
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

pub fn section_heading(text: impl Into<String>) -> impl WidgetView<AppState> {
    label(text.into())
        .text_size(10.5)
        .weight(FontWeight::EXTRA_BOLD)
        .color(ACCENT_CYAN)
}

pub fn section_header(
    title: impl Into<String>,
    badge: Option<(&'static str, Color, Color, Color)>,
) -> impl WidgetView<AppState> {
    flex_row((
        section_heading(title),
        badge.map(|(txt, bg, border, fg)| status_badge(txt, bg, border, fg)),
    ))
    .main_axis_alignment(MainAxisAlignment::SpaceBetween)
    .cross_axis_alignment(masonry::properties::types::CrossAxisAlignment::Center)
}

pub fn body_text(text: impl Into<String>) -> impl WidgetView<AppState> {
    label(text.into()).text_size(12.0).color(TEXT_PRIMARY)
}

pub fn muted_text(text: impl Into<String>) -> impl WidgetView<AppState> {
    label(text.into()).text_size(11.0).color(TEXT_MUTED)
}

pub fn mono_text(text: impl Into<String>, color: Color) -> impl WidgetView<AppState> {
    label(text.into())
        .text_size(11.0)
        .font(mono_font())
        .color(color)
}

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
    .padding(Padding::from_vh(2.px(), 6.px()))
    .background_color(bg)
    .border(border, 1.px())
    .corner_radius(4.px())
}

pub fn card_box<V: WidgetView<AppState>>(child: V) -> impl WidgetView<AppState> {
    sized_box(child)
        .padding(Padding::all(10.px()))
        .background_color(BG_CARD)
        .border(BORDER_SUBTLE, 1.px())
        .corner_radius(8.px())
}

pub fn well_box<V: WidgetView<AppState>>(child: V) -> impl WidgetView<AppState> {
    sized_box(child)
        .padding(Padding::all(8.px()))
        .background_color(BG_WELL)
        .border(BORDER_SUBTLE, 1.px())
        .corner_radius(6.px())
}

pub fn metric_tile(
    title: impl Into<String>,
    value: impl Into<String>,
    value_color: Color,
) -> impl WidgetView<AppState> {
    sized_box(
        flex_col((
            label(title.into())
                .text_size(9.0)
                .weight(FontWeight::BOLD)
                .color(TEXT_DIM),
            label(value.into())
                .text_size(13.5)
                .font(mono_font())
                .weight(FontWeight::BOLD)
                .color(value_color),
        ))
        .cross_axis_alignment(masonry::properties::types::CrossAxisAlignment::Start)
        .gap(2.px()),
    )
    .padding(Padding::from_vh(6.px(), 8.px()))
    .background_color(BG_WELL)
    .border(BORDER_SUBTLE, 1.px())
    .corner_radius(6.px())
}

/// Segmented navigation tab button (uses visual active glow, never `.disabled(true)`).
pub fn tab_button(
    title: impl Into<String>,
    active: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let fg = if active { ACCENT_CYAN } else { TEXT_MUTED };
    let bg = if active {
        ACCENT_CYAN_SOFT
    } else {
        Color::TRANSPARENT
    };
    let border = if active {
        ACCENT_CYAN_BORDER
    } else {
        Color::TRANSPARENT
    };
    button(
        label(title.into())
            .text_size(12.0)
            .weight(if active {
                FontWeight::BOLD
            } else {
                FontWeight::MEDIUM
            })
            .color(fg),
        on_click,
    )
    .padding(Padding::from_vh(6.px(), 8.px()))
    .background_color(bg)
    .border(border, 1.px())
    .corner_radius(6.px())
}

/// Compact filter/mode pill button with unambiguous cyan selection state.
pub fn pill_button(
    title: impl Into<String>,
    active: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    pill_button_dis(title, active, false, on_click)
}

/// Filter/stepper pill button supporting explicit disabled state without pure-black collapse.
pub fn pill_button_dis(
    title: impl Into<String>,
    active: bool,
    disabled: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let fg = if disabled {
        TEXT_DIM
    } else if active {
        ACCENT_CYAN
    } else {
        TEXT_SECONDARY
    };
    let bg = if disabled {
        BG_CONTROL_DISABLED
    } else if active {
        ACCENT_CYAN_SOFT
    } else {
        BG_WELL
    };
    let border = if disabled {
        BORDER_SUBTLE
    } else if active {
        ACCENT_CYAN_BORDER
    } else {
        BORDER_SUBTLE
    };
    button(
        label(title.into())
            .text_size(10.5)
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
    .corner_radius(5.px())
}

/// Primary high-emphasis CTA button (e.g., Drive in Lab, Start Race, Box This Lap).
pub fn primary_button(
    title: impl Into<String>,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    button(
        label(title.into())
            .text_size(11.5)
            .weight(FontWeight::BOLD)
            .color(TEXT_PRIMARY),
        on_click,
    )
    .padding(Padding::from_vh(6.px(), 10.px()))
    .background_color(ACCENT_CYAN_BRIGHT)
    .border(ACCENT_CYAN_BORDER, 1.px())
    .corner_radius(6.px())
}

/// Recording toggle CTA with crimson live state vs crimson-accented armed state.
pub fn record_button(
    recording: bool,
    title: impl Into<String>,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let (bg, border, fg) = if recording {
        (ACCENT_RED_SOLID, ACCENT_RED, TEXT_PRIMARY)
    } else {
        (ACCENT_RED_SOFT, ACCENT_RED_BORDER, ACCENT_RED)
    };
    button(
        label(title.into())
            .text_size(11.0)
            .weight(FontWeight::EXTRA_BOLD)
            .color(fg),
        on_click,
    )
    .padding(Padding::from_vh(5.px(), 9.px()))
    .background_color(bg)
    .border(border, 1.px())
    .corner_radius(6.px())
}

/// Subtle quiet utility button (Hide, Clear, Reset, directional steppers).
pub fn ghost_button(
    title: impl Into<String>,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    button(
        label(title.into())
            .text_size(10.5)
            .weight(FontWeight::MEDIUM)
            .color(TEXT_MUTED),
        on_click,
    )
    .padding(Padding::from_vh(4.px(), 8.px()))
    .background_color(Color::TRANSPARENT)
    .border(BORDER_SUBTLE, 1.px())
    .corner_radius(5.px())
}

/// Full-width collapsible disclosure header button with `▾` / `▸` and right summary.
pub fn collapsible_bar(
    title: impl Into<String>,
    summary: impl Into<String>,
    open: bool,
    on_click: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> impl WidgetView<AppState> {
    let prefix = if open { "▾" } else { "▸" };
    let title_str = format!("{prefix}  {}", title.into());
    let summary_str = summary.into();
    button(
        flex_row((
            label(title_str)
                .text_size(10.5)
                .weight(FontWeight::EXTRA_BOLD)
                .color(if open { ACCENT_CYAN } else { TEXT_SECONDARY }),
            label(summary_str)
                .text_size(10.0)
                .font(mono_font())
                .color(TEXT_MUTED),
        ))
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(masonry::properties::types::CrossAxisAlignment::Center),
        on_click,
    )
    .padding(Padding::from_vh(6.px(), 8.px()))
    .background_color(if open { BG_CARD_ELEVATED } else { BG_WELL })
    .border(if open { BORDER_CARD } else { BORDER_SUBTLE }, 1.px())
    .corner_radius(6.px())
}

/// Transport dock button with tiny bordered keycap badge + crisp label.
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
        ACCENT_CYAN
    } else {
        TEXT_PRIMARY
    };
    let bg = if active {
        ACCENT_CYAN_SOFT
    } else if disabled {
        BG_CONTROL_DISABLED
    } else {
        BG_CONTROL
    };
    let border = if active {
        ACCENT_CYAN_BORDER
    } else {
        BORDER_SUBTLE
    };
    button(
        flex_row((
            sized_box(
                label(key)
                    .text_size(9.5)
                    .font(mono_font())
                    .weight(FontWeight::BOLD)
                    .color(if disabled { TEXT_DIM } else { ACCENT_GOLD }),
            )
            .padding(Padding::from_vh(1.px(), 4.px()))
            .background_color(BG_WELL)
            .border(BORDER_CARD, 1.px())
            .corner_radius(3.px()),
            label(title.into())
                .text_size(11.0)
                .weight(if active {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .color(fg),
        ))
        .cross_axis_alignment(masonry::properties::types::CrossAxisAlignment::Center)
        .gap(5.px()),
        on_click,
    )
    .disabled(disabled)
    .padding(Padding::from_vh(4.px(), 7.px()))
    .background_color(bg)
    .border(border, 1.px())
    .corner_radius(6.px())
}
