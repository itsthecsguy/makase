// Watches a part of the screen. Prints "<ms since 1970> <sum of its pixels>" for each frame the screen makes.
//   eye <x> <y> <width> <height> <milliseconds>
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>
#include "screencopy.h"
static struct wl_shm *shm; static struct wl_output *out; static struct zwlr_screencopy_manager_v1 *man;
static size_t size; static struct wl_buffer *buf; static unsigned char *px; static int done, bad; static uint32_t fmt;
static double now(void) { struct timespec t; clock_gettime(CLOCK_REALTIME, &t); return t.tv_sec * 1e3 + t.tv_nsec / 1e6; }
static void glob(void *d, struct wl_registry *r, uint32_t n, const char *i, uint32_t v) {
  if (!strcmp(i, "wl_shm")) shm = wl_registry_bind(r, n, &wl_shm_interface, 1);
  if (!strcmp(i, "wl_output") && !out) out = wl_registry_bind(r, n, &wl_output_interface, 1);
  if (!strcmp(i, "zwlr_screencopy_manager_v1")) man = wl_registry_bind(r, n, &zwlr_screencopy_manager_v1_interface, 2);
}
static void gone(void *d, struct wl_registry *r, uint32_t n) {}
static const struct wl_registry_listener rl = { glob, gone };
static void buffer(void *d, struct zwlr_screencopy_frame_v1 *f, uint32_t format, uint32_t w, uint32_t h, uint32_t stride) {
  if (!buf) {
    size = (size_t)stride * h; int fd = memfd_create("eye", 0); if (ftruncate(fd, stride * h)) exit(1);
    px = mmap(0, stride * h, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    struct wl_shm_pool *p = wl_shm_create_pool(shm, fd, stride * h); buf = wl_shm_pool_create_buffer(p, 0, w, h, stride, format); fmt = format;
  }
  zwlr_screencopy_frame_v1_copy_with_damage(f, buf);
}
static void hurt(void *d, struct zwlr_screencopy_frame_v1 *f, uint32_t x, uint32_t y, uint32_t w, uint32_t h) {}
static void flags(void *d, struct zwlr_screencopy_frame_v1 *f, uint32_t x) {}
static void ready(void *d, struct zwlr_screencopy_frame_v1 *f, uint32_t a, uint32_t b, uint32_t c) { done = 1; }
static void failed(void *d, struct zwlr_screencopy_frame_v1 *f) { done = bad = 1; }
static const struct zwlr_screencopy_frame_v1_listener fl = { .buffer = buffer, .flags = flags, .ready = ready, .failed = failed, .damage = hurt };
int main(int c, char **v) {
  struct wl_display *d = wl_display_connect(0); if (!d) return 1;
  wl_registry_add_listener(wl_display_get_registry(d), &rl, 0); wl_display_roundtrip(d);
  if (!man || !out || !shm) { fprintf(stderr, "no screencopy\n"); return 1; }
  double end = now() + atoi(v[5]);
  while (now() < end) {
    done = bad = 0;
    struct zwlr_screencopy_frame_v1 *f = zwlr_screencopy_manager_v1_capture_output_region(man, 0, out, atoi(v[1]), atoi(v[2]), atoi(v[3]), atoi(v[4]));
    zwlr_screencopy_frame_v1_add_listener(f, &fl, 0);
    while (!done) if (wl_display_dispatch(d) < 0) return 1;
    if (!bad) { unsigned long s = 5381; for (size_t i = 0; i < size; i += 4) s = s * 33 + *(unsigned *)(px + i); printf("%.1f %lu\n", now(), s); fflush(stdout); } else usleep(2000);
    zwlr_screencopy_frame_v1_destroy(f);
  }
}
