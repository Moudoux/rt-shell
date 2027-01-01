#extension GL_OES_standard_derivatives : enable
precision mediump float;
varying vec2 v_uv;
varying vec4 v_col;
uniform vec4 u_a;
uniform vec4 u_b;
uniform sampler2D u_tex;
// swizzled vector operand, with enough uniforms to reach the exchange slots
void main() {
  vec4 a = dFdx(v_uv.yxyx * u_b.xxyy) * 16.0;
  gl_FragColor = a * u_a.w + u_a.zyxw * 0.5 + u_b.wwww * 0.25 - vec4(0.03, 0.07, 0.11, 0.13) * u_b.yxyx;
}
