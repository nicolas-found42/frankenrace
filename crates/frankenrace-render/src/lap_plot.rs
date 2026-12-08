use frankenrace_runtimes::workers::DartComparison;
use masonry::imaging::{Painter, record::Scene};
use masonry::kurbo::{BezPath, Line, Rect, RoundedRect, Size, Stroke};
use masonry::peniko::Color;

fn parse_hex_color(hex: &str) -> Color {
    let h = hex.trim_start_matches('#');
    if h.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        )
    {
        return Color::from_rgb8(r, g, b);
    }
    Color::from_rgb8(0x00, 0xd4, 0xff)
}

/// Renders the Dart telemetry comparison polylines and distance cursor into a
/// Vello `Scene` sized to the Pit Wall chart widget.
pub fn render_lap_plot(plot: &DartComparison, scene: &mut Scene, size: Size) {
    let w = size.width.max(1.0);
    let h = size.height.max(1.0);
    let sx = w / 440.0;
    let sy = h / 110.0;
    let mut painter = Painter::new(scene);

    let bg = RoundedRect::new(0.0, 0.0, w, h, 6.0);
    painter.fill(bg, Color::from_rgb8(0x0d, 0x11, 0x18)).draw();
    painter
        .stroke(bg, &Stroke::new(1.0), Color::from_rgba8(255, 255, 255, 26))
        .draw();

    // Subtle horizontal gridlines
    for frac in [0.25, 0.5, 0.75] {
        let y = h * frac;
        painter
            .stroke(
                Line::new((0.0, y), (w, y)),
                &Stroke::new(1.0),
                Color::from_rgba8(255, 255, 255, 18),
            )
            .draw();
    }

    painter.with_fill_clip(Rect::new(0.0, 0.0, w, h), |painter| {
        for series in &plot.series {
            if series.points.len() < 2 {
                continue;
            }
            let mut path = BezPath::new();
            for (idx, pt) in series.points.iter().enumerate() {
                let px = pt[0] * sx;
                let py = pt[1] * sy;
                if idx == 0 {
                    path.move_to((px, py));
                } else {
                    path.line_to((px, py));
                }
            }
            let col = parse_hex_color(&series.color);
            painter.stroke(&path, &Stroke::new(2.0), col).draw();
        }

        // Vertical distance cursor line
        let cx = (plot.cursor_x * sx).clamp(1.0, w - 1.0);
        painter
            .stroke(
                Line::new((cx, 0.0), (cx, h)),
                &Stroke::new(1.5),
                Color::from_rgba8(248, 250, 252, 215),
            )
            .draw();
    });
}
