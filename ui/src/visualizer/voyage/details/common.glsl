// World offsets in backdrop heights. Keep every anchor rigid during the push.
vec2 offset_from(vec2 buv, vec2 anchor) {
    return (buv - anchor) * vec2(backdrop_aspect(), 1.0);
}

float profile(float x, float width) {
    float q = x / width;
    return exp(-q * q);
}

vec3 illuminate(vec3 base, vec3 light) {
    return base + (1.0 - base) * (1.0 - exp(-max(light, vec3(0.0))));
}
