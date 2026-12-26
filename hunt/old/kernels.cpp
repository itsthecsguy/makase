// The products of the model's 4-bit weights, with the best instructions the
// running processor has. They are most of the work of a request. ggml picks
// its instructions when it is built, and a release is built for the oldest
// processor it must run on.
//
// Every result is the same bit for bit as ggml's for AVX2 and for ARMv8.0.
// The whole numbers inside a block of 32 can be added in any order. The
// floats cannot, so each row keeps the eight running sums ggml has and adds
// them up in the same order.
//
// The linker puts this in front of two functions of ggml, see `--wrap` in
// build.rs, so llama.cpp is built as it comes. What this does not handle goes
// on to ggml. tests/kernels.rs compares the two.

#include "kernels.h"

#include "ggml-quants.h"
#include "llamafile/sgemm.h"
#include "ops.h"
#include "simd-mappings.h"

#include <algorithm>
#include <atomic>
#include <cstdlib>
#include <cstring>
#include <vector>

#if defined(__x86_64__)
#include <cpuid.h>
#include <immintrin.h>
#else
#include <arm_neon.h>
#include <sys/auxv.h>
#endif

// Declared from ggml's own headers, so a new form of either one fails to build.
extern "C" {
decltype(llamafile_sgemm) __real_llamafile_sgemm, __wrap_llamafile_sgemm;
decltype(ggml_compute_forward_flash_attn_ext) __real_ggml_compute_forward_flash_attn_ext, __wrap_ggml_compute_forward_flash_attn_ext;
}

namespace {

// C = A times B, for `m` rows of weights and `n` columns, each `k` blocks
// long. `lda`, `ldb` and `ldc` lead from one row or column to the next.
struct Product {
    int64_t m, n, k;
    const block_q4_0 *A;
    int64_t lda;
    const block_q8_0 *B;
    int64_t ldb;
    float *C;
    int64_t ldc;
    int ith, nth;
};

// The longest row it takes, in blocks.
constexpr int64_t LONGEST = 128;

// Rows are read several at a time, an order the processor does not see
// coming. So it is told of the ones after the next.
constexpr int64_t AHEAD = 2;

template <int ROWS>
inline void fetch(const block_q4_0 *A, int64_t lda, int64_t l) {
    const char *next = (const char *) (A + ROWS * (AHEAD * lda + l));
    for (size_t at = 0; at < ROWS * sizeof(block_q4_0); at += 64) {
        __builtin_prefetch(next + at);
    }
}

#if defined(__x86_64__)

// ggml makes the weights signed, -8 to 7, and moves their sign to the other
// side for an instruction that wants one side unsigned. Here they stay 0 to
// 15, and 8 times the other side comes off again as a whole number.

inline __m128i pairs(const block_q4_0 *a) {
    return _mm_loadu_si128((const __m128i *) a->qs);
}

// How to add the products of `u`, 0 to 15, and `s`, signed, to `sum`.
struct Avx2 {
    static __m256i add(__m256i sum, __m256i u, __m256i s) {
        return _mm256_add_epi32(sum, _mm256_madd_epi16(_mm256_set1_epi16(1), _mm256_maddubs_epi16(u, s)));
    }
};

// Written out, because the compiler takes the intrinsic only in a function
// that is built for AVX-VNNI, and will not put that into one that is not.
struct AvxVnni {
    static __m256i add(__m256i sum, __m256i u, __m256i s) {
        __asm__("%{vex%} vpdpbusd %2, %1, %0" : "+x"(sum) : "x"(u), "xm"(s));
        return sum;
    }
};

// Four rows at a time in 256 bits.
template <class Dot>
struct Four {
    static constexpr int ROWS = 4, COLUMNS = 2;

    static __m256i weights(const block_q4_0 *a) {
        const __m256i by = _mm256_set_epi32(4, 4, 4, 4, 0, 0, 0, 0);
        return _mm256_and_si256(_mm256_srlv_epi32(_mm256_broadcastsi128_si256(pairs(a)), by), _mm256_set1_epi8(15));
    }

    static __m128 scales(const block_q4_0 *a, int64_t lda) {
        return _mm_cvtph_ps(_mm_set_epi16(0, 0, 0, 0, a[3 * lda].d, a[2 * lda].d, a[lda].d, a[0].d));
    }

    static void unpack(int64_t k, const block_q4_0 *A, int64_t lda, uint8_t *w, float *dw) {
        for (int64_t l = 0; l < k; ++l) {
            fetch<ROWS>(A, lda, l);
            for (int i = 0; i < ROWS; ++i) {
                _mm256_store_si256((__m256i *) (w + 32 * (ROWS * l + i)), weights(A + i * lda + l));
            }
            _mm_store_ps(dw + ROWS * l, scales(A + l, lda));
        }
    }

    // The rows with N columns. Without `w` the weights come from the model.
    template <int N, bool UNPACKED>
    static void tile(int64_t k, const block_q4_0 *A, int64_t lda, const uint8_t *w, const float *dw, const block_q8_0 *B, int64_t ldb, const float *db, float *C, int64_t ldc) {
        const __m256i zero = _mm256_setzero_si256();
        __m256 sum[N][ROWS];
        for (int j = 0; j < N; ++j) {
            for (int i = 0; i < ROWS; ++i) {
                sum[j][i] = _mm256_setzero_ps();
            }
        }
        for (int64_t l = 0; l < k; ++l) {
            if (!UNPACKED) {
                fetch<ROWS>(A, lda, l);
            }
            __m256i a[ROWS];
            for (int i = 0; i < ROWS; ++i) {
                a[i] = UNPACKED ? _mm256_load_si256((const __m256i *) (w + 32 * (ROWS * l + i))) : weights(A + i * lda + l);
            }
            const __m128 da = UNPACKED ? _mm_load_ps(dw + ROWS * l) : scales(A + l, lda);
            for (int j = 0; j < N; ++j) {
                const __m256i b = _mm256_loadu_si256((const __m256i *) B[ldb * j + l].qs);
                const __m256i less = _mm256_sub_epi32(zero, Dot::add(zero, _mm256_set1_epi8(8), b));
                const __m128 half = _mm_mul_ps(da, _mm_set1_ps(db[k * j + l]));
                const __m256 d = _mm256_insertf128_ps(_mm256_castps128_ps256(half), half, 1);
                sum[j][0] = _mm256_fmadd_ps(_mm256_permute_ps(d, 0x00), _mm256_cvtepi32_ps(Dot::add(less, a[0], b)), sum[j][0]);
                sum[j][1] = _mm256_fmadd_ps(_mm256_permute_ps(d, 0x55), _mm256_cvtepi32_ps(Dot::add(less, a[1], b)), sum[j][1]);
                sum[j][2] = _mm256_fmadd_ps(_mm256_permute_ps(d, 0xAA), _mm256_cvtepi32_ps(Dot::add(less, a[2], b)), sum[j][2]);
                sum[j][3] = _mm256_fmadd_ps(_mm256_permute_ps(d, 0xFF), _mm256_cvtepi32_ps(Dot::add(less, a[3], b)), sum[j][3]);
            }
        }
        // hsum() of ggml's sgemm.cpp, for four rows at once.
        for (int j = 0; j < N; ++j) {
            __m128 r[ROWS];
            for (int i = 0; i < ROWS; ++i) {
                r[i] = _mm_add_ps(_mm256_extractf128_ps(sum[j][i], 1), _mm256_castps256_ps128(sum[j][i]));
            }
            _MM_TRANSPOSE4_PS(r[0], r[1], r[2], r[3]);
            _mm_storeu_ps(C + ldc * j, _mm_add_ps(_mm_add_ps(r[0], r[2]), _mm_add_ps(r[1], r[3])));
        }
    }

    static constexpr decltype(&tile<1, true>) straight[] = {nullptr, tile<1, false>, tile<2, false>};
    static constexpr decltype(&tile<1, true>) unpacked[] = {nullptr, tile<1, true>, tile<2, true>};
};

// Eight rows at a time in 512 bits, two in each register.
#define AVX512 __attribute__((target("avx512f,avx512bw,avx512dq,avx512vl,avx512vnni")))
struct Eight {
    static constexpr int ROWS = 8, COLUMNS = 4;

    AVX512 static inline __m512i weights(const block_q4_0 *a, const block_q4_0 *b) {
        const __m512i both = _mm512_inserti64x4(_mm512_castsi256_si512(_mm256_broadcastsi128_si256(pairs(a))), _mm256_broadcastsi128_si256(pairs(b)), 1);
        const __m512i by = _mm512_set_epi32(4, 4, 4, 4, 0, 0, 0, 0, 4, 4, 4, 4, 0, 0, 0, 0);
        return _mm512_and_si512(_mm512_srlv_epi32(both, by), _mm512_set1_epi8(15));
    }

    AVX512 static inline __m256 scales(const block_q4_0 *a, int64_t lda) {
        return _mm256_cvtph_ps(_mm_set_epi16(a[7 * lda].d, a[6 * lda].d, a[5 * lda].d, a[4 * lda].d, a[3 * lda].d, a[2 * lda].d, a[lda].d, a[0].d));
    }

    AVX512 static void unpack(int64_t k, const block_q4_0 *A, int64_t lda, uint8_t *w, float *dw) {
        for (int64_t l = 0; l < k; ++l) {
            fetch<ROWS>(A, lda, l);
            for (int i = 0; i < 4; ++i) {
                _mm512_store_si512(w + 64 * (4 * l + i), weights(A + 2 * i * lda + l, A + (2 * i + 1) * lda + l));
            }
            _mm256_store_ps(dw + ROWS * l, scales(A + l, lda));
        }
    }

    template <int N, bool UNPACKED>
    AVX512 static void tile(int64_t k, const block_q4_0 *A, int64_t lda, const uint8_t *w, const float *dw, const block_q8_0 *B, int64_t ldb, const float *db, float *C, int64_t ldc) {
        const __m512i zero = _mm512_setzero_si512();
        const __m512i of[4] = {
            _mm512_set_epi32(1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0),
            _mm512_set_epi32(3, 3, 3, 3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2),
            _mm512_set_epi32(5, 5, 5, 5, 5, 5, 5, 5, 4, 4, 4, 4, 4, 4, 4, 4),
            _mm512_set_epi32(7, 7, 7, 7, 7, 7, 7, 7, 6, 6, 6, 6, 6, 6, 6, 6),
        };
        __m512 sum[N][4];
        for (int j = 0; j < N; ++j) {
            for (int i = 0; i < 4; ++i) {
                sum[j][i] = _mm512_setzero_ps();
            }
        }
        for (int64_t l = 0; l < k; ++l) {
            if (!UNPACKED) {
                fetch<ROWS>(A, lda, l);
            }
            __m512i a[4];
            for (int i = 0; i < 4; ++i) {
                a[i] = UNPACKED ? _mm512_load_si512(w + 64 * (4 * l + i)) : weights(A + 2 * i * lda + l, A + (2 * i + 1) * lda + l);
            }
            const __m256 da = UNPACKED ? _mm256_load_ps(dw + ROWS * l) : scales(A + l, lda);
            for (int j = 0; j < N; ++j) {
                const __m512i b = _mm512_broadcast_i64x4(_mm256_loadu_si256((const __m256i *) B[ldb * j + l].qs));
                const __m512i less = _mm512_sub_epi32(zero, _mm512_dpbusd_epi32(zero, _mm512_set1_epi8(8), b));
                const __m512 d = _mm512_castps256_ps512(_mm256_mul_ps(da, _mm256_set1_ps(db[k * j + l])));
                for (int i = 0; i < 4; ++i) {
                    sum[j][i] = _mm512_fmadd_ps(_mm512_permutexvar_ps(of[i], d), _mm512_cvtepi32_ps(_mm512_dpbusd_epi32(less, a[i], b)), sum[j][i]);
                }
            }
        }
        // hsum() again: the upper half of each row on its lower half, then as
        // for four rows, with rows 0 2 4 6 below and 1 3 5 7 above.
        for (int j = 0; j < N; ++j) {
            __m256 r[4];
            for (int i = 0; i < 4; ++i) {
                const __m512 upper = _mm512_shuffle_f32x4(sum[j][i], sum[j][i], 0xED), lower = _mm512_shuffle_f32x4(sum[j][i], sum[j][i], 0xE8);
                r[i] = _mm256_add_ps(_mm512_castps512_ps256(upper), _mm512_castps512_ps256(lower));
            }
            const __m256 t0 = _mm256_unpacklo_ps(r[0], r[1]), t1 = _mm256_unpackhi_ps(r[0], r[1]);
            const __m256 t2 = _mm256_unpacklo_ps(r[2], r[3]), t3 = _mm256_unpackhi_ps(r[2], r[3]);
            const __m256 even = _mm256_add_ps(_mm256_shuffle_ps(t0, t2, 0x44), _mm256_shuffle_ps(t1, t3, 0x44));
            const __m256 odd = _mm256_add_ps(_mm256_shuffle_ps(t0, t2, 0xEE), _mm256_shuffle_ps(t1, t3, 0xEE));
            const __m256 all = _mm256_add_ps(even, odd);
            const __m128 a = _mm256_castps256_ps128(all), b = _mm256_extractf128_ps(all, 1);
            _mm_storeu_ps(C + ldc * j, _mm_unpacklo_ps(a, b));
            _mm_storeu_ps(C + ldc * j + 4, _mm_unpackhi_ps(a, b));
        }
    }

    static constexpr decltype(&tile<1, true>) straight[] = {nullptr, tile<1, false>, tile<2, false>, tile<3, false>, tile<4, false>};
    static constexpr decltype(&tile<1, true>) unpacked[] = {nullptr, tile<1, true>, tile<2, true>, tile<3, true>, tile<4, true>};
};

template <class K>
bool multiply(const Product &p) {
    if (p.m % K::ROWS != 0 || p.k > LONGEST) {
        return false;
    }
    alignas(64) uint8_t w[LONGEST * K::ROWS * 32];
    alignas(64) float dw[LONGEST * K::ROWS];
    thread_local std::vector<float> db;
    db.resize(p.n * p.k);
    for (int64_t j = 0; j < p.n; ++j) {
        for (int64_t l = 0; l < p.k; ++l) {
            db[p.k * j + l] = GGML_CPU_FP16_TO_FP32(p.B[p.ldb * j + l].d);
        }
    }
    const int64_t groups = p.m / K::ROWS;
    for (int64_t i = groups * p.ith / p.nth * K::ROWS; i < groups * (p.ith + 1) / p.nth * K::ROWS; i += K::ROWS) {
        const block_q4_0 *A = p.A + p.lda * i;
        if (p.n <= K::COLUMNS) {
            K::straight[p.n](p.k, A, p.lda, w, dw, p.B, p.ldb, db.data(), p.C + i, p.ldc);
            continue;
        }
        K::unpack(p.k, A, p.lda, w, dw);
        for (int64_t j = 0; j < p.n; j += K::COLUMNS) {
            K::unpacked[std::min<int64_t>(p.n - j, K::COLUMNS)](p.k, A, p.lda, w, dw, p.B + p.ldb * j, p.ldb, db.data() + p.k * j, p.C + p.ldc * j + i, p.ldc);
        }
    }
    return true;
}

bool has_avx512() {
    __builtin_cpu_init();
    return __builtin_cpu_supports("avx512f") && __builtin_cpu_supports("avx512bw") && __builtin_cpu_supports("avx512dq") && __builtin_cpu_supports("avx512vl") &&
           __builtin_cpu_supports("avx512vnni");
}

bool has_avxvnni() {
    unsigned a = 0, b, c, d;
    return __get_cpuid_count(7, 1, &a, &b, &c, &d) != 0 && (a >> 4 & 1) != 0;
}

#else

#if defined(__clang__)
#define DOTPROD __attribute__((target("dotprod")))
#else
#define DOTPROD __attribute__((target("+dotprod")))
#endif

// ggml's code for ARMv8.0 adds bytes 0, 1, 8 and 9 in the first of four sums,
// 2, 3, 10 and 11 in the second and so on. The instruction adds four in a row.
inline int8x16_t in_order(int8x16_t v) {
    const int16x8_t w = vreinterpretq_s16_s8(v);
    return vreinterpretq_s8_s16(vzip1q_s16(w, vextq_s16(w, w, 4)));
}

DOTPROD inline float32x4_t block_sums(const int8_t *a, int8x16_t low, int8x16_t high) {
    return vcvtq_f32_s32(vdotq_s32(vdotq_s32(vdupq_n_s32(0), vld1q_s8(a), low), vld1q_s8(a + 16), high));
}

// Four rows and N columns. ggml has two registers of sums and gives them the
// blocks in turn.
template <int N>
DOTPROD void tile(int64_t k, const int8_t *w, const float *dw, const int8_t *b, const float *db, float *C, int64_t ldc) {
    float32x4_t sum[2][N][4];
    for (auto &turn : sum) {
        for (auto &column : turn) {
            for (auto &row : column) {
                row = vdupq_n_f32(0);
            }
        }
    }
    for (int64_t l = 0; l < k; l += 2) {
        for (int t = 0; t < 2; ++t) {
            const int8_t *a = w + 128 * (l + t);
            for (int j = 0; j < N; ++j) {
                const int8x16_t low = vld1q_s8(b + 32 * (k * j + l + t)), high = vld1q_s8(b + 32 * (k * j + l + t) + 16);
                const float32x4_t d = vmulq_n_f32(vld1q_f32(dw + 4 * (l + t)), db[k * j + l + t]);
                // A product and then a sum, not both in one step.
                sum[t][j][0] = vaddq_f32(sum[t][j][0], vmulq_laneq_f32(block_sums(a, low, high), d, 0));
                sum[t][j][1] = vaddq_f32(sum[t][j][1], vmulq_laneq_f32(block_sums(a + 32, low, high), d, 1));
                sum[t][j][2] = vaddq_f32(sum[t][j][2], vmulq_laneq_f32(block_sums(a + 64, low, high), d, 2));
                sum[t][j][3] = vaddq_f32(sum[t][j][3], vmulq_laneq_f32(block_sums(a + 96, low, high), d, 3));
            }
        }
    }
    for (int j = 0; j < N; ++j) {
        for (int i = 0; i < 4; ++i) {
            C[ldc * j + i] = vaddvq_f32(sum[0][j][i]) + vaddvq_f32(sum[1][j][i]);
        }
    }
}

bool multiply(const Product &p) {
    if (p.m % 4 != 0 || p.k % 2 != 0 || p.k > LONGEST) {
        return false;
    }
    int8_t w[LONGEST * 4 * 32];
    float dw[LONGEST * 4];
    thread_local std::vector<float> db;
    thread_local std::vector<int8_t> b;
    db.resize(p.n * p.k);
    b.resize(p.n * p.k * 32);
    for (int64_t j = 0; j < p.n; ++j) {
        for (int64_t l = 0; l < p.k; ++l) {
            const block_q8_0 &from = p.B[p.ldb * j + l];
            const int64_t at = p.k * j + l;
            db[at] = GGML_CPU_FP16_TO_FP32(from.d);
            vst1q_s8(&b[32 * at], in_order(vld1q_s8(from.qs)));
            vst1q_s8(&b[32 * at + 16], in_order(vld1q_s8(from.qs + 16)));
        }
    }
    const int64_t groups = p.m / 4;
    for (int64_t i = groups * p.ith / p.nth * 4; i < groups * (p.ith + 1) / p.nth * 4; i += 4) {
        const block_q4_0 *A = p.A + p.lda * i;
        for (int64_t l = 0; l < p.k; ++l) {
            fetch<4>(A, p.lda, l);
            for (int r = 0; r < 4; ++r) {
                const block_q4_0 &from = A[r * p.lda + l];
                const uint8x16_t pairs = vreinterpretq_u8_s8(in_order(vreinterpretq_s8_u8(vld1q_u8(from.qs))));
                vst1q_s8(w + 32 * (4 * l + r), vsubq_s8(vreinterpretq_s8_u8(vandq_u8(pairs, vdupq_n_u8(15))), vdupq_n_s8(8)));
                vst1q_s8(w + 32 * (4 * l + r) + 16, vsubq_s8(vreinterpretq_s8_u8(vshrq_n_u8(pairs, 4)), vdupq_n_s8(8)));
                dw[4 * l + r] = GGML_CPU_FP16_TO_FP32(from.d);
            }
        }
        for (int64_t j = 0; j < p.n; j += 2) {
            (j + 1 < p.n ? tile<2> : tile<1>)(p.k, w, dw, &b[32 * p.k * j], &db[p.k * j], p.C + p.ldc * j + i, p.ldc);
        }
    }
    return true;
}

bool has_dotprod() {
    return (getauxval(AT_HWCAP) & HWCAP_ASIMDDP) != 0;
}

#endif

struct Kernel {
    const char *name;
    // Null for one that every processor can run.
    bool (*runs_here)();
    // Says no to a shape it does not do. Null leaves the products to ggml.
    bool (*multiply)(const Product &);
};

// The best one first.
const Kernel KERNELS[] = {
#if defined(__x86_64__)
    {"avx512", has_avx512, multiply<Eight>},
    {"avxvnni", has_avxvnni, multiply<Four<AvxVnni>>},
    {"avx2", nullptr, multiply<Four<Avx2>>},
#else
    {"dotprod", has_dotprod, multiply},
    {"neon", nullptr, nullptr},
#endif
};

const Kernel *pick(const char *name) {
    const bool any = name == nullptr || *name == '\0';
    for (const Kernel &kernel : KERNELS) {
        if ((any || strcmp(name, kernel.name) == 0) && (kernel.runs_here == nullptr || kernel.runs_here())) {
            return &kernel;
        }
    }
    return nullptr;
}

// Null leaves everything to ggml.
const Kernel *used = pick(getenv("MAKASE_KERNEL"));
std::atomic<bool> has_multiplied, has_attended;

// Most calls find it set, and then the threads need not take it from each other.
void set(std::atomic<bool> &done) {
    if (!done.load(std::memory_order_relaxed)) {
        done.store(true, std::memory_order_relaxed);
    }
}

} // namespace

bool mk_use_kernel(const char *name) {
    used = pick(name);
    has_multiplied = has_attended = false;
    return used != nullptr;
}

const char *mk_kernel() {
    const bool all = has_attended && (has_multiplied || used->multiply == nullptr);
    return all ? used->name : "ggml";
}

bool __wrap_llamafile_sgemm(const ggml_compute_params *params, int64_t m, int64_t n, int64_t k, const void *A, int64_t lda, const void *B, int64_t ldb, void *C, int64_t ldc, int Atype, int Btype, int Ctype) {
    if (used != nullptr && used->multiply != nullptr && Atype == GGML_TYPE_Q4_0 && Btype == GGML_TYPE_Q8_0 && Ctype == GGML_TYPE_F32 &&
        used->multiply({m, n, k, (const block_q4_0 *) A, lda, (const block_q8_0 *) B, ldb, (float *) C, ldc, params->ith, params->nth})) {
        set(has_multiplied);
        return true;
    }
    return __real_llamafile_sgemm(params, m, n, k, A, lda, B, ldb, C, ldc, Atype, Btype, Ctype);
}

void __wrap_ggml_compute_forward_flash_attn_ext(const ggml_compute_params *params, ggml_tensor *dst) {
    if (used != nullptr && mk_attention(params, dst)) {
        set(has_attended);
        return;
    }
    __real_ggml_compute_forward_flash_attn_ext(params, dst);
}
extern "C" bool mk_check_kernel() { return true; }
