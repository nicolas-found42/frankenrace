// Frankenrace Native Metal 3D PBR-Remastered HDR Shaders (WGSL — Milestone 2 Full Graph)
//
// Features:
//  - Live 256^2 x 6 Rgba16Float Dynamic Reflection Cubemap IBL around the player car
//  - 4-Cascade Texel-Snapped Directional Shadow Maps (2048^2 x 4 Depth32Float + 3x3 PCF)
//  - Procedural asphalt/concrete micro-grain normals + wet.frag GPU puddle reflections
//  - Dual-lobe automotive clearcoat + live cubemap reflections on paint, glass, chrome & wet roads
//  - Analytical grounding contact AO under every vehicle
//  - Clustered nearby streetlamps + twin headlamp spot cones + crimson brake-light road bounce
//  - 4-level Dual-Kawase HDR Bloom + AgX Punchy Filmic Tone Mapping + Vello HUD Composite

struct LightPoint {
    pos_radius: vec4<f32>,   // xyz = world pos (m), w = radius (m)
    color_int: vec4<f32>,    // rgb = linear color, w = intensity
}

struct SpotBeam {
    pos_range: vec4<f32>,    // xyz = world origin, w = range (m)
    dir_cos: vec4<f32>,      // xyz = unit forward, w = cos(outer_half_angle)
    color_int: vec4<f32>,    // rgb = linear color, w = intensity
}

struct CarShadowBox {
    pos_yaw: vec4<f32>,      // xyz = ground center (m), w = heading_rad
    half_ext: vec4<f32>,     // x = half_length, y = half_width, z = active (0/1), w = road_pitch_rad
}

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    csm_vp: array<mat4x4<f32>, 4>,
    csm_splits: vec4<f32>,      // far distances in meters for cascades 0..3
    camera_pos: vec4<f32>,      // xyz = eye, w = time_s
    sun_dir: vec4<f32>,         // xyz = to-sun unit dir, w = sun_intensity
    sun_color: vec4<f32>,       // rgb = linear sun color, w = night_factor
    ambient_sky: vec4<f32>,     // rgb = sky hemisphere, w = wetness
    ambient_ground: vec4<f32>,  // rgb = ground bounce, w = rain_intensity
    fog_color: vec4<f32>,       // rgb = fog color, w = fog_density
    sky_zenith: vec4<f32>,      // rgb = zenith, w = exposure
    sky_horizon: vec4<f32>,     // rgb = horizon, w = bloom_strength
    wet_bounds: vec4<f32>,      // xy = world min xz (m), zw = inv_span xz (1/m)
    post_params: vec4<f32>,     // x = bloom_threshold, y = active_lights, z = active_spots, w = has_wet_map
    env_params: vec4<f32>,      // x = env_cube_ready (0/1), y = showroom lighting, z = rendering_env_cube, w = active_car_shadows
    lights: array<LightPoint, 48>,
    spots: array<SpotBeam, 12>,
    car_ao: array<CarShadowBox, 12>,
    convoy: vec4<f32>,          // selected shadow index, wide shot weight, car height, reserved
}

struct CarUniforms {
    model: mat4x4<f32>,
    accent: vec4<f32>,      // rgb = linear paint override, w = brake_heat (0..1)
    flags: vec4<f32>,       // x = headlamp_on, y = braking, z = reverse, w = use_texture (0=proc, 1=tex, 2=tex+paint_override)
    custom: vec4<f32>,      // rgb = rim metallic tint, w = rim mode (-1=stock wheel, 0=body, 1=alloy tint, 2=wheel tint)
}

@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var shadow_tex: texture_depth_2d_array;
@group(0) @binding(2) var shadow_samp: sampler_comparison;
@group(0) @binding(3) var wet_tex: texture_2d<f32>;
@group(0) @binding(4) var linear_samp: sampler;
@group(0) @binding(5) var env_cube: texture_cube<f32>;

// Optional active albedo texture for world/car draw calls
@group(1) @binding(0) var albedo_tex: texture_2d<f32>;
@group(1) @binding(1) var albedo_samp: sampler;
@group(1) @binding(2) var car_normal_tex: texture_2d<f32>;
@group(1) @binding(3) var car_orm_tex: texture_2d<f32>;

// Per-car draw uniforms (dynamic offset)
@group(2) @binding(0) var<uniform> car_u: CarUniforms;

// Minimal uniform for shadow cascade / cubemap face passes (no texture conflicts!)
struct PassMatrixUniform {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    eye_pos: vec4<f32>,
}
@group(0) @binding(0) var<uniform> pass_u: PassMatrixUniform;

const PI: f32 = 3.14159265;

// ---- Fast procedural hash & value noise ----
fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm2(p: vec2<f32>) -> f32 {
    return 0.62 * value_noise(p) + 0.38 * value_noise(p * 2.13 + vec2<f32>(17.2, 9.4));
}

// ---- Atmospheric Rayleigh/Mie sky dome ----
fn eval_sky_radiance(dir: vec3<f32>, include_stars: bool) -> vec3<f32> {
    let d = normalize(dir);
    let up_t = clamp(d.y, 0.0, 1.0);
    let horizon_pow = pow(1.0 - up_t, 2.7);
    var col = mix(frame.sky_zenith.rgb, frame.sky_horizon.rgb, horizon_pow);

    if (d.y < 0.0) {
        let g_t = clamp(-d.y * 3.0, 0.0, 1.0);
        col = mix(frame.sky_horizon.rgb * 0.62, frame.ambient_ground.rgb, g_t);
    }

    let sun_d = normalize(frame.sun_dir.xyz);
    let cos_s = max(dot(d, sun_d), 0.0);
    let night = frame.sun_color.w;
    let mie = pow(cos_s, 14.0) * 0.45 * (1.0 - 0.65 * night) + pow(cos_s, 180.0) * 1.4;
    col += frame.sun_color.rgb * mie * (0.35 + 0.45 * frame.sun_dir.w);

    // Subtle high-altitude wispy clouds during daytime & twilight so clear skies never look flat
    if (d.y > 0.035 && night < 0.55) {
        let cloud_uv = d.xz / (d.y + 0.16) * 0.72 + vec2<f32>(frame.camera_pos.w * 0.0025, 0.0);
        let c1 = fbm2(cloud_uv * 1.15);
        let c2 = fbm2(cloud_uv * 2.6 + vec2<f32>(7.4, -3.1));
        let wisp = smoothstep(0.50, 0.84, c1 * 0.68 + c2 * 0.32) * smoothstep(0.035, 0.24, d.y) * (1.0 - smoothstep(0.65, 0.98, d.y));
        let day_w = 1.0 - smoothstep(0.18, 0.55, night);
        let cloud_col = mix(vec3<f32>(0.94, 0.96, 1.0), frame.sky_horizon.rgb * 1.15, smoothstep(0.0, 0.35, night));
        col = mix(col, cloud_col, wisp * 0.26 * day_w);
    }

    if (include_stars && cos_s > 0.9991 && d.y > -0.02) {
        let disc = smoothstep(0.9991, 0.99965, cos_s);
        let disc_boost = mix(12.0, 3.2, night);
        col += frame.sun_color.rgb * disc * disc_boost;
    }

    // Gate stars strictly to true night (zero salt-noise dots in peach/violet dusk skies!)
    if (include_stars && night > 0.72 && d.y > 0.08) {
        let night_vis = smoothstep(0.72, 0.95, night);
        let clear = 1.0 - frame.ambient_ground.w * 0.88;
        let p_sky = d.xz / (d.y + 0.22) * 115.0;
        let cell = floor(p_sky);
        let f_uv = fract(p_sky);
        let h1 = hash21(cell);
        if (h1 > 0.988) {
            let h2 = hash21(cell + vec2<f32>(37.1, 19.7));
            let h3 = hash21(cell + vec2<f32>(91.3, 53.9));
            let center = vec2<f32>(0.25 + 0.50 * h2, 0.25 + 0.50 * h3);
            let dist = length(f_uv - center);
            let star_rad = mix(0.08, 0.19, fract(h1 * 83.0));
            let core = smoothstep(star_rad, 0.0, dist);
            let mag = pow(fract(h1 * 31.7), 1.6);
            let twinkle = 0.72 + 0.28 * sin(frame.camera_pos.w * 2.1 + h1 * 120.0);
            let tint = mix(vec3<f32>(1.0, 0.90, 0.76), vec3<f32>(0.78, 0.88, 1.0), h2);
            col += tint * core * (0.28 + 1.05 * mag) * twinkle * night_vis * clear * smoothstep(0.08, 0.36, d.y);
        }
    }
    return col;
}

// ---- Live Dynamic Reflection Cubemap IBL lookup (roughness-filtered multi-tap, clamped HDR) ----
fn sample_env_ibl(dir: vec3<f32>, roughness: f32) -> vec3<f32> {
    let d = normalize(dir);
    let sky_fb = eval_sky_radiance(d, false);
    if (frame.env_params.x < 0.5 || frame.env_params.z > 0.5) {
        return sky_fb;
    }
    var cube_rad = textureSampleLevel(env_cube, linear_samp, d, 0.0).rgb;
    let spread = clamp(roughness * 0.22, 0.0, 0.18);
    if (spread > 0.015) {
        let up_ref = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(d.y) > 0.92);
        let t1 = normalize(cross(up_ref, d)) * spread;
        let t2 = cross(d, t1);
        cube_rad = cube_rad * 0.36
            + textureSampleLevel(env_cube, linear_samp, normalize(d + t1), 0.0).rgb * 0.16
            + textureSampleLevel(env_cube, linear_samp, normalize(d - t1), 0.0).rgb * 0.16
            + textureSampleLevel(env_cube, linear_samp, normalize(d + t2), 0.0).rgb * 0.16
            + textureSampleLevel(env_cube, linear_samp, normalize(d - t2), 0.0).rgb * 0.16;
    }
    cube_rad = min(cube_rad, vec3<f32>(2.8));
    // Blend smoothly with smooth sky as roughness increases so rough surfaces stay noise-free
    let sharp = clamp(1.0 - roughness * 0.92, 0.08, 0.88);
    return mix(sky_fb, cube_rad, sharp);
}

// ---- 4-Cascade Directional Shadow Map Sampling (3x3 PCF) ----
fn sample_csm_shadow(world_pos: vec3<f32>, n_dot_l: f32) -> f32 {
    let dist = length(world_pos - frame.camera_pos.xyz);
    var cascade = 3;
    if (dist < frame.csm_splits.x) {
        cascade = 0;
    } else if (dist < frame.csm_splits.y) {
        cascade = 1;
    } else if (dist < frame.csm_splits.z) {
        cascade = 2;
    }

    let lp = frame.csm_vp[cascade] * vec4<f32>(world_pos, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if (uv.x <= 0.01 || uv.x >= 0.99 || uv.y <= 0.01 || uv.y >= 0.99 || ndc.z <= 0.0 || ndc.z >= 1.0) {
        return 1.0;
    }
    let cascade_bias_scale = 1.0 + f32(cascade) * 0.55;
    let bias = max(0.00018, 0.00075 * (1.0 - n_dot_l)) * cascade_bias_scale;
    let depth_cmp = clamp(ndc.z - bias, 0.0, 1.0);
    let texel = 1.0 / 2048.0;
    var acc = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            acc += textureSampleCompare(
                shadow_tex,
                shadow_samp,
                uv + vec2<f32>(f32(dx), f32(dy)) * texel,
                cascade,
                depth_cmp,
            );
        }
    }
    return acc / 9.0;
}

// ---- Analytical grounding contact AO under every vehicle (tight underbody + wheel pockets) ----
fn eval_car_contact_ao(world_pos: vec3<f32>) -> f32 {
    let count = u32(frame.env_params.w);
    var ao = 1.0;
    for (var i = 0u; i < count; i++) {
        let box = frame.car_ao[i];
        if (box.half_ext.z < 0.5) {
            continue;
        }
        let rel = world_pos.xz - box.pos_yaw.xz;
        let ca = cos(box.pos_yaw.w);
        let sa = sin(box.pos_yaw.w);
        let lx = rel.x * ca + rel.y * sa;
        let lz = -rel.x * sa + rel.y * ca;
        let local_ground_y = box.pos_yaw.y + lx * tan(clamp(box.half_ext.w, -0.75, 0.75));
        let dy = world_pos.y - local_ground_y;
        if (dy > 0.25 || dy < -0.45) {
            continue;
        }
        let above_fade = 1.0 - smoothstep(0.05, 0.25, dy);
        let below_fade = smoothstep(-0.45, -0.05, dy);
        let v_fade = select(below_fade, above_fade, dy >= 0.0);
        // Rounded-box signed distance to exact chassis footprint so bumper/wheel edges feel planted
        let rounding = select(0., min(0.38, box.half_ext.y * 0.5), frame.env_params.y > 1.5);
        let q = abs(vec2<f32>(lx, lz)) - vec2<f32>(box.half_ext.x * 0.96, box.half_ext.y * 0.94) + vec2<f32>(rounding);
        let outside_d = length(max(q, vec2<f32>(0.0)));
        let inside_d = min(max(q.x, q.y), 0.0);
        let sdf = outside_d + inside_d - rounding;
        if (sdf < 0.65) {
            let core = (1.0 - smoothstep(-0.12, 0.22, sdf)) * 0.86;
            let penumbra = (1.0 - smoothstep(0.0, 0.62, sdf)) * 0.42;
            let shadow_f = max(core, penumbra) * v_fade;
            ao = min(ao, 1.0 - shadow_f);
        }
    }
    return clamp(ao, 0.12, 1.0);
}

// ---- Dual-normal PBR GGX + Kelemen Clearcoat BRDF for vehicles ----
fn eval_car_pbr_direct(
    n_base: vec3<f32>,
    n_coat: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    clearcoat: f32,
) -> vec3<f32> {
    let ndl_base = max(dot(n_base, l), 0.0);
    let ndl_coat = max(dot(n_coat, l), 0.0);
    if (ndl_base <= 0.0 && ndl_coat <= 0.0) {
        return vec3<f32>(0.0);
    }
    let ndv_base = max(dot(n_base, v), 0.001);
    let h = normalize(v + l);
    let vdh = max(dot(v, h), 0.0);

    var cc_spec = 0.0;
    var base_atten = 1.0;
    if (clearcoat > 0.01) {
        let cc_f = 0.04 + 0.96 * pow(1.0 - vdh, 5.0);
        base_atten = 1.0 - cc_f * clamp(clearcoat, 0.0, 1.0);
        if (ndl_coat > 0.0) {
            let ndh_c = max(dot(n_coat, h), 0.0);
            let cc_a2 = 0.0045;
            let cc_d_den = ndh_c * ndh_c * (cc_a2 - 1.0) + 1.0;
            let cc_d = cc_a2 / (PI * cc_d_den * cc_d_den + 1e-5);
            cc_spec = min(cc_d * cc_f * clearcoat * 0.34, 5.2) * ndl_coat;
        }
    }

    var out_c = vec3<f32>(cc_spec);
    if (ndl_base > 0.0) {
        let ndh_b = max(dot(n_base, h), 0.0);
        let r = clamp(roughness, 0.045, 1.0);
        let a = r * r;
        let a2 = a * a;
        let denom = ndh_b * ndh_b * (a2 - 1.0) + 1.0;
        let d_ggx = a2 / (PI * denom * denom + 1e-5);

        let k = (r + 1.0) * (r + 1.0) * 0.125;
        let gv = ndv_base / (ndv_base * (1.0 - k) + k);
        let gl = ndl_base / (ndl_base * (1.0 - k) + k);
        let g_vis = gv * gl;

        let f0 = mix(vec3<f32>(0.04), albedo, metallic);
        let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vdh, 5.0);
        let spec = min((d_ggx * g_vis) * fresnel / (4.0 * ndv_base * ndl_base + 1e-4), vec3<f32>(6.0));
        let kd = (vec3<f32>(1.0) - fresnel) * (1.0 - metallic);
        out_c += (kd * albedo / PI + spec) * ndl_base * base_atten;
    }
    return out_c;
}

// ---- PBR GGX + Dual-Lobe Clearcoat BRDF ----
fn eval_pbr_direct(
    n: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    clearcoat: f32,
) -> vec3<f32> {
    let ndl = max(dot(n, l), 0.0);
    if (ndl <= 0.0) {
        return vec3<f32>(0.0);
    }
    let ndv = max(dot(n, v), 0.001);
    let h = normalize(v + l);
    let ndh = max(dot(n, h), 0.0);
    let vdh = max(dot(v, h), 0.0);

    let r = clamp(roughness, 0.045, 1.0);
    let a = r * r;
    let a2 = a * a;
    let denom = ndh * ndh * (a2 - 1.0) + 1.0;
    let d_ggx = a2 / (PI * denom * denom + 1e-5);

    let k = (r + 1.0) * (r + 1.0) * 0.125;
    let gv = ndv / (ndv * (1.0 - k) + k);
    let gl = ndl / (ndl * (1.0 - k) + k);
    let g_vis = gv * gl;

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vdh, 5.0);

    let spec = min((d_ggx * g_vis) * fresnel / (4.0 * ndv * ndl + 1e-4), vec3<f32>(6.0));
    let kd = (vec3<f32>(1.0) - fresnel) * (1.0 - metallic);
    var out_c = (kd * albedo / PI + spec) * ndl;

    if (clearcoat > 0.01) {
        let cc_a2 = 0.0085;
        let cc_d_den = ndh * ndh * (cc_a2 - 1.0) + 1.0;
        let cc_d = cc_a2 / (PI * cc_d_den * cc_d_den + 1e-5);
        let cc_f = 0.04 + 0.96 * pow(1.0 - vdh, 5.0);
        out_c += vec3<f32>(min(cc_d * cc_f * clearcoat * 0.28, 4.5)) * ndl;
    }
    return out_c;
}

fn eval_dynamic_lights(
    world_pos: vec3<f32>,
    n: vec3<f32>,
    v: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    clearcoat: f32,
) -> vec3<f32> {
    var total = vec3<f32>(0.0);
    let n_lights = u32(frame.post_params.y);
    for (var i = 0u; i < n_lights; i++) {
        let lp = frame.lights[i];
        let to_l = lp.pos_radius.xyz - world_pos;
        let dist2 = dot(to_l, to_l);
        let rad = lp.pos_radius.w;
        if (dist2 < rad * rad) {
            let dist = sqrt(max(dist2, 0.04));
            let atten = pow(clamp(1.0 - dist / rad, 0.0, 1.0), 2.0) / (1.0 + 0.022 * dist2);
            let l = to_l / dist;
            total += eval_pbr_direct(n, v, l, albedo, metallic, roughness, clearcoat)
                * lp.color_int.rgb * lp.color_int.w * atten * 6.5;
        }
    }
    let n_spots = u32(frame.post_params.z);
    for (var i = 0u; i < n_spots; i++) {
        let sp = frame.spots[i];
        let to_p = world_pos - sp.pos_range.xyz;
        let dist2 = dot(to_p, to_p);
        let range = sp.pos_range.w;
        if (dist2 < range * range && dist2 > 0.04) {
            let dist = sqrt(dist2);
            let dir_to_p = to_p / dist;
            let cone = dot(dir_to_p, sp.dir_cos.xyz);
            let spot_f = smoothstep(sp.dir_cos.w, sp.dir_cos.w + 0.28, cone);
            if (spot_f > 0.001) {
                let atten = pow(clamp(1.0 - dist / range, 0.0, 1.0), 1.5) * spot_f / (1.0 + 0.014 * dist2);
                let l = -dir_to_p;
                let direct_s = eval_pbr_direct(n, v, l, albedo, metallic, roughness, clearcoat);
                // Grazing-angle road scatter floor ensures headlamps visibly illuminate even dark wet asphalt
                let road_wrap = max(dot(n, l), 0.28 * smoothstep(-0.10, 0.22, dot(n, l))) * step(0.55, n.y);
                let road_albedo = max(albedo, vec3<f32>(0.095));
                let road_bounce = (road_albedo / PI) * road_wrap * 1.15;
                total += (direct_s + road_bounce) * sp.color_int.rgb * sp.color_int.w * atten * 3.4;
            }
        }
    }
    return total;
}

fn apply_fog(color: vec3<f32>, world_pos: vec3<f32>) -> vec3<f32> {
    let dist = length(world_pos - frame.camera_pos.xyz);
    let height_scale = exp(-max(world_pos.y - 2.0, 0.0) * 0.012);
    let fog_f = 1.0 - exp(-dist * frame.fog_color.w * (0.55 + 0.45 * height_scale));
    return mix(color, frame.fog_color.rgb, clamp(fog_f, 0.0, 0.90));
}

// ============================================================================
// 1. SKY DOME PASS
// ============================================================================
struct FullscreenOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> FullscreenOut {
    let x = f32((vid & 1u) * 2u) * 2.0 - 1.0;
    let y = f32((vid & 2u)) * 2.0 - 1.0;
    var out: FullscreenOut;
    out.pos = vec4<f32>(x, y, 0.9999, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

// Procedural cyclorama. Use the same camera ray for the background
// and the floor behind a reflected vehicle, including contact shadows.
fn studio(ray: vec3<f32>) -> vec3<f32> {
    let eye = frame.camera_pos.xyz;
    let floor_p = eye + ray * (-eye.y / min(-0.00001, ray.y));
    let p = floor_p.xz;
    // Widen the pool of light along with the camera to ground the outer cars.
    let wide = frame.convoy.y;
    let scale = mix(1.0, max(1.0, length(eye) / 8.3), wide);
    let radius = length(p) / scale;
    let angle = atan2(ray.z, ray.x);
    let steel = vec3<f32>(0.087, 0.121, 0.185);
    let lamp = vec3<f32>(0.53, 0.79, 1.0);
    let intensity = 0.68 + 0.32 * cos(4.0 * angle + 2.8);
    let height = ray.y + eye.y / 16.0;
    let panels = abs(fract(angle * 13.0) - 0.5);
    let edge = 1.0 - smoothstep(0.0, 0.007, panels);
    let wash = exp(-abs(height * 5.8)) * intensity;
    let strip = abs(height - 0.021);
    let wall = steel * (0.032 + wash * 0.69) * (1.0 - edge * 0.32)
        + lamp * (exp(-strip * 400.0) * 0.46 + exp(-strip * 28.0) * 0.08) * intensity;
    let ellipse = p * vec2<f32>(0.24, 0.36) / scale;
    let pool = 0.62 * exp(-dot(ellipse, ellipse));
    let ao = eval_car_contact_ao(floor_p);
    let mirror = 0.07 * exp(-abs(radius - 8.0) * 0.46) * intensity;
    let border = abs(radius - 3.72);
    let band = (1.0 - smoothstep(0.004, 0.014, border)) * 0.23;
    let tick = abs(fract(atan2(p.x, p.y) * 22.9183) - 0.5);
    let ticks = (1.0 - smoothstep(0.0, 0.012, tick))
        * (1.0 - smoothstep(0.04, 0.05, border)) * 0.54;
    var marker = vec3<f32>(0.0);
    if wide > 0.001 {
        let chosen = frame.car_ao[u32(frame.convoy.x)];
        let delta = p - chosen.pos_yaw.xz;
        let q = abs(delta) - chosen.half_ext.xy - vec2<f32>(0.06, 0.10);
        let line = abs(length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - 0.18);
        let glow = exp(-line * 28.0 / sqrt(scale)) * 0.85 + exp(-line * 5.0) * 0.2;
        marker = vec3<f32>(0.74, 1.0, 0.11) * wide * glow;
    }
    let deck = (band + ticks) * (1.0 - wide);
    let ground = (steel * (pool * 2.0 + 0.15 + deck) + lamp * mirror + marker) * ao * ao;
    let background = mix(ground, wall, smoothstep(8.0, 16.0, radius));
    if wide < 0.35 { return background; }

    // A down chevron stays legible when the floor outline is edge-on.
    let center = frame.car_ao[u32(frame.convoy.x)].pos_yaw.xyz;
    let pointer = center + vec3<f32>(0.0, frame.convoy.z + 0.46, 0.0);
    let axis = normalize(pointer - eye);
    let right = normalize(cross(axis, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(right, axis);
    let uv = vec2<f32>(dot(ray, right), dot(ray, up));
    let mask = max(abs(uv.x) - 0.009, abs(uv.y - 0.65 * abs(uv.x)) - 0.0025);
    let alpha = (1.0 - smoothstep(-0.0005, 0.0005, mask)) * smoothstep(0.35, 0.88, wide);
    return mix(background, vec3<f32>(1.7, 2.5, 0.05), alpha);
}

@fragment
fn fs_sky(in: FullscreenOut) -> @location(0) vec4<f32> {
    let ndc = vec4<f32>(in.uv.x * 2.0 - 1.0, (1.0 - in.uv.y) * 2.0 - 1.0, 1.0, 1.0);
    let wp = frame.inv_view_proj * ndc;
    let dir = normalize(wp.xyz / wp.w - frame.camera_pos.xyz);
    if frame.env_params.y > 1.5 {
        return vec4<f32>(studio(dir), 1.);
    }
    let show_stars = frame.env_params.z < 0.5;
    return vec4<f32>(eval_sky_radiance(dir, show_stars), 1.0);
}

// ============================================================================
// 2. 4-CASCADE SHADOW MAP DEPTH PASSES (uses pass_u with zero texture conflicts)
// ============================================================================
struct WorldVertIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) tex_idx: u32,
    @location(5) flags: u32,
}

struct CarVertIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) material_kind: u32,
    @location(5) tex_idx: u32,
    @location(6) clearcoat: f32,
    @location(7) tangent: vec4<f32>,
}

@vertex
fn vs_shadow_world(v: WorldVertIn) -> @builtin(position) vec4<f32> {
    return pass_u.view_proj * vec4<f32>(v.pos, 1.0);
}

@vertex
fn vs_shadow_car(v: CarVertIn) -> @builtin(position) vec4<f32> {
    let wp = car_u.model * vec4<f32>(v.pos, 1.0);
    return pass_u.view_proj * wp;
}

// ============================================================================
// 3. LIVE 256x256x6 CUBEMAP REFLECTION PASS (fast emissive + textured city!)
// ============================================================================
struct EnvVertOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) @interpolate(flat) flags: u32,
    @location(5) @interpolate(flat) tex_idx: u32,
}

@vertex
fn vs_env_world(v: WorldVertIn) -> EnvVertOut {
    var out: EnvVertOut;
    out.clip_pos = pass_u.view_proj * vec4<f32>(v.pos, 1.0);
    out.world_pos = v.pos;
    out.world_normal = normalize(v.normal);
    out.uv = v.uv;
    out.color = v.color;
    out.flags = v.flags;
    out.tex_idx = v.tex_idx;
    return out;
}

@fragment
fn fs_env_sky(in: FullscreenOut) -> @location(0) vec4<f32> {
    let ndc = vec4<f32>(in.uv.x * 2.0 - 1.0, (1.0 - in.uv.y) * 2.0 - 1.0, 1.0, 1.0);
    let wp = pass_u.inv_view_proj * ndc;
    let dir = normalize(wp.xyz / wp.w - pass_u.eye_pos.xyz);
    let night = pass_u.eye_pos.w;
    let up_t = clamp(dir.y, 0.0, 1.0);
    let dusk = sin(clamp(night, 0.0, 1.0) * PI);
    let zen = mix(mix(vec3<f32>(0.12, 0.34, 0.76), vec3<f32>(0.10, 0.14, 0.30), dusk), vec3<f32>(0.008, 0.012, 0.028), night);
    let hor = mix(mix(vec3<f32>(0.54, 0.68, 0.84), vec3<f32>(0.85, 0.38, 0.22), dusk), vec3<f32>(0.032, 0.028, 0.056), night);
    return vec4<f32>(mix(zen, hor, pow(1.0 - up_t, 2.5)), 1.0);
}

@fragment
fn fs_env_world(in: EnvVertOut) -> @location(0) vec4<f32> {
    let bucket = in.flags & 7u;
    let has_spec_alpha = (in.flags & 16u) != 0u;
    let explicit_cutout = (in.flags & 64u) != 0u;
    var albedo = pow(in.color.rgb, vec3<f32>(2.2));
    var alpha = in.color.a;
    if (in.tex_idx != 0xFFFFFFFFu) {
        let tex_s = textureSample(albedo_tex, albedo_samp, in.uv);
        albedo *= pow(tex_s.rgb, vec3<f32>(2.2));
        if (!has_spec_alpha) {
            alpha *= tex_s.a;
        }
    }
    if ((bucket == 4u || explicit_cutout) && !has_spec_alpha && alpha < 0.42) {
        discard;
    }
    let night = pass_u.eye_pos.w;
    if (bucket == 3u) {
        let neon = min(albedo * mix(1.0, 2.4, night), vec3<f32>(2.8));
        return vec4<f32>(neon, alpha);
    }
    let n = normalize(in.world_normal);
    let hemi = n.y * 0.5 + 0.5;
    let light_lvl = mix(mix(0.28, 1.05, hemi), mix(0.05, 0.16, hemi), night);
    return vec4<f32>(min(albedo * light_lvl, vec3<f32>(2.8)), alpha);
}

// ============================================================================
// 4. WORLD PBR PASS
// ============================================================================
struct WorldVertOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) @interpolate(flat) flags: u32,
    @location(5) @interpolate(flat) tex_idx: u32,
}

@vertex
fn vs_world(v: WorldVertIn) -> WorldVertOut {
    var out: WorldVertOut;
    out.clip_pos = frame.view_proj * vec4<f32>(v.pos, 1.0);
    out.world_pos = v.pos;
    out.world_normal = normalize(v.normal);
    out.uv = v.uv;
    out.color = v.color;
    out.flags = v.flags;
    out.tex_idx = v.tex_idx;
    return out;
}

@fragment
fn fs_world(in: WorldVertOut) -> @location(0) vec4<f32> {
    let bucket = in.flags & 7u;
    let has_spec_alpha = (in.flags & 16u) != 0u;
    let explicit_cutout = (in.flags & 64u) != 0u;
    var albedo = pow(in.color.rgb, vec3<f32>(2.2));
    var alpha = in.color.a;
    var spec_mask = 0.0;

    if (in.tex_idx != 0xFFFFFFFFu) {
        let tex_s = textureSample(albedo_tex, albedo_samp, in.uv);
        albedo *= pow(tex_s.rgb, vec3<f32>(2.2));
        if (has_spec_alpha) {
            spec_mask = tex_s.a;
        } else {
            alpha *= tex_s.a;
        }
    }

    // Alpha cutout foliage & overhead wires (`sb=4` or `0x7A1FC8`, never opaque `0x7A1EF8` glass!)
    if ((bucket == 4u || explicit_cutout) && !has_spec_alpha && alpha < 0.42) {
        discard;
    }

    // Additive neon / glowing billboards (`sb=3`) — luminance-clamped to prevent white tower bloom blowouts
    if (bucket == 3u) {
        let night = frame.sun_color.w;
        let boost = mix(0.45, 1.35, night);
        let raw_e = albedo * boost;
        let luma_e = dot(raw_e, vec3<f32>(0.2126, 0.7152, 0.0722));
        let max_luma = mix(0.60, 1.42, night);
        let emissive = raw_e * (min(luma_e, max_luma) / max(luma_e, 1e-4));
        return vec4<f32>(apply_fog(emissive, in.world_pos), alpha);
    }

    var n = normalize(in.world_normal);
    let v = normalize(frame.camera_pos.xyz - in.world_pos);
    var roughness = 0.84;
    var metallic = 0.0;
    var clearcoat = spec_mask * 0.75;

    // Roadbed (`bucket == 1`): micro-grain asphalt + cohesive damp sheen (no cellular puddle blotches)
    if (bucket == 1u) {
        if (n.y < 0.0) {
            n = -n;
        }
        let grain_hi = value_noise(in.world_pos.xz * 12.0) - 0.5;
        let grain_lo = fbm2(in.world_pos.xz * 0.35) - 0.5;
        albedo *= (0.93 + 0.10 * grain_lo + 0.05 * grain_hi);
        n = normalize(n + vec3<f32>(grain_hi * 0.018, 0.0, grain_lo * 0.008));
        roughness = clamp(0.78 + 0.10 * grain_lo, 0.45, 0.92);

        var local_wet = frame.ambient_sky.w;
        if (frame.post_params.w > 0.5) {
            let wuv = (in.world_pos.xz - frame.wet_bounds.xy) * frame.wet_bounds.zw;
            if (wuv.x >= 0.0 && wuv.x <= 1.0 && wuv.y >= 0.0 && wuv.y <= 1.0) {
                let wet_s = textureSample(wet_tex, linear_samp, wuv);
                local_wet = mix(local_wet * 0.88, max(local_wet * 0.80, wet_s.a * 0.90), 0.25);
            }
        }
        if (local_wet > 0.02) {
            let p_lo = value_noise(in.world_pos.xz * 0.022);
            let p_mid = value_noise(in.world_pos.xz * 0.065 + vec2<f32>(11.3, 4.7));
            let puddle_n = 0.65 * p_lo + 0.35 * p_mid;
            let puddle = mix(0.45, 0.85, smoothstep(0.18, 0.84, puddle_n)) * local_wet;
            albedo *= mix(1.0, 0.62, clamp(local_wet * 0.58 + puddle * 0.14, 0.0, 0.72));
            // Cohesive satin-wet tarmac (roughness 0.24..0.40) and subtle clearcoat so reflections stay silky, never blotchy
            let damp_rough = mix(roughness, 0.40, clamp(local_wet * 0.85, 0.0, 0.88));
            roughness = mix(damp_rough, 0.24, clamp(puddle * 0.72, 0.0, 0.76));
            clearcoat = max(clearcoat, local_wet * 0.20 + puddle * 0.14);
            n = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), clamp(local_wet * 0.92, 0.0, 0.96)));
        }
    } else if (bucket == 5u) {
        // Animated reflective water (`0x7A1F58`)
        let t = frame.camera_pos.w;
        let w1 = value_noise(in.world_pos.xz * 0.35 + vec2<f32>(t * 0.45, t * 0.25)) - 0.5;
        let w2 = value_noise(in.world_pos.xz * 0.85 - vec2<f32>(t * 0.35, -t * 0.4)) - 0.5;
        n = normalize(vec3<f32>((w1 + w2) * 0.14, 1.0, (w1 - w2) * 0.14));
        albedo = vec3<f32>(0.02, 0.06, 0.11);
        roughness = 0.08;
        clearcoat = 1.0;
    } else {
        let det = fbm2(in.world_pos.xz * 0.28 + in.world_pos.yy * 0.4) - 0.5;
        let macro_det = fbm2(in.world_pos.xz * 0.042 + vec2<f32>(3.7, 8.2)) - 0.5;
        let terrain_boost = select(0.0, 0.16 * macro_det, bucket == 0u && n.y > 0.55);
        albedo *= (0.94 + 0.12 * det + terrain_boost);
        if (has_spec_alpha) {
            roughness = mix(0.82, 0.22, spec_mask);
            metallic = spec_mask * 0.24;
        }
        // Damp curb/sidewalk specular anti-aliasing so wet edges never firefly at grazing angles
        let curb_wet = frame.ambient_sky.w;
        if (curb_wet > 0.1 && n.y > 0.6) {
            roughness = max(roughness, 0.34);
            clearcoat = min(clearcoat, 0.28);
        }
    }

    let sun_l = normalize(frame.sun_dir.xyz);
    let ndl = max(dot(n, sun_l), 0.0);
    let shadow = select(1.0, sample_csm_shadow(in.world_pos + n * 0.02, ndl), ndl > 0.001);
    let car_ao = eval_car_contact_ao(in.world_pos);

    var lit = eval_pbr_direct(n, v, sun_l, albedo, metallic, roughness, clearcoat)
        * frame.sun_color.rgb * frame.sun_dir.w * shadow * mix(0.30, 1.0, car_ao);

    let hemi = n.y * 0.5 + 0.5;
    let amb = mix(frame.ambient_ground.rgb, frame.ambient_sky.rgb, hemi);
    lit += albedo * amb * (1.0 - metallic * 0.7) * 0.56 * car_ao;

    // Live cubemap + sky reflection on wet puddles, water, and specular skyscraper glass!
    let refl = reflect(-v, n);
    let ndv_w = max(dot(n, v), 0.05);
    let fres = 0.04 + 0.72 * pow(1.0 - ndv_w, 4.5);
    let env_spec = sample_env_ibl(refl, roughness) * fres * (1.0 - roughness * 0.85)
        * (0.14 + 0.36 * clearcoat) * (car_ao * car_ao) * mix(0.45, 1.0, shadow);
    lit += min(env_spec, vec3<f32>(1.8));

    lit += eval_dynamic_lights(in.world_pos, n, v, albedo, metallic, roughness, clearcoat) * car_ao;

    if (frame.env_params.y > 0.5) {
        // A pool of light anchored to the parked vehicle. Preserve contact shadows.
        let radius = length(in.world_pos.xz * vec2<f32>(0.72, 1.0));
        let pool = (1.0 - smoothstep(1.0, 4.8, radius)) * max(n.y, 0.0);
        lit += vec3<f32>(0.13, 0.16, 0.24) * pool * car_ao * car_ao;
    }
    return vec4<f32>(apply_fog(lit, in.world_pos), alpha);
}

// ============================================================================
// 5. VEHICLE PBR + DUAL-LOBE CLEARCOAT + LIVE CUBEMAP IBL PASS
// ============================================================================
struct CarVertOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) @interpolate(flat) mat_kind: u32,
    @location(5) clearcoat: f32,
    @location(6) world_tangent: vec4<f32>,
    @location(7) local_pos: vec3<f32>,
    @location(8) @interpolate(flat) mirrored: u32,
}

@vertex
fn vs_car(v: CarVertIn, @builtin(instance_index) inst: u32) -> CarVertOut {
    var out: CarVertOut;
    let wp = car_u.model * vec4<f32>(v.pos, 1.0);
    // Only Studio submits a second instance, mirrored through the floor.
    out.mirrored = inst;
    var projected = wp;
    if inst > 0u { projected.y = -wp.y; }
    out.clip_pos = frame.view_proj * projected;
    out.world_pos = wp.xyz;
    let wn = (car_u.model * vec4<f32>(v.normal, 0.0)).xyz;
    out.world_normal = normalize(wn);
    let raw_wt = (car_u.model * vec4<f32>(v.tangent.xyz, 0.0)).xyz;
    let wt_len = length(raw_wt);
    out.world_tangent = vec4<f32>(
        select(vec3<f32>(1.0, 0.0, 0.0), raw_wt / max(wt_len, 1e-5), wt_len > 1e-4),
        v.tangent.w
    );
    out.uv = v.uv;
    out.color = v.color;
    out.mat_kind = v.material_kind;
    out.clearcoat = v.clearcoat;
    out.local_pos = v.pos;
    return out;
}

// Reflect long overhead panels and two side strips in the clear coat.
// Intersection in stage space keeps each highlight fixed to a light as the camera orbits.
fn studio_lights(p: vec3<f32>, ray: vec3<f32>, blur: f32) -> vec3<f32> {
    let top = p.xz + ray.xz * (4.2 - p.y) / max(0.001, ray.y);
    let u = abs(abs(top.y) - 1.85);
    let ceiling = (1.0 - smoothstep(0.14, 0.19 + blur, u))
        * (1.0 - smoothstep(3.8, 4.2 + blur, abs(top.x))) * step(0.0, ray.y);
    let flank = p.xy + ray.xy * (4.0 - sign(ray.z) * p.z) / max(0.001, abs(ray.z));
    let side = (1.0 - smoothstep(0.17, 0.25 + blur, abs(flank.y - 2.55)))
        * (1.0 - smoothstep(3.4, 3.8 + blur, abs(flank.x)));
    return vec3<f32>(3.55, 3.5, 3.4) * ceiling + vec3<f32>(2.7, 3.2, 4.0) * side;
}

const STRICT_ALPHA_CUTOFF: f32 = 0.48;

// Reviewed windscreens and lamp covers share this pass. The opaque trim has
// already written depth in fs_car. Blend only the side facing the eye.
@fragment
fn fs_pane(in: CarVertOut) -> @location(0) vec4<f32> {
    let tex = textureSample(albedo_tex, albedo_samp, in.uv);
    let v = normalize(frame.camera_pos.xyz - in.world_pos);
    let n = normalize(in.world_normal);
    let ndv = dot(n, v);
    if (tex.a >= STRICT_ALPHA_CUTOFF || ndv <= 0.0) {
        discard;
    }
    // Approximate both air/glass interfaces at normal incidence. Use the
    // authored opacity for absorption, leaving the cabin and road visible.
    let f = 0.08 + 0.92 * pow(1.0 - clamp(ndv, 0.0, 1.0), 5.0);
    let alpha = f + (1.0 - f) * tex.a * 0.71;
    var env = sample_env_ibl(reflect(-v, n), 0.04);
    if (frame.env_params.y > 0.5) {
        env += studio_lights(in.world_pos, reflect(-v, n), 0.12);
    }
    // Straight-alpha blending multiplies the reflected radiance by alpha.
    return vec4<f32>(apply_fog(env * f / alpha, in.world_pos), alpha);
}

@fragment
fn fs_car(in: CarVertOut) -> @location(0) vec4<f32> {
    var n_coat = normalize(in.world_normal);
    let v = normalize(frame.camera_pos.xyz - in.world_pos);
    // Double-sided donor car meshes (e.g. GT1 RX-7 wheel hubs) can carry inward-pointing normals;
    // align with view hemisphere so Fresnel never spikes to 1.0 pure white on tire faces.
    if (dot(n_coat, v) < 0.0) {
        n_coat = -n_coat;
    }

    // Unconditional texture samples satisfy WGSL derivative uniformity before branch selection
    let tex_s = textureSample(albedo_tex, albedo_samp, in.uv);
    let n_tex = textureSample(car_normal_tex, albedo_samp, in.uv).xyz * 2.0 - 1.0;
    let orm_s = textureSample(car_orm_tex, albedo_samp, in.uv);

    var n_base = n_coat;
    var tangent_x = vec3<f32>(1.0, 0.0, 0.0);
    var tangent_y = vec3<f32>(0.0, 0.0, 1.0);
    let t_proj = in.world_tangent.xyz - n_coat * dot(in.world_tangent.xyz, n_coat);
    let t_len = length(t_proj);
    if (t_len > 1e-4) {
        tangent_x = t_proj / t_len;
        tangent_y = cross(n_coat, tangent_x) * in.world_tangent.w;
        if (car_u.flags.w > 0.5 && in.mat_kind == 11u) {
            n_base = normalize(tangent_x * n_tex.x + tangent_y * n_tex.y + n_coat * max(n_tex.z, 0.12));
        }
    } else {
        let up_ref = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n_coat.y) > 0.9);
        tangent_x = normalize(cross(up_ref, n_coat));
        tangent_y = cross(n_coat, tangent_x);
    }

    var albedo = pow(in.color.rgb, vec3<f32>(2.2));
    let stock_wheel = car_u.custom.w < -0.5;
    var metallic = 0.1;
    var roughness = 0.30;
    var clearcoat = in.clearcoat;
    var emissive = vec3<f32>(0.0);
    var ao = 1.0;

    if (car_u.flags.w > 0.5 && in.mat_kind == 11u) {
        if (in.color.a < 0.35 && tex_s.a < STRICT_ALPHA_CUTOFF) {
            discard;
        }
        if (in.color.a < 0.75 && tex_s.a < 0.02) {
            discard;
        }
        // Suppress un-premultiplied RGB spikes on low-alpha UV borders without punching holes in GT4 bumpers
        var tex_rgb = tex_s.rgb;
        if (in.color.a >= 0.35 && in.color.a < 0.75 && tex_s.a < 0.35) {
            tex_rgb *= smoothstep(0.05, 0.35, tex_s.a);
        }
        // albedo_tex uses Rgba8UnormSrgb hardware sRGB->linear decoding; modulate by linearized vertex tint
        albedo = tex_rgb * pow(in.color.rgb, vec3<f32>(2.2));
        ao = clamp(orm_s.r, 0.35, 1.0);
        // Custom GT4 Paint0/accent override on clearcoat body panels (preserves panel seams & decals)
        if (car_u.flags.w > 1.5 && in.clearcoat > 0.72) {
            let luma = dot(albedo, vec3<f32>(0.299, 0.587, 0.114));
            let painted = car_u.accent.rgb * (0.45 + 0.95 * clamp(luma, 0.08, 1.0));
            albedo = mix(albedo, painted, 0.88);
            metallic = 0.38;
            roughness = 0.18;
        }
        // Custom Garage Rim metallic tint on textured wheel nodes (preserve black rubber tires!)
        if (car_u.custom.w > 1.5) {
            let luma = dot(albedo, vec3<f32>(0.299, 0.587, 0.114));
            if (luma > 0.08) {
                albedo = car_u.custom.rgb * (0.55 + 0.65 * clamp(luma, 0.1, 1.0));
                metallic = 0.90;
                roughness = 0.16;
                clearcoat = 0.65;
            }
        }
    }

    switch (in.mat_kind) {
        case 0u: { // Metallic Automotive Clearcoat Paint
            albedo = car_u.accent.rgb;
            metallic = 0.36;
            roughness = 0.22;
            clearcoat = max(clearcoat, 0.96);
        }
        case 1u: { // Tinted Windshield / Window Glass
            albedo = vec3<f32>(0.007, 0.010, 0.012);
            metallic = 0.05;
            roughness = 0.04;
            clearcoat = 1.0;
        }
        case 2u: { // Rubber Tire
            albedo = vec3<f32>(0.024, 0.025, 0.029);
            metallic = 0.0;
            roughness = 0.88;
            clearcoat = 0.0;
        }
        case 3u: { // Carbon / Matte Black Trim
            albedo = vec3<f32>(0.030, 0.033, 0.040);
            metallic = 0.12;
            roughness = 0.46;
            clearcoat = 0.25;
        }
        case 4u: { // Chrome / Exhaust Tips
            // Keep source metal tints on stock wheels. Exhaust chrome is separate.
            albedo = select(vec3<f32>(0.88, 0.90, 0.94), albedo, stock_wheel);
            metallic = 0.96;
            roughness = select(0.07, 0.11, stock_wheel);
            clearcoat = 0.5;
        }
        case 5u: { // Brushed Alloy Rim (with optional custom Garage rim finish)
            let alloy = select(vec3<f32>(0.74, 0.77, 0.82), albedo, stock_wheel);
            albedo = select(alloy, car_u.custom.rgb, car_u.custom.w > 0.5);
            metallic = 0.90;
            roughness = select(0.17, 0.20, stock_wheel);
            clearcoat = 0.55;
        }
        case 6u: { // Vented Brake Disc Rotor (glows hot orange-red under braking!)
            albedo = vec3<f32>(0.34, 0.36, 0.40);
            metallic = 0.85;
            roughness = 0.32;
            let heat = car_u.accent.w;
            if (heat > 0.12) {
                let glow = smoothstep(0.12, 0.95, heat);
                emissive = mix(vec3<f32>(1.8, 0.15, 0.02), vec3<f32>(6.0, 1.8, 0.25), glow) * glow;
            }
        }
        case 7u: { // Painted Brembo Caliper
            albedo = vec3<f32>(0.72, 0.04, 0.04);
            metallic = 0.25;
            roughness = 0.28;
            clearcoat = 0.8;
        }
        case 8u: { // Headlamps
            albedo = vec3<f32>(0.86, 0.89, 0.94);
            metallic = 0.25;
            roughness = 0.08;
            let hl = mix(0.18, 6.2, car_u.flags.x);
            emissive = vec3<f32>(1.0, 0.95, 0.84) * hl;
        }
        case 9u: { // Taillamps & Brake Lights
            albedo = vec3<f32>(0.42, 0.015, 0.02);
            roughness = 0.12;
            let tail_base = mix(0.12, 1.8, frame.sun_color.w);
            let brake_boost = car_u.flags.y * mix(2.2, 6.5, frame.sun_color.w);
            emissive = vec3<f32>(1.0, 0.04, 0.03) * (tail_base + brake_boost);
        }
        case 10u: { // Reverse Lamp
            albedo = vec3<f32>(0.85, 0.88, 0.92);
            roughness = 0.15;
            emissive = vec3<f32>(0.92, 0.96, 1.0) * (car_u.flags.z * 4.5);
        }
        case 12u: { // Textured headlamp reflector under a separate cover
            if (tex_s.a < STRICT_ALPHA_CUTOFF) {
                discard;
            }
            // The donor tile already contains dark baked lighting. Reduce its
            // contrast for the metal base but retain it on the luminous parts.
            let reflector = tex_s.rgb * albedo;
            albedo = sqrt(reflector);
            metallic = 0.58;
            roughness = 0.21;
            clearcoat = 0.08;
            // Approximate sky light inside the housing, then apply the same
            // night ramp and peak intensity as the solid headlamp material.
            let fill = dot(frame.ambient_sky.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            emissive = reflector * (vec3<f32>(fill) + vec3<f32>(1.0, 0.95, 0.84) * (6.2 * car_u.flags.x));
        }
        default: { // Textured GT4/MC3/GT1 livery & wheels (`11`)
            // Respect per-vertex clearcoat so textured rubber tires stay rich dark matte while painted panels stay glossy.
            let is_rubber_part = in.clearcoat < 0.14;
            let is_matte_part = in.clearcoat < 0.52;
            if (is_rubber_part) {
                metallic = 0.0;
                roughness = 0.88;
                clearcoat = 0.0;
            } else {
                metallic = select(0.24, 0.04, is_matte_part);
                roughness = select(0.25, 0.72, is_matte_part);
                clearcoat = select(clamp(in.clearcoat, 0.45, 0.85), in.clearcoat * 0.35, is_matte_part);
            }
            if (car_u.flags.w > 0.5) {
                let r_mult = mix(0.65, 1.35, orm_s.g);
                roughness = clamp(roughness * r_mult, 0.045, 0.98);
                metallic = clamp(metallic + orm_s.b * 0.35, 0.0, 0.96);
            }
        }
    }

    // Textured rim faces are often pre-lit. Preserve the baked hue and shadow
    // pattern, and let bright metal respond to the environment independently
    // of the dark tire and painted openings on the same atlas tile.
    if (stock_wheel && in.mat_kind == 11u && in.clearcoat >= 0.4) {
        let bright = max(albedo.r, max(albedo.g, albedo.b));
        let metal_mask = smoothstep(0.012, 0.12, bright);
        albedo *= 1.0 + (0.85 + 1.65 * (1.0 - smoothstep(0.035, 0.26, bright))) * metal_mask * (1.0 - bright);
        metallic = mix(0.02, 0.48, metal_mask);
        roughness = mix(0.81, 0.28, metal_mask);
        clearcoat = 0.32 * metal_mask;
    }

    // Distance-faded local-space metallic flake perturbation on base paint layer while clearcoat stays smooth
    if (in.mat_kind == 0u || (in.mat_kind == 11u && clearcoat > 0.65)) {
        let cam_dist = length(frame.camera_pos.xyz - in.world_pos);
        let flake_fade = 1.0 - smoothstep(4.0, 14.0, cam_dist);
        if (flake_fade > 0.01) {
            let fp = in.local_pos.xz * 260.0 + in.local_pos.yy * 180.0;
            let fx = hash21(floor(fp)) - 0.5;
            let fy = hash21(floor(fp + vec2<f32>(37.0, 91.0))) - 0.5;
            n_base = normalize(n_base + (tangent_x * fx + tangent_y * fy) * (0.036 * flake_fade));
        }
    }

    let sun_l = normalize(frame.sun_dir.xyz);
    let ndl = max(dot(n_coat, sun_l), max(dot(n_base, sun_l), 0.0));
    let shadow = select(1.0, sample_csm_shadow(in.world_pos + n_coat * 0.025, ndl), ndl > 0.001);

    // Vehicles fully receive environment shadows (e.g. overhead Laguna Seca bridge) with realistic darkening
    var lit = eval_car_pbr_direct(n_base, n_coat, v, sun_l, albedo, metallic, roughness, clearcoat)
        * frame.sun_color.rgb * frame.sun_dir.w * shadow;

    let env_shadow_scale = mix(0.46, 1.0, shadow);
    let hemi = n_base.y * 0.5 + 0.5;
    let amb = mix(frame.ambient_ground.rgb, frame.ambient_sky.rgb, hemi);
    let indirect_diffuse = albedo * amb * (1.0 - metallic * 0.65) * 0.52 * ao * mix(0.62, 1.0, shadow);

    // Dual-normal IBL: smooth clearcoat lacquer over normal-mapped/flake base metal
    let refl_base = reflect(-v, n_base);
    let refl_coat = reflect(-v, n_coat);
    let ndv_base = max(dot(n_base, v), 0.04);
    let ndv_coat = max(dot(n_coat, v), 0.04);
    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let fres = f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * pow(1.0 - ndv_base, 5.0);
    let cc_fres = (0.04 + 0.96 * pow(1.0 - ndv_coat, 5.0)) * clearcoat;
    let env_base = sample_env_ibl(refl_base, roughness);
    let env_coat = sample_env_ibl(refl_coat, 0.04);
    // The lacquer reflects a fraction of the environment before it reaches the base.
    let indirect_specular = env_base * fres * (1.0 - roughness * 0.82) * ao * env_shadow_scale;
    let painted = in.mat_kind == 0u || (in.mat_kind == 11u && clearcoat > 0.65);
    // Strict cutout liveries combine paint with pre-shaded glass on the
    // same palette sheet. Avoid a second bright sky reflection on dark areas.
    let palette_mask = in.mat_kind == 11u && in.color.a < 0.35;
    let value = max(albedo.r, max(albedo.g, albedo.b));
    let coat_gain = select(1.0, smoothstep(0.015, 0.15, value), palette_mask);
    let coat = cc_fres * select(0.24, 0.24 + 0.48 * coat_gain, painted);
    lit += (indirect_diffuse + indirect_specular) * (1.0 - coat)
         + env_coat * coat * env_shadow_scale;

    lit += eval_dynamic_lights(in.world_pos, n_base, v, albedo, metallic, roughness, clearcoat);
    lit += emissive;
    if (frame.env_params.y > 0.5) {
        let key = max(dot(n_base, normalize(vec3<f32>(0.76, 0.78, 0.43))), 0.0);
        let rim = pow(1.0 - ndv_coat, 3.0) * smoothstep(-0.5, 0.5, n_coat.y);
        lit += albedo * (0.31 + 0.98 * key) * ao;
        lit += vec3<f32>(0.12, 0.20, 0.36) * rim * clearcoat;
        lit += studio_lights(in.world_pos, refl_coat, roughness) * cc_fres * coat_gain * ao;
    }
    if in.mirrored > 0u {
        let reflected = in.world_pos * vec3<f32>(1., -1., 1.);
        let floor_color = studio(normalize(reflected - frame.camera_pos.xyz));
        let strength = exp(-max(0., in.world_pos.y) * 2.8) * 0.21;
        return vec4<f32>(mix(floor_color, min(lit * 0.45, vec3<f32>(0.8)), strength), 1.);
    }
    return vec4<f32>(apply_fog(lit, in.world_pos), 1.0);
}

// ============================================================================
// 6. 3D FX PASS (Skids, Depth-Soft Smoke/Spray, Sparks, Backfire, 3D Rain)
// ============================================================================
@group(1) @binding(0) var fx_scene_depth: texture_depth_2d;

struct FxVertIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) kind: u32,
    @location(4) seed: f32,
}

struct FxVertOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) kind: u32,
    @location(3) @interpolate(flat) seed: f32,
}

fn linearize_depth(d: f32) -> f32 {
    let near_p = 0.15;
    let far_p = 2600.0;
    return (near_p * far_p) / max(far_p - d * (far_p - near_p), 1e-4);
}

@vertex
fn vs_fx(v: FxVertIn) -> FxVertOut {
    var out: FxVertOut;
    out.clip_pos = frame.view_proj * vec4<f32>(v.pos, 1.0);
    out.uv = v.uv;
    out.color = v.color;
    out.kind = v.kind;
    out.seed = v.seed;
    return out;
}

@fragment
fn fs_fx(in: FxVertOut) -> @location(0) vec4<f32> {
    var a = in.color.a;
    if (in.kind == 1u) {
        // Soft procedural wispy smoke/spray with guaranteed 0.0 falloff before quad border (r >= 0.48)
        let centered = in.uv - vec2<f32>(0.5);
        let r = length(centered);
        if (r >= 0.48) {
            discard;
        }
        let radial = smoothstep(0.48, 0.06, r);
        let ang = in.seed * 6.28318;
        let ca = cos(ang);
        let sa = sin(ang);
        let rot_uv = vec2<f32>(centered.x * ca - centered.y * sa, centered.x * sa + centered.y * ca);
        let wisp = fbm2(rot_uv * 4.4 + vec2<f32>(in.seed * 19.3, in.seed * 7.1 + frame.camera_pos.w * 0.35));
        a *= radial * radial * (0.45 + 0.75 * wisp);

        // Depth-buffer soft-particle fade eliminates straight quad intersections with asphalt/diffusers
        let dims = textureDimensions(fx_scene_depth);
        let px = clamp(vec2<i32>(in.clip_pos.xy), vec2<i32>(0), vec2<i32>(dims) - vec2<i32>(1));
        let scene_d = textureLoad(fx_scene_depth, px, 0);
        let depth_diff = linearize_depth(scene_d) - linearize_depth(in.clip_pos.z);
        a *= smoothstep(0.0, 0.75, depth_diff);
    } else if (in.kind == 2u) {
        let edge_x = 1.0 - abs(in.uv.x * 2.0 - 1.0);
        let edge_y = sin(in.uv.y * PI);
        a *= edge_x * edge_y;
    } else if (in.kind == 3u) {
        // Pure smooth radial light halo (strictly 0.0 before r >= 0.48, zero square borders!)
        let r = length(in.uv - vec2<f32>(0.5));
        if (r >= 0.48) {
            discard;
        }
        let falloff = smoothstep(0.48, 0.0, r);
        a *= falloff * falloff * falloff;
    }
    if (a < 0.004) {
        discard;
    }
    return vec4<f32>(in.color.rgb, a);
}

// ============================================================================
// 7. 4-LEVEL DUAL-KAWASE HDR BLOOM + AGX FILMIC TONE MAPPING + VELLO COMPOSITE
// ============================================================================
@group(0) @binding(0) var post_tex_a: texture_2d<f32>;
@group(0) @binding(1) var post_tex_b: texture_2d<f32>;
@group(0) @binding(2) var post_samp: sampler;
@group(0) @binding(3) var<uniform> post_u: vec4<f32>;

@fragment
fn fs_bloom_extract(in: FullscreenOut) -> @location(0) vec4<f32> {
    let hdr = textureSample(post_tex_a, post_samp, in.uv).rgb;
    let luma = dot(hdr, vec3<f32>(0.2126, 0.7152, 0.0722));
    let thresh = post_u.x;
    let soft = clamp((luma - thresh + 0.35) / 0.7, 0.0, 1.0);
    let contrib = max(luma - thresh, 0.0) + soft * soft * 0.22;
    let bloom = hdr * (contrib / max(luma, 1e-4));
    return vec4<f32>(min(bloom, vec3<f32>(12.0)), 1.0);
}

// Dual-Kawase Downsample (5-tap center + diagonals)
@fragment
fn fs_kawase_down(in: FullscreenOut) -> @location(0) vec4<f32> {
    let hp = post_u.yz;
    var acc = textureSample(post_tex_a, post_samp, in.uv).rgb * 0.5;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>( hp.x,  hp.y)).rgb * 0.125;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>(-hp.x,  hp.y)).rgb * 0.125;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>( hp.x, -hp.y)).rgb * 0.125;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>(-hp.x, -hp.y)).rgb * 0.125;
    return vec4<f32>(acc, 1.0);
}

// Dual-Kawase Upsample (8-tap tent filter blended with higher-res mip in post_tex_b)
@fragment
fn fs_kawase_up(in: FullscreenOut) -> @location(0) vec4<f32> {
    let hp = post_u.yz;
    var acc = vec3<f32>(0.0);
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>(-hp.x * 2.0, 0.0)).rgb;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>( hp.x * 2.0, 0.0)).rgb;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>(0.0, -hp.y * 2.0)).rgb;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>(0.0,  hp.y * 2.0)).rgb;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>(-hp.x, -hp.y)).rgb * 2.0;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>( hp.x, -hp.y)).rgb * 2.0;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>(-hp.x,  hp.y)).rgb * 2.0;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>( hp.x,  hp.y)).rgb * 2.0;
    let up = acc / 12.0;
    let hi = textureSample(post_tex_b, post_samp, in.uv).rgb;
    return vec4<f32>(hi + up * 0.72, 1.0);
}

// ACES Filmic Tone Mapping (deep blacks, punchy contrast, vivid Tokyo neon & crimson brake lights!)
fn aces_filmic_punchy(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    let mapped = clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
    let luma = dot(mapped, vec3<f32>(0.2126, 0.7152, 0.0722));
    return clamp(mix(vec3<f32>(luma), mapped, 1.12), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_tonemap(in: FullscreenOut) -> @location(0) vec4<f32> {
    let hdr = textureSample(post_tex_a, post_samp, in.uv).rgb;
    let bloom = textureSample(post_tex_b, post_samp, in.uv).rgb;
    let combined = (hdr + bloom * post_u.y) * post_u.x;
    var mapped = aces_filmic_punchy(combined);
    let vig_d = length(in.uv - vec2<f32>(0.5));
    mapped *= (1.0 - smoothstep(0.48, 0.88, vig_d) * 0.12);
    let srgb = pow(clamp(mapped, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(srgb, 1.0);
}

@fragment
fn fs_composite(in: FullscreenOut) -> @location(0) vec4<f32> {
    let bg = textureSample(post_tex_a, post_samp, in.uv);
    let ui = textureSample(post_tex_b, post_samp, in.uv);
    let out_rgb = ui.rgb * ui.a + bg.rgb * (1.0 - ui.a);
    return vec4<f32>(out_rgb, 1.0);
}
