use frankenrace_sim::CarModelSpec;
use masonry::imaging::{PaintSink, Painter};
use masonry::kurbo::{BezPath, Rect, Stroke};
use masonry::peniko::Color;

// Dark blue enamel, ultraviolet panels and high-visibility race numbers.
pub const BG_WELL: Color = Color::from_rgb8(8, 11, 24);
pub const BG_PLATE: Color = Color::from_rgba8(14, 19, 40, 244);
pub const BG_PLATE_OPAQUE: Color = Color::from_rgb8(14, 19, 40);
pub const BG_ELEVATED: Color = Color::from_rgb8(36, 43, 77);
pub const BG_ROW_EVEN: Color = Color::from_rgb8(16, 22, 43);
pub const BG_ROW_ALT: Color = Color::from_rgb8(23, 30, 55);
pub const BG_CONTROL: Color = Color::from_rgb8(33, 41, 73);
pub const BG_CONTROL_HOVER: Color = Color::from_rgb8(54, 65, 109);
pub const BG_CONTROL_ACTIVE: Color = Color::from_rgb8(66, 76, 126);
pub const BG_CONTROL_DISABLED: Color = Color::from_rgb8(20, 24, 42);
pub const BORDER_BEVEL_HI: Color = Color::from_rgba8(186, 203, 255, 82);
pub const BORDER_BEVEL_LO: Color = Color::from_rgba8(0, 0, 0, 180);
pub const BORDER_HAIRLINE: Color = Color::from_rgb8(55, 66, 103);
pub const TEXT_PRIMARY: Color = Color::from_rgb8(249, 250, 255);
pub const TEXT_SECONDARY: Color = Color::from_rgb8(214, 223, 252);
pub const TEXT_MUTED: Color = Color::from_rgb8(169, 182, 216);
pub const TEXT_DIM: Color = Color::from_rgb8(127, 141, 176);
pub const LIVERY: Color = Color::from_rgb8(82, 62, 221);
pub const ACCENT_LIME: Color = Color::from_rgb8(218, 255, 54);
pub const ACCENT_LIME_TEXT: Color = BG_WELL;
pub const ACCENT_LIME_SOFT: Color = Color::from_rgba8(218, 255, 54, 34);
pub const ACCENT_LIME_BORDER: Color = Color::from_rgba8(218, 255, 54, 170);

pub const ACCENT_XENON: Color = Color::from_rgb8(0xdc, 0xe8, 0xff);
pub const TELEM_REDLINE: Color = Color::from_rgb8(0xfc, 0x41, 0x5f);
pub const TELEM_REDLINE_SOFT: Color = Color::from_rgba8(230, 46, 58, 38);
pub const TELEM_REDLINE_BORDER: Color = Color::from_rgba8(230, 46, 58, 165);
pub const TELEM_OPTIMAL: Color = Color::from_rgb8(0x42, 0xed, 0xad);
pub const TELEM_COLD: Color = Color::from_rgb8(0x58, 0xb8, 0xff);
pub const TELEM_PURPLE: Color = Color::from_rgb8(0xd1, 0x9b, 0xff);

/// A cut from the same diagonal stripe used on instruments and the Pit Wall.
pub fn stripe(rect: Rect, rake: f64) -> BezPath {
    let mut path = BezPath::new();
    path.move_to((rect.x0 + rake, rect.y0));
    path.line_to((rect.x1, rect.y0));
    path.line_to((rect.x1 - rake, rect.y1));
    path.line_to((rect.x0, rect.y1));
    path.close_path();
    path
}

pub fn draw_race_mark<S: PaintSink + ?Sized>(painter: &mut Painter<'_, S>, x: f64, y: f64, h: f64) {
    // A cut-out F on the same rake as the number plates, with two trailing speed lines.
    let mut monogram = BezPath::new();
    let point = |u: f64, v: f64| (x + h * (u + 0.36 * (1. - v)), y + v * h);
    monogram.move_to(point(0.54, 0.));
    for (u, v) in [
        (1.3, 0.),
        (1.3, 0.25),
        (0.83, 0.25),
        (0.83, 0.4),
        (1.19, 0.4),
        (1.19, 0.64),
        (0.83, 0.64),
        (0.83, 1.),
        (0.54, 1.),
    ] {
        monogram.line_to(point(u, v));
    }
    monogram.close_path();
    painter.fill(monogram, ACCENT_LIME).draw();
    for (u, v) in [(0., 0.4), (0.26, 0.)] {
        let (left, _) = point(u, 1.);
        let (right, top) = point(u + 0.17, v);
        painter
            .fill(
                stripe(Rect::new(left, top, right, y + h), 0.36 * h * (1. - v)),
                Color::WHITE,
            )
            .draw();
    }
}

/// Donor homologation decal colors `(bg, border, fg)`.
pub fn homologation_colors(game_short: &str) -> (Color, Color, Color) {
    match game_short.trim().to_ascii_uppercase().as_str() {
        "GT4" => (
            Color::from_rgb8(0x14, 0x46, 0xa0),
            Color::from_rgb8(0xc0, 0xc8, 0xd4),
            Color::WHITE,
        ),
        "GT1" => (
            Color::from_rgb8(0x9e, 0x1b, 0x24),
            Color::from_rgba8(255, 255, 255, 70),
            Color::WHITE,
        ),
        "MC3" => (
            Color::from_rgb8(0xd9, 0x9b, 0x00),
            Color::from_rgba8(10, 11, 13, 120),
            Color::from_rgb8(0x0a, 0x0b, 0x0d),
        ),
        "MCLA" => (
            Color::from_rgb8(0xe0, 0x5a, 0x19),
            Color::from_rgba8(255, 255, 255, 70),
            Color::WHITE,
        ),
        "FR2" => (
            Color::from_rgb8(0xd0, 0xd5, 0xdd),
            Color::from_rgba8(10, 11, 13, 120),
            Color::from_rgb8(0x0a, 0x0b, 0x0d),
        ),
        _ => (BG_ELEVATED, BORDER_HAIRLINE, TEXT_PRIMARY),
    }
}

/// Maps internal bot handles (`APEX`, `VOLT`, `NOVA`) to period-authentic driver names.
pub fn display_driver_name(id: &str) -> &str {
    match id {
        "YOU" => "YOU",
        "APEX" => "K. Yamauchi",
        "VOLT" => "M. Rossi",
        "NOVA" => "T. Vance",
        other => other,
    }
}

/// Converts raw scenario slugs and trailing-underscore strings into clean engineering titles.
pub fn sanitize_scenario_title(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('_');
    let key = trimmed.to_ascii_lowercase();
    let mapped = match key.as_str() {
        "susp_twist_ditch_10" => Some("Twist Ditch — 10 km/h"),
        "low_speed_120mm_kerb" => Some("120mm Kerb Climb"),
        "skidpad_r40" => Some("Skidpad R=40m"),
        "susp_chirp_sweep_60" => Some("Chirp Sweep — 60 km/h"),
        "susp_washboard_35" => Some("Washboard — 35 km/h"),
        "susp_speed_humps_30" => Some("Humps & Cleats — 30 km/h"),
        "susp_washboard_brake_80" => Some("Washboard ABS Brake — 80"),
        "two_wheel_off_76mm" => Some("76mm Drop-Off Recovery"),
        "wet_8mm_aquaplaning" => Some("8mm Aquaplaning Trough"),
        "cal_launch_402m" => Some("Calibration 402m Launch"),
        "step_steer_80" => Some("Step Steer — 80 km/h"),
        "sine_steer_sweep" => Some("Sine Steer 0.2-2 Hz"),
        "lift_off_brake_in_turn" => Some("Lift-Off & Brake Turn"),
        "fmvss126_sine_with_dwell" => Some("FMVSS 126 Sine-Dwell"),
        "nhtsa_fishhook" => Some("NHTSA Fishhook"),
        "nhtsa_j_turn" => Some("NHTSA J-Turn"),
        "iso7975_brake_in_turn" => Some("ISO 7975 Brake-Turn"),
        "iso9816_power_off_turn" => Some("ISO 9816 Power-Off"),
        "iso13674_on_centre_weave" => Some("ISO 13674 Weave"),
        "throttle_on_in_turn" => Some("Throttle-On in Turn"),
        "handbrake_180_spin" => Some("Handbrake 180 Spin"),
        "reverse_slalom_brake" => Some("Reverse Slalom Brake"),
        "trail_braking_entry" => Some("Trail-Braking Entry"),
        "car_to_car_mpdb" => Some("Car-to-Car 50% Impact"),
        "top_speed_vmax" => Some("Top-Speed Vmax Run"),
        "gear_shift_transient" => Some("Gear-Shift Transient"),
        "tire_thermal_snubs" => Some("Thermal & Brake Snubs"),
        "lane_change_iso3888_2" => Some("ISO 3888-2 Moose Test"),
        "curb_jump_bump" => Some("Curb / Jump / Bumps"),
        "surface_transition_split_mu" => Some("Split-Mu Transition"),
        "barrier_impact" => Some("Barrier Impact 30°"),
        "slalom_18m_30m" => Some("18m Periodic Slalom"),
        "iso12021_crosswind" => Some("ISO 12021 Crosswind"),
        "fmvss135_20pct_hill" => Some("FMVSS 135 20% Hill"),
        "brake_100_0_abs" => Some("Brake 100-0 (ABS)"),
        "launch_0_100_qmile_roll80_120" => Some("Launch 0-100 & 402m"),
        "coastdown" => Some("Coastdown 120-20"),
        "free roam (open test)" | "free roam (open pad)" => Some("Free Roam (Open Pad)"),
        _ => None,
    };
    if let Some(m) = mapped {
        return m.to_string();
    }

    // Also normalize minor redundant prefixes or raw snake_case spots
    if let Some(rest) = trimmed.strip_prefix("Susp ") {
        if rest == "Twist Ditch 10 km/h" {
            return "Twist Ditch — 10 km/h".to_string();
        }
        return rest.to_string();
    }

    if !trimmed.contains(' ') && trimmed.contains('_') {
        trimmed
            .split('_')
            .filter(|w| !w.is_empty())
            .map(|w| {
                if w.eq_ignore_ascii_case("sd")
                    || w.eq_ignore_ascii_case("pg")
                    || w.eq_ignore_ascii_case("atl")
                    || w.eq_ignore_ascii_case("iso")
                    || w.eq_ignore_ascii_case("abs")
                    || w.eq_ignore_ascii_case("gt4")
                {
                    w.to_ascii_uppercase()
                } else {
                    let mut chars = w.chars();
                    match chars.next() {
                        Some(first) => {
                            format!("{}{}", first.to_ascii_uppercase(), chars.as_str())
                        }
                        None => String::new(),
                    }
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        trimmed.to_string()
    }
}

/// Strips duplicate `[GT4]` tags and redundant years so catalog rows split cleanly into
/// `(year, clean_model_name)` for the `(Stamp | Year | Make & Model)` table.
pub fn clean_catalog_columns(spec: &CarModelSpec) -> (String, String) {
    clean_catalog_parts(&spec.game_short, &spec.year, &spec.name)
}

pub fn clean_catalog_parts(game_short: &str, raw_year: &str, raw_name: &str) -> (String, String) {
    let mut name = raw_name.trim().to_string();

    // Strip leading bracket tags such as `[GT4] `, `[MC3] `, etc.
    loop {
        let trimmed = name.trim_start();
        if let Some(after_open) = trimmed.strip_prefix('[')
            && let Some(close_idx) = after_open.find(']')
            && close_idx <= 8
        {
            name = after_open[close_idx + 1..].trim_start().to_string();
            continue;
        }
        if !game_short.is_empty()
            && trimmed
                .get(..game_short.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(game_short))
            && trimmed
                .as_bytes()
                .get(game_short.len())
                .is_some_and(|b| b.is_ascii_whitespace())
        {
            name = trimmed[game_short.len()..].trim_start().to_string();
            continue;
        }
        break;
    }

    let mut year = raw_year.trim().to_string();
    if !year.is_empty() {
        // Remove redundant ` (YYYY)` suffix if present
        let paren_year = format!("({year})");
        if name.ends_with(&paren_year) {
            name = name[..name.len() - paren_year.len()].trim_end().to_string();
        }
        // Remove leading `YYYY ` prefix when the year column already displays it
        if name.starts_with(&year)
            && name
                .as_bytes()
                .get(year.len())
                .is_some_and(|b| b.is_ascii_whitespace())
        {
            name = name[year.len()..].trim_start().to_string();
        }
        // Remove trailing ` 'YY` matching 2-digit suffix of `year` when Year column shows 4 digits
        if year.len() == 4 {
            let short_y = format!("'{}", &year[2..]);
            if name.ends_with(&short_y) {
                name = name[..name.len() - short_y.len()].trim_end().to_string();
            }
        }
    } else {
        // Infer year if missing from `spec.year`
        let tokens: Vec<&str> = name.split_whitespace().collect();
        if let Some(first) = tokens.first()
            && first.len() == 4
            && first.chars().all(|c| c.is_ascii_digit())
        {
            year = (*first).to_string();
            name = tokens[1..].join(" ");
        } else if let Some(last) = tokens.last()
            && let Some(yy) = last.strip_prefix('\'')
            && yy.len() == 2
            && yy.chars().all(|c| c.is_ascii_digit())
        {
            let y_num: u32 = yy.parse().unwrap_or(0);
            year = if y_num <= 29 {
                format!("20{yy}")
            } else {
                format!("19{yy}")
            };
            name = tokens[..tokens.len() - 1].join(" ");
        }
    }

    if year.is_empty() {
        year = "----".to_string();
    }

    (year, name)
}

/// Clean single-line vehicle title for headers where no separate Year column is shown (e.g. `BMW M3 '04`).
pub fn clean_car_title(spec: &CarModelSpec) -> String {
    let (year, model) = clean_catalog_columns(spec);
    if year == "----" {
        model
    } else if year.len() == 4 {
        format!("{model} '{}", &year[2..])
    } else {
        format!("{model} ({year})")
    }
}

/// Opposing-corner 45° chamfered polygon
/// `(0,0) -> (w-cut,0) -> (w,cut) -> (w,h) -> (cut,h) -> (0,h-cut)`.
pub fn chamfer_path(x: f64, y: f64, w: f64, h: f64, cut: f64) -> BezPath {
    let c = cut.min(w * 0.45).min(h * 0.45).max(0.0);
    let mut p = BezPath::new();
    p.move_to((x, y));
    p.line_to((x + w - c, y));
    p.line_to((x + w, y + c));
    p.line_to((x + w, y + h));
    p.line_to((x + c, y + h));
    p.line_to((x, y + h - c));
    p.close_path();
    p
}

/// Paints a machined smoked-asphalt chamfered plate with 4% 2px CRT scanlines and 1px directional bevels.
#[allow(clippy::too_many_arguments)]
pub fn draw_chamfered_plate<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    cut: f64,
    bg: Color,
    bevel_hi: Color,
    bevel_lo: Color,
    with_scanlines: bool,
) {
    let poly = chamfer_path(x, y, w, h, cut);
    painter.fill(&poly, bg).draw();

    if with_scanlines && h >= 10.0 {
        painter.with_fill_clip(&poly, |painter| {
            draw_scanlines(painter, Rect::new(x, y, x + w, y + h), 5);
        });
    }

    let c = cut.min(w * 0.45).min(h * 0.45).max(0.0);
    // Top + left + upper-right chamfer highlight bevel
    let mut hi = BezPath::new();
    hi.move_to((x, y + h - c));
    hi.line_to((x, y));
    hi.line_to((x + w - c, y));
    hi.line_to((x + w, y + c));
    painter.stroke(&hi, &Stroke::new(1.0), bevel_hi).draw();

    // Bottom + right + lower-left chamfer shadow bevel
    let mut lo = BezPath::new();
    lo.move_to((x + w, y + c));
    lo.line_to((x + w, y + h));
    lo.line_to((x + c, y + h));
    lo.line_to((x, y + h - c));
    painter.stroke(&lo, &Stroke::new(1.0), bevel_lo).draw();
}

/// Draws subtle horizontal CRT scanlines over an arbitrary rect.
pub fn draw_scanlines<S: PaintSink + ?Sized>(
    painter: &mut Painter<'_, S>,
    rect: Rect,
    alpha_u8: u8,
) {
    let scan_c = Color::from_rgba8(255, 255, 255, alpha_u8);
    let mut sy = rect.y0 + 1.0;
    while sy < rect.y1 {
        painter
            .fill(Rect::new(rect.x0, sy, rect.x1, sy + 1.0), scan_c)
            .draw();
        sy += 3.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_scenario_titles_maps_raw_slugs_and_trailing_underscores() {
        assert_eq!(
            sanitize_scenario_title("susp_twist_ditch_10"),
            "Twist Ditch — 10 km/h"
        );
        assert_eq!(
            sanitize_scenario_title("low_speed_120mm_kerb"),
            "120mm Kerb Climb"
        );
        assert_eq!(sanitize_scenario_title("skidpad_r40"), "Skidpad R=40m");
        assert_eq!(
            sanitize_scenario_title("Proving Ground_"),
            "Proving Ground"
        );
    }

    #[test]
    fn clean_catalog_parts_deduplicates_tags_and_double_years() {
        let (yr, model) = clean_catalog_parts("GT4", "1966", "[GT4] AC Cars 427 S/C '66 (1966)");
        assert_eq!(yr, "1966");
        assert_eq!(model, "AC Cars 427 S/C");

        let (yr2, model2) = clean_catalog_parts("GT4", "2000", "2000 Ford Falcon XR8");
        assert_eq!(yr2, "2000");
        assert_eq!(model2, "Ford Falcon XR8");

        let (yr3, model3) = clean_catalog_parts("GT4", "2001", "Acura CL 3.2 Type-S '01");
        assert_eq!(yr3, "2001");
        assert_eq!(model3, "Acura CL 3.2 Type-S");
    }

    #[test]
    fn driver_names_replace_generic_bot_handles() {
        assert_eq!(display_driver_name("YOU"), "YOU");
        assert_eq!(display_driver_name("APEX"), "K. Yamauchi");
        assert_eq!(display_driver_name("VOLT"), "M. Rossi");
        assert_eq!(display_driver_name("NOVA"), "T. Vance");
    }
}
