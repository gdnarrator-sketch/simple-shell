// Draws with SDL's own Metal renderer: shapes, a picture, blending, a picture drawn into, and reading back.
#include <stdio.h>
#include <string.h>
typedef struct { int x, y, w, h; } Rc; typedef struct { float x, y; } Pt; typedef struct { unsigned char r, g, b, a; } Co; typedef struct { Pt p; Co c; Pt t; } Vx; typedef unsigned char Ev[128];
typedef struct { const char *name; unsigned flags, n, f[16]; int w, h; } Info;
int SDL_Init(unsigned); void *SDL_CreateWindow(const char*, int, int, int, int, unsigned); void *SDL_CreateRenderer(void*, int, unsigned); const char *SDL_GetError(void); int SDL_SetHint(const char*, const char*);
int SDL_SetRenderDrawColor(void*, int, int, int, int), SDL_RenderClear(void*), SDL_RenderFillRect(void*, const Rc*), SDL_RenderDrawLine(void*, int, int, int, int), SDL_RenderCopy(void*, void*, const Rc*, const Rc*), SDL_SetRenderTarget(void*, void*), SDL_SetTextureBlendMode(void*, int), SDL_SetRenderDrawBlendMode(void*, int), SDL_RenderGeometry(void*, void*, const Vx*, int, const int*, int), SDL_UpdateTexture(void*, const Rc*, const void*, int), SDL_PollEvent(void*), SDL_GetRendererInfo(void*, Info*), SDL_RenderReadPixels(void*, const Rc*, unsigned, void*, int), SDL_RenderSetClipRect(void*, const Rc*); void SDL_RenderPresent(void*), SDL_Delay(unsigned); void *SDL_CreateTexture(void*, unsigned, int, int, int);
#define ARGB 372645892u
static int bad; static void ok(const char *n, int c) { printf("%s %s\n", c ? "ok " : "BAD", n); fflush(stdout); bad += !c; }
int main(void) {
  SDL_SetHint("SDL_RENDER_DRIVER", "metal"); if (SDL_Init(0x20)) { printf("init %s\n", SDL_GetError()); return 1; }
  void *w = SDL_CreateWindow("Metal", 300, 200, 640, 400, 4); void *r = SDL_CreateRenderer(w, -1, 0); if (!r) { printf("no renderer: %s\n", SDL_GetError()); return 1; }
  Info i; SDL_GetRendererInfo(r, &i); ok(i.name, !strcmp(i.name, "metal"));
  unsigned px[64 * 64]; for (int y = 0; y < 64; y++) for (int x = 0; x < 64; x++) px[y * 64 + x] = 0xff000000u | (x * 4) << 16 | (y * 4) << 8 | ((x / 8 + y / 8) & 1 ? 255 : 60);
  void *t = SDL_CreateTexture(r, ARGB, 0, 64, 64); SDL_UpdateTexture(t, 0, px, 256); void *to = SDL_CreateTexture(r, ARGB, 2, 100, 100); SDL_SetTextureBlendMode(t, 1);
  for (int f = 0; f < 600; f++) { Ev e; while (SDL_PollEvent(e)) if (*(unsigned*)e == 0x100) return bad;
    SDL_SetRenderTarget(r, to); SDL_SetRenderDrawColor(r, 255, 255, 255, 255); SDL_RenderClear(r); SDL_SetRenderDrawColor(r, 200, 0, 120, 255); Rc a = {0, 0, 50, 20}; SDL_RenderFillRect(r, &a); SDL_SetRenderTarget(r, 0);
    SDL_SetRenderDrawColor(r, 20, 30, 60, 255); SDL_RenderClear(r); SDL_SetRenderDrawColor(r, 255, 80, 0, 255); Rc b = {20, 20, 100, 60}; SDL_RenderFillRect(r, &b); SDL_SetRenderDrawBlendMode(r, 1); SDL_SetRenderDrawColor(r, 0, 255, 0, 128); Rc c = {70, 50, 100, 60}; SDL_RenderFillRect(r, &c);
    SDL_SetRenderDrawColor(r, 255, 255, 255, 255); SDL_RenderDrawLine(r, 20, 380, 620, 300); Rc d = {200, 20, 192, 192}; SDL_RenderCopy(r, t, 0, &d); Rc g = {420, 20, 100, 100}; SDL_RenderCopy(r, to, 0, &g);
    Vx v[3] = {{{300 + f % 100, 230}, {255, 0, 0, 255}}, {{200, 370}, {0, 255, 0, 255}}, {{450, 370}, {0, 0, 255, 255}}}; SDL_RenderGeometry(r, 0, v, 3, 0, 0);
    if (f == 5) { unsigned q[4] = {0}; Rc s = {30, 30, 1, 1}; SDL_RenderReadPixels(r, &s, ARGB, q, 4); ok("a plain color", q[0] == 0xffff5000); printf("%x\n", q[0]); s.x = 75; s.y = 55; SDL_RenderReadPixels(r, &s, ARGB, q, 4); printf("%x\n", q[0]); ok("seen through", (q[0] >> 8 & 255) > 160 && (q[0] >> 16 & 255) < 135); s.x = 203; s.y = 23; SDL_RenderReadPixels(r, &s, ARGB, q, 4); printf("%x\n", q[0]); ok("a picture, upright", (q[0] >> 16 & 255) < 12 && (q[0] >> 8 & 255) < 12); s.x = 430; s.y = 25; SDL_RenderReadPixels(r, &s, ARGB, q, 4); printf("%x\n", q[0]); ok("a picture drawn before, upright", q[0] == 0xffc80078); }
    SDL_RenderPresent(r); SDL_Delay(10); }
  return bad;
}
