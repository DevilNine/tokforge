precision mediump float;
uniform vec2 u_res;
uniform float u_time;
uniform float u_bass;
uniform float u_is_bg;

float hash21(vec2 p) {
    p = fract(p * vec2(234.34, 435.345));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
}

float starLayer(vec2 uv, float scale, float speed, float density) {
    vec2 g = uv * scale + vec2(u_time * speed * 0.18, -u_time * speed);
    vec2 id = floor(g);
    vec2 f = fract(g) - 0.5;
    float rnd = hash21(id);
    if (rnd < density) return 0.0;
    vec2 offs = vec2(hash21(id + 11.7) - 0.5, hash21(id + 27.3) - 0.5) * 0.62;
    float d = length(f - offs);
    float twinkle = 0.62 + 0.38 * sin(u_time * (1.8 + rnd * 3.5) + rnd * 40.0);
    float core = smoothstep(0.095, 0.012, d) * twinkle;
    return core;
}

void main() {
    vec2 uv = gl_FragCoord.xy / max(u_res, vec2(1.0));
    vec2 p = (uv - 0.5) * vec2(u_res.x / max(u_res.y, 1.0), 1.0);

    float s1 = starLayer(p, 16.0, 0.14, 0.78);
    float s2 = starLayer(p + 3.7, 28.0, 0.08, 0.84) * 0.72;
    float s3 = starLayer(p - 6.1, 46.0, 0.04, 0.88) * 0.45;

    // Subtle deep-space horizon glow at bottom edge
    float horizon = exp(-abs(uv.y - 0.05) * 5.2) * (0.22 + u_bass * 0.16);
    float sideNebula = exp(-length(p - vec2(-0.55, 0.25)) * 2.4) * 0.16
                     + exp(-length(p - vec2(0.58, -0.18)) * 2.6) * 0.14;

    vec3 bg = vec3(0.008, 0.010, 0.020);
    vec3 cyan = vec3(0.133, 0.827, 0.933);
    vec3 violet = vec3(0.545, 0.361, 0.965);
    vec3 starTint = mix(vec3(0.86, 0.95, 1.0), vec3(0.98, 0.82, 0.96), fract(s2 * 7.3));

    vec3 col = bg
             + cyan * horizon
             + mix(cyan, violet, uv.x) * sideNebula
             + starTint * (s1 + s2 + s3);

    float starEnergy = clamp(s1 + s2 + s3 + horizon * 0.5, 0.0, 0.42);
    float alpha = mix(starEnergy, 1.0, step(0.5, u_is_bg));
    gl_FragColor = vec4(col, alpha);
}
