// Frankenrace Native Metal 3D PBR-Remastered HDR Shaders (WGSL)

struct LightPoint {
    pos_radius: vec4<f32>,   // xyz = world pos (m), w = radius (m)
    color_int: vec4<f32>,    // rgb = linear color, w = intensity
}

struct SpotBeam {
    pos_range: vec4<f32>,    // xyz = world origin, w = range (m)
    dir_cos: vec4<f32>,      // xyz = unit forward, w = cos(outer_half_angle)
    color_int: vec4<f32>,    // rgb = linear color, w = intensity
}

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_vp: mat4x4<f32>,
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
    lights: array<LightPoint, 32>,
    spots: array<SpotBeam, 12>,
}

struct CarUniforms {
    model: mat4x4<f32>,
    accent: vec4<f32>,      // rgb = linear paint override, w = brake_heat (0..1)
    flags: vec4<f32>,       // x = headlamp_on, y = braking, z = reverse, w = use_texture
}

@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var shadow_tex: texture_depth_2d;
@group(0) @binding(2) var shadow_samp: sampler_comparison;
@group(0) @binding(3) var wet_tex: texture_2d<f32>;
@group(0) @binding(4) var linear_samp: sampler;

// Optional active albedo texture for world/car draw calls
@group(1) @binding(0) var albedo_tex: texture_2d<f32>;
@group(1) @binding(1) var albedo_samp: sampler;

// Per-car draw uniforms
@group(2) @binding(0) var<uniform> car_u: CarUniforms;

const PI: f32 = 3.14159265;

// ---- Fast procedural hash & value noise for micro-detail asphalt/concrete normals & stars ----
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

// ---- Environment IBL approximation (continuous Rayleigh/Mie + urban neon horizon) ----
fn eval_sky_radiance(dir: vec3<f32>, include_stars: bool) -> vec3<f32> {
    let d = normalize(dir);
    let up_t = clamp(d.y, 0.0, 1.0);
    let horizon_pow = pow(1.0 - up_t, 2.8);
    var col = mix(frame.sky_zenith.rgb, frame.sky_horizon.rgb, horizon_pow);

    // Subtle ground hemisphere reflection when looking down
    if (d.y < 0.0) {
        let g_t = clamp(-d.y * 3.0, 0.0, 1.0);
        col = mix(frame.sky_horizon.rgb * 0.65, frame.ambient_ground.rgb, g_t);
    }

    // Mie forward scatter halo around sun/moon
    let sun_d = normalize(frame.sun_dir.xyz);
    let cos_s = max(dot(d, sun_d), 0.0);
    let night = frame.sun_color.w;
    let mie = pow(cos_s, 14.0) * 0.45 * (1.0 - 0.65 * night) + pow(cos_s, 180.0) * 1.4;
    col += frame.sun_color.rgb * mie * (0.35 + 0.45 * frame.sun_dir.w);

    // Crisp sun / moon disc (sky dome only)
    if (include_stars && cos_s > 0.9991 && d.y > -0.02) {
        let disc = smoothstep(0.9991, 0.99965, cos_s);
        let disc_boost = mix(12.0, 3.2, night);
        col += frame.sun_color.rgb * disc * disc_boost;
    }

    // Procedural twinkling starfield at night (sky dome only — never in surface reflections!)
    if (include_stars && night > 0.25 && d.y > 0.05) {
        let star_uv = floor(d.xz / (d.y + 0.18) * 160.0);
        let h = hash21(star_uv);
        if (h > 0.995) {
            let twinkle = 0.65 + 0.35 * sin(frame.camera_pos.w * 2.5 + h * 120.0);
            let clear = 1.0 - frame.ambient_ground.w * 0.85;
            col += vec3<f32>(0.85, 0.92, 1.0) * twinkle * night * clear * smoothstep(0.05, 0.35, d.y) * 1.6;
        }
    }
    return col;
}

// ---- Shadow sampling (3x3 PCF) ----
fn sample_shadow(world_pos: vec3<f32>, n_dot_l: f32) -> f32 {
    let lp = frame.light_vp * vec4<f32>(world_pos, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if (uv.x <= 0.01 || uv.x >= 0.99 || uv.y <= 0.01 || uv.y >= 0.99 || ndc.z <= 0.0 || ndc.z >= 1.0) {
        return 1.0;
    }
    let bias = max(0.0005, 0.0022 * (1.0 - n_dot_l));
    let depth_cmp = clamp(ndc.z - bias, 0.0, 1.0);
    let texel = 1.0 / 2048.0;
    var acc = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            acc += textureSampleCompare(
                shadow_tex,
                shadow_samp,
                uv + vec2<f32>(f32(dx), f32(dy)) * texel,
                depth_cmp,
            );
        }
    }
    return acc / 9.0;
}

// ---- PBR GGX BRDF helper ----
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

    let spec = (d_ggx * g_vis) * fresnel / (4.0 * ndv * ndl + 1e-4);
    let kd = (vec3<f32>(1.0) - fresnel) * (1.0 - metallic);
    var out_c = (kd * albedo / PI + spec) * ndl;

    // Second clearcoat specular lobe (low roughness dielectric lacquer for cars & wet asphalt)
    if (clearcoat > 0.01) {
        let cc_a2 = 0.0036; // roughness ~0.245^2 -> sharp crisp automotive highlight
        let cc_d_den = ndh * ndh * (cc_a2 - 1.0) + 1.0;
        let cc_d = cc_a2 / (PI * cc_d_den * cc_d_den + 1e-5);
        let cc_f = 0.04 + 0.96 * pow(1.0 - vdh, 5.0);
        out_c += vec3<f32>(cc_d * cc_f * clearcoat * 0.28) * ndl;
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
            let atten = pow(clamp(1.0 - dist / rad, 0.0, 1.0), 2.0) / (1.0 + 0.025 * dist2);
            let l = to_l / dist;
            total += eval_pbr_direct(n, v, l, albedo, metallic, roughness, clearcoat)
                * lp.color_int.rgb * lp.color_int.w * atten * 6.0;
        }
    }
    let n_spots = u32(frame.post_params.z);
    for (var i = 0u; i < n_spots; i++) {
        let sp = frame.spots[i];
        let to_p = world_pos - sp.pos_range.xyz;
        let dist2 = dot(to_p, to_p);
        let range = sp.pos_range.w;
        if (dist2 < range * range && dist2 > 0.01) {
            let dist = sqrt(dist2);
            let dir_to_p = to_p / dist;
            let cone = dot(dir_to_p, sp.dir_cos.xyz);
            let spot_f = smoothstep(sp.dir_cos.w, sp.dir_cos.w + 0.22, cone);
            if (spot_f > 0.001) {
                let atten = pow(clamp(1.0 - dist / range, 0.0, 1.0), 1.8) * spot_f / (1.0 + 0.04 * dist2);
                let l = -dir_to_p;
                total += eval_pbr_direct(n, v, l, albedo, metallic, roughness, clearcoat)
                    * sp.color_int.rgb * sp.color_int.w * atten * 2.4;
            }
        }
    }
    return total;
}

fn apply_fog(color: vec3<f32>, world_pos: vec3<f32>) -> vec3<f32> {
    let dist = length(world_pos - frame.camera_pos.xyz);
    let height_scale = exp(-max(world_pos.y - 2.0, 0.0) * 0.012);
    let fog_f = 1.0 - exp(-dist * frame.fog_color.w * (0.55 + 0.45 * height_scale));
    return mix(color, frame.fog_color.rgb, clamp(fog_f, 0.0, 0.92));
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

@fragment
fn fs_sky(in: FullscreenOut) -> @location(0) vec4<f32> {
    let ndc = vec4<f32>(in.uv.x * 2.0 - 1.0, (1.0 - in.uv.y) * 2.0 - 1.0, 1.0, 1.0);
    let wp = frame.inv_view_proj * ndc;
    let dir = normalize(wp.xyz / wp.w - frame.camera_pos.xyz);
    return vec4<f32>(eval_sky_radiance(dir, true), 1.0);
}

// ============================================================================
// 2. SHADOW MAP DEPTH PASSES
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
}

@vertex
fn vs_shadow_world(v: WorldVertIn) -> @builtin(position) vec4<f32> {
    return frame.light_vp * vec4<f32>(v.pos, 1.0);
}

@vertex
fn vs_shadow_car(v: CarVertIn) -> @builtin(position) vec4<f32> {
    let wp = car_u.model * vec4<f32>(v.pos, 1.0);
    return frame.light_vp * wp;
}

// ============================================================================
// 3. WORLD PBR PASS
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

    // Alpha cutout foliage (`sb=4`, skip discard on opaque specular-alpha `0x7A1EF8` buildings!)
    if (bucket == 4u && !has_spec_alpha && alpha < 0.42) {
        discard;
    }

    // Additive neon / glowing billboards (`sb=3`)
    if (bucket == 3u) {
        let night = frame.sun_color.w;
        let boost = mix(1.4, 4.4, night);
        let emissive = albedo * boost;
        return vec4<f32>(apply_fog(emissive, in.world_pos), alpha);
    }

    var n = normalize(in.world_normal);
    let v = normalize(frame.camera_pos.xyz - in.world_pos);
    var roughness = 0.84;
    var metallic = 0.0;
    var clearcoat = spec_mask * 0.7;

    // Roadbed (`bucket == 1`): micro-grain asphalt detail + GPU wet.frag puddle reflections!
    if (bucket == 1u) {
        let grain_hi = value_noise(in.world_pos.xz * 7.5) - 0.5;
        let grain_lo = fbm2(in.world_pos.xz * 0.45) - 0.5;
        // Subtle asphalt aggregate color variation
        albedo *= (0.90 + 0.18 * grain_lo + 0.08 * grain_hi);
        // Micro-detail normal perturbation
        n = normalize(n + vec3<f32>(grain_hi * 0.09, 0.0, grain_lo * 0.06));
        roughness = clamp(0.76 + 0.14 * grain_lo, 0.35, 0.92);

        var local_wet = frame.ambient_sky.w;
        if (frame.post_params.w > 0.5) {
            let wuv = (in.world_pos.xz - frame.wet_bounds.xy) * frame.wet_bounds.zw;
            if (wuv.x >= 0.0 && wuv.x <= 1.0 && wuv.y >= 0.0 && wuv.y <= 1.0) {
                let wet_s = textureSample(wet_tex, linear_samp, wuv);
                local_wet = max(local_wet * 0.65, wet_s.a * 1.15);
            }
        }
        if (local_wet > 0.02) {
            let puddle_n = fbm2(in.world_pos.xz * 0.16);
            let puddle = smoothstep(0.62 - local_wet * 0.42, 0.78 - local_wet * 0.32, puddle_n) * local_wet;
            // Wet asphalt darkens due to internal total reflection & gets mirror-smooth in puddles
            albedo *= mix(1.0, 0.52, clamp(local_wet * 0.75 + puddle * 0.35, 0.0, 0.88));
            roughness = mix(roughness, 0.07, clamp(puddle * 0.95 + local_wet * 0.35, 0.0, 0.95));
            clearcoat = max(clearcoat, puddle * 0.95 + local_wet * 0.3);
            n = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), puddle * 0.85));
        }
    } else if (bucket == 5u) {
        // Animated reflective water (`0x7A1F58`)
        let t = frame.camera_pos.w;
        let w1 = value_noise(in.world_pos.xz * 0.35 + vec2<f32>(t * 0.45, t * 0.25)) - 0.5;
        let w2 = value_noise(in.world_pos.xz * 0.85 - vec2<f32>(t * 0.35, -t * 0.4)) - 0.5;
        n = normalize(vec3<f32>((w1 + w2) * 0.14, 1.0, (w1 - w2) * 0.14));
        albedo = vec3<f32>(0.02, 0.06, 0.11);
        roughness = 0.06;
        clearcoat = 1.0;
    } else {
        // Architectural/terrain micro-variation so untextured hills/barriers look crisp
        let det = fbm2(in.world_pos.xz * 0.28 + in.world_pos.yy * 0.4) - 0.5;
        albedo *= (0.93 + 0.14 * det);
        if (has_spec_alpha) {
            roughness = mix(0.82, 0.16, spec_mask);
            metallic = spec_mask * 0.25;
        }
    }

    let sun_l = normalize(frame.sun_dir.xyz);
    let ndl = max(dot(n, sun_l), 0.0);
    let shadow = select(1.0, sample_shadow(in.world_pos + n * 0.04, ndl), ndl > 0.001);

    var lit = eval_pbr_direct(n, v, sun_l, albedo, metallic, roughness, clearcoat)
        * frame.sun_color.rgb * frame.sun_dir.w * shadow;

    // Hemisphere ambient IBL
    let hemi = n.y * 0.5 + 0.5;
    let amb = mix(frame.ambient_ground.rgb, frame.ambient_sky.rgb, hemi);
    lit += albedo * amb * (1.0 - metallic * 0.7) * 0.58;

    // Specular sky/environment reflection on wet puddles, water, and specular-alpha windows
    let refl = reflect(-v, n);
    let fres = 0.04 + 0.96 * pow(1.0 - max(dot(n, v), 0.0), 5.0);
    let env_spec = eval_sky_radiance(refl, false) * fres * (1.0 - roughness) * (0.28 + 0.62 * clearcoat);
    lit += env_spec;

    // Dynamic streetlamps + twin vehicle headlamps + red brake light bounce
    lit += eval_dynamic_lights(in.world_pos, n, v, albedo, metallic, roughness, clearcoat);

    return vec4<f32>(apply_fog(lit, in.world_pos), alpha);
}

// ============================================================================
// 4. VEHICLE PBR + DUAL-LOBE CLEARCOAT PASS
// ============================================================================
struct CarVertOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) @interpolate(flat) mat_kind: u32,
    @location(5) clearcoat: f32,
}

@vertex
fn vs_car(v: CarVertIn) -> CarVertOut {
    var out: CarVertOut;
    let wp = car_u.model * vec4<f32>(v.pos, 1.0);
    out.clip_pos = frame.view_proj * wp;
    out.world_pos = wp.xyz;
    // Uniform-scale rigid car transform -> upper 3x3 rotates normals accurately
    let wn = (car_u.model * vec4<f32>(v.normal, 0.0)).xyz;
    out.world_normal = normalize(wn);
    out.uv = v.uv;
    out.color = v.color;
    out.mat_kind = v.material_kind;
    out.clearcoat = v.clearcoat;
    return out;
}

@fragment
fn fs_car(in: CarVertOut) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let v = normalize(frame.camera_pos.xyz - in.world_pos);
    var albedo = pow(in.color.rgb, vec3<f32>(2.2));
    var metallic = 0.1;
    var roughness = 0.32;
    var clearcoat = in.clearcoat;
    var emissive = vec3<f32>(0.0);

    if (car_u.flags.w > 0.5 && in.mat_kind == 11u) {
        let tex_s = textureSample(albedo_tex, albedo_samp, in.uv);
        albedo = pow(tex_s.rgb, vec3<f32>(2.2));
    }

    switch (in.mat_kind) {
        case 0u: { // Metallic Automotive Clearcoat Paint
            albedo = car_u.accent.rgb;
            metallic = 0.38;
            roughness = 0.24;
            clearcoat = max(clearcoat, 0.95);
        }
        case 1u: { // Tinted Windshield / Window Glass
            albedo = vec3<f32>(0.015, 0.024, 0.036);
            metallic = 0.05;
            roughness = 0.05;
            clearcoat = 1.0;
        }
        case 2u: { // Rubber Tire
            albedo = vec3<f32>(0.025, 0.026, 0.030);
            metallic = 0.0;
            roughness = 0.88;
            clearcoat = 0.0;
        }
        case 3u: { // Carbon / Matte Black Trim
            albedo = vec3<f32>(0.032, 0.035, 0.042);
            metallic = 0.12;
            roughness = 0.48;
            clearcoat = 0.25;
        }
        case 4u: { // Chrome / Exhaust Tips
            albedo = vec3<f32>(0.86, 0.88, 0.92);
            metallic = 0.96;
            roughness = 0.08;
            clearcoat = 0.5;
        }
        case 5u: { // Brushed Alloy Rim
            albedo = vec3<f32>(0.72, 0.75, 0.80);
            metallic = 0.88;
            roughness = 0.20;
            clearcoat = 0.5;
        }
        case 6u: { // Vented Brake Disc Rotor (glows hot orange-red under braking!)
            albedo = vec3<f32>(0.34, 0.36, 0.40);
            metallic = 0.85;
            roughness = 0.32;
            let heat = car_u.accent.w;
            if (heat > 0.12) {
                let glow = smoothstep(0.12, 0.95, heat);
                emissive = mix(vec3<f32>(1.8, 0.15, 0.02), vec3<f32>(5.5, 1.6, 0.25), glow) * glow;
            }
        }
        case 7u: { // Painted Brembo-style Caliper
            albedo = vec3<f32>(0.72, 0.04, 0.04);
            metallic = 0.25;
            roughness = 0.28;
            clearcoat = 0.8;
        }
        case 8u: { // Headlamps (HDR emissive when night or driving)
            albedo = vec3<f32>(0.95, 0.96, 1.0);
            roughness = 0.08;
            let hl = mix(0.65, 6.2, car_u.flags.x);
            emissive = vec3<f32>(1.0, 0.95, 0.84) * hl;
        }
        case 9u: { // Taillamps & Brake Lights (bright crimson bloom on brake!)
            albedo = vec3<f32>(0.45, 0.01, 0.02);
            roughness = 0.12;
            let tail_base = mix(0.35, 1.6, frame.sun_color.w);
            let brake_boost = car_u.flags.y * 5.8;
            emissive = vec3<f32>(1.0, 0.04, 0.03) * (tail_base + brake_boost);
        }
        case 10u: { // Reverse Lamp
            albedo = vec3<f32>(0.85, 0.88, 0.92);
            roughness = 0.15;
            emissive = vec3<f32>(0.92, 0.96, 1.0) * (car_u.flags.z * 4.5);
        }
        default: { // Textured livery (`11`)
            metallic = 0.25;
            roughness = 0.24;
            clearcoat = max(clearcoat, 0.85);
        }
    }

    let sun_l = normalize(frame.sun_dir.xyz);
    let ndl = max(dot(n, sun_l), 0.0);
    let shadow = select(1.0, sample_shadow(in.world_pos + n * 0.03, ndl), ndl > 0.001);

    var lit = eval_pbr_direct(n, v, sun_l, albedo, metallic, roughness, clearcoat)
        * frame.sun_color.rgb * frame.sun_dir.w * (0.28 + 0.72 * shadow);

    let hemi = n.y * 0.5 + 0.5;
    let amb = mix(frame.ambient_ground.rgb, frame.ambient_sky.rgb, hemi);
    lit += albedo * amb * (1.0 - metallic * 0.65) * 0.52;

    // Physically-based Schlick Fresnel environment reflection:
    // Preserves deep saturated paint color face-on, sharp glossy sky reflection at grazing angles!
    let refl = reflect(-v, n);
    let ndv = max(dot(n, v), 0.0);
    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let fres = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - ndv, 5.0);
    let cc_fres = (0.04 + 0.96 * pow(1.0 - ndv, 5.0)) * clearcoat;
    let env_rad = eval_sky_radiance(refl, false);
    lit += env_rad * (fres * (1.0 - roughness * 0.78) + vec3<f32>(cc_fres * 0.42));

    // Dynamic streetlamps & rival headlamps illuminating the car bodywork
    lit += eval_dynamic_lights(in.world_pos, n, v, albedo, metallic, roughness, clearcoat);
    lit += emissive;

    return vec4<f32>(apply_fog(lit, in.world_pos), 1.0);
}

// ============================================================================
// 5. 3D FX PASS (Skids, Smoke/Sparks/Backfire Billboards, 3D Rain Streaks)
// ============================================================================
struct FxVertIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) kind: u32, // 0 = solid/skid, 1 = radial smoke/spark, 2 = rain streak
}

struct FxVertOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) kind: u32,
}

@vertex
fn vs_fx(v: FxVertIn) -> FxVertOut {
    var out: FxVertOut;
    out.clip_pos = frame.view_proj * vec4<f32>(v.pos, 1.0);
    out.uv = v.uv;
    out.color = v.color;
    out.kind = v.kind;
    return out;
}

@fragment
fn fs_fx(in: FxVertOut) -> @location(0) vec4<f32> {
    var a = in.color.a;
    if (in.kind == 1u) {
        let d = length(in.uv * 2.0 - vec2<f32>(1.0));
        let falloff = clamp(1.0 - d * d, 0.0, 1.0);
        a *= falloff * falloff;
    } else if (in.kind == 2u) {
        let edge_x = 1.0 - abs(in.uv.x * 2.0 - 1.0);
        let edge_y = sin(in.uv.y * PI);
        a *= edge_x * edge_y;
    }
    if (a < 0.005) {
        discard;
    }
    return vec4<f32>(in.color.rgb, a);
}

// ============================================================================
// 6. HDR BLOOM EXTRACT, KAWASE BLUR, ACES FILMIC TONE MAP & VELLO COMPOSITE
// ============================================================================
@group(0) @binding(0) var post_tex_a: texture_2d<f32>;
@group(0) @binding(1) var post_tex_b: texture_2d<f32>;
@group(0) @binding(2) var post_samp: sampler;
@group(0) @binding(3) var<uniform> post_u: vec4<f32>; // x=threshold/exposure, y=bloom_strength/dx, z=dy, w=unused

@fragment
fn fs_bloom_extract(in: FullscreenOut) -> @location(0) vec4<f32> {
    let hdr = textureSample(post_tex_a, post_samp, in.uv).rgb;
    let luma = dot(hdr, vec3<f32>(0.2126, 0.7152, 0.0722));
    let thresh = post_u.x;
    let soft = clamp((luma - thresh + 0.35) / 0.7, 0.0, 1.0);
    let contrib = max(luma - thresh, 0.0) + soft * soft * 0.18;
    let bloom = hdr * (contrib / max(luma, 1e-4));
    return vec4<f32>(min(bloom, vec3<f32>(10.0)), 1.0);
}

@fragment
fn fs_bloom_blur(in: FullscreenOut) -> @location(0) vec4<f32> {
    let off = post_u.yz;
    var acc = textureSample(post_tex_a, post_samp, in.uv).rgb * 0.28;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>( off.x,  off.y)).rgb * 0.18;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>(-off.x,  off.y)).rgb * 0.18;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>( off.x, -off.y)).rgb * 0.18;
    acc += textureSample(post_tex_a, post_samp, in.uv + vec2<f32>(-off.x, -off.y)).rgb * 0.18;
    return vec4<f32>(acc, 1.0);
}

fn aces_filmic(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_tonemap(in: FullscreenOut) -> @location(0) vec4<f32> {
    let hdr = textureSample(post_tex_a, post_samp, in.uv).rgb;
    let bloom = textureSample(post_tex_b, post_samp, in.uv).rgb;
    let combined = (hdr + bloom * post_u.y) * post_u.x;
    let mapped = aces_filmic(combined);
    let srgb = pow(mapped, vec3<f32>(1.0 / 2.2));
    return vec4<f32>(srgb, 1.0);
}

// Zero-copy fullscreen composite of Vello/Masonry UI (post_tex_b, premultiplied/straight) over 3D scene (post_tex_a).
@fragment
fn fs_composite(in: FullscreenOut) -> @location(0) vec4<f32> {
    let bg = textureSample(post_tex_a, post_samp, in.uv);
    let ui = textureSample(post_tex_b, post_samp, in.uv);
    // Vello writes straight-alpha RGBA8 pixels to its Rgba8Unorm target.
    let out_rgb = ui.rgb * ui.a + bg.rgb * (1.0 - ui.a);
    return vec4<f32>(out_rgb, 1.0);
}
