precision mediump float;
uniform vec2 u_res;
uniform float u_time;

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

void main() {
    vec2 uv = gl_FragCoord.xy / max(u_res, vec2(1.0));
    float t = floor(u_time * 24.0);
    float n = hash(floor(gl_FragCoord.xy * 0.75) + t * 17.3);
    vec2 d = uv - 0.5;
    float vig = smoothstep(0.38, 0.92, length(d)) * 0.16;
    float grain = (n - 0.5) * 0.09;
    vec3 col = grain > 0.0 ? vec3(1.0) : vec3(0.0);
    float alpha = clamp(abs(grain) + vig, 0.0, 0.24);
    gl_FragColor = vec4(col, alpha);
}
