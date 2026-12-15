precision mediump float;
uniform vec2 u_res;
uniform float u_time;
uniform float u_bass;
uniform float u_mid;
uniform float u_high;
uniform float u_is_bg;

void main() {
    vec2 uv = gl_FragCoord.xy / max(u_res, vec2(1.0));
    vec2 p = (uv - 0.5) * vec2(u_res.x / max(u_res.y, 1.0), 1.0);
    float t = u_time * 0.35;

    // Layered flowing aurora ribbons over deep obsidian
    float w1 = sin(p.x * 2.4 + t * 1.1 + sin(p.y * 2.2 - t * 0.7) * 0.85);
    float w2 = cos(p.x * 3.1 - t * 0.85 + sin(p.x * 1.3 + p.y * 2.8 + t * 0.5) * 0.7);
    float w3 = sin((p.x - p.y) * 2.2 + t * 0.65);

    float band1 = exp(-abs(p.y * 2.1 - w1 * 0.36 + 0.14) * 3.6);
    float band2 = exp(-abs(p.y * 2.3 + w2 * 0.34 - 0.18) * 4.2);
    float band3 = exp(-abs(p.y * 1.8 - w3 * 0.28) * 5.0);

    vec3 obsidian = vec3(0.020, 0.024, 0.042);
    vec3 cyan     = vec3(0.133, 0.827, 0.933);
    vec3 magenta  = vec3(0.976, 0.094, 0.502);
    vec3 indigo   = vec3(0.388, 0.400, 0.945);

    float pulse = 1.0 + u_bass * 0.35 + u_mid * 0.15;
    vec3 aurora = cyan * band1 * (0.42 * pulse)
                + magenta * band2 * (0.34 * pulse)
                + indigo * band3 * (0.26 + u_high * 0.18);

    // Subtle radial vignette to frame center video cleanly
    float vig = smoothstep(1.35, 0.18, length(p));
    vec3 col = obsidian + aurora * (0.65 + 0.45 * vig);

    float alpha = mix(clamp((band1 + band2 + band3) * 0.22, 0.0, 0.32), 1.0, step(0.5, u_is_bg));
    gl_FragColor = vec4(col, alpha);
}
