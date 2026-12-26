// Attention of a few new tokens over all kept ones, for heads of 64 numbers
// and a memory of 16-bit floats, which is what the model has.
//
// The sums are those of ggml_compute_forward_flash_attn_ext_f16_one_chunk in
// the same order, so every bit is the same. It is faster because a kept token
// is turned into 32-bit floats once for all that look at it, the running sums
// stay in registers, and the weights come eight at a time.
//
// One thing differs on purpose. For a single new token and 512 or more kept
// ones ggml gives each thread a part of the kept ones, which rounds in another
// way for each number of threads. Here the result is always that of one thread.

#include "kernels.h"

#include "common.h"
#include "ggml-cpu.h"
#include "simd-mappings.h"

#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <cstring>

namespace {

constexpr int WIDTH = 64;
// How many kept tokens are read at a time, and for how many new ones.
constexpr int KEPT = 32;
constexpr int NEW = 16;

// The steps of expf in glibc, which come from the Arm Optimized Routines. They
// give the same float for every number from -87 to 0. The table holds 2^(i/32)
// with i taken off the exponent.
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
constexpr double PER_STEP = 0x1.71547652b82fep+0 * 32;
constexpr double C0 = 0x1.c6af84b912394p-5 / 32 / 32 / 32;
constexpr double C1 = 0x1.ebfce50fac4f3p-3 / 32 / 32;
constexpr double C2 = 0x1.62e42ff0c52d6p-1 / 32;

#if defined(__x86_64__)

constexpr int LANES = 8;
using Floats = __m256;

inline Floats load(const float *p) {
    return _mm256_loadu_ps(p);
}

inline Floats load(const ggml_fp16_t *p) {
    return _mm256_cvtph_ps(_mm_loadu_si128((const __m128i *) p));
}

inline void store(float *p, Floats v) {
    _mm256_storeu_ps(p, v);
}

inline Floats all(float x) {
    return _mm256_set1_ps(x);
}

inline Floats times(Floats a, Floats b) {
    return _mm256_mul_ps(a, b);
}

// sum + a * b in one step.
inline Floats plus(Floats sum, Floats a, Floats b) {
    return _mm256_fmadd_ps(a, b, sum);
}

inline __m128 exp4(__m256d x) {
    const __m256d shift = _mm256_set1_pd(0x1.8p+52), per_step = _mm256_set1_pd(PER_STEP);
    // The product is not rounded on its own, here and for r. Of all floats one
    // comes out different otherwise.
    const __m256d k = _mm256_fmadd_pd(x, per_step, shift);
    const __m256i bits = _mm256_castpd_si256(k);
    const __m256d r = _mm256_fmsub_pd(x, per_step, _mm256_sub_pd(k, shift));
    // Not with a gather, which is slow on Intel up to the 11th generation.
    alignas(32) uint64_t i[4];
    _mm256_store_si256((__m256i *) i, _mm256_and_si256(bits, _mm256_set1_epi64x(31)));
    const __m256i power = _mm256_set_epi64x((int64_t) POWERS.of[i[3]], (int64_t) POWERS.of[i[2]], (int64_t) POWERS.of[i[1]], (int64_t) POWERS.of[i[0]]);
    const __m256d scale = _mm256_castsi256_pd(_mm256_add_epi64(power, _mm256_slli_epi64(bits, 47)));
    const __m256d a = _mm256_fmadd_pd(_mm256_set1_pd(C0), r, _mm256_set1_pd(C1));
    const __m256d b = _mm256_fmadd_pd(_mm256_set1_pd(C2), r, _mm256_set1_pd(1.0));
    return _mm256_cvtpd_ps(_mm256_mul_pd(_mm256_fmadd_pd(a, _mm256_mul_pd(r, r), b), scale));
}

inline void exp8(const float *x, float *out) {
    _mm_storeu_ps(out, exp4(_mm256_cvtps_pd(_mm_loadu_ps(x))));
    _mm_storeu_ps(out + 4, exp4(_mm256_cvtps_pd(_mm_loadu_ps(x + 4))));
}

// `q` times each of eight kept tokens. In the order of ggml_vec_dot_f16_f32.
inline void dot8(const float *q, const float (*k)[WIDTH], float *out) {
    __m256 p[8];
    for (int c = 0; c < 8; ++c) {
        __m256 sum[4];
        for (int i = 0; i < 4; ++i) {
            sum[i] = _mm256_fmadd_ps(load(k[c] + 32 + 8 * i), load(q + 32 + 8 * i), _mm256_mul_ps(load(k[c] + 8 * i), load(q + 8 * i)));
        }
        p[c] = _mm256_add_ps(_mm256_add_ps(sum[0], sum[1]), _mm256_add_ps(sum[2], sum[3]));
    }
    // The upper half of each on the lower, then neighbours, then the two left.
    __m256 h[4];
    for (int c = 0; c < 4; ++c) {
        h[c] = _mm256_add_ps(_mm256_permute2f128_ps(p[c], p[c + 4], 0x20), _mm256_permute2f128_ps(p[c], p[c + 4], 0x31));
    }
    const __m256 u = _mm256_add_ps(_mm256_unpacklo_ps(h[0], h[1]), _mm256_unpackhi_ps(h[0], h[1]));
    const __m256 v = _mm256_add_ps(_mm256_unpacklo_ps(h[2], h[3]), _mm256_unpackhi_ps(h[2], h[3]));
    _mm256_storeu_ps(out, _mm256_add_ps(_mm256_shuffle_ps(u, v, 0x44), _mm256_shuffle_ps(u, v, 0xEE)));
}

#else

constexpr int LANES = 4;
using Floats = float32x4_t;

inline Floats load(const float *p) {
    return vld1q_f32(p);
}

inline Floats load(const ggml_fp16_t *p) {
    return vcvt_f32_f16(vld1_f16((const __fp16 *) p));
}

inline void store(float *p, Floats v) {
    vst1q_f32(p, v);
}

inline Floats all(float x) {
    return vdupq_n_f32(x);
}

inline Floats times(Floats a, Floats b) {
    return vmulq_f32(a, b);
}

// sum + a * b in one step.
inline Floats plus(Floats sum, Floats a, Floats b) {
    return vfmaq_f32(sum, a, b);
}

inline float32x2_t exp2(float64x2_t x) {
    const float64x2_t z = vmulq_f64(x, vdupq_n_f64(PER_STEP));
    const float64x2_t r = vsubq_f64(z, vrndaq_f64(z));
    const int64x2_t k = vcvtaq_s64_f64(z);
    const uint64x2_t power = vcombine_u64(vld1_u64(&POWERS.of[vgetq_lane_s64(k, 0) & 31]), vld1_u64(&POWERS.of[vgetq_lane_s64(k, 1) & 31]));
    const float64x2_t scale = vreinterpretq_f64_u64(vaddq_u64(power, vshlq_n_u64(vreinterpretq_u64_s64(k), 47)));
    const float64x2_t a = vfmaq_f64(vdupq_n_f64(C1), vdupq_n_f64(C0), r);
    const float64x2_t b = vfmaq_f64(vdupq_n_f64(1.0), vdupq_n_f64(C2), r);
    return vcvt_f32_f64(vmulq_f64(vfmaq_f64(b, a, vmulq_f64(r, r)), scale));
}

inline void exp8(const float *x, float *out) {
    for (int i = 0; i < 8; i += 2) {
        vst1_f32(out + i, exp2(vcvt_f64_f32(vld1_f32(x + i))));
    }
}

// `q` times each of eight kept tokens. In the order of ggml_vec_dot_f16_f32.
inline void dot8(const float *q, const float (*k)[WIDTH], float *out) {
    for (int c = 0; c < 8; ++c) {
        float32x4_t sum[4];
        for (int i = 0; i < 4; ++i) {
            sum[i] = vmulq_f32(load(k[c] + 4 * i), load(q + 4 * i));
        }
        for (int i = 4; i < 16; ++i) {
            sum[i % 4] = vfmaq_f32(sum[i % 4], load(k[c] + 4 * i), load(q + 4 * i));
        }
        out[c] = vaddvq_f32(vaddq_f32(vaddq_f32(sum[0], sum[2]), vaddq_f32(sum[1], sum[3])));
    }
}

#endif

constexpr int PARTS = WIDTH / LANES;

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

// How many of `n` numbers are not zero, and how many are not minus infinity.
inline void look_at(const float *mask, int n, int &marked, int &open) {
    marked = open = 0;
    for (int c = 0; c < n; ++c) {
        marked += mask[c] != 0.0f;
        open += mask[c] != -INFINITY;
    }
}

// Goes over all kept tokens for `n` looks at the same head of the memory.
void attend(Look *looks, int n, const char *keys, size_t key_step, const char *values, size_t value_step, int64_t kept, float scale) {
    alignas(32) float K[KEPT][WIDTH], V[KEPT][WIDTH], mask[NEW][KEPT];
    for (int i = 0; i < n; ++i) {
        looks[i].highest = -INFINITY;
        looks[i].weights = 0.0f;
        memset(looks[i].values, 0, sizeof(looks[i].values));
    }
    for (int64_t from = 0; from < kept; from += KEPT) {
        const int cells = (int) std::min<int64_t>(KEPT, kept - from);
        // What is added to a score. Minus infinity hides the cell, and so the
        // ones past the end.
        int marked[NEW], open[NEW], seen = 0;
        for (int i = 0; i < n; ++i) {
            for (int c = 0; c < KEPT; ++c) {
                mask[i][c] = c >= cells ? -INFINITY : 0.0f;
            }
            if (looks[i].mask != nullptr) {
                ggml_cpu_fp16_to_fp32(looks[i].mask + from, mask[i], cells);
            }
            look_at(mask[i], KEPT, marked[i], open[i]);
            seen += open[i];
        }
        if (seen == 0) {
            continue;
        }
        memset(K[cells / 8 * 8], 0, (KEPT - cells / 8 * 8) * sizeof(K[0]));
        for (int c = 0; c < cells; ++c) {
            const ggml_fp16_t *key = (const ggml_fp16_t *) (keys + (from + c) * key_step), *value = (const ggml_fp16_t *) (values + (from + c) * value_step);
            for (int p = 0; p < PARTS; ++p) {
                store(K[c] + LANES * p, load(key + LANES * p));
                store(V[c] + LANES * p, load(value + LANES * p));
            }
        }
        for (int i = 0; i < n; ++i) {
            Look &look = looks[i];
            if (open[i] == 0) {
                continue;
            }
            alignas(32) float score[KEPT], below[KEPT], weight[KEPT];
            // By how much a new highest score shrinks what was there before.
            float shrink[KEPT];
            for (int c = 0; c < KEPT; c += 8) {
                dot8(look.query, K + c, score + c);
            }
            int higher = 0;
            for (int c = 0; c < KEPT; ++c) {
                score[c] *= scale;
                higher += score[c] > look.highest;
            }
            // Most of the time every cell is open and none has a new highest score.
            const bool plain = marked[i] == 0 && higher == 0;
            if (plain) {
                for (int c = 0; c < KEPT; ++c) {
                    below[c] = score[c] - look.highest;
                }
            } else {
                for (int c = 0; c < KEPT; ++c) {
                    shrink[c] = 1.0f;
                    below[c] = 0.0f;
                    if (mask[i][c] == -INFINITY) {
                        continue;
                    }
                    score[c] += mask[i][c];
                    if (score[c] > look.highest) {
                        shrink[c] = expf(look.highest - score[c]);
                        look.highest = score[c];
                    }
                    below[c] = score[c] - look.highest;
                }
            }
            int far = 0;
            for (int c = 0; c < KEPT; ++c) {
                far += below[c] < -87.0f;
            }
            for (int c = 0; c < KEPT; c += 8) {
                exp8(below + c, weight + c);
            }
            if (far != 0) {
                for (int c = 0; c < KEPT; ++c) {
                    weight[c] = expf(below[c]);
                }
            }
            Floats sum[PARTS];
#pragma GCC unroll 16
            for (int p = 0; p < PARTS; ++p) {
                sum[p] = load(look.values + LANES * p);
            }
            float weights = look.weights;
            for (int c = 0; c < cells; ++c) {
                if (!plain) {
                    if (mask[i][c] == -INFINITY) {
                        continue;
                    }
                    const Floats by = all(shrink[c]);
#pragma GCC unroll 16
                    for (int p = 0; p < PARTS; ++p) {
                        sum[p] = times(sum[p], by);
                    }
                }
                const Floats by = all(weight[c]);
#pragma GCC unroll 16
                for (int p = 0; p < PARTS; ++p) {
                    sum[p] = plus(sum[p], load(V[c] + LANES * p), by);
                }
                // In one step too, as the compiler does it in ggml.
                weights = plain ? weights + weight[c] : fmaf(weights, shrink[c], weight[c]);
            }
            look.weights = weights;
#pragma GCC unroll 16
            for (int p = 0; p < PARTS; ++p) {
                store(look.values + LANES * p, sum[p]);
            }
        }
    }
    for (int i = 0; i < n; ++i) {
        const Floats by = all(looks[i].weights == 0.0f ? 0.0f : 1.0f / looks[i].weights);
        for (int p = 0; p < PARTS; ++p) {
            store(looks[i].out + LANES * p, times(load(looks[i].values + LANES * p), by));
        }
    }
}

} // namespace

bool mk_attention(const ggml_compute_params *params, ggml_tensor *dst, bool is_wide) {
    const ggml_tensor *q = dst->src[0], *k = dst->src[1], *v = dst->src[2], *mask = dst->src[3];
    float option[3];
    memcpy(option, dst->op_params, sizeof(option));
    const float scale = option[0], max_bias = option[1], softcap = option[2];
    if (params->use_ref || max_bias != 0.0f || softcap != 0.0f || q->type != GGML_TYPE_F32 || k->type != GGML_TYPE_F16 || v->type != GGML_TYPE_F16 ||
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
    // ggml adds up in another order for this many.
    if (q->ne[1] >= GGML_FA_TILE_Q) {
        static const char *many = getenv("MAKASE_MANY"); // for measuring only
        if (many != nullptr && strcmp(many, "off") == 0) {
            return false;
        }
        mk_attention_many(params, dst, is_wide && (many == nullptr || strcmp(many, "narrow") != 0));
        return true;
    }
    const int64_t tokens = q->ne[1], heads = q->ne[2], share = heads / k->ne[2], all_looks = tokens * heads;
    const int64_t end = all_looks * (params->ith + 1) / params->nth;
    for (int64_t at = all_looks * params->ith / params->nth; at < end;) {
        const int64_t head = at / tokens / share;
        Look looks[NEW];
        int n = 0;
        for (; n < NEW && at < end && at / tokens / share == head; ++n, ++at) {
            const int64_t token = at % tokens, h = at / tokens;
            looks[n].query = (const float *) ((const char *) q->data + token * q->nb[1] + h * q->nb[2]);
            looks[n].mask = mask == nullptr ? nullptr : (const ggml_fp16_t *) ((const char *) mask->data + token * mask->nb[1] + h % mask->ne[2] * mask->nb[2]);
            looks[n].out = (float *) ((char *) dst->data + (h + token * dst->ne[1]) * dst->nb[1]);
        }
        attend(looks, n, (const char *) k->data + head * k->nb[2], k->nb[1], (const char *) v->data + head * v->nb[2], v->nb[1], k->ne[1], scale);
    }
    return true;
}
