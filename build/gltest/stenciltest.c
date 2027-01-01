/* Stencil test for grate (Surface RT): draws into a 64x64 FBO with a
 * GL_DEPTH24_STENCIL8 (or GL_STENCIL_INDEX8) renderbuffer and checks the
 * pixels. Headless, like gltest. Prints one line per case; exit status 1 if
 * any fails. GRATE or softpipe: LIBGL_ALWAYS_SOFTWARE=1 is the control.
 * Build: build/gltest/build.sh. */
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES2/gl2.h>
#include <GLES2/gl2ext.h>
#include <stdio.h>
#include <stdlib.h>

#define N 64
static GLint u_col, u_z;
static int failures;

/* quad over [x0,x1]x[y0,y1] in pixels; flip reverses the winding */
static void quad(float x0, float y0, float x1, float y1, float z, int flip, float r, float g, float b)
{
   float v[8] = {x0, y0, x1, y0, x0, y1, x1, y1};
   if (flip) {
      float f[8] = {x0, y0, x0, y1, x1, y0, x1, y1};
      for (int i = 0; i < 8; i++) v[i] = f[i];
   }
   for (int i = 0; i < 8; i++) v[i] = v[i] / (N / 2) - 1.0f;
   glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, v);
   glUniform4f(u_col, r, g, b, 1.0f);
   glUniform1f(u_z, z);
   glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
}

static void expect(const char *name, int x, int y, int r, int g, int b)
{
   unsigned char p[4];
   glReadPixels(x, y, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, p);
   int ok = abs(p[0] - r) < 6 && abs(p[1] - g) < 6 && abs(p[2] - b) < 6;
   printf("%s %-34s (%d,%d) = %d %d %d, want %d %d %d\n", ok ? "PASS" : "FAIL", name, x, y, p[0], p[1], p[2], r, g, b);
   failures += !ok;
}

static void reset(int s)
{
   glDisable(GL_DEPTH_TEST);
   glDisable(GL_STENCIL_TEST);
   glStencilMask(0xff);
   glDepthMask(GL_TRUE);
   glColorMask(1, 1, 1, 1);
   glClearColor(0, 0, 0, 1);
   glClearDepthf(1.0f);
   glClearStencil(s);
   glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
   glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
   glStencilFunc(GL_ALWAYS, 0, 0xff);
}

/* paints red where the stencil equals v; x is the column of the sample */
static void probe(const char *name, int v, int x, int want)
{
   glDisable(GL_DEPTH_TEST);
   glEnable(GL_STENCIL_TEST);
   glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
   glStencilFunc(GL_EQUAL, v, 0xff);
   quad(0, 0, N, N, 0, 0, 1, 0, 0);
   expect(name, x, 32, want ? 255 : 0, 0, 0);
}

static void op_case(const char *name, int start, GLenum op, int ref, int result)
{
   reset(start);
   glEnable(GL_STENCIL_TEST);
   glColorMask(0, 0, 0, 0);
   glStencilFunc(GL_ALWAYS, ref, 0xff);
   glStencilOp(GL_KEEP, GL_KEEP, op);
   quad(0, 0, 32, N, 0, 0, 1, 1, 1);
   glColorMask(1, 1, 1, 1);
   probe(name, result, 16, 1);
   if (result != start)
      expect("  outside the quad", 48, 32, 0, 0, 0);
}

/* two-sided: front faces +1, back faces -1; both glFrontFace settings,
 * and culling has to agree on which face is which */
static void faces(int stencil)
{
   for (int cw = 0; cw < 2; cw++) {
      char name[48];
      glFrontFace(cw ? GL_CW : GL_CCW);
      if (stencil) {
         reset(10);
         glEnable(GL_STENCIL_TEST);
         glStencilOpSeparate(GL_FRONT, GL_KEEP, GL_KEEP, GL_INCR);
         glStencilOpSeparate(GL_BACK, GL_KEEP, GL_KEEP, GL_DECR);
         quad(0, 0, 32, N, 0, 0, 0, 0, 0);
         quad(32, 0, N, N, 0, 1, 0, 0, 0);
         snprintf(name, sizeof(name), "%s: ccw quad %s", cw ? "GL_CW" : "GL_CCW", cw ? "decrements" : "increments");
         probe(name, cw ? 9 : 11, 16, 1);
         glClear(GL_COLOR_BUFFER_BIT);
         snprintf(name, sizeof(name), "%s: cw quad %s", cw ? "GL_CW" : "GL_CCW", cw ? "increments" : "decrements");
         probe(name, cw ? 11 : 9, 48, 1);
      }
      for (int back = 0; back < 2; back++) {
         reset(0);
         glEnable(GL_CULL_FACE);
         glCullFace(back ? GL_BACK : GL_FRONT);
         quad(0, 0, 32, N, 0, 0, 0, 1, 0);
         quad(32, 0, N, N, 0, 1, 0, 1, 0);
         glDisable(GL_CULL_FACE);
         snprintf(name, sizeof(name), "%s: cull %s, ccw quad", cw ? "GL_CW" : "GL_CCW", back ? "back" : "front");
         expect(name, 16, 32, 0, back != cw ? 255 : 0, 0);
         snprintf(name, sizeof(name), "%s: cull %s, cw quad", cw ? "GL_CW" : "GL_CCW", back ? "back" : "front");
         expect(name, 48, 32, 0, back == cw ? 255 : 0, 0);
      }
   }
   glFrontFace(GL_CCW);
}

static void suite(const char *what, int depth)
{
   printf("== %s\n", what);
   op_case("replace", 0, GL_REPLACE, 5, 5);
   op_case("keep", 7, GL_KEEP, 5, 7);
   op_case("zero", 7, GL_ZERO, 5, 0);
   op_case("incr", 7, GL_INCR, 0, 8);
   op_case("incr saturates", 255, GL_INCR, 0, 255);
   op_case("incr wraps", 255, GL_INCR_WRAP, 0, 0);
   op_case("decr", 7, GL_DECR, 0, 6);
   op_case("decr saturates", 0, GL_DECR, 0, 0);
   op_case("decr wraps", 0, GL_DECR_WRAP, 0, 255);
   op_case("invert", 0x0f, GL_INVERT, 0, 0xf0);

   /* every comparison: ref 3 against a stored 2, 3, 4 */
   static const struct { GLenum f; const char *n; int pass[3]; } fn[] = {
      {GL_NEVER, "never", {0, 0, 0}}, {GL_LESS, "less", {0, 0, 1}}, {GL_EQUAL, "equal", {0, 1, 0}},
      {GL_LEQUAL, "lequal", {0, 1, 1}}, {GL_GREATER, "greater", {1, 0, 0}},
      {GL_NOTEQUAL, "notequal", {1, 0, 1}}, {GL_GEQUAL, "gequal", {1, 1, 0}}, {GL_ALWAYS, "always", {1, 1, 1}},
   };
   for (unsigned i = 0; i < 8; i++)
      for (int s = 0; s < 3; s++) {
         char name[40];
         snprintf(name, sizeof(name), "func %s, 3 against %d", fn[i].n, s + 2);
         reset(s + 2);
         glEnable(GL_STENCIL_TEST);
         glStencilFunc(fn[i].f, 3, 0xff);
         quad(0, 0, N, N, 0, 0, 0, 1, 0);
         expect(name, 20, 20, 0, fn[i].pass[s] ? 255 : 0, 0);
      }

   /* masks */
   reset(0xf0);
   glEnable(GL_STENCIL_TEST);
   glStencilMask(0x0f);
   glStencilFunc(GL_ALWAYS, 0xff, 0xff);
   glStencilOp(GL_KEEP, GL_KEEP, GL_REPLACE);
   quad(0, 0, N, N, 0, 0, 0, 0, 0);
   glStencilFunc(GL_ALWAYS, 0x3c, 0xff);
   quad(0, 0, N, N, 0, 0, 0, 0, 0);
   probe("write mask", 0xfc, 32, 1);
   reset(0x35);
   glEnable(GL_STENCIL_TEST);
   glStencilFunc(GL_EQUAL, 0xf5, 0x0f);
   quad(0, 0, N, N, 0, 0, 0, 0, 1);
   expect("value mask", 32, 32, 0, 0, 255);

   faces(1);

   /* clearing one plane keeps the other */
   reset(3);
   glClearStencil(9);
   glClear(GL_STENCIL_BUFFER_BIT);
   probe("stencil-only clear", 9, 32, 1);
   if (!depth)
      return;
   reset(3);
   glClearDepthf(0.25f);
   glClear(GL_DEPTH_BUFFER_BIT);
   probe("depth clear keeps the stencil", 3, 32, 1);
   glDisable(GL_STENCIL_TEST);
   glClearStencil(1);
   glClear(GL_STENCIL_BUFFER_BIT);
   glEnable(GL_DEPTH_TEST);
   glDepthFunc(GL_LESS);
   quad(0, 0, N, N, 0.0f, 0, 0, 1, 0); /* window z 0.5: behind 0.25 */
   expect("stencil clear keeps the depth", 32, 32, 255, 0, 0);
   glDepthFunc(GL_GEQUAL);
   quad(0, 0, N, N, 0.0f, 0, 0, 1, 0);
   expect("depth func gequal", 32, 32, 0, 255, 0);

   /* zfail and the depth test together */
   reset(0);
   glClearDepthf(0.5f);
   glClear(GL_DEPTH_BUFFER_BIT);
   glEnable(GL_STENCIL_TEST);
   glEnable(GL_DEPTH_TEST);
   glDepthFunc(GL_LESS);
   glStencilFunc(GL_ALWAYS, 2, 0xff);
   glStencilOp(GL_KEEP, GL_REPLACE, GL_INCR);
   quad(0, 0, 32, N, 0.5f, 0, 0, 1, 0);  /* behind: zfail -> 2 */
   quad(32, 0, N, N, -0.5f, 0, 0, 0, 1); /* in front: zpass -> 1 */
   expect("zfail draws nothing", 16, 32, 0, 0, 0);
   expect("zpass draws", 48, 32, 0, 0, 255);
   probe("zfail op", 2, 16, 1);
   glClear(GL_COLOR_BUFFER_BIT);
   probe("zpass op", 1, 48, 1);
   /* fail: the stencil test itself */
   reset(4);
   glEnable(GL_STENCIL_TEST);
   glStencilFunc(GL_NEVER, 6, 0xff);
   glStencilOp(GL_REPLACE, GL_KEEP, GL_KEEP);
   quad(0, 0, N, N, 0, 0, 0, 1, 0);
   probe("fail op", 6, 32, 1);

   /* a clip that is no rectangle: triangle mask, then a full quad */
   reset(0);
   glEnable(GL_STENCIL_TEST);
   glColorMask(0, 0, 0, 0);
   glStencilFunc(GL_ALWAYS, 1, 0xff);
   glStencilOp(GL_KEEP, GL_KEEP, GL_REPLACE);
   static const float tri[6] = {-1, -1, 1, -1, -1, 1};
   glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, tri);
   glDrawArrays(GL_TRIANGLES, 0, 3);
   glColorMask(1, 1, 1, 1);
   glStencilFunc(GL_EQUAL, 1, 0xff);
   glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
   quad(0, 0, N, N, 0, 0, 1, 1, 0);
   expect("triangle clip, inside", 10, 10, 255, 255, 0);
   expect("triangle clip, outside", 54, 54, 0, 0, 0);
}

int main(void)
{
   PFNEGLGETPLATFORMDISPLAYEXTPROC get_display = (void *)eglGetProcAddress("eglGetPlatformDisplayEXT");
   EGLDisplay dpy = get_display(EGL_PLATFORM_SURFACELESS_MESA, EGL_DEFAULT_DISPLAY, NULL);
   if (!eglInitialize(dpy, NULL, NULL)) return 1;
   eglBindAPI(EGL_OPENGL_ES_API);
   static const EGLint ca[] = {EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
                               EGL_RED_SIZE, 8, EGL_ALPHA_SIZE, 8, EGL_STENCIL_SIZE, 8, EGL_NONE};
   EGLConfig cfg = NULL;
   EGLint n = 0;
   if (!eglChooseConfig(dpy, ca, &cfg, 1, &n) || !n) { printf("FAIL no pbuffer config with stencil\n"); return 1; }
   static const EGLint xa[] = {EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE};
   EGLContext ctx = eglCreateContext(dpy, cfg, EGL_NO_CONTEXT, xa);
   static const EGLint pa[] = {EGL_WIDTH, N, EGL_HEIGHT, N, EGL_NONE};
   EGLSurface surf = eglCreatePbufferSurface(dpy, cfg, pa);
   if (ctx == EGL_NO_CONTEXT || !eglMakeCurrent(dpy, surf, surf, ctx)) return 1;
   printf("renderer: %s\n", glGetString(GL_RENDERER));

   GLuint tex, fbo, rb[2];
   glGenTextures(1, &tex);
   glBindTexture(GL_TEXTURE_2D, tex);
   glTexImage2D(GL_TEXTURE_2D, 0, GL_BGRA_EXT, N, N, 0, GL_BGRA_EXT, GL_UNSIGNED_BYTE, NULL);
   glGenFramebuffers(1, &fbo);
   glBindFramebuffer(GL_FRAMEBUFFER, fbo);
   glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex, 0);
   glGenRenderbuffers(2, rb);

   const char *vs = "attribute vec2 p; uniform float z; void main() { gl_Position = vec4(p, z, 1.0); }";
   const char *fs = "precision mediump float; uniform vec4 c; void main() { gl_FragColor = c; }";
   GLuint prog = glCreateProgram(), s[2] = {glCreateShader(GL_VERTEX_SHADER), glCreateShader(GL_FRAGMENT_SHADER)};
   glShaderSource(s[0], 1, &vs, NULL);
   glShaderSource(s[1], 1, &fs, NULL);
   for (int i = 0; i < 2; i++) { glCompileShader(s[i]); glAttachShader(prog, s[i]); }
   glBindAttribLocation(prog, 0, "p");
   glLinkProgram(prog);
   glUseProgram(prog);
   u_col = glGetUniformLocation(prog, "c");
   u_z = glGetUniformLocation(prog, "z");
   glEnableVertexAttribArray(0);
   glViewport(0, 0, N, N);

   glBindRenderbuffer(GL_RENDERBUFFER, rb[0]);
   glRenderbufferStorage(GL_RENDERBUFFER, 0x88F0 /* GL_DEPTH24_STENCIL8_OES */, N, N);
   glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, rb[0]);
   glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_STENCIL_ATTACHMENT, GL_RENDERBUFFER, rb[0]);
   if (glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE) { printf("FAIL D24S8 incomplete\n"); return 1; }
   suite("GL_DEPTH24_STENCIL8", 1);

   glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, 0);
   glBindRenderbuffer(GL_RENDERBUFFER, rb[1]);
   glRenderbufferStorage(GL_RENDERBUFFER, GL_STENCIL_INDEX8, N, N);
   glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_STENCIL_ATTACHMENT, GL_RENDERBUFFER, rb[1]);
   if (glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE) { printf("FAIL S8 incomplete\n"); return 1; }
   suite("GL_STENCIL_INDEX8", 0);

   /* a window-system surface is upside down in memory compared to an FBO */
   glBindFramebuffer(GL_FRAMEBUFFER, 0);
   GLint sb = 0;
   glGetIntegerv(GL_STENCIL_BITS, &sb);
   printf("== pbuffer, %d stencil bits\n", sb);
   faces(sb > 0);
   printf("== %d failed (GL error 0x%x)\n", failures, glGetError());
   return failures != 0;
}
