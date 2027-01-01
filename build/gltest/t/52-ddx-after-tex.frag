#extension GL_OES_standard_derivatives : enable
precision mediump float;
varying vec2 v_uv;
varying vec4 v_col;
uniform vec4 u_a;
uniform vec4 u_b;
uniform sampler2D u_tex;
void main() {
  vec4 t = texture2D(u_tex, v_uv);
  vec2 d = dFdx(v_uv * u_b.x) * 8.0;
  gl_FragColor = vec4(t.rg * 0.5, 0.0, 1.0) + vec4(d, dFdx(u_a.x), 0.0);
}
