// Orbital Dial. Inspired by kevinraymond/fosfora (MIT).
// assets/shaders/astrolabe.wgsl

vec3 scene() {
    vec2 p = scene_pos();
    float r = length(p), a = polar_angle(p);
    float t = u_time, lo = u_band_energy.x, hi = u_band_energy.w;
    vec3 c = vec3(0.002, 0.003, 0.008);

    vec3 ice = vec3(0.13, 0.74, 1.0), sun = vec3(1.0, 0.34, 0.056);
    c += ice * 0.006 * light_line(r - 0.3, 0.2);
    for (int j = 0; j < 8; j++) {
        float i = float(j), q = a + (mod(i, 2.0) - 0.5) * t * (0.33 + i * 0.17) + i * 4.3;
        float rad = 0.11 + 0.047 * i + 0.014 * sin(t * 2.094 + i) + lo * 0.011;
        float w = r - rad, teeth = 24.0 + i * 12.0, d = abs(fract(q * teeth / TAU) - 0.5);
        float mask = smoothstep(-0.6, 0.6, cos(q * (2.0 + mod(i, 4.0)) + i));
        vec3 ink = mod(i, 3.0) == 1.0 ? sun : ice;
        c += ink * (0.12 + mask) *
             (0.38 * light_line(w, 0.001) + light_line(w, 0.011) * light_line(d, 0.068) +
              0.4 * light_line(w - 0.008, 0.0016) * step(0.72, mask));
        c += ink * 0.26 * light_line(w, 0.01) * pow(max(0.0, cos(q * 3.0)), 40.0) * (1.0 + hi);
    }
    float ray = abs(sin(a - t * 1.047));
    c += sun * light_line(ray * r, 0.0015) * (1.0 - smoothstep(0.12, 0.48, r)) +
         sun * 0.12 * light_line(ray * r, 0.024);
    c += ice * (light_line(r - 0.04 - 0.023 * lo, 0.0022) * 2.0 + 0.55 * light_line(r, 0.045));

    return shutter(luminous_ink(c, p), prev_at(scene_pos(), 1.0));
}

vec3 comp() {
    return img(v_uv);
}
