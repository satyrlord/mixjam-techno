// Recycle projected planes behind the eye, and bring them back through haze.
// Keep the plane number in world coordinates so ornaments never jump on wrap.
float plane_fade(float depth, float count) {
    return smoothstep(0.0, 0.75, depth) * fade_out(count * 0.60, count, depth);
}

float glint(float d, float width) {
    float x = d / width;
    return exp(-x * x);
}

// Compensate subpixel emitters for the pixel footprint in their local plane.
float filament(float distance_to_wire, float width, float footprint) {
    float w = max(width, 0.7 * footprint);
    return glint(distance_to_wire, w) * (width / w);
}

vec2 radial(float angle) {
    return vec2(cos(angle), sin(angle));
}

// Interpolate the repeating 64^3 noise lattice in world coordinates.
float lattice(vec3 p) {
    vec3 f = fract(p);
    vec3 uv = floor(p) + f * f * (3.0 - 2.0 * f) + 0.5;
    return textureLod(u_volume_noise, uv / 64.0, 0.0).r;
}

float turbulence(vec3 p) {
    return 0.52 * lattice(p)
        + 0.26 * lattice(p.yzx * 2.03 + 9.2)
        + 0.14 * lattice(p.zxy * 4.11 + 17.7)
        + 0.08 * lattice(p * 8.29 - 5.3);
}
