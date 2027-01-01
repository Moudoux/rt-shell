#extension GL_OES_standard_derivatives : enable
precision mediump float;
varying vec2 v_uv;
varying vec4 v_col;
uniform vec4 u_a;
uniform vec4 u_b;
uniform sampler2D u_tex;
// no slope across the other axis; a slope of a computed value
void main() {
  float d = v_uv.x * 0.75 + v_uv.y * 0.25;
  gl_FragColor = vec4(dFdy(v_uv.x) * 32.0, dFdx(v_uv.y) * 32.0, dFdx(d) * 32.0, dFdy(d) * 32.0);
}
