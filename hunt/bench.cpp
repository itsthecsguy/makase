// Times the products and the attention on their own, on made-up numbers. bench <name> <threads> <kernel>
#include "ggml.h"
#include "ggml-cpu.h"
#include <algorithm>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <vector>
#ifdef MINE
extern "C" bool mk_use_kernel(const char *);
#else
extern "C" { __attribute__((weak)) const char *mk_kernel(); }
#endif
static float rnd() { static unsigned long long s = 88172645463325252ull; s ^= s << 13; s ^= s >> 7; s ^= s << 17; return (s >> 40) / 8388608.0f - 1.0f; }
static std::vector<float> many(size_t n, float by) { std::vector<float> v(n); for (auto &x : v) x = by * rnd(); return v; }
static double run(ggml_context *ctx, ggml_cgraph *g, int threads) {
    std::vector<double> t; auto start = std::chrono::steady_clock::now();
    do { auto a = std::chrono::steady_clock::now(); ggml_graph_compute_with_ctx(ctx, g, threads); t.push_back(std::chrono::duration<double, std::micro>(std::chrono::steady_clock::now() - a).count()); }
    while (t.size() < 5 || std::chrono::duration<double>(std::chrono::steady_clock::now() - start).count() < 0.12);
    std::sort(t.begin(), t.end()); return t[t.size() / 4];
}
int main(int, char **a) {
    const int threads = atoi(a[2]);
#ifdef MINE
    if (!mk_use_kernel(a[3][0] ? a[3] : nullptr) && a[3][0] && a[3][0] != 'o') { return 0; }
#else
    printf("%s", mk_kernel ? "" : "");
#endif
    ggml_cpu_init(); printf("%-22s %d threads, us | products", a[1], threads);
    {
        ggml_context *ctx = ggml_init({size_t(400) << 20, nullptr, false}); std::vector<ggml_tensor *> w; auto from = many(1536 * 576, 0.3f);
        for (int i = 0; i < 48; ++i) { auto *t = ggml_new_tensor_2d(ctx, GGML_TYPE_Q4_0, i % 2 ? 1536 : 576, i % 2 ? 576 : 1536); ggml_quantize_chunk(GGML_TYPE_Q4_0, from.data(), t->data, 0, t->ne[1], t->ne[0], nullptr); w.push_back(t); }
        for (int n : {1, 2, 3, 5, 6, 7, 8}) {
            ggml_context *c = ggml_init({size_t(400) << 20, nullptr, false}); auto *x = ggml_new_tensor_2d(c, GGML_TYPE_F32, 576, n); auto in = many(576 * n, 4); std::copy(in.begin(), in.end(), (float *) x->data);
            for (auto *t : w) { x = ggml_mul_mat(c, t, x); } auto *g = ggml_new_graph(c); ggml_build_forward_expand(g, x); printf(" %d:%.0f", n, run(c, g, threads)); ggml_free(c);
        }
    }
    printf(" | attention, x30");
    for (int kept : {150, 700, 1800}) for (int n : {1, 3, 16}) {
        ggml_context *c = ggml_init({size_t(400) << 20, nullptr, false}); auto *g = ggml_new_graph(c);
        auto *mask = ggml_new_tensor_2d(c, GGML_TYPE_F16, kept, n); for (int i = 0; i < n; ++i) for (int j = 0; j < kept; ++j) ((ggml_fp16_t *) mask->data)[i * kept + j] = j >= kept - n + i + 1 ? 0xFC00 : 0;
        for (int l = 0; l < 30; ++l) {
            auto *q = ggml_new_tensor_3d(c, GGML_TYPE_F32, 64, n, 9); auto *k = ggml_new_tensor_3d(c, GGML_TYPE_F16, 64, kept, 3); auto *v = ggml_new_tensor_3d(c, GGML_TYPE_F16, 64, kept, 3);
            auto qq = many(64 * n * 9, 1), kk = many(64 * kept * 3, 2); std::copy(qq.begin(), qq.end(), (float *) q->data); ggml_fp32_to_fp16_row(kk.data(), (ggml_fp16_t *) k->data, kk.size()); ggml_fp32_to_fp16_row(kk.data(), (ggml_fp16_t *) v->data, kk.size());
            ggml_build_forward_expand(g, ggml_flash_attn_ext(c, q, k, v, mask, 0.125f, 0, 0));
        }
        printf(" %dx%d:%.0f", n, kept, run(c, g, threads)); ggml_free(c);
    }
    printf("\n");
}
