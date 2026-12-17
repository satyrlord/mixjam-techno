// Ink Flow. Project marble onto a cylinder and curl the pigment tangentially.
// Cartesian noise coordinates keep the color field seamless around the wall.
vec3 scene() {
    vec2 p = scene_pos();
    float r = max(length(p), 0.045);
    vec4 b = u_band_energy;
    vec4 phase = u_band_phase;
    float z = 0.49 / r;
    float world = z + u_travel * 0.81;
    vec2 dir = rot(0.19 * sin(phase.y + world)) * p / r;
    vec3 surface = vec3(dir * 1.83, world);
    vec3 offset = vec3(0.0, 0.0, phase.x * 0.12);
    float h = lattice(surface + offset);
    vec2 curl = vec2(lattice(surface + offset + vec3(0.0, 0.05, 0.0)) - h,
                     h - lattice(surface + offset + vec3(0.05, 0.0, 0.0))) / 0.05;
    surface.xy += 0.12 * curl;
    vec2 layer = vec2(turbulence(surface + offset), turbulence(surface.yzx + 7.3 - offset));
    vec3 fold = surface + vec3(layer, h) * 1.96;
    float field = turbulence(fold + 1.21 * turbulence(fold.zxy + 11.1));
    float vein = glint(field - 0.51, 0.054);
    float glow = smoothstep(0.05, 0.54, field);
    float color = 0.71 * layer.x + 0.58 * h + 0.53 * layer.y + 0.095 * phase.z;
    vec3 hue = cosine_palette(color, vec3(0.52), vec3(0.48),
                              vec3(1.0), vec3(0.0, 0.33, 0.67));
    float drive = 0.58 + 0.47 * b.y + 0.41 * sample_spec(0.04 + 0.85 * layer.x);
    vec3 c = hue * (0.095 + 0.97 * vein * vein) * glow * drive;
    c += mix(hue, vec3(0.53, 0.86, 1.0), 0.47) * glint(field - 0.65, 0.02) * (0.12 + 0.18 * b.w);
    c *= fade_out(1.35, 5.3, z) * (0.78 + 0.22 * cos(3.0 * world + phase.y));
    vec2 outflow = gate_warp_pos(p, 0.002, 0.017, 0.003, 0.0);
    return mix(c, prev_at(outflow - curl * 0.001 * u_frame_scale, 1.0), keep(0.53));
}

vec3 comp() {
    vec3 c = img(v_uv);
    vec3 n = normalize(vec3(-dFdx(luma(c)), -dFdy(luma(c)), 0.06));
    float shine = pow(max(dot(n, normalize(vec3(-0.45, 0.55, 0.7))), 0.0), 24.0);
    c += 0.24 * shine * smoothstep(0.02, 0.25, luma(c));
    return tonemap(c + bloom(v_uv) * (0.4 + 0.19 * gate_comp_drive())) * vignette(v_uv);
}
