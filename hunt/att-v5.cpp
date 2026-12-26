// Attention of a few new tokens over all kept ones, for heads of 64 numbers
// and a memory of 16-bit floats, which is what the model has.
//
// The sums are those of ggml_compute_forward_flash_attn_ext_f16_one_chunk in
// the same order, so every bit is the same. It is faster because a kept token
// is turned into 32-bit floats once for all that look at it, the running sums
// stay in registers, and the weights come many at a time.
//
// One thing differs on purpose. For a single new token and 512 or more kept
// ones ggml gives each thread a part of the kept ones, which rounds in another
// way for each number of threads. Here the result is always that of one thread.

#include "kernels.h"

#include "common.h"
#include "ggml-cpu.h"
#include "simd-mappings.h"

#include <cmath>
#include <cstring>

namespace {

constexpr int WIDTH = 64;
constexpr int PARTS = WIDTH / LANES;
// How many kept tokens are read at a time, and for how many new ones.
constexpr int KEPT = 32;
constexpr int NEW = 16;

inline Floats load(const float *p) {
    Floats v;
    memcpy(&v, p, sizeof(v));
    return v;
}

inline void store(float *p, Floats v) {
    memcpy(p, &v, sizeof(v));
}

inline void widen(const char *from, float *to) {
    for (int p = 0; p < LANES; p += LANES) {
#if defined(__x86_64__)
        store(to + p, _mm256_cvtph_ps(_mm_loadu_si128((const __m128i *) ((const ggml_fp16_t *) from + p))));
#else
        store(to + p, vcvt_f32_f16(vld1_f16((const __fp16 *) from + p)));
#endif
    }
}

// In the order of ggml_vec_dot_f16_f32.
inline float dot(const float *a, const float *b) {
    Floats sum[4] = {};
#pragma GCC unroll 16
    for (int p = 0; p < PARTS; ++p) {
        sum[p % 4] = plus(sum[p % 4], load(a + LANES * p), load(b + LANES * p));
    }
#if defined(__x86_64__)
    return total((sum[0] + sum[1]) + (sum[2] + sum[3]));
#else
    return total((sum[0] + sum[2]) + (sum[1] + sum[3]));
#endif
}

// The steps of expf in glibc, which come from the Arm Optimized Routines, so
// that the compiler can do several at once. They give the same float for every
// number from -87 to 0. The table holds 2^(i/32) with i taken off the exponent.
struct Powers {
    uint64_t of[32];
    Powers() {
        for (uint64_t i = 0; i < 32; ++i) {
            const double power = exp2(i / 32.0);
            memcpy(&of[i], &power, sizeof(power));
            of[i] -= i << 47;
        }
    }
};
const Powers POWERS;

void exp_all(const float *x, float *out, int n) {
    constexpr double PER_STEP = 0x1.71547652b82fep+0 * 32, SHIFT = 0x1.8p+52;
    constexpr double C0 = 0x1.c6af84b912394p-5 / 32 / 32 / 32, C1 = 0x1.ebfce50fac4f3p-3 / 32 / 32, C2 = 0x1.62e42ff0c52d6p-1 / 32;
    alignas(32) double r[KEPT], scale[KEPT];
    alignas(32) uint64_t step[KEPT];
    for (int i = 0; i < n; ++i) {
        // glibc rounds to a step in another way on each of the two, and of all
        // floats one comes out different with the wrong one.
#if defined(__x86_64__)
        const double k = fma(x[i], PER_STEP, SHIFT);
        r[i] = fma(x[i], PER_STEP, SHIFT - k);
        memcpy(&step[i], &k, sizeof(k));
#else
        const double z = x[i] * PER_STEP, k = round(z);
        r[i] = z - k;
        step[i] = (uint64_t) (int64_t) k;
#endif
    }
    for (int i = 0; i < n; ++i) {
        const uint64_t bits = POWERS.of[step[i] % 32] + (step[i] << 47);
        memcpy(&scale[i], &bits, sizeof(bits));
    }
    for (int i = 0; i < n; ++i) {
        out[i] = (float) (fma(fma(C0, r[i], C1), r[i] * r[i], fma(C2, r[i], 1.0)) * scale[i]);
    }
    for (int i = 0; i < n; ++i) {
        if (x[i] < -87.0f) {
            out[i] = expf(x[i]);
        }
    }
}

// What one new token does in one head.
struct Look {
    const float *query;
    const ggml_fp16_t *mask; // or null
    float *out;
    // The highest score so far, the sum of the weights, and the kept values
    // times their weights.
    float highest, weights;
    float values[WIDTH];
};

// Goes over all kept tokens for `n` looks at the same head of the memory.
void attend(Look *looks, int n, const char *keys, size_t key_step, const char *values, size_t value_step, int64_t kept, float scale) {
    // Two arrays of 8 KB lie so that a processor takes a key it reads for the
    // value it wrote 8 KB further on, and waits. Side by side they do not.
    struct alignas(64) {
        float key[WIDTH], value[WIDTH];
    } wide[KEPT] = {};
    for (int64_t from = 0; from < kept; from += KEPT) {
        const int cells = (int) std::min<int64_t>(KEPT, kept - from);
        bool ready = false;
        for (int i = 0; i < n; ++i) {
            Look &look = looks[i];
            alignas(32) float score[KEPT], shift[KEPT], shrink[KEPT], below[KEPT], weight[KEPT];
            // What is added to a score. Minus infinity hides the cell.
            if (look.mask != nullptr) {
                ggml_cpu_fp16_to_fp32(look.mask + from, shift, cells);
                if (std::all_of(shift, shift + cells, [](float x) { return x == -INFINITY; })) {
                    continue;
                }
            } else {
                std::fill_n(shift, KEPT, 0.0f);
            }
            for (int c = 0; !ready && c < cells; ++c) {
                const char *k = keys + (from + c) * key_step, *v = values + (from + c) * value_step;
                for (int p = 0; p < WIDTH; p += LANES) {
                    widen(k + 2 * p, wide[c].key + p);
                    widen(v + 2 * p, wide[c].value + p);
                }
            }
            ready = true;
            for (int c = cells; c < KEPT; ++c) {
                shift[c] = -INFINITY;
            }
            int higher = 0;
            for (int c = 0; c < KEPT; ++c) {
                score[c] = dot(look.query, wide[c].key);
            }
            for (int c = 0; c < KEPT; ++c) {
                score[c] = score[c] * scale + shift[c];
                higher += score[c] > look.highest;
            }
            // Most of the time none is higher than all before.
            for (int c = 0; c < KEPT; ++c) {
                below[c] = score[c] - look.highest;
            }
            for (int c = 0; higher != 0 && c < KEPT; ++c) {
                // By how much a new highest score shrinks what was there before.
                shrink[c] = score[c] > look.highest ? expf(look.highest - score[c]) : 1.0f;
                look.highest = std::max(look.highest, score[c]);
                below[c] = score[c] == -INFINITY ? score[c] : score[c] - look.highest;
            }
            for (int c = 0; c < KEPT; ++c) weight[c] = expf(below[c]);
            Floats sum[PARTS];
#pragma GCC unroll 16
            for (int p = 0; p < PARTS; ++p) {
                sum[p] = load(look.values + LANES * p);
            }
            float weights = look.weights;
            // A hidden cell has the weight 0 and changes nothing.
            for (int c = 0; c < KEPT; ++c) {
                if (higher != 0) {
#pragma GCC unroll 16
                    for (int p = 0; p < PARTS; ++p) {
                        sum[p] = sum[p] * all(shrink[c]);
                    }
                }
#pragma GCC unroll 16
                for (int p = 0; p < PARTS; ++p) {
                    sum[p] = plus(sum[p], load(wide[c].value + LANES * p), all(weight[c]));
                }
                // In one step too, as the compiler does it in ggml.
                weights = higher != 0 ? fmaf(weights, shrink[c], weight[c]) : weights + weight[c];
            }
            look.weights = weights;
#pragma GCC unroll 16
            for (int p = 0; p < PARTS; ++p) {
                store(look.values + LANES * p, sum[p]);
            }
        }
    }
    for (int i = 0; i < n; ++i) {
        const float by = looks[i].weights == 0.0f ? 0.0f : 1.0f / looks[i].weights;
        for (int p = 0; p < WIDTH; ++p) {
            looks[i].out[p] = looks[i].values[p] * by;
        }
    }
}

} // namespace

bool mk_attention(const ggml_compute_params *params, ggml_tensor *dst) {
    const ggml_tensor *q = dst->src[0], *k = dst->src[1], *v = dst->src[2], *mask = dst->src[3];
    float option[3];
    memcpy(option, dst->op_params, sizeof(option));
    const float scale = option[0], max_bias = option[1], softcap = option[2];
    // ggml goes another way for GGML_FA_TILE_Q new tokens or more.
    if (params->use_ref || max_bias != 0.0f || softcap != 0.0f || q->type != GGML_TYPE_F32 || k->type != GGML_TYPE_F16 || v->type != GGML_TYPE_F16 || q->ne[1] >= GGML_FA_TILE_Q ||
        q->ne[0] != WIDTH || k->ne[0] != WIDTH || v->ne[0] != WIDTH || q->ne[3] != 1 || k->ne[3] != 1 || v->ne[3] != 1 || k->ne[2] != v->ne[2] || q->ne[2] % k->ne[2] != 0 ||
        q->nb[0] != sizeof(float) || k->nb[0] != sizeof(ggml_fp16_t) || v->nb[0] != sizeof(ggml_fp16_t) || dst->nb[0] != sizeof(float) ||
        (mask != nullptr && (mask->type != GGML_TYPE_F16 || mask->ne[3] != 1))) {
        return false;
    }
    for (int i = 4; i < GGML_MAX_SRC; ++i) {
        if (dst->src[i] != nullptr) {
            return false;
        }
    }
    const int64_t tokens = q->ne[1], heads = q->ne[2], same = tokens * (heads / k->ne[2]);
    share(params, tokens * heads, 4, [&](int64_t at, int64_t end) {
        while (at < end) {
            const int64_t head = at / same;
            Look looks[NEW];
            int n = 0;
            for (; n < NEW && at < end && at / same == head; ++n, ++at) {
                const int64_t token = at % tokens, h = at / tokens;
                looks[n] = {};
                looks[n].query = (const float *) ((const char *) q->data + token * q->nb[1] + h * q->nb[2]);
                looks[n].mask = mask == nullptr ? nullptr : (const ggml_fp16_t *) ((const char *) mask->data + token * mask->nb[1] + h % mask->ne[2] * mask->nb[2]);
                looks[n].out = (float *) ((char *) dst->data + (h + token * dst->ne[1]) * dst->nb[1]);
                looks[n].highest = -INFINITY;
            }
            attend(looks, n, (const char *) k->data + head * k->nb[2], k->nb[1], (const char *) v->data + head * v->nb[2], v->nb[1], k->ne[1], scale);
        }
    });
    return true;
}
