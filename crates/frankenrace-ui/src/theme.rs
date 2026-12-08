use masonry::layout::AsUnit;
use masonry::parley::{FontFamily, FontFamilyName, FontWeight, GenericFamily};
use masonry::peniko::Color;
use masonry::properties::Padding;
use xilem::style::Style as _;
use xilem::view::{label, sized_box};
use xilem::WidgetView;

use crate::state::AppState;

pub const BG_ROOT: Color = Color::from_rgb8(0x0b, 0x0f, 0x16);
pub const BG_RAIL: Color = Color::from_rgb8(0x10, 0x15, 0x1f);
pub const BG_CARD: Color = Color::from_rgb8(0x16, 0x1d, 0x2b);
pub const BG_OVERLAY: Color = Color::from_rgba8(11, 15, 22, 238);
pub const BORDER_CARD: Color = Color::from_rgba8(255, 255, 255, 28);
pub const BORDER_ACCENT: Color = Color::from_rgba8(0, 212, 255, 95);
pub const TEXT_PRIMARY: Color = Color::from_rgb8(0xf1, 0xf5, 0xf9);
pub const TEXT_MUTED: Color = Color::from_rgb8(0x94, 0xa3, 0xb8);
pub const ACCENT_CYAN: Color = Color::from_rgb8(0x00, 0xd4, 0xff);
pub const ACCENT_GOLD: Color = Color::from_rgb8(0xff, 0xd1, 0x66);
pub const ACCENT_GREEN: Color = Color::from_rgb8(0x38, 0xef, 0x7d);
pub const ACCENT_RED: Color = Color::from_rgb8(0xff, 0x4d, 0x6d);
pub const FLAG_YELLOW: Color = Color::from_rgb8(0xfb, 0xbf, 0x24);

pub fn mono_font() -> FontFamily<'static> {
    FontFamily::Single(FontFamilyName::Generic(GenericFamily::Monospace))
}

pub fn section_heading(text: impl Into<String>) -> impl WidgetView<AppState> {
    label(text.into())
        .text_size(11.0)
        .weight(FontWeight::BOLD)
        .color(ACCENT_CYAN)
}

pub fn body_text(text: impl Into<String>) -> impl WidgetView<AppState> {
    label(text.into()).text_size(12.0).color(TEXT_PRIMARY)
}

pub fn muted_text(text: impl Into<String>) -> impl WidgetView<AppState> {
    label(text.into()).text_size(11.0).color(TEXT_MUTED)
}

pub fn mono_text(text: impl Into<String>, color: Color) -> impl WidgetView<AppState> {
    label(text.into())
        .text_size(11.5)
        .font(mono_font())
        .color(color)
}

pub fn card_box<V: WidgetView<AppState>>(child: V) -> impl WidgetView<AppState> {
    sized_box(child)
        .padding(Padding::all(10.px()))
        .background_color(BG_CARD)
        .border(BORDER_CARD, 1.px())
        .corner_radius(8.px())
}
