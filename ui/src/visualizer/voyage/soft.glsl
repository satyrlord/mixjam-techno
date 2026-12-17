
#define INHABITED
uniform sampler2D u_detail;

// Nine bilinear taps approximate a five-by-five Gaussian. Keep the footprint
// in screen space during the push. The landscape and its masks stay sharp.
vec4 soft_detail(float radius) {
    vec2 d = clamp(radius * u_resolution.y / 1000.0, 0.82, 1.32) / u_resolution;
    vec2 x = vec2(d.x, 0.0);
    vec2 y = vec2(0.0, d.y);
    vec4 center = textureLod(u_detail, v_uv, 0.0);
    vec4 sides = textureLod(u_detail, v_uv + x, 0.0) + textureLod(u_detail, v_uv - x, 0.0)
               + textureLod(u_detail, v_uv + y, 0.0) + textureLod(u_detail, v_uv - y, 0.0);
    vec4 corners = textureLod(u_detail, v_uv + x + y, 0.0) + textureLod(u_detail, v_uv - x - y, 0.0)
                 + textureLod(u_detail, v_uv + x - y, 0.0) + textureLod(u_detail, v_uv - x + y, 0.0);
    // At 1.2 pixels the bilinear pairs give the binomial weights 1,4,6,4,1.
    return (36.0 * center + 30.0 * sides + 25.0 * corners) / 256.0;
}
