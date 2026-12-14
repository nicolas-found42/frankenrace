//! One slanted, fixed-pitch alphabet for the timing plates and the garage masthead.
//! Each stroke lives on a 7 × 10 grid. The flat corners stay crisp at small sizes.
use masonry::imaging::{PaintSink, Painter};
use masonry::kurbo::{BezPath, Join, Stroke};
use masonry::peniko::Color;

fn strokes(c: char) -> &'static [&'static [(u8, u8)]] {
    match c {
        ':' => &[&[(1, 3), (1, 4)], &[(0, 7), (0, 8)]],
        '.' => &[&[(1, 8), (1, 10)]],
        '-' => &[&[(1, 5), (6, 5)]],
        '0' => &[&[
            (2, 1),
            (5, 1),
            (6, 2),
            (6, 8),
            (5, 9),
            (2, 9),
            (1, 8),
            (1, 2),
            (2, 1),
        ]],
        '1' => &[&[(1, 3), (4, 1), (4, 9)], &[(1, 9), (6, 9)]],
        '2' => &[&[
            (1, 3),
            (1, 2),
            (2, 1),
            (5, 1),
            (6, 2),
            (6, 4),
            (5, 5),
            (2, 5),
            (1, 6),
            (1, 9),
            (7, 9),
        ]],
        '3' => &[
            &[
                (0, 1),
                (5, 1),
                (6, 2),
                (6, 4),
                (5, 5),
                (6, 6),
                (6, 8),
                (5, 9),
                (0, 9),
            ],
            &[(2, 5), (5, 5)],
        ],
        '4' => &[&[(2, 0), (1, 6), (7, 6)], &[(5, 3), (5, 10)]],
        '5' => &[&[
            (7, 1),
            (1, 1),
            (1, 5),
            (5, 5),
            (6, 6),
            (6, 8),
            (5, 9),
            (0, 9),
        ]],
        '6' => &[&[
            (7, 1),
            (2, 1),
            (1, 2),
            (1, 8),
            (2, 9),
            (5, 9),
            (6, 8),
            (6, 6),
            (5, 5),
            (1, 5),
        ]],
        '7' => &[&[(0, 1), (6, 1), (6, 3), (2, 10)]],
        '8' => &[&[
            (2, 5),
            (1, 4),
            (1, 2),
            (2, 1),
            (5, 1),
            (6, 2),
            (6, 4),
            (5, 5),
            (2, 5),
            (1, 6),
            (1, 8),
            (2, 9),
            (5, 9),
            (6, 8),
            (6, 6),
            (5, 5),
        ]],
        '9' => &[&[
            (0, 9),
            (5, 9),
            (6, 8),
            (6, 2),
            (5, 1),
            (2, 1),
            (1, 2),
            (1, 4),
            (2, 5),
            (6, 5),
        ]],
        'F' => &[&[(1, 10), (1, 1), (7, 1)], &[(1, 5), (6, 5)]],
        'R' => &[
            &[(1, 10), (1, 1), (5, 1), (6, 2), (6, 4), (5, 5), (1, 5)],
            &[(3, 5), (6, 10)],
        ],
        'A' => &[
            &[(1, 10), (1, 3), (3, 1), (6, 1), (6, 10)],
            &[(1, 6), (6, 6)],
        ],
        'N' => &[&[(1, 10), (1, 1), (6, 9), (6, 0)]],
        'K' => &[
            &[(1, 0), (1, 10)],
            &[(6, 0), (3, 5), (6, 10)],
            &[(1, 5), (3, 5)],
        ],
        'E' => &[&[(7, 1), (1, 1), (1, 9), (7, 9)], &[(1, 5), (6, 5)]],
        'C' => &[&[(7, 1), (2, 1), (1, 2), (1, 8), (2, 9), (7, 9)]],
        _ => &[],
    }
}

pub fn lettering<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    text: &str,
    left: f64,
    top: f64,
    height: f64,
    ink: Color,
) {
    let unit = height / 10.;
    let mut path = BezPath::new();
    let mut offset = 0.;
    for c in text.chars() {
        for line in strokes(c) {
            for (j, &(x, y)) in line.iter().enumerate() {
                let point = (
                    left + unit * (offset + f64::from(x) + 0.19 * f64::from(10 - y)),
                    top + f64::from(y) * unit,
                );
                if j == 0 {
                    path.move_to(point);
                } else {
                    path.line_to(point);
                }
            }
        }
        offset += if matches!(c, ':' | '.') { 4.9 } else { 9.35 };
    }
    painter
        .stroke(path, &Stroke::new(1.78 * unit).with_join(Join::Bevel), ink)
        .draw();
}
