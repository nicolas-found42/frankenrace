//! Continuous real-time Time-of-Day & Weather atmospheric model anchored to MC3
//! `global_lighting.gt` dawn, dusk, and midnight palettes.

use glam::Vec3;

#[derive(Debug, Clone, Copy)]
pub struct AtmosphereParams {
    pub sun_dir: Vec3,
    pub sun_color: Vec3,
    pub sun_intensity: f32,
    pub ambient_sky: Vec3,
    pub ambient_ground: Vec3,
    pub fog_color: Vec3,
    pub fog_density: f32,
    pub sky_zenith: Vec3,
    pub sky_horizon: Vec3,
    /// `0.0` = bright daylight, `1.0` = full night (drives streetlamps, `sb=3` neon, headlights, stars).
    pub night_factor: f32,
    pub bloom_strength: f32,
    pub bloom_threshold: f32,
    pub exposure: f32,
    pub wetness: f32,
    pub rain_intensity: f32,
}

fn lerp3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Evaluates continuous Time-of-Day (`hours` in `[0.0, 24.0)`) and weather (`wetness`, `rain`)
/// using physically-based sun elevation plus MC3 `global_lighting.gt` color anchors.
pub fn evaluate_atmosphere(
    time_of_day_hours: f32,
    wetness: f32,
    rain_intensity: f32,
    is_tokyo: bool,
) -> AtmosphereParams {
    let h = time_of_day_hours.rem_euclid(24.0);
    let wet = wetness.clamp(0.0, 1.0);
    let rain = rain_intensity.clamp(0.0, 1.0);

    // Sun arc: rises at 6:00, peaks at 12:30, sets at 19:00.
    // Cap peak elevation around ~46 deg (mid-latitude racing sun) so vehicles cast crisp,
    // unmistakable directional shadows across the track during daytime instead of straight down.
    let day_angle = ((h - 6.0) / 13.0) * std::f32::consts::PI;
    let sun_elev = day_angle.sin();
    let sun_azim = (h / 24.0) * std::f32::consts::TAU - 1.1;

    let night_factor = 1.0 - smoothstep(-0.14, 0.16, sun_elev);
    let twilight = smoothstep(-0.18, 0.02, sun_elev) * (1.0 - smoothstep(0.08, 0.36, sun_elev));

    // When sun is below horizon, directional light becomes cool moonlight overhead (matching MC3 midnight).
    let raw_sun_dir = if sun_elev > -0.05 {
        let clamped_elev = (sun_elev * 0.72).clamp(0.14, 0.74);
        let horiz = (1.0 - clamped_elev * clamped_elev).max(0.0).sqrt();
        Vec3::new(sun_azim.cos() * horiz, clamped_elev, sun_azim.sin() * horiz).normalize()
    } else {
        Vec3::new(-0.24, 0.88, -0.41).normalize()
    };

    // Anchors grounded in MC3 `global_lighting.gt`:
    // Dawn/Dusk warm sun: (0.955, 0.756, 0.416) / (0.930, 0.381, 0.242)
    // Midnight Tokyo moon: (0.480, 0.522, 0.650)
    let day_sun = Vec3::new(1.0, 0.96, 0.90);
    let dusk_sun = Vec3::new(0.98, 0.44, 0.22);
    let moon_col = Vec3::new(0.46, 0.54, 0.72);
    let mut sun_color = lerp3(day_sun, dusk_sun, twilight);
    sun_color = lerp3(sun_color, moon_col, night_factor);

    let clear_sun_intensity =
        lerp3(Vec3::splat(3.2), Vec3::splat(2.1), twilight).x * (1.0 - night_factor)
            + 0.42 * night_factor;
    let overcast_dim = 1.0 - 0.45 * rain.max(wet * 0.4);
    let sun_intensity = clear_sun_intensity * overcast_dim;

    // Sky zenith & horizon colors
    let day_zenith = Vec3::new(0.14, 0.36, 0.78);
    let day_horizon = Vec3::new(0.56, 0.74, 0.92);
    let dusk_zenith = Vec3::new(0.10, 0.14, 0.30);
    let dusk_horizon = Vec3::new(0.88, 0.38, 0.20);
    let night_zenith = if is_tokyo {
        Vec3::new(0.015, 0.022, 0.048)
    } else {
        Vec3::new(0.012, 0.018, 0.036)
    };
    let night_horizon = if is_tokyo {
        Vec3::new(0.065, 0.058, 0.105)
    } else {
        Vec3::new(0.038, 0.052, 0.075)
    };

    let mut sky_zenith = lerp3(lerp3(day_zenith, dusk_zenith, twilight), night_zenith, night_factor);
    let mut sky_horizon =
        lerp3(lerp3(day_horizon, dusk_horizon, twilight), night_horizon, night_factor);

    // Rain clouds desaturate and cool the sky & horizon
    let storm_col = lerp3(Vec3::new(0.24, 0.28, 0.34), Vec3::new(0.035, 0.048, 0.068), night_factor);
    sky_zenith = lerp3(sky_zenith, storm_col * 0.85, rain * 0.65);
    sky_horizon = lerp3(sky_horizon, storm_col * 1.1, rain * 0.70);

    let ambient_sky = lerp3(
        lerp3(Vec3::new(0.45, 0.56, 0.72), Vec3::new(0.32, 0.30, 0.48), twilight),
        Vec3::new(0.14, 0.18, 0.26),
        night_factor,
    );
    let ambient_ground = lerp3(
        Vec3::new(0.16, 0.17, 0.19),
        Vec3::new(0.05, 0.06, 0.08),
        night_factor,
    );

    let fog_color = lerp3(sky_horizon, storm_col, 0.25 + 0.45 * rain);
    let fog_density = 0.0014 + 0.0016 * night_factor + 0.0028 * rain;

    // Bloom ramps up gracefully at dusk/night for Tokyo neon, streetlamps, and brake lights
    let bloom_strength = 0.18 + 0.34 * night_factor + 0.14 * twilight;
    let bloom_threshold = 1.25 - 0.40 * night_factor;
    let exposure = 1.05 + 0.28 * night_factor;

    AtmosphereParams {
        sun_dir: raw_sun_dir,
        sun_color,
        sun_intensity,
        ambient_sky,
        ambient_ground,
        fog_color,
        fog_density,
        sky_zenith,
        sky_horizon,
        night_factor,
        bloom_strength,
        bloom_threshold,
        exposure,
        wetness: wet,
        rain_intensity: rain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuous_tod_transitions_smoothly_from_day_to_dusk_to_midnight() {
        let day = evaluate_atmosphere(13.0, 0.0, 0.0, true);
        let dusk = evaluate_atmosphere(18.8, 0.0, 0.0, true);
        let night = evaluate_atmosphere(23.5, 0.8, 0.7, true);
        assert!(day.night_factor < 0.05 && day.sun_intensity > 2.5);
        assert!(dusk.sun_color.x > dusk.sun_color.z, "dusk sun must be warm");
        assert!(night.night_factor > 0.95 && night.bloom_strength > day.bloom_strength);
    }
}
