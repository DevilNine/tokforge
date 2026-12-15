precision mediump float;
uniform vec2 u_res;
uniform float u_time;

void main() {
    vec2 cell = mod(floor(gl_FragCoord.xy), 4.0);
    float pattern = mod(cell.x * 3.0 + cell.y * 5.0, 16.0) / 16.0;
    vec2 uv = gl_FragCoord.xy / max(u_res, vec2(1.0));
    float edge = smoothstep(0.28, 0.85, length(uv - 0.5));
    float pulse = 0.03 * sin(u_time * 1.2 + uv.y * 6.0);
    float mask = step(0.55 - edge * 0.35 + pulse, pattern);
    gl_FragColor = vec4(0.02, 0.03, 0.06, mask * edge * 0.18);
}
