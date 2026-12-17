// Afterglow. Inspired by kevinraymond/fosfora (MIT).
// assets/shaders/iris.wgsl

vec3 scene() {
    vec2 p = scene_pos();
    float r = length(p), a = polar_angle(p);
    float t = u_time, lo = u_band_energy.x, hi = u_band_energy.w;
    vec3 c = vec3(0.002, 0.003, 0.008);

    for (int i = 0; i < 6; i++) {
        float j = float(i);
        float angle = a - j * TAU / 6.0 - t * 1.047;
        float trail = mod(-angle, TAU);
        float orbit = 0.29 + 0.087 * cos(a * 3.0 + t * 1.57) +
                      0.036 * sin(a * 7.0 + t * 0.524 + j) + 0.046 * lo;
        float w = abs(r - orbit);
        vec3 col = 0.54 + 0.46 * cos(vec3(0.25, 2.1, 4.3) + j * 0.66 + t * 0.524);
        c += col *
             (0.92 * light_line(w, 0.002) + 0.22 * light_line(w, 0.016) +
              0.06 * light_line(w, 0.052)) *
             exp(-trail * 1.15) * (1.0 + hi);
        float head = length(vec2(w, r * min(trail, TAU - trail)));
        c += (col + 0.3) * (4.0 * light_line(head, 0.007) + 0.49 * light_line(head, 0.036));
    }

    return shutter(luminous_ink(c, p), prev_at(scene_pos(), 1.0));
}

vec3 comp() {
    return img(v_uv);
}
