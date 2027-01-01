#extension GL_OES_standard_derivatives : enable
precision mediump float;
varying vec2 v_uv;
varying vec4 v_col;
uniform vec4 u_a;
uniform vec4 u_b;
uniform sampler2D u_tex;
// antialiased circle edge
void main() {
  float d = length(v_uv - vec2(0.45, 0.4)) - 0.3;
  float w = fwidth(d);
  gl_FragColor = vec4(w * 16.0, clamp(0.5 - d / (w * 8.0), 0.0, 1.0), 0.0, 1.0);
}
