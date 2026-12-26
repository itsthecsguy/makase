// The loop for many new tokens, included once for each width of register.
// Needs TARGET, LANES, ROWS, COLUMNS, Vec and the small functions on it.

// C += A times B. R rows of 64 numbers against 64 rows of 64, the way
// simd_gemm() of ggml adds them up, which is one after the other.
template <int R>
TARGET inline void product(const float *const *a, const float *b, float *const *c) {
    for (int at = 0; at < TILE; at += COLUMNS * LANES) {
        Vec sum[R][COLUMNS];
#pragma GCC unroll 8
        for (int i = 0; i < R; ++i) {
#pragma GCC unroll 8
            for (int j = 0; j < COLUMNS; ++j) {
                sum[i][j] = vload(c[i] + at + j * LANES);
            }
        }
        for (int l = 0; l < TILE; ++l) {
            Vec with[COLUMNS];
#pragma GCC unroll 8
            for (int j = 0; j < COLUMNS; ++j) {
                with[j] = vload(b + l * TILE + at + j * LANES);
            }
#pragma GCC unroll 8
            for (int i = 0; i < R; ++i) {
                const Vec by = vall(a[i][l]);
#pragma GCC unroll 8
                for (int j = 0; j < COLUMNS; ++j) {
                    sum[i][j] = vplus(sum[i][j], with[j], by);
                }
            }
        }
#pragma GCC unroll 8
        for (int i = 0; i < R; ++i) {
#pragma GCC unroll 8
            for (int j = 0; j < COLUMNS; ++j) {
                vstore(c[i] + at + j * LANES, sum[i][j]);
            }
        }
    }
}

// `n` looks at one tile of the memory, each of which sees some of it.
template <int R>
TARGET void look_all(Glance *const *looks, const float *keys, const float *values, float scale) {
    alignas(64) float score[R][TILE];
    const float *queries[R];
    float *scores[R], *sums[R];
    for (int i = 0; i < R; ++i) {
        queries[i] = looks[i]->query;
        scores[i] = score[i];
        sums[i] = looks[i]->values;
    }
    memset(score, 0, sizeof(score));
    product<R>(queries, keys, scores);
    for (int i = 0; i < R; ++i) {
        Glance &look = *looks[i];
        const Vec by = vall(scale);
        Vec top = vall(-INFINITY);
        for (int c = 0; c < TILE; c += LANES) {
            Vec x = vtimes(vload(score[i] + c), by);
            if (look.marks != nullptr) {
                x = vadd(x, vload(look.marks + c));
            }
            top = vmost(top, x);
            vstore(score[i] + c, x);
        }
        const float highest = vhighest(top);
        if (highest == -INFINITY) {
            memset(score[i], 0, sizeof(score[i]));
            continue;
        }
        if (highest > look.highest) {
            const float shrink = expf(look.highest - highest);
            const Vec less = vall(shrink);
            for (int p = 0; p < TILE; p += LANES) {
                vstore(look.values + p, vtimes(vload(look.values + p), less));
            }
            look.weights *= shrink;
            look.highest = highest;
        }
        const Vec off = vall(look.highest);
        double weights = 0;
        for (int c = 0; c < TILE; c += LANES) {
            const Vec w = vexp(vminus(vload(score[i] + c), off));
            vstore(score[i] + c, w);
            weights = vsum(weights, w);
        }
        look.weights = (float) ((double) look.weights + weights);
    }
    product<R>(scores, values, sums);
}

TARGET void look_all(Glance *const *looks, int n, const float *keys, const float *values, float scale) {
    static constexpr decltype(&look_all<1>) some[] = {nullptr, look_all<1>, look_all<2>, look_all<3>, look_all<4>, look_all<5>, look_all<6>};
    static_assert(ROWS == 6);
    for (; n > 0; n -= ROWS, looks += ROWS) {
        some[n < ROWS ? n : ROWS](looks, keys, values, scale);
    }
}

#undef TARGET
#undef LANES
#undef COLUMNS
#undef ROWS
