// The products of the model's 4-bit weights, with the best instructions the
// running processor has. They are most of the work of a request. ggml picks
// its instructions when it is built, and a release is built for the oldest
// processor it must run on.
//
// Every result is the same bit for bit as ggml's for AVX2 and for ARMv8.0.
// The whole numbers inside a block of 32 can be added in any order. The
// floats cannot, so each row keeps the running sums ggml has and adds them up
// in the same order.
//
// The linker puts this in front of two functions of ggml, see `--wrap` in
// build.rs, so llama.cpp is built as it comes. What this does not handle goes
// on to ggml. tests/kernels.rs compares the two.

#include "kernels.h"

#include "ggml-cpu.h"
#include "ggml-quants.h"
#include "llamafile/sgemm.h"
#include "ops.h"
#include "simd-mappings.h"

#include <atomic>
#include <cstdlib>
#include <cstring>
#include <utility>
#include <vector>

#if defined(__x86_64__)
#include <cpuid.h>
#else
#include <sys/auxv.h>
#endif

// Declared from ggml's own headers, so a new form of either one fails to build.
extern "C" {
decltype(llamafile_sgemm) __real_llamafile_sgemm, __wrap_llamafile_sgemm;
decltype(ggml_compute_forward_flash_attn_ext) __real_ggml_compute_forward_flash_attn_ext, __wrap_ggml_compute_forward_flash_attn_ext;
}

namespace {

// Whole numbers, one for each of the floats.
typedef int32_t Ints __attribute__((vector_size(sizeof(Floats))));
typedef float Four __attribute__((vector_size(16)));

// Rows are done four at a time and columns two at a time, more do not fit in
// the registers. The longest row has this many blocks.
constexpr int ROWS = 4, COLUMNS = 2;
constexpr int64_t LONGEST = 128;

// One block of each of four rows. ggml makes the weights signed, -8 to 7. Here
// they stay 0 to 15, and 8 times the other side comes off as a whole number.
struct alignas(32) Weights {
    uint8_t of[ROWS][32];
    Four scale;
};

// One block of a column, and minus 8 times the sums of its numbers.
struct alignas(32) Input {
    int8_t of[32];
    Ints less;
    float scale;
};

// Each kernel has one function. It multiplies 32 numbers from 0 to 15 with 32
// signed ones and adds each four products that are side by side to a sum.
#if defined(__x86_64__)

struct Avx2 {
    static Ints add(Ints sum, const uint8_t *a, const int8_t *b) {
        const __m256i two = _mm256_maddubs_epi16(_mm256_load_si256((const __m256i *) a), _mm256_load_si256((const __m256i *) b));
        return sum + (Ints) _mm256_madd_epi16(two, _mm256_set1_epi16(1));
    }
};

// Written out, because the compiler takes the intrinsic only in a function
// that is built for it, and will not put that into one that is not. The same
// instruction has two forms, and a processor may know only one of them.
struct AvxVnni {
    static Ints add(Ints sum, const uint8_t *a, const int8_t *b) {
        __asm__("%{vex%} vpdpbusd %2, %1, %0" : "+x"(sum) : "x"(_mm256_load_si256((const __m256i *) a)), "m"(*(const __m256i *) b));
        return sum;
    }
};

struct Avx512Vnni {
    static Ints add(Ints sum, const uint8_t *a, const int8_t *b) {
        __asm__("%{evex%} vpdpbusd %2, %1, %0" : "+x"(sum) : "x"(_mm256_load_si256((const __m256i *) a)), "m"(*(const __m256i *) b));
        return sum;
    }
};

// ggml adds up the blocks in this many turns, each with its own sums.
constexpr int TURNS = 1;

// The lower halves of 16 bytes and then the upper ones.
inline void unpack(const uint8_t *from, uint8_t *to) {
    const __m256i twice = _mm256_broadcastsi128_si256(_mm_loadu_si128((const __m128i *) from));
    const __m256i by = _mm256_set_epi32(4, 4, 4, 4, 0, 0, 0, 0);
    _mm256_store_si256((__m256i *) to, _mm256_and_si256(_mm256_srlv_epi32(twice, by), _mm256_set1_epi8(15)));
}

inline void copy(const int8_t *from, int8_t *to) {
    memcpy(to, from, 32);
}

// Adds the products of row I.
template <int I>
inline void add(Floats &sum, Ints products, Four scales) {
    const __m256 twice = _mm256_insertf128_ps(_mm256_castps128_ps256((__m128) scales), (__m128) scales, 1);
    sum = plus(sum, _mm256_cvtepi32_ps((__m256i) products), _mm256_permute_ps(twice, 0x55 * I));
}

// The sum of each row. As hsum() in ggml's sgemm.cpp, for four at once.
inline void totals(const Floats (&sum)[TURNS][ROWS], float *to) {
    __m128 r[ROWS];
    for (int i = 0; i < ROWS; ++i) {
        r[i] = _mm_add_ps(_mm256_extractf128_ps(sum[0][i], 1), _mm256_castps256_ps128(sum[0][i]));
    }
    _MM_TRANSPOSE4_PS(r[0], r[1], r[2], r[3]);
    _mm_storeu_ps(to, _mm_add_ps(_mm_add_ps(r[0], r[2]), _mm_add_ps(r[1], r[3])));
}

bool has_avxvnni() {
    unsigned a = 0, b, c, d;
    return __get_cpuid_count(7, 1, &a, &b, &c, &d) != 0 && (a >> 4 & 1) != 0;
}

bool has_avx512vnni() {
    __builtin_cpu_init();
    return __builtin_cpu_supports("avx512vl") && __builtin_cpu_supports("avx512vnni");
}

#else

struct Dotprod {
    static Ints add(Ints sum, const uint8_t *a, const int8_t *b) {
        for (int i = 0; i < 32; i += 16) {
            __asm__(".arch_extension dotprod\n\tsdot %0.4s, %1.16b, %2.16b" : "+w"(sum) : "w"(vld1q_u8(a + i)), "w"(vld1q_s8(b + i)));
        }
        return sum;
    }
};

constexpr int TURNS = 2;

// ggml's code for ARMv8.0 adds bytes 0, 1, 8 and 9 in the first of four sums,
// 2, 3, 10 and 11 in the second and so on. The instruction adds four in a row.
inline int8x16_t in_order(int8x16_t v) {
    const int16x8_t w = vreinterpretq_s16_s8(v);
    return vreinterpretq_s8_s16(vzip1q_s16(w, vextq_s16(w, w, 4)));
}

inline void copy(const int8_t *from, int8_t *to) {
    vst1q_s8(to, in_order(vld1q_s8(from)));
    vst1q_s8(to + 16, in_order(vld1q_s8(from + 16)));
}

// The lower halves of 16 bytes and then the upper ones.
inline void unpack(const uint8_t *from, uint8_t *to) {
    const uint8x16_t pairs = vreinterpretq_u8_s8(in_order(vld1q_s8((const int8_t *) from)));
    vst1q_u8(to, vandq_u8(pairs, vdupq_n_u8(15)));
    vst1q_u8(to + 16, vshrq_n_u8(pairs, 4));
}

// A product and then a sum, not both in one step.
template <int I>
inline void add(Floats &sum, Ints products, Four scales) {
    sum = vaddq_f32(sum, vmulq_laneq_f32(vcvtq_f32_s32((int32x4_t) products), (float32x4_t) scales, I));
}

inline void totals(const Floats (&sum)[TURNS][ROWS], float *to) {
    for (int i = 0; i < ROWS; ++i) {
        to[i] = vaddvq_f32(sum[0][i]) + vaddvq_f32(sum[1][i]);
    }
}

bool has_dotprod() {
    return (getauxval(AT_HWCAP) & HWCAP_ASIMDDP) != 0;
}

#endif

inline float number(ggml_fp16_t half) {
    return GGML_CPU_FP16_TO_FP32(half);
}

template <class Kernel>
void read(const block_q8_0 &from, Input &to) {
    alignas(32) uint8_t eight[32];
    memset(eight, 8, sizeof(eight));
    copy(from.qs, to.of);
    to.less = -Kernel::add(Ints{}, eight, to.of);
    to.scale = number(from.d);
}

// Four rows times N columns. The first columns that meet the rows unpack them.
template <class Kernel, int N, bool FIRST>
void tile(int64_t k, const block_q4_0 *A, int64_t lda, Weights *weights, const Input *B, float *C, int64_t ldc) {
    Floats sum[N][TURNS][ROWS] = {};
    for (int64_t l = 0; l < k; l += TURNS) {
#pragma GCC unroll 2
        for (int t = 0; t < TURNS; ++t) {
            Weights &a = weights[l + t];
            if (FIRST) {
                // Four rows at a time is an order the processor does not see
                // coming, so it is told of the ones after the next.
                const char *next = (const char *) (A + ROWS * (2 * lda + l + t));
                __builtin_prefetch(next);
                __builtin_prefetch(next + 64);
                const block_q4_0 *from = A + l + t;
                for (int i = 0; i < ROWS; ++i) {
                    unpack(from[i * lda].qs, a.of[i]);
                }
                a.scale = Four{number(from[0].d), number(from[lda].d), number(from[2 * lda].d), number(from[3 * lda].d)};
            }
#pragma GCC unroll 2
            for (int j = 0; j < N; ++j) {
                const Input &b = B[k * j + l + t];
                const Four scales = a.scale * b.scale;
                add<0>(sum[j][t][0], Kernel::add(b.less, a.of[0], b.of), scales);
                add<1>(sum[j][t][1], Kernel::add(b.less, a.of[1], b.of), scales);
                add<2>(sum[j][t][2], Kernel::add(b.less, a.of[2], b.of), scales);
                add<3>(sum[j][t][3], Kernel::add(b.less, a.of[3], b.of), scales);
            }
        }
    }
    for (int j = 0; j < N; ++j) {
        totals(sum[j], C + ldc * j);
    }
}

// C = A times B, for `m` rows of weights and `n` columns, each `k` blocks
// long. `lda`, `ldb` and `ldc` lead from one row or column to the next. Says
// no to a shape it does not do.
template <class Kernel>
bool multiply(const ggml_compute_params *params, int64_t m, int64_t n, int64_t k, const block_q4_0 *A, int64_t lda, const block_q8_0 *B, int64_t ldb, float *C, int64_t ldc) {
    if (m % ROWS != 0 || k % TURNS != 0 || k > LONGEST) {
        return false;
    }
    Weights weights[LONGEST];
    thread_local std::vector<Input> input;
    input.resize(n * k);
    for (int64_t j = 0; j < n; ++j) {
        for (int64_t l = 0; l < k; ++l) {
            read<Kernel>(B[ldb * j + l], input[k * j + l]);
        }
    }
    share(params, m / ROWS, 4, [&](int64_t from, int64_t to) {
        for (int64_t i = from * ROWS; i < to * ROWS; i += ROWS) {
            for (int64_t j = 0; j < n; j += COLUMNS) {
                const auto of = j + 1 < n ? (j == 0 ? tile<Kernel, 2, true> : tile<Kernel, 2, false>) : (j == 0 ? tile<Kernel, 1, true> : tile<Kernel, 1, false>);
                of(k, A + lda * i, lda, weights, &input[k * j], C + ldc * j + i, ldc);
            }
        }
    });
    // ggml meets after each step, but one step can be several products.
    ggml_barrier(params->threadpool);
    return true;
}

const struct Choice {
    const char *name;
    // Null for one that every processor can run.
    bool (*runs_here)();
    // Null leaves the products to ggml.
    decltype(&multiply<struct None>) multiply;
}
// The best one first.
CHOICES[] = {
#if defined(__x86_64__)
    {"avx512vnni", has_avx512vnni, multiply<Avx512Vnni>},
    {"avxvnni", has_avxvnni, multiply<AvxVnni>},
    {"avx2", nullptr, multiply<Avx2>},
#else
    {"dotprod", has_dotprod, multiply<Dotprod>},
    {"neon", nullptr, nullptr},
#endif
};

const Choice *pick(const char *name) {
    const bool any = name == nullptr || *name == '\0';
    for (const Choice &choice : CHOICES) {
        if ((any || strcmp(name, choice.name) == 0) && (choice.runs_here == nullptr || choice.runs_here())) {
            return &choice;
        }
    }
    return nullptr;
}

// Null leaves everything to ggml.
const Choice *used = pick(getenv("MAKASE_KERNEL"));
std::atomic<bool> has_multiplied, has_attended;

// Most calls find it set, and then the threads need not take it from each other.
void set(std::atomic<bool> &done) {
    if (!done.load(std::memory_order_relaxed)) {
        done.store(true, std::memory_order_relaxed);
    }
}

// Three tokens through made-up weights and over 40 made-up kept ones.
std::vector<float> made_up_sums() {
    ggml_context *ctx = ggml_init({1 << 20, nullptr, false});
    ggml_tensor *weights = ggml_new_tensor_2d(ctx, GGML_TYPE_Q4_0, 64, 64), *kept = ggml_new_tensor_2d(ctx, GGML_TYPE_F16, 64, 40), *input = ggml_new_tensor_2d(ctx, GGML_TYPE_F32, 64, 3);
    uint32_t random = 1;
    auto next = [&] { return (random = random * 1664525 + 1013904223) >> 16; };
    for (size_t i = 0; i < ggml_nbytes(weights); ++i) {
        ((uint8_t *) weights->data)[i] = (uint8_t) next();
    }
    for (int i = 0; i < 128; ++i) {
        // From 1/16 to 1/8 as a 16-bit float.
        ((block_q4_0 *) weights->data)[i].d = (ggml_fp16_t) (0x2C00 + next() % 1024);
    }
    for (int i = 0; i < 64 * 40; ++i) {
        ((ggml_fp16_t *) kept->data)[i] = ggml_fp32_to_fp16((float) next() / 32768 - 1);
    }
    for (int i = 0; i < 64 * 3; ++i) {
        ((float *) input->data)[i] = (float) next() / 32768 - 1;
    }
    ggml_tensor *result = ggml_flash_attn_ext(ctx, ggml_mul_mat(ctx, weights, input), kept, kept, nullptr, 0.125f, 0, 0);
    ggml_cgraph *graph = ggml_new_graph_custom(ctx, 8, false);
    ggml_build_forward_expand(graph, result);
    ggml_graph_compute_with_ctx(ctx, graph, 1);
    const float *at = (const float *) result->data;
    std::vector<float> sums(at, at + ggml_nelements(result));
    ggml_free(ctx);
    return sums;
}

} // namespace

bool mk_use_kernel(const char *name) {
    used = pick(name);
    has_multiplied = has_attended = false;
    return used != nullptr;
}

bool mk_check_kernel() {
    ggml_cpu_init();
    const Choice *chosen = std::exchange(used, nullptr);
    const std::vector<float> want = made_up_sums();
    used = chosen;
    const std::vector<float> got = made_up_sums();
    has_multiplied = has_attended = false;
    if (memcmp(want.data(), got.data(), want.size() * sizeof(float)) != 0) {
        used = nullptr;
    }
    return used == chosen;
}

const char *mk_kernel() {
    const bool all = has_attended && (has_multiplied || used->multiply == nullptr);
    return all ? used->name : "ggml";
}

bool __wrap_llamafile_sgemm(const ggml_compute_params *params, int64_t m, int64_t n, int64_t k, const void *A, int64_t lda, const void *B, int64_t ldb, void *C, int64_t ldc, int Atype, int Btype, int Ctype) {
    if (used != nullptr && used->multiply != nullptr && Atype == GGML_TYPE_Q4_0 && Btype == GGML_TYPE_Q8_0 && Ctype == GGML_TYPE_F32 &&
        used->multiply(params, m, n, k, (const block_q4_0 *) A, lda, (const block_q8_0 *) B, ldb, (float *) C, ldc)) {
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
