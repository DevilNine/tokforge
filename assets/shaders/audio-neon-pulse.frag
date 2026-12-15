precision mediump float;
uniform vec2 u_res;
uniform float u_time;
uniform float u_bass;
uniform float u_mid;
uniform float u_high;

void main() {
  vec2 uv = gl_FragCoord.xy / max(u_res, vec2(1.0));
  vec2 edge = min(uv, 1.0 - uv);
  float borderDist = min(edge.x, edge.y);
  float pulse = 0.015 + u_bass * 0.045;
  float glow = smoothstep(pulse, 0.0, borderDist);
  float wave = 0.5 + 0.5 * sin(uv.x * 12.0 + u_time * 3.0 + u_mid * 6.0);
  vec3 cyan = vec3(0.133, 0.827, 0.933);
  vec3 magenta = vec3(0.976, 0.094, 0.502);
  vec3 col = mix(cyan, magenta, wave);
  float alpha = glow * (0.14 + u_bass * 0.42 + u_high * 0.16);
  gl_FragColor = vec4(col, clamp(alpha, 0.0, 0.65));
}
