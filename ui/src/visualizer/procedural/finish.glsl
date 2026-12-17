// Use sustained levels for the color balance. Fast transients affect geometry.
vec3 spectral_tint(vec3 color) {
    return color * (vec3(0.90, 0.93, 0.89) + vec3(0.19, 0.12, 0.20) * u_slow.xyw);
}

// These effects already emit display-referred colors. Preserve their highlights
// with a short, frame-rate independent exposure instead of tone mapping twice.
vec3 shutter(vec3 color, vec3 previous) {
    return mix(color, previous, keep(0.055));
}

float light_line(float offset, float width) {
    return exp(-abs(offset) / width);
}

vec3 luminous_ink(vec3 color, vec2 p) {
    vec3 ink = max(color * (1.0 - 0.45 * dot(p, p)), vec3(0.0));
    return pow(1.0 - exp(-ink), vec3(0.54));
}

vec3 sculpture_light(vec3 radiance) {
    float exposure = 0.72 + 0.44 * energy() + 0.38 * u_slow.w;
    return pow(tonemap(radiance * exposure), vec3(1.0 / 2.2));
}
