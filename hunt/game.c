// A fullscreen program that draws a new frame each time the screen asks for one, as a game does.
//   game <seconds>    Prints the frames it got each second.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wayland-client.h>
#include <wayland-egl.h>
#include <EGL/egl.h>
#include <GLES2/gl2.h>
#include "xdg-shell.h"
static struct wl_compositor *comp; static struct xdg_wm_base *base; static int W, H, ready, closed; static struct wl_egl_window *win;
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }
static void ping(void *d, struct xdg_wm_base *b, uint32_t s) { xdg_wm_base_pong(b, s); }
static const struct xdg_wm_base_listener bl = { ping };
static void glob(void *d, struct wl_registry *r, uint32_t n, const char *i, uint32_t v) {
  if (!strcmp(i, "wl_compositor")) comp = wl_registry_bind(r, n, &wl_compositor_interface, 4);
  if (!strcmp(i, "xdg_wm_base")) { base = wl_registry_bind(r, n, &xdg_wm_base_interface, 1); xdg_wm_base_add_listener(base, &bl, 0); }
}
static void gone(void *d, struct wl_registry *r, uint32_t n) {}
static const struct wl_registry_listener rl = { glob, gone };
static void conf(void *d, struct xdg_surface *s, uint32_t n) { xdg_surface_ack_configure(s, n); ready = 1; }
static const struct xdg_surface_listener sl = { conf };
static void size(void *d, struct xdg_toplevel *t, int32_t w, int32_t h, struct wl_array *a) { if (w && h) { W = w; H = h; if (win) wl_egl_window_resize(win, w, h, 0, 0); } }
static void shut(void *d, struct xdg_toplevel *t) { closed = 1; }
static const struct xdg_toplevel_listener tl = { size, shut };
int main(int c, char **v) {
  struct wl_display *d = wl_display_connect(0); struct wl_registry *r = wl_display_get_registry(d); wl_registry_add_listener(r, &rl, 0); wl_display_roundtrip(d);
  struct wl_surface *s = wl_compositor_create_surface(comp); struct xdg_surface *x = xdg_wm_base_get_xdg_surface(base, s); xdg_surface_add_listener(x, &sl, 0);
  struct xdg_toplevel *t = xdg_surface_get_toplevel(x); xdg_toplevel_add_listener(t, &tl, 0); xdg_toplevel_set_app_id(t, "game"); xdg_toplevel_set_fullscreen(t, 0); wl_surface_commit(s);
  while (!ready) wl_display_dispatch(d);
  if (!W) { W = 1280; H = 800; }
  struct wl_region *o = wl_compositor_create_region(comp); wl_region_add(o, 0, 0, 1 << 20, 1 << 20); wl_surface_set_opaque_region(s, o);
  EGLDisplay e = eglGetDisplay((EGLNativeDisplayType)d); eglInitialize(e, 0, 0); eglBindAPI(EGL_OPENGL_ES_API);
  EGLint want[] = { EGL_SURFACE_TYPE, EGL_WINDOW_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 0, EGL_NONE }, two[] = { EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE };
  EGLConfig all[64], cfg; EGLint n; eglChooseConfig(e, want, all, 64, &n); cfg = all[0];
  for (int i = 0; i < n; i++) { EGLint a; eglGetConfigAttrib(e, all[i], EGL_ALPHA_SIZE, &a); if (!a) { cfg = all[i]; break; } }
  EGLContext g = eglCreateContext(e, cfg, EGL_NO_CONTEXT, two); win = wl_egl_window_create(s, W, H); EGLSurface f = eglCreateWindowSurface(e, cfg, (EGLNativeWindowType)win, 0); eglMakeCurrent(e, f, f, g); eglSwapInterval(e, 1);
  printf("# %s %dx%d\n", glGetString(GL_RENDERER), W, H); fflush(stdout);
  double end = now() + atof(v[1]), tick = now() + 1; int k = 0, all_ = 0;
  while (!closed && now() < end) {
    glViewport(0, 0, W, H); glDisable(GL_SCISSOR_TEST); glClearColor(.1, .2, .3, 1); glClear(GL_COLOR_BUFFER_BIT); glEnable(GL_SCISSOR_TEST); glScissor((all_ * 7) % W, H / 3, 80, 80); glClearColor(1, .8, 0, 1); glClear(GL_COLOR_BUFFER_BIT);
    eglSwapBuffers(e, f); k++; all_++;
    if (now() >= tick) { printf("%d ", k); fflush(stdout); k = 0; tick += 1; }
  }
  printf("\n"); return 0;
}
