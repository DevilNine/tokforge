precision mediump float;
uniform vec2 u_res;
uniform float u_time;

void main() {
    vec2 uv = gl_FragCoord.xy / max(u_res, vec2(1.0));
    float scan = sin(gl_FragCoord.y * 1.5707963) * 0.5 + 0.5;
    float lineAlpha = (1.0 - scan) * 0.085;
    vec2 d = uv - 0.5;
    float vig = smoothstep(0.32, 0.86, length(d)) * 0.24;
    float flicker = 0.01 * sin(u_time * 8.0);
    float alpha = clamp(lineAlpha + vig + flicker, 0.0, 0.34);
    gl_FragColor = vec4(0.0, 0.01, 0.02, alpha);
}
