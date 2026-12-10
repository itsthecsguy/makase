// The only C++ in Makase. It wraps the handful of llama.cpp calls the binary
// needs behind a flat C interface, so the Rust side never has to mirror
// llama.cpp's structs.
//
// One call runs one request: load the saved state for the fixed part of the
// prompt if there is one, evaluate the rest, then decode under a grammar.

#include "llama.h"

#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <unistd.h>
#include <vector>

extern "C" {

struct mk_model {
    llama_model *model;
    llama_context *ctx;
    const llama_vocab *vocab;
};

struct mk_timing {
    int32_t prompt_tokens;
    int32_t cached_tokens;
    int32_t output_tokens;
    double prompt_ms;
    double decode_ms;
};

}  // extern "C"

static void quiet(enum ggml_log_level, const char *, void *) {}

static void fail(char *err, size_t cap, const std::string &message) {
    if (err != nullptr && cap > 0) {
        snprintf(err, cap, "%s", message.c_str());
    }
}

// `special` is false for text the user typed, so a request can never smuggle
// in a control token such as <|im_end|>.
static bool tokenize(const llama_vocab *vocab, const char *text, bool special, std::vector<llama_token> &out) {
    const int32_t len = (int32_t) strlen(text);
    if (len == 0) {
        return true;
    }
    int32_t n = llama_tokenize(vocab, text, len, nullptr, 0, false, special);
    if (n == INT32_MIN) {
        return false;
    }
    n = n < 0 ? -n : n;
    const size_t at = out.size();
    out.resize(at + n);
    const int32_t got = llama_tokenize(vocab, text, len, out.data() + at, n, false, special);
    if (got < 0) {
        return false;
    }
    out.resize(at + got);
    return true;
}

static int32_t process(mk_model *m, llama_batch_ext *batch, const llama_token *tokens, int32_t n, llama_pos pos_0) {
    llama_batch_ext_clear(batch);
    for (int32_t i = 0; i < n; ++i) {
        const int32_t idx = llama_batch_ext_add_token(batch, 0, tokens[i]);
        if (idx < 0) {
            return -1;
        }
        const llama_pos pos = pos_0 + i;
        llama_batch_ext_set_pos(batch, idx, &pos);
    }
    llama_batch_ext_set_output_logits(batch, n - 1, true);
    return llama_process(m->ctx, LLAMA_PROCESS_TYPE_DECODE, batch);
}

// Picks the most likely token the grammar allows.
//
// Checking the grammar against all 248,000 tokens costs more than a forward
// pass of a small model. A trained model's first choice almost always fits,
// so that one token is checked alone, and the full scan runs only when it
// does not.
static llama_token pick(llama_sampler *grammar, const float *logits, int32_t n_vocab, std::vector<llama_token_data> &all) {
    llama_token best = 0;
    for (llama_token id = 1; id < n_vocab; ++id) {
        if (logits[id] > logits[best]) {
            best = id;
        }
    }
    if (grammar == nullptr) {
        return best;
    }
    llama_token_data one = {best, logits[best], 0.0f};
    llama_token_data_array single = {&one, 1, -1, false};
    llama_sampler_apply(grammar, &single);
    if (std::isinf(one.logit)) {
        all.resize(n_vocab);
        for (llama_token id = 0; id < n_vocab; ++id) {
            all[id] = {id, logits[id], 0.0f};
        }
        llama_token_data_array every = {all.data(), all.size(), -1, false};
        llama_sampler_apply(grammar, &every);
        size_t top = 0;
        for (size_t i = 1; i < every.size; ++i) {
            if (every.data[i].logit > every.data[top].logit) {
                top = i;
            }
        }
        best = every.data[top].id;
    }
    llama_sampler_accept(grammar, best);
    return best;
}

extern "C" {

mk_model *mk_load(const char *path, int32_t n_ctx, int32_t n_threads, char *err, size_t err_cap) {
    if (getenv("MAKASE_DEBUG") == nullptr) {
        llama_log_set(quiet, nullptr);
    }
    llama_backend_init();

    llama_model_params mp = llama_model_default_params();
    mp.n_gpu_layers = 0;
    llama_model *model = llama_model_load_from_file(path, mp);
    if (model == nullptr) {
        fail(err, err_cap, "could not load the model file");
        return nullptr;
    }

    llama_context_params cp = llama_context_default_params();
    cp.n_ctx = (uint32_t) n_ctx;
    cp.n_batch = (uint32_t) n_ctx;
    cp.n_threads = n_threads;
    cp.n_threads_batch = n_threads;
    cp.no_perf = true;
    llama_context *ctx = llama_init_from_model(model, cp);
    if (ctx == nullptr) {
        llama_model_free(model);
        fail(err, err_cap, "could not start the model");
        return nullptr;
    }
    return new mk_model{model, ctx, llama_model_get_vocab(model)};
}

void mk_free(mk_model *m) {
    if (m == nullptr) {
        return;
    }
    llama_free(m->ctx);
    llama_model_free(m->model);
    delete m;
}

// 1 when `text` is exactly one token of this model's vocabulary. The binary
// asks this about turn markers to learn which family the model comes from.
int32_t mk_one_token(mk_model *m, const char *text) {
    std::vector<llama_token> ids;
    return tokenize(m->vocab, text, true, ids) && ids.size() == 1 ? 1 : 0;
}

// Runs `prefix + request + suffix` and writes the reply into `out`.
//
// `prefix` is the part that is the same for every request on this machine.
// Its evaluated state is kept in `state_path`, so later calls skip it.
// Returns the reply length, or -1 with a message in `err`.
int32_t mk_generate(mk_model *m, const char *prefix, const char *request, const char *suffix, const char *grammar,
                    const char *state_path, int32_t max_tokens, char *out, size_t out_cap, mk_timing *timing,
                    char *err, size_t err_cap) {
    std::vector<llama_token> head;
    std::vector<llama_token> tail;
    if (!tokenize(m->vocab, prefix, true, head) || !tokenize(m->vocab, request, false, tail) ||
        !tokenize(m->vocab, suffix, true, tail)) {
        fail(err, err_cap, "could not tokenize the request");
        return -1;
    }
    const int32_t n_head = (int32_t) head.size();
    const int32_t n_tail = (int32_t) tail.size();
    if (n_head == 0 || n_tail == 0) {
        fail(err, err_cap, "the prompt is empty");
        return -1;
    }
    if ((uint32_t)(n_head + n_tail + max_tokens) > llama_n_ctx(m->ctx)) {
        fail(err, err_cap, "the request is too long");
        return -1;
    }

    llama_memory_t memory = llama_get_memory(m->ctx);
    llama_memory_clear(memory, true);
    llama_batch_ext *batch = llama_batch_ext_init(m->ctx);
    const int64_t t_start = llama_time_us();

    // A saved state counts only if it holds exactly this prefix.
    bool cached = false;
    if (state_path != nullptr && state_path[0] != '\0') {
        std::vector<llama_token> saved(n_head + 1);
        size_t n_saved = 0;
        if (FILE *probe = fopen(state_path, "rb")) {
            fclose(probe);
            cached = llama_state_load_file(m->ctx, state_path, saved.data(), saved.size(), &n_saved) &&
                     n_saved == (size_t) n_head && memcmp(saved.data(), head.data(), n_head * sizeof(llama_token)) == 0;
            if (!cached) {
                llama_memory_clear(memory, true);
            }
        }
    }

    if (!cached) {
        if (process(m, batch, head.data(), n_head, 0) != 0) {
            llama_batch_ext_free(batch);
            fail(err, err_cap, "the model failed on the prompt");
            return -1;
        }
        if (state_path != nullptr && state_path[0] != '\0') {
            // Written beside the target and renamed, so a crash never leaves half a
            // file. The name is this process's own: the service at login and a
            // request can both get here at once.
            const std::string tmp = std::string(state_path) + "." + std::to_string((long) getpid()) + ".tmp";
            if (llama_state_save_file(m->ctx, tmp.c_str(), head.data(), head.size())) {
                rename(tmp.c_str(), state_path);
            } else {
                remove(tmp.c_str());
            }
        }
    }

    if (process(m, batch, tail.data(), n_tail, n_head) != 0) {
        llama_batch_ext_free(batch);
        fail(err, err_cap, "the model failed on the request");
        return -1;
    }
    const int64_t t_prompt = llama_time_us();

    llama_sampler *rules = nullptr;
    if (grammar != nullptr && grammar[0] != '\0') {
        rules = llama_sampler_init_grammar(m->vocab, grammar, "root");
        if (rules == nullptr) {
            llama_batch_ext_free(batch);
            fail(err, err_cap, "the grammar did not parse");
            return -1;
        }
    }
    const int32_t n_vocab = llama_vocab_n_tokens(m->vocab);
    std::vector<llama_token_data> scratch;

    std::string reply;
    int32_t n_out = 0;
    llama_pos pos = n_head + n_tail;
    while (n_out < max_tokens) {
        const float *logits = llama_get_logits_ith(m->ctx, -1);
        if (logits == nullptr) {
            break;
        }
        const llama_token token = pick(rules, logits, n_vocab, scratch);
        if (llama_vocab_is_eog(m->vocab, token)) {
            break;
        }
        char piece[256];
        const int32_t n = llama_token_to_piece(m->vocab, token, piece, sizeof(piece), 0, false);
        if (n > 0) {
            reply.append(piece, n);
        }
        ++n_out;
        if (process(m, batch, &token, 1, pos++) != 0) {
            break;
        }
    }
    const int64_t t_end = llama_time_us();
    if (rules != nullptr) {
        llama_sampler_free(rules);
    }
    llama_batch_ext_free(batch);

    if (timing != nullptr) {
        timing->prompt_tokens = n_head + n_tail;
        timing->cached_tokens = cached ? n_head : 0;
        timing->output_tokens = n_out;
        timing->prompt_ms = (t_prompt - t_start) / 1000.0;
        timing->decode_ms = (t_end - t_prompt) / 1000.0;
    }
    if (reply.size() + 1 > out_cap) {
        fail(err, err_cap, "the reply is too long");
        return -1;
    }
    memcpy(out, reply.data(), reply.size());
    out[reply.size()] = '\0';
    return (int32_t) reply.size();
}

}  // extern "C"
