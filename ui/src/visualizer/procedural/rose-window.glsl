// Rose Window. Adapted from octopus7/rustlab (MIT).
// sfxlab/effects/rose-window/effect.wgsl

const vec3 lead = vec3(0.97, 0.59, 0.23);
const vec3 lamp = vec3(1.0, 0.78, 0.28);
vec2 glass(vec3 p, float room) {
    float x = p.x;
    float y = abs(p.y);
    float width = min(0.056 * sin(13.9 * x) + 0.002, room);
    float edge = max(max(0.0 - x, x - 0.221), y - width);
    float inner = abs(length(vec2(x - 0.150, y)) - 0.031);
    float bar = abs(abs(x - 0.072) * 0.55 + y - 0.026);
    float ribs = abs(y - 0.031 * abs(sin(22.1 * x)));
    float tracery = abs(length(vec2(x - 0.151, y - 0.018)) - 0.013);
    float arch = abs(length(vec2(x - 0.104, y - 0.010)) - 0.021);
    float dist = min(min(arch, tracery), min(abs(edge), min(inner, min(bar, ribs))));
    float leaded = max(dist - 0.002, abs(p.z) - 0.009);
    float slab = max(edge, abs(p.z) - 0.005);
    float raised = max(leaded, edge - 0.0035);
    float hue = 1.0;
    if (inner < 0.012) {
        hue = 2.0;
    }
    if (bar < 0.016) {
        hue = 3.0;
    }
    if (raised < slab) {
        hue = 4.0;
    }
    return vec2(min(slab, raised), hue);
}

mat3 ringFrame, bandFrame, laceFrame, petalFrame;
mat3 inverseTurn(vec3 axis, float angle) {
    vec3 n = normalize(axis);
    float c = cos(angle), s = sin(-angle);
    mat3 crossN = mat3(0.0, n.z, -n.y, -n.z, 0.0, n.x, n.y, -n.x, 0.0);
    return mat3(c) + (1.0 - c) * outerProduct(n, n) + s * crossN;
}

vec2 panel(vec3 world, float t) {
    vec3 p = bandFrame * world;
    float r = length(p.xy);
    float strip = length(vec2(abs(r - 0.326) - 0.018, p.z)) - 0.005;
    float base = max(abs(r - 0.325) - 0.017, abs(p.z) - 0.004);
    vec3 flower = petalFrame * world;
    float cap = length(vec2(length(flower.xy) - 0.052, flower.z)) - 0.008;
    float gem = length(vec3(flower.xy, flower.z * 1.6)) - 0.046;
    vec2 s = vec2(min(strip, cap), 4.0);
    if (base < s.x) {
        s = vec2(base, 5.0);
    }
    if (gem * 0.6 < s.x) {
        s = vec2(gem * 0.6, 6.0);
    }
    vec3 frame = td_fold(p.xy, 24.0);
    float crest = abs(frame.x - 0.352) + 0.64 * abs(frame.y) - 0.024;
    float bead = max(crest, abs(p.z) - 0.009);
    if (bead < s.x) {
        s = vec2(bead, 7.0);
    }
    p = flower / 0.786;
    for (int i = 0; i < 2; i++) {
        float layer = float(i);
        vec3 q = td_fold(rot(layer * 0.261799) * p.xy, 12.0);
        float phase = 0.5 + 0.5 * cos(2.31 * t + q.z * 0.523599);
        float pitch = ((i == 1) ? (-0.22 - 0.62 * phase) : (0.21 + 0.81 * phase));
        vec2 v = rot(-pitch) * vec2(q.x - 0.077, p.z);
        vec3 local = vec3(v.x, q.y, v.y);
        vec2 h = glass(local, max(0.005, 0.256 * q.x - 0.005));
        h.x *= 0.786;
        if (h.x < s.x) {
            s = vec2(h.x, ((i == 1) ? (h.y + 7.0) : (h.y)));
        }
    }
    vec3 dial = ringFrame * world;
    vec3 wheel = td_fold(dial.xy, 36.0);
    vec3 lace = laceFrame * world;
    vec3 links = td_fold(lace.xy, 18.0);
    float halo = length(vec2(length(dial.xy) - 0.438, dial.z)) - 0.003;
    float loop = length(vec2(length(vec2(wheel.x - 0.409, wheel.y)) - 0.029, dial.z)) - 0.0025;
    float inset = length(vec3(wheel.x - 0.409, wheel.y, dial.z)) - 0.011;
    float arc = length(vec2(length(vec2(links.x - 0.271, links.y)) - 0.028, lace.z)) - 0.003;
    float trace = length(vec2(length(lace.xy) - 0.271, lace.z)) - 0.0028;
    float wire = min(min(halo, loop), min(arc, trace));
    if (wire < s.x) {
        s = vec2(wire, 4.0);
    }
    if (inset < s.x) {
        s = vec2(inset, 9.0);
    }
    return vec2(s.x * 0.69, s.y);
}

vec3 rosette(vec3 ro, vec3 rd, float t) {
    vec3 o = ro - vec3(0.0, 0.30, 0.0);
    vec3 d = rd;
    vec3 color = vec3(0.0);
    vec2 bounds = td_ball(o, d, 0.445);
    float k = bounds.x;
    float depth = 8.0;
    vec3 glow = vec3(0.0);
    for (int j = 0; j < 155 && k < bounds.y; j++) {
        vec3 p = o + d * k;
        vec2 h = panel(p, t);
        float radius = length(p.xy);
        float angle = polar_angle(p.xy);
        if (h.x < 0.00039) {
            depth = k;
            vec2 e = vec2(0.00056, -0.00056);
            vec3 n = normalize(e.xyy * panel(p + e.xyy, t).x + e.yyx * panel(p + e.yyx, t).x +
                               e.yxy * panel(p + e.yxy, t).x + e.xxx * panel(p + e.xxx, t).x);
            float flakes = td_fbm3(p * 72.0);
            float glitter =
                pow(max(0.0, dot(reflect(d, n), normalize(vec3(0.32, 0.62, 0.71)))), 17.0);
            float lum = 0.57 + 0.31 * cos(angle * 3.0 - 2.1 * t) + 0.40 * flakes;
            bool rear = h.y > 7.5;
            float material = ((rear) ? (h.y - 7.0) : (h.y));
            vec3 ruby = ((rear) ? (vec3(0.13, 0.41, 1.0)) : (vec3(0.97, 0.10, 0.29)));
            color = ruby * lum;
            if (material > 1.5) {
                color = vec3(0.13, 0.87, 0.73) * lum;
            }
            if (material > 2.5) {
                color = vec3(1.0, 0.47, 0.12) * lum;
            }
            if (material > 3.5) {
                color = td_brass(n, d, lead) * 0.63 + 0.19 * lead;
            }
            if (material > 4.5) {
                vec3 stripe = td_fold((bandFrame * p).xy, 48.0);
                color = vec3(0.036, 0.18, 0.5) * lum + lamp * td_glow(stripe.y, 0.0019);
            }
            if (material > 5.5) {
                vec3 sector = td_fold((petalFrame * p).xy / 0.76, 8.0);
                float star = abs(abs(sector.x - 0.032) * 0.37 + abs(sector.y) - 0.009);
                color = vec3(0.72, 0.19, 0.08) + lamp * td_glow(star, 0.0021);
            }
            if (material > 6.5) {
                vec3 outer = td_fold((bandFrame * p).xy, 24.0);
                float gem = abs(outer.x - 0.352) + 0.67 * abs(outer.y);
                color = td_brass(n, d, lead) + 0.18 * lead;
                if (gem < 0.011) {
                    color = vec3(0.15, 0.62, 0.75) * lum;
                }
            }
            vec3 local = petalFrame * p;
            if (material < 3.5) {
                color *= 0.48 + 0.38 * pow(abs(cos(36.0 * polar_angle(local.xy) +
                                                   2.0 * sin(length(local.xy) * 102.0))),
                                           2.0);
            }
            if (material == 4.0) {
                color *= 0.37 + 0.23 * flakes;
            }
            color += vec3(0.81, 0.71, 0.57) * glitter;
            break;
        }
        float ds = 0.84 * h.x;
        glow +=
            mix(vec3(0.55, 0.16, 0.12), vec3(0.11, 0.32, 0.72), smoothstep(0.20, 0.36, radius)) *
            exp(-h.x * 113.0) * ds;
        k += ds;
    }
    for (int j = 0; j < 12; j++) {
        float theta = float(j) * TAU / 12.0;
        vec2 v = td_polar(theta);
        vec3 tip = transpose(bandFrame) * vec3(v * 0.355, 0.0) - o;
        float k = 0.5 + 0.5 * cos(theta * 2.0 + 3.1 * t);
        if (dot(tip, d) < depth + 0.024) {
            color += lamp * td_star(tip, d, 0.003 + 0.0023 * k);
        }
    }
    for (int i = 0; i < 27; i++) {
        float f = float(i);
        float h = fract(f * 0.618034 + t * 0.41);
        vec2 dir = td_polar(f * 2.38 + h * 0.96);
        vec3 point = vec3(dir * (0.08 + 0.32 * h), 0.12 + 0.13 * sin(f + h * 3.3)) - o;
        if (dot(point, d) < depth) {
            color += mix(lamp, vec3(0.42, 0.91, 1.0), h) * td_glow(td_ray(point, d), 0.0026) *
                     sin(3.14159 * h);
        }
    }
    return color + glow * 1.8;
}

vec3 effect_main(vec3 ro, vec3 rd, float time) {
    vec3 dx = (dFdx(rd) + dFdy(rd)) * 0.24;
    return 0.5 * (rosette(ro, normalize(rd + dx), time) + rosette(ro, normalize(rd - dx), time));
}

vec3 rose(vec2 pos) {
    float yaw = 0.18 * sin(u_time * 0.28) + 0.075 * (u_band_energy.y - 0.35);
    float pitch = 0.21 + 0.06 * cos(u_time * 0.21);
    float dist = 1.88 - 0.038 * u_band_energy.x - 0.016 * kick();
    vec3 ro, rd;
    td_camera(pos, yaw, pitch, dist, 1.72, ro, rd);
    float t = u_time;
    float phase = t * TAU / 12.0;
    ringFrame = inverseTurn(vec3(1.0, 0.0, 0.0), phase + 0.28);
    bandFrame = inverseTurn(vec3(0.0, 1.0, 0.0), -2.0 * phase - 0.36);
    laceFrame = inverseTurn(vec3(1.0, 1.0, 0.28), 2.0 * phase + 0.27);
    petalFrame = inverseTurn(vec3(-0.50, 0.65, 1.0), -phase - 0.2);

    return sculpture_light(effect_main(ro, rd, t));
}

#ifndef INHABITED
vec3 scene() {
    vec3 color = rose(scene_pos());
    return shutter(color, prev_at(scene_pos(), 1.0));
}

vec3 comp() {
    return img(v_uv);
}
#endif
