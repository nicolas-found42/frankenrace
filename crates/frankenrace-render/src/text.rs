use masonry::core::{BrushIndex, StyleProperty, render_text};
use masonry::imaging::{PaintSink, Painter};
use masonry::kurbo::Affine;
use masonry::parley::{FontContext, FontFamily, FontFamilyName, FontWeight, GenericFamily, LayoutContext};
use masonry::peniko::{Brush, Color};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontKind {
    Sans,
    Mono,
    Display,
}

#[allow(clippy::too_many_arguments)]
pub fn draw_text<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    text: &str,
    x: f64,
    y_baseline: f64,
    size: f32,
    weight: FontWeight,
    color: Color,
    align: TextAlign,
    kind: FontKind,
) {
    let mut builder = layout_cx.ranged_builder(font_cx, text, 1.0, false);
    builder.push_default(StyleProperty::FontSize(size));
    builder.push_default(StyleProperty::FontWeight(weight));
    builder.push_default(StyleProperty::Brush(BrushIndex(0)));
    match kind {
        FontKind::Sans => {
            builder.push_default(StyleProperty::FontFamily(FontFamily::Single(
                FontFamilyName::Generic(GenericFamily::SansSerif),
            )));
        }
        FontKind::Mono => {
            builder.push_default(StyleProperty::FontFamily(FontFamily::Single(
                FontFamilyName::Generic(GenericFamily::Monospace),
            )));
        }
        FontKind::Display => {
            builder.push_default(StyleProperty::FontFamily(FontFamily::Source(
                "Barlow Condensed, sans-serif".into(),
            )));
        }
    }
    let mut layout = builder.build(text);
    layout.break_all_lines(None);
    let width = layout.width() as f64;
    let baseline = layout
        .lines()
        .next()
        .map_or(f64::from(size) * 0.8, |line| f64::from(line.metrics().baseline));
    let dx = match align {
        TextAlign::Left => x,
        TextAlign::Center => x - width * 0.5,
        TextAlign::Right => x - width,
    };
    let dy = y_baseline - baseline;
    render_text(
        painter,
        Affine::translate((dx, dy)),
        &layout,
        &[Brush::Solid(color)],
        true,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_text_shadowed<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    text: &str,
    x: f64,
    y_baseline: f64,
    size: f32,
    weight: FontWeight,
    color: Color,
    align: TextAlign,
    kind: FontKind,
) {
    draw_text(
        painter,
        font_cx,
        layout_cx,
        text,
        x + 1.0,
        y_baseline + 1.0,
        size,
        weight,
        Color::from_rgba8(0, 0, 0, 210),
        align,
        kind,
    );
    draw_text(
        painter,
        font_cx,
        layout_cx,
        text,
        x,
        y_baseline,
        size,
        weight,
        color,
        align,
        kind,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_text_skewed<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    text: &str,
    x: f64,
    y_baseline: f64,
    size: f32,
    weight: FontWeight,
    color: Color,
    shadow_color: Option<Color>,
    align: TextAlign,
    kind: FontKind,
    skew_x_deg: f64,
) {
    let mut builder = layout_cx.ranged_builder(font_cx, text, 1.0, false);
    builder.push_default(StyleProperty::FontSize(size));
    builder.push_default(StyleProperty::FontWeight(weight));
    builder.push_default(StyleProperty::Brush(BrushIndex(0)));
    match kind {
        FontKind::Sans => {
            builder.push_default(StyleProperty::FontFamily(FontFamily::Single(
                FontFamilyName::Generic(GenericFamily::SansSerif),
            )));
        }
        FontKind::Mono => {
            builder.push_default(StyleProperty::FontFamily(FontFamily::Single(
                FontFamilyName::Generic(GenericFamily::Monospace),
            )));
        }
        FontKind::Display => {
            builder.push_default(StyleProperty::FontFamily(FontFamily::Source(
                "Barlow Condensed, sans-serif".into(),
            )));
        }
    }
    let mut layout = builder.build(text);
    layout.break_all_lines(None);
    let width = layout.width() as f64;
    let baseline = layout
        .lines()
        .next()
        .map_or(f64::from(size) * 0.8, |line| f64::from(line.metrics().baseline));
    let dx = match align {
        TextAlign::Left => x,
        TextAlign::Center => x - width * 0.5,
        TextAlign::Right => x - width,
    };
    let dy = y_baseline - baseline;
    let k = skew_x_deg.to_radians().tan();
    let base_transform = Affine::translate((dx, dy)) * Affine::new([1.0, 0.0, k, 1.0, -k * baseline, 0.0]);
    if let Some(sh) = shadow_color {
        render_text(
            painter,
            Affine::translate((1.0, 1.0)) * base_transform,
            &layout,
            &[Brush::Solid(sh)],
            true,
        );
    }
    render_text(
        painter,
        base_transform,
        &layout,
        &[Brush::Solid(color)],
        true,
    );
}
