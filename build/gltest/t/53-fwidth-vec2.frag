#extension GL_OES_standard_derivatives : enable
precision mediump float;
varying vec2 v_uv;
varying vec4 v_col;
uniform vec4 u_a;
uniform vec4 u_b;
uniform sampler2D u_tex;
void main() {
  vec2 p = v_uv * v_uv;
  gl_FragColor = vec4(fwidth(p) * 16.0, fwidth(v_uv) * 32.0);
}
