// Distances in backdrop heights, so a detail stays in place during the gate push.
vec2 place_offset(vec2 buv, vec2 anchor) {
    return (buv - anchor) * vec2(backdrop_aspect(), 1.0);
}

float place_glow(float dist, float radius) {
    float x = dist / radius;
    return exp(-x * x);
}
