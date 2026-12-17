// Flux Gyroscope. Project each ray onto the three independently tilting
// gimbals. Their paired bearings hold the liquid cores off the flight axis.
vec3 scene() {
    vec2 p = scene_pos();
    vec4 phase = u_band_phase;
    vec4 b = u_band_energy;
    vec3 c = vec3(0.008, 0.012, 0.03);
    float travel = u_travel * 1.24;
    for (int i = 8; i >= 0; --i) {
        float z = float(i + 1) - fract(travel);
        float index = floor(travel) + float(i);
        float ring = mod(index, 3.0);
        float spin = ring < 1.0 ? phase.x : (ring < 2.0 ? -phase.y : phase.z);
        vec2 ray = rot(spin * 0.67 + index * 1.17) * p / 1.25;
        // The plane in local coordinates is Z = z + slope * Y.
        float slope = 0.96 * sin(phase.y * 0.85 + index * 2.21);
        float distance_z = z / max(0.12, 1.0 - slope * ray.y);
        vec2 q = ray * distance_z * vec2(1.0, sqrt(1.0 + slope * slope));
        float a = polar_angle(q);
        float d = length(q) - 1.0;
        float px = distance_z / u_resolution.y;
        float fade = plane_fade(z, 9.0);
        vec3 hue = mix(vec3(0.03, 0.72, 1.0), vec3(1.0, 0.17, 0.025), ring * 0.5);
        float bevel = glint(abs(d) - 0.078, 0.013);
        float cut = abs(fract(48.0 * a / TAU + 0.5) - 0.5) * TAU / 48.0;
        float grooves = filament(cut, 0.0045, px) * glint(d, 0.035);
        float shine = glint(sin(3.0 * a - spin), 0.28);
        vec3 metal = vec3(0.024, 0.067, 0.13) + vec3(0.68, 0.39, 0.14) * bevel;
        vec3 ring_col = metal * (0.52 + 1.32 * shine + 0.4 * cos(5.0 * a));
        ring_col += hue * (grooves + 0.25 * glint(d, 0.02));
        c = mix(c, ring_col, fade * fade_out(0.084, 0.1, abs(d)));
        float arc = filament(d + 0.113, 0.0065, px) + 0.07 * glint(d + 0.11, 0.076);
        c += hue * arc * fade * (0.82 + 0.58 * sin(a * 2.0 + phase.w) + 0.38 * b.z);
        vec2 bearing = (vec2(abs(q.x), q.y) - vec2(1.0, 0.0)) / (0.137 + 0.014 * b.x);
        float r = length(bearing);
        if (r > 1.5) {
            continue;
        }
        vec3 n = vec3(bearing, sqrt(max(1.0 - r * r, 0.0)));
        float cloud = turbulence(n * 2.9 + vec3(0.0, 0.0, spin));
        float plasma = glint(cloud - 0.49, 0.04);
        vec3 ball = hue * (0.12 + 0.93 * plasma + 0.43 * cloud);
        ball += 0.65 * glint(r - 0.94, 0.086) + (0.9 + b.w) * glint(length(n.xy + 0.36), 0.2);
        c = mix(c, ball, fade * fade_out(0.95, 1.0, r));
        c += vec3(0.97, 0.57, 0.19) * fade * glint(r - 1.13, 0.092);
    }
    c += vec3(0.31, 0.72, 1.0) * gate_star_streaks(p, -travel, 0.52, b.w, 0.88) * 0.22;
    return mix(c, prev_at(gate_warp_pos(p, 0.001, 0.012, 0.003, 0.0), 1.0), keep(0.27));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.002, 0.63);
}
