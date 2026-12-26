// Attention of 64 new tokens or more over all kept ones, which is how a list
// of names is read. The other half of attention.cpp.
//
// The sums are those of ggml_compute_forward_flash_attn_ext_tiled in the same
// order, so every bit is the same. It is faster because a tile of the memory
// is turned into 32-bit floats eight tokens at a time, a mask is looked at as
// whole numbers, a token does no work for tiles it cannot see, no work is done
// for rows that only fill up a tile, and because it uses 512 bits if the
// processor has them.

#include "kernels.h"

#include "common.h"
#include "ggml-cpu.h"
#include "simd-mappings.h"

#include <cmath>
#include <cstring>

#if defined(__x86_64__)
#include <immintrin.h>
#else
#include <arm_neon.h>
#endif

namespace {

constexpr int TILE = 64;
// ggml adds the weights up tile by tile, so its tiles are part of the sum.
static_assert(ggml_fa_tile_config::KV == TILE);

// How many looks share one conversion of the memory.
constexpr int SLAB = 96;

// What one new token does in one head.
struct Glance {
    alignas(64) float values[TILE];
    const float *query;
    const ggml_fp16_t *mask; // or null
    // What is added to the scores of this tile, or null for nothing.
    const float *marks;
    float *out;
    float highest, weights;
};

#if defined(__x86_64__)

namespace narrow {
#define TARGET
#define LANES 8
#define COLUMNS 2
#define ROWS 6
using Vec = __m256;
inline Vec vload(const float *p) { return _mm256_loadu_ps(p); }
inline void vstore(float *p, Vec v) { _mm256_storeu_ps(p, v); }
inline Vec vall(float x) { return _mm256_set1_ps(x); }
inline Vec vtimes(Vec a, Vec b) { return _mm256_mul_ps(a, b); }
inline Vec vadd(Vec a, Vec b) { return _mm256_add_ps(a, b); }
inline Vec vminus(Vec a, Vec b) { return _mm256_sub_ps(a, b); }
inline Vec vmost(Vec a, Vec b) { return _mm256_max_ps(a, b); }
inline Vec vplus(Vec sum, Vec a, Vec b) { return _mm256_fmadd_ps(a, b, sum); }
inline float half_highest(__m256 v) {
    __m128 x = _mm_max_ps(_mm256_castps256_ps128(v), _mm256_extractf128_ps(v, 1));
    x = _mm_max_ps(x, _mm_movehl_ps(x, x));
    return _mm_cvtss_f32(_mm_max_ss(x, _mm_movehdup_ps(x)));
}
inline float vhighest(Vec v) { return half_highest(v); }
// ggml_vec_soft_max_f32 adds eight weights in this order, then that to a double.
inline double vsum(double sum, __m256 v) {
    __m128 x = _mm_add_ps(_mm256_extractf128_ps(v, 1), _mm256_castps256_ps128(v));
    x = _mm_add_ps(x, _mm_movehl_ps(x, x));
    return sum + (double) _mm_cvtss_f32(_mm_add_ss(x, _mm_movehdup_ps(x)));
}
// ggml's own.
inline Vec vexp(Vec x) {
    const Vec r = vall(0x1.8p23f), z = _mm256_fmadd_ps(x, vall(0x1.715476p+0f), r), n = _mm256_sub_ps(z, r);
    const Vec b = _mm256_fnmadd_ps(n, vall(0x1.7f7d1cp-20f), _mm256_fnmadd_ps(n, vall(0x1.62e4p-1f), x));
    const __m256i e = _mm256_slli_epi32(_mm256_castps_si256(z), 23);
    const Vec k = _mm256_castsi256_ps(_mm256_add_epi32(e, _mm256_castps_si256(vall(1))));
    const Vec size = _mm256_andnot_ps(vall(-0.f), n), far = _mm256_cmp_ps(size, vall(126), _CMP_GT_OQ), u = _mm256_mul_ps(b, b);
    const Vec j = _mm256_fmadd_ps(_mm256_fmadd_ps(_mm256_fmadd_ps(vall(0x1.0e4020p-7f), b, vall(0x1.573e2ep-5f)), u, _mm256_fmadd_ps(vall(0x1.555e66p-3f), b, vall(0x1.fffdb6p-2f))), u,
                                  _mm256_mul_ps(vall(0x1.ffffecp-1f), b));
    const Vec near = _mm256_fmadd_ps(j, k, k);
    if (!_mm256_movemask_ps(far)) {
        return near;
    }
    const __m256i g = _mm256_and_si256(_mm256_castps_si256(_mm256_cmp_ps(n, _mm256_setzero_ps(), _CMP_LE_OQ)), _mm256_set1_epi32((int) 0x82000000u));
    const Vec s1 = _mm256_castsi256_ps(_mm256_add_epi32(g, _mm256_set1_epi32(0x7f000000))), s2 = _mm256_castsi256_ps(_mm256_sub_epi32(e, g));
    const Vec beyond = _mm256_cmp_ps(size, vall(192), _CMP_GT_OQ);
    return _mm256_blendv_ps(_mm256_blendv_ps(near, _mm256_mul_ps(_mm256_fmadd_ps(s2, j, s2), s1), far), _mm256_mul_ps(s1, s1), beyond);
}
#include "attention_many.inc"
} // namespace narrow

namespace wide {
#define TARGET __attribute__((target("avx512f,avx512bw,avx512dq,avx512vl")))
#define LANES 16
#define COLUMNS 4
#define ROWS 6
using Vec = __m512;
TARGET inline Vec vload(const float *p) { return _mm512_loadu_ps(p); }
TARGET inline void vstore(float *p, Vec v) { _mm512_storeu_ps(p, v); }
TARGET inline Vec vall(float x) { return _mm512_set1_ps(x); }
TARGET inline Vec vtimes(Vec a, Vec b) { return _mm512_mul_ps(a, b); }
TARGET inline Vec vadd(Vec a, Vec b) { return _mm512_add_ps(a, b); }
TARGET inline Vec vminus(Vec a, Vec b) { return _mm512_sub_ps(a, b); }
TARGET inline Vec vmost(Vec a, Vec b) { return _mm512_max_ps(a, b); }
TARGET inline Vec vplus(Vec sum, Vec a, Vec b) { return _mm512_fmadd_ps(a, b, sum); }
TARGET inline __m256 upper(Vec v) { return _mm512_extractf32x8_ps(v, 1); }
TARGET inline float vhighest(Vec v) { return _mm512_reduce_max_ps(v); }
// Eight and then eight, as above.
TARGET inline double vsum(double sum, Vec v) {
    const __m256 low = _mm512_castps512_ps256(v), high = upper(v);
    const __m256 x = _mm256_add_ps(_mm256_permute2f128_ps(low, high, 0x31), _mm256_permute2f128_ps(low, high, 0x20));
    const __m256 y = _mm256_add_ps(x, _mm256_permute_ps(x, 0xEE));
    const __m256 z = _mm256_add_ps(y, _mm256_movehdup_ps(y));
    return sum + (double) _mm_cvtss_f32(_mm256_castps256_ps128(z)) + (double) _mm_cvtss_f32(_mm256_extractf128_ps(z, 1));
}
TARGET inline Vec vexp(Vec x) {
    const Vec r = vall(0x1.8p23f), z = _mm512_fmadd_ps(x, vall(0x1.715476p+0f), r), n = _mm512_sub_ps(z, r);
    const Vec b = _mm512_fnmadd_ps(n, vall(0x1.7f7d1cp-20f), _mm512_fnmadd_ps(n, vall(0x1.62e4p-1f), x));
    const __m512i e = _mm512_slli_epi32(_mm512_castps_si512(z), 23);
    const Vec k = _mm512_castsi512_ps(_mm512_add_epi32(e, _mm512_castps_si512(vall(1))));
    const Vec size = _mm512_abs_ps(n), u = _mm512_mul_ps(b, b);
    const __mmask16 far = _mm512_cmp_ps_mask(size, vall(126), _CMP_GT_OQ);
    const Vec j = _mm512_fmadd_ps(_mm512_fmadd_ps(_mm512_fmadd_ps(vall(0x1.0e4020p-7f), b, vall(0x1.573e2ep-5f)), u, _mm512_fmadd_ps(vall(0x1.555e66p-3f), b, vall(0x1.fffdb6p-2f))), u,
                                  _mm512_mul_ps(vall(0x1.ffffecp-1f), b));
    const Vec near = _mm512_fmadd_ps(j, k, k);
    if (far == 0) {
        return near;
    }
    const __m512i g = _mm512_maskz_set1_epi32(_mm512_cmp_ps_mask(n, _mm512_setzero_ps(), _CMP_LE_OQ), (int) 0x82000000u);
    const Vec s1 = _mm512_castsi512_ps(_mm512_add_epi32(g, _mm512_set1_epi32(0x7f000000))), s2 = _mm512_castsi512_ps(_mm512_sub_epi32(e, g));
    const Vec some = _mm512_mask_blend_ps(far, near, _mm512_mul_ps(_mm512_fmadd_ps(s2, j, s2), s1));
    return _mm512_mask_blend_ps(_mm512_cmp_ps_mask(size, vall(192), _CMP_GT_OQ), some, _mm512_mul_ps(s1, s1));
}
#include "attention_many.inc"
} // namespace wide

// Eight kept tokens side by side, in 32 bits.
inline void turn8(const ggml_fp16_t *const *from, float *to) {
    for (int d = 0; d < TILE; d += 8) {
        __m256 r[8], t[8];
        for (int c = 0; c < 8; ++c) {
            r[c] = _mm256_cvtph_ps(_mm_loadu_si128((const __m128i *) (from[c] + d)));
        }
        for (int c = 0; c < 8; c += 4) {
            const __m256 a = _mm256_unpacklo_ps(r[c], r[c + 1]), b = _mm256_unpackhi_ps(r[c], r[c + 1]);
            const __m256 e = _mm256_unpacklo_ps(r[c + 2], r[c + 3]), f = _mm256_unpackhi_ps(r[c + 2], r[c + 3]);
            t[c] = _mm256_shuffle_ps(a, e, 0x44), t[c + 1] = _mm256_shuffle_ps(a, e, 0xEE);
            t[c + 2] = _mm256_shuffle_ps(b, f, 0x44), t[c + 3] = _mm256_shuffle_ps(b, f, 0xEE);
        }
        for (int i = 0; i < 4; ++i) {
            _mm256_storeu_ps(to + TILE * (d + i), _mm256_permute2f128_ps(t[i], t[i + 4], 0x20));
            _mm256_storeu_ps(to + TILE * (d + i + 4), _mm256_permute2f128_ps(t[i], t[i + 4], 0x31));
        }
    }
}

inline void widen(const ggml_fp16_t *from, float *to) {
    for (int d = 0; d < TILE; d += 8) {
        _mm256_storeu_ps(to + d, _mm256_cvtph_ps(_mm_loadu_si128((const __m128i *) (from + d))));
    }
}

// Whether all of a tile's mask is 0, or all of it minus infinity.
inline void look_at(const ggml_fp16_t *mask, bool &open, bool &closed) {
    const __m256i none = _mm256_set1_epi16((short) 0xFC00);
    __m256i any = _mm256_setzero_si256(), other = any;
    for (int c = 0; c < TILE; c += 16) {
        const __m256i m = _mm256_loadu_si256((const __m256i *) (mask + c));
        any = _mm256_or_si256(any, m);
        other = _mm256_or_si256(other, _mm256_xor_si256(m, none));
    }
    open = _mm256_testz_si256(any, any), closed = _mm256_testz_si256(other, other);
}

#else

namespace narrow {
#define TARGET
#define LANES 4
#define COLUMNS 4
#define ROWS 6
using Vec = float32x4_t;
inline Vec vload(const float *p) { return vld1q_f32(p); }
inline void vstore(float *p, Vec v) { vst1q_f32(p, v); }
inline Vec vall(float x) { return vdupq_n_f32(x); }
inline Vec vtimes(Vec a, Vec b) { return vmulq_f32(a, b); }
inline Vec vadd(Vec a, Vec b) { return vaddq_f32(a, b); }
inline Vec vminus(Vec a, Vec b) { return vsubq_f32(a, b); }
inline Vec vmost(Vec a, Vec b) { return vmaxq_f32(a, b); }
inline Vec vplus(Vec sum, Vec a, Vec b) { return vfmaq_f32(sum, a, b); }
inline float vhighest(Vec v) { return vmaxvq_f32(v); }
inline double vsum(double sum, Vec v) { return sum + (double) vaddvq_f32(v); }
// ggml's own.
inline Vec vexp(Vec x) {
    const Vec r = vall(0x1.8p23f), z = vfmaq_f32(r, x, vall(0x1.715476p+0f)), n = vsubq_f32(z, r);
    const Vec b = vfmsq_f32(vfmsq_f32(x, n, vall(0x1.62e4p-1f)), n, vall(0x1.7f7d1cp-20f));
    const uint32x4_t e = vshlq_n_u32(vreinterpretq_u32_f32(z), 23);
    const Vec k = vreinterpretq_f32_u32(vaddq_u32(e, vreinterpretq_u32_f32(vall(1))));
    const uint32x4_t far = vcagtq_f32(n, vall(126));
    const Vec u = vmulq_f32(b, b);
    const Vec j = vfmaq_f32(vmulq_f32(vall(0x1.ffffecp-1f), b), vfmaq_f32(vfmaq_f32(vall(0x1.fffdb6p-2f), vall(0x1.555e66p-3f), b), vfmaq_f32(vall(0x1.573e2ep-5f), vall(0x1.0e4020p-7f), b), u), u);
    const Vec near = vfmaq_f32(k, j, k);
    if (vmaxvq_u32(far) == 0) {
        return near;
    }
    const uint32x4_t d = vandq_u32(vclezq_f32(n), vdupq_n_u32(0x82000000));
    const Vec s1 = vreinterpretq_f32_u32(vaddq_u32(d, vdupq_n_u32(0x7f000000))), s2 = vreinterpretq_f32_u32(vsubq_u32(e, d));
    return vbslq_f32(vcagtq_f32(n, vall(192)), vmulq_f32(s1, s1), vbslq_f32(far, vmulq_f32(vfmaq_f32(s2, s2, j), s1), near));
}
#include "attention_many.inc"
} // namespace narrow

inline void turn8(const ggml_fp16_t *const *from, float *to) {
    for (int half = 0; half < 8; half += 4) {
        for (int d = 0; d < TILE; d += 4) {
            float32x4_t r[4];
            for (int c = 0; c < 4; ++c) {
                r[c] = vcvt_f32_f16(vld1_f16((const __fp16 *) (from[half + c] + d)));
            }
            const float32x4x2_t a = vzipq_f32(r[0], r[2]), b = vzipq_f32(r[1], r[3]);
            const float32x4x2_t low = vzipq_f32(a.val[0], b.val[0]), high = vzipq_f32(a.val[1], b.val[1]);
            vst1q_f32(to + TILE * d + half, low.val[0]);
            vst1q_f32(to + TILE * (d + 1) + half, low.val[1]);
            vst1q_f32(to + TILE * (d + 2) + half, high.val[0]);
            vst1q_f32(to + TILE * (d + 3) + half, high.val[1]);
        }
    }
}

inline void widen(const ggml_fp16_t *from, float *to) {
    for (int d = 0; d < TILE; d += 4) {
        vst1q_f32(to + d, vcvt_f32_f16(vld1_f16((const __fp16 *) (from + d))));
    }
}

inline void look_at(const ggml_fp16_t *mask, bool &open, bool &closed) {
    uint16x8_t any = vdupq_n_u16(0), other = any;
    for (int c = 0; c < TILE; c += 8) {
        const uint16x8_t m = vld1q_u16(mask + c);
        any = vorrq_u16(any, m);
        other = vorrq_u16(other, veorq_u16(m, vdupq_n_u16(0xFC00)));
    }
    open = vmaxvq_u16(any) == 0, closed = vmaxvq_u16(other) == 0;
}

#endif

using Looks = void (*)(Glance *const *, int, const float *, const float *, float);

// Goes over all kept tokens for `n` looks at the same head of the memory.
void attend(Looks look_all, Glance *looks, int n, const char *keys, size_t key_step, const char *values, size_t value_step, int64_t kept, float scale) {
    static const ggml_fp16_t nothing[TILE] = {};
    alignas(64) float K[TILE * TILE], V[TILE * TILE];
    // The marks of those looks that see a part of the tile.
    alignas(64) float marks[SLAB][TILE];
    for (int i = 0; i < n; ++i) {
        looks[i].highest = -INFINITY;
        looks[i].weights = 0.0f;
        memset(looks[i].values, 0, sizeof(looks[i].values));
    }
    for (int64_t from = 0; from < kept; from += TILE) {
        const int cells = (int) (kept - from < TILE ? kept - from : TILE);
        Glance *see[SLAB];
        int seeing = 0;
        for (int i = 0; i < n; ++i) {
            ggml_fp16_t some[TILE];
            const ggml_fp16_t *mask = looks[i].mask == nullptr ? nothing : looks[i].mask + from;
            if (cells < TILE) {
                for (int c = 0; c < TILE; ++c) {
                    some[c] = c < cells ? mask[c] : 0xFC00;
                }
                mask = some;
            }
            bool open, closed;
            look_at(mask, open, closed);
            if (closed) {
                continue;
            }
            looks[i].marks = nullptr;
            if (!open) {
                widen(mask, marks[i]);
                looks[i].marks = marks[i];
            }
            see[seeing++] = &looks[i];
        }
        if (seeing == 0) {
            continue;
        }
        const ggml_fp16_t *rows[TILE];
        for (int c = 0; c < TILE; ++c) {
            rows[c] = c < cells ? (const ggml_fp16_t *) (keys + (from + c) * key_step) : nothing;
        }
        for (int c = 0; c < TILE; c += 8) {
            turn8(rows + c, K + c);
        }
        for (int c = 0; c < TILE; ++c) {
            widen(c < cells ? (const ggml_fp16_t *) (values + (from + c) * value_step) : nothing, V + TILE * c);
        }
        look_all(see, seeing, K, V, scale);
    }
    for (int i = 0; i < n; ++i) {
        const float by = looks[i].weights == 0.0f ? 0.0f : 1.0f / looks[i].weights;
        for (int p = 0; p < TILE; ++p) {
            looks[i].out[p] = looks[i].values[p] * by;
        }
    }
}

} // namespace

void mk_attention_many(const ggml_compute_params *params, ggml_tensor *dst, bool is_wide) {
    const ggml_tensor *q = dst->src[0], *k = dst->src[1], *v = dst->src[2], *mask = dst->src[3];
    float scale;
    memcpy(&scale, dst->op_params, sizeof(scale));
    Looks look_all = narrow::look_all;
#if defined(__x86_64__)
    if (is_wide) {
        look_all = wide::look_all;
    }
#endif
    const int64_t tokens = q->ne[1], heads = q->ne[2], share = heads / k->ne[2], all = tokens * heads;
    const int64_t end = all * (params->ith + 1) / params->nth;
    Glance looks[SLAB];
    for (int64_t at = all * params->ith / params->nth; at < end;) {
        const int64_t head = at / tokens / share;
        int n = 0;
        for (; n < SLAB && at < end && at / tokens / share == head; ++n, ++at) {
            const int64_t token = at % tokens, h = at / tokens;
            looks[n].query = (const float *) ((const char *) q->data + token * q->nb[1] + h * q->nb[2]);
            looks[n].mask = mask == nullptr ? nullptr : (const ggml_fp16_t *) ((const char *) mask->data + token * mask->nb[1] + h % mask->ne[2] * mask->nb[2]);
            looks[n].out = (float *) ((char *) dst->data + (h + token * dst->ne[1]) * dst->nb[1]);
        }
        attend(look_all, looks, n, (const char *) k->data + head * k->nb[2], k->nb[1], (const char *) v->data + head * v->nb[2], v->nb[1], k->ne[1], scale);
    }
}
