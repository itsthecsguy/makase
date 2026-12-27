// What stands in front of ggml's own code. See kernels.cpp.
#pragma once

#include "ggml-cpu-impl.h"

#include <algorithm>

#if defined(__x86_64__)
#include <immintrin.h>
#else
#include <arm_neon.h>
#endif

// As many floats as ggml adds up side by side.
#if defined(__x86_64__)
using Floats = __m256;

// sum + a * b in one step.
inline Floats plus(Floats sum, Floats a, Floats b) {
    return _mm256_fmadd_ps(a, b, sum);
}

inline Floats all(float x) {
    return _mm256_set1_ps(x);
}

// Not with memcpy. With that GCC 13 made the attention up to 1.7 times slower.
inline Floats load(const float *p) {
    return _mm256_loadu_ps(p);
}

inline void store(float *p, Floats v) {
    _mm256_storeu_ps(p, v);
}

// In the order of hsum() in ggml's sgemm.cpp and of ggml_vec_dot_f16_f32.
inline float total(Floats v) {
    __m128 half = _mm_add_ps(_mm256_castps256_ps128(v), _mm256_extractf128_ps(v, 1));
    half = _mm_add_ps(half, _mm_movehl_ps(half, half));
    return _mm_cvtss_f32(_mm_add_ss(half, _mm_movehdup_ps(half)));
}
#else
using Floats = float32x4_t;

inline Floats plus(Floats sum, Floats a, Floats b) {
    return vfmaq_f32(sum, a, b);
}

inline Floats all(float x) {
    return vdupq_n_f32(x);
}

inline Floats load(const float *p) {
    return vld1q_f32(p);
}

inline void store(float *p, Floats v) {
    vst1q_f32(p, v);
}

inline float total(Floats v) {
    return vaddvq_f32(v);
}
#endif

constexpr int LANES = sizeof(Floats) / sizeof(float);

// Shares `n` things between the threads as ggml does. Each takes a piece when
// it is done with the last one, so a slow core does fewer of them. A piece has
// `least` things or more, unless that leaves a thread without one. The count
// of the pieces is the same one for whoever comes next, so the threads have to
// meet before that.
template <class Work>
void share(const ggml_compute_params *params, int64_t n, int64_t least, Work work) {
    constexpr int64_t MOST = 4;
    const int64_t pieces = params->nth == 1 ? 1 : params->nth * std::clamp<int64_t>(n / (params->nth * least), 1, MOST);
    if (params->ith == 0) {
        ggml_threadpool_chunk_set(params->threadpool, params->nth);
    }
    ggml_barrier(params->threadpool);
    for (int64_t at = params->ith; at < pieces; at = ggml_threadpool_chunk_add(params->threadpool, 1)) {
        work(n * at / pieces, n * (at + 1) / pieces);
    }
}

// Does the attention `dst` asks for and says so, or leaves it to ggml.
bool mk_attention(const ggml_compute_params *params, ggml_tensor *dst);

extern "C" {
// Picks a kernel by name for what comes next, or the best one without. Says
// no and leaves the work to ggml when the name is none, such as "off", or when
// this processor cannot run it. Not while a model runs.
bool mk_use_kernel(const char *name);
// Does a few made-up sums with the kernel and with ggml's own code, and leaves
// the work to ggml from then on if one bit differs.
bool mk_check_kernel();
// The kernel that has done the work so far, or "ggml".
const char *mk_kernel();
}
