// Solar Eclipse. A warm, shallow ring and four moons turn behind the ruined walls.
vec3 eclipse_sky(vec2 p, float t, float aa) {
    float radius = 0.151;
    float r = length(p);
    vec2 radial = p / max(r, 0.0001);
    float d = r - radius;
    vec3 ruby = vec3(1.0, 0.13, 0.032);
    vec3 gold = vec3(1.0, 0.62, 0.15);
    vec2 gas = rot(0.11 * t + 2.8 * r) * radial;
    float cloud = realm_fbm(6.7 * gas + vec2(0.45 * t, 4.8 * r));
    float stream = realm_fbm(31.0 * gas + 3.6 * cloud - 2.0 * t);
    float tongues = smoothstep(0.26, 0.74, cloud + 0.45 * stream - 6.1 * d);
    float heat = 0.74 + 0.29 * u_band_energy.y + 0.32 * u_band_energy.x;
    vec3 corona = mix(ruby, gold, clamp(cloud * 1.65, 0.0, 1.0));
    vec3 sky = vec3(0.057, 0.064, 0.139) + vec3(0.24, 0.13, 0.10) * exp(-2.2 * r);
    sky += corona * (0.32 + 0.45 * stream) * exp(-7.4 * max(0.0, d)) * heat;
    sky += ruby * (0.48 + 0.44 * stream) * tongues;

    float relief = realm_fbm(p * 21.0 + vec2(t * 0.05, 0.0));
    float fissure = abs(realm_fbm(p * 53.0 + 1.6 * relief) - 0.46);
    vec3 night = vec3(0.024, 0.008, 0.046) + vec3(0.25, 0.044, 0.063) * relief;
    night += ruby * exp(-94.0 * fissure) * (0.06 + 0.16 * relief);
    float disk = fade_out(-aa, aa, d);
    sky = mix(sky, night, disk);
    sky += corona * exp(-91.0 * abs(d)) * heat;
    sky += vec3(1.0, 0.86, 0.45) * place_glow(d, 0.0038);

    vec2 orbit = rot(0.28 + 0.09 * sin(0.43 * t)) * p;
    orbit.y /= 0.32;
    float ring_r = length(orbit);
    float front = 1.0 - disk * smoothstep(-0.02, 0.02, orbit.y);
    float phase = ring_r * 208.0 - 4.0 * t + 3.0 * polar_angle(orbit);
    float rings = 0.56 + 0.27 * sin(phase) + 0.17 * cos(2.0 * phase + 1.5 * stream);
    sky += mix(ruby, gold, rings) * place_glow(ring_r - 0.24, 0.046) * rings * front;
    for (int j = 0; j < 4; j++) {
        float i = float(j);
        float a = i * 1.68 + t * (0.61 - 0.064 * i);
        vec2 center = (0.204 + 0.033 * i) * vec2(cos(a), sin(a));
        vec2 q = (orbit - center) * vec2(1.0, 0.32);
        float size = 0.024 - 0.0032 * i;
        float dist = length(q);
        vec3 n = vec3(q / size, sqrt(max(0.0, 1.0 - dot(q, q) / (size * size))));
        float light = max(0.0, dot(n, normalize(vec3(-center.x, -center.y * 0.32, center.y))));
        vec3 moon = vec3(0.087, 0.061, 0.139) + gold * light;
        sky = mix(sky, moon, front * fade_out(-aa, aa, dist - size));
        sky += gold * place_glow(dist - size, 0.002) * front * 0.68;
    }
    return sky;
}

vec4 detail(vec2 buv) {
    if (textureLod(u_scene_mask, buv, 0.0).r < 0.01) return vec4(0.0);
    vec2 p = place_offset(buv - u_parallax.xy * 0.52, vec2(0.466, 0.716));
    vec3 sky = eclipse_sky(p * 1.12, u_time + 0.13 * u_band_phase.y, 0.81 / (u_resolution.y * u_cam.z));
    return vec4(1.0 - exp(-sky * 1.15), 1.0);
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    vec2 p = place_offset(buv - u_parallax.xy * 0.52, vec2(0.466, 0.716));
    float mask = textureLod(u_scene_mask, buv, 0.0).r;
    vec4 surf = surface_map(buv);
    float visibility = smoothstep(0.05, 0.67, mask) * fade_out(0.12, 0.47, surf.r * u_has_depth);
    vec3 stone = mix(base, vec3(luma(base)), 0.65) * vec3(0.72, 0.54, 0.64);
    vec3 n = surface_normal(surf);
    float key = max(0.0, dot(n, normalize(vec3(-p, 0.12))));
    stone += vec3(0.53, 0.19, 0.037) * key * exp(-2.9 * length(p)) * surf.a;
    if (visibility <= 0.0) {
        return stone;
    }
    // Let the original fog rise above the hills on either side of the valley.
    float fog = realm_fbm(p * vec2(5.4, 12.0) + vec2(u_time * 0.057, 0.0));
    float altitude = buv.y - 0.17 * p.x * p.x - 0.09 * fog;
    float haze = fade_out(0.40, 0.64, altitude) * smoothstep(0.16, 0.39, length(p));
    visibility *= 1.0 - haze;
    // Keep the landscape's own cloud cover in front of the orbit.
    vec3 sky = soft_detail(1.42).rgb * mix(0.76, 1.0, vignette(uv));
    return mix(stone, sky, visibility * (0.78 + 0.12 * (0.5 - fog)));
}
