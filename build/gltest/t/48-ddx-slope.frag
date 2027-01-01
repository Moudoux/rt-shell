#extension GL_OES_standard_derivatives : enable
precision mediump float;
varying vec2 v_uv;
varying vec4 v_col;
uniform vec4 u_a;
uniform vec4 u_b;
uniform sampler2D u_tex;
// slopes scaled up to about 0.5 and 0.25, signs kept
void main() {
  gl_FragColor = vec4(dFdx(v_uv.x) * 32.0, dFdy(v_uv.y) * 32.0, 0.5 + dFdx(-v_uv.x) * 16.0, 0.5 + dFdy(-v_uv.y) * 16.0);
}
