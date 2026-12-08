#version 450
precision highp float;

layout(set = 0, binding = 0) uniform WetParams {
    vec4 sectorA;
    vec4 sectorB;
};
layout(set = 0, binding = 1) uniform texture2D surfaceMap;
layout(set = 0, binding = 2) uniform sampler surfaceSampler;

layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 fragColor;

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float noiseAt(vec2 p) {
    vec2 cell = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(cell), hash(cell + vec2(1.0, 0.0)), f.x),
        mix(hash(cell + vec2(0.0, 1.0)), hash(cell + vec2(1.0, 1.0)), f.x),
        f.y
    );
}

void main() {
    vec3 survey = texture(sampler2D(surfaceMap, surfaceSampler), uv).rgb;
    float i = floor(survey.r * 6.0);
    float water = i < 1.0 ? sectorA.x
                : i < 2.0 ? sectorA.y
                : i < 3.0 ? sectorA.z
                : i < 4.0 ? sectorB.x
                : i < 5.0 ? sectorB.y
                : sectorB.z;
    float lighting = sectorB.w;
    vec2 world = uv * vec2(4200.0, 3400.0) - vec2(2080.0, 1730.0);
    float basin = noiseAt(world * vec2(0.014, 0.029));
    float skin = noiseAt(world * vec2(0.032, 0.18));
    float pool = smoothstep(0.39, 0.77, 0.52 * basin + 0.25 * skin + 0.30 * survey.g);
    vec3 reflectedSky = mix(vec3(0.49, 0.55, 0.58), vec3(0.11, 0.18, 0.25), lighting);
    vec3 colour = mix(vec3(0.035, 0.055, 0.061), reflectedSky, (0.13 + 0.74 * pool) * (0.48 + 0.24 * survey.g));
    float grain = noiseAt(world * vec2(0.11, 0.56));
    float post = abs(fract((world.x + 742.0) / 94.0) - 0.5) * 94.0;
    float patchVal = exp(-post * post / (39.0 + 61.0 * skin)) * exp(-pow((world.y - 806.0) / 110.0, 2.0));
    float garages = smoothstep(-843.0, -724.0, world.x) * (1.0 - smoothstep(-213.0, -111.0, world.x));
    float lamp = patchVal * garages * (0.17 + 0.52 * skin + 0.31 * grain) * lighting;
    colour += vec3(0.93, 0.76, 0.45) * lamp;
    float alpha = survey.b * water * (0.32 + 0.26 * pool + 0.24 * lamp);
    fragColor = vec4(colour, alpha);
}
