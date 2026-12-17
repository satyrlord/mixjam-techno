// Trace double-ended hexagonal crystals by intersecting their face planes.
// The chipped edges split and refract the cavern behind each face.
vec4 crystal(vec2 buv, vec4 base, vec2 center, float size, float twist) {
    vec2 delta = offset_from(buv, center) + u_parallax.xy * size;
    vec2 p = rot(0.3 * sin(twist * 0.6)) * delta / size;
    if (length(p) > 1.4) return base;
    float front = 4.0, back = -4.0, runner = 4.0;
    vec3 n = vec3(0.0);
    for (int i = 0; i < 6; i++) {
        float a = float(i) * PI / 3.0 + twist;
        for (int j = -1; j <= 1; j++) {
            vec3 face = vec3(sin(a), 0.72 * float(j), cos(a));
            float plane = j == 0 ? 0.36 : 0.72;
            float gap = plane - dot(p, face.xy);
            // Clip both ends of the ray. A face that turns away still
            // bounds the silhouette, including when it is edge-on.
            if (abs(face.z) < 0.00001) {
                if (gap < 0.0) return base;
            } else if (face.z < 0.0) {
                back = max(back, gap / face.z);
            } else {
                float hit = gap / face.z;
                runner = min(runner, max(front, hit));
                if (hit < front) n = normalize(face);
                front = min(front, hit);
            }
        }
    }
    float thickness = front - back;
    float inside = smoothstep(-0.034, 0.034, thickness);
    vec2 shift = size * (0.32 * n.xy - p * 0.44);
    vec3 refraction = textureLod(u_backdrop, buv + shift, 0.0).rgb;
    refraction.r = textureLod(u_backdrop, buv + 1.13 * shift, 0.0).r;
    refraction.b = textureLod(u_backdrop, buv + 0.87 * shift, 0.0).b;
    float rim = profile(runner - front, 0.047) + profile(thickness, 0.072);
    float reflection = pow(max(dot(n, normalize(vec3(-0.7, 0.4, 0.7))), 0.0), 9.0);
    vec3 ice = refraction * (0.8 + n.y * 0.52) + vec3(0.16, 0.65, 1.0) * (0.18 + reflection);
    ice += vec3(0.69, 0.88, 1.0) * rim * (0.35 + 0.60 * u_slow.w);
    vec3 glow = vec3(0.10, 0.52, 0.94) * profile(length(p), 0.65) * (0.18 + 0.37 * u_slow.z);
    return mix(base + vec4(glow, 0.0), vec4(ice, 1.0), inside);
}

vec4 detail(vec2 buv) {
    vec4 base = vec4(0.0);
    for (int i = 0; i < 5; i++) {
        float f = float(i);
        float a = 2.4 * f + u_band_phase.y * 0.53;
        vec2 center = vec2(0.708 + 0.118 * sin(1.7 * f), 0.48 + 0.21 * cos(f * 2.3));
        if (i == 3) center = vec2(0.235, 0.51);
        center.y += 0.027 * sin(a);
        base = crystal(buv, base, center, 0.057 + 0.020 * f, a);
    }
    return base;
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    vec4 ice = soft_detail(1.28) * 0.59;
    return base * (1.0 - ice.a) + ice.rgb;
}
