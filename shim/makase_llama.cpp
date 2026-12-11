// The only C++ in Makase. It wraps the handful of llama.cpp calls the binary
// needs behind a flat C interface, so the Rust side never has to mirror
// llama.cpp's structs.
//
// One call runs one request: evaluate what the model has not read yet, then
// decode under a grammar. The fixed part of the prompt is read once. Its
// state stays in this process's memory for the next request and in a file
// for the next process.

#include "llama.h"

#include <algorithm>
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
    const llama_vocab *vocab;
    int32_t n_ctx_min;
    int32_t n_threads;
    bool kv_q8;
    // Made by the first request, when the size of the prompt is known, and
    // made again if a later one needs more room.
    llama_context *ctx;
    llama_batch_ext *batch;
    // The fixed part of the prompt as this context holds it, in cells 0 to
    // n-1. Empty when the context holds something else or nothing.
    std::vector<llama_token> pinned_head;
    // The state right after that part, for a model whose memory cannot drop
    // the tokens that came after it. LFM2.5 is one: its convolution layers
    // keep no state per token.
    std::vector<uint8_t> pinned_state;
    bool trims;
    std::vector<llama_token_data> scratch;
};

struct mk_timing {
    int32_t prompt_tokens;
    int32_t cached_tokens;
    int32_t output_tokens;
    // 1 when the model ended the reply itself, 0 when the token limit or a
    // failure cut it off.
    int32_t ended;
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

// Evaluates `n` tokens that start at position `pos_0`, a batch at a time.
static int32_t process(mk_model *m, const llama_token *tokens, int32_t n, llama_pos pos_0) {
    const int32_t step = (int32_t) llama_n_batch(m->ctx);
    for (int32_t done = 0; done < n; done += step) {
        const int32_t count = std::min(step, n - done);
        llama_batch_ext_clear(m->batch);
        for (int32_t i = 0; i < count; ++i) {
            const int32_t idx = llama_batch_ext_add_token(m->batch, 0, tokens[done + i]);
            if (idx < 0) {
                return -1;
            }
            const llama_pos pos = pos_0 + done + i;
            llama_batch_ext_set_pos(m->batch, idx, &pos);
        }
        llama_batch_ext_set_output_logits(m->batch, count - 1, true);
        const int32_t status = llama_process(m->ctx, LLAMA_PROCESS_TYPE_DECODE, m->batch);
        if (status != 0) {
            return status;
        }
    }
    return 0;
}

static void drop_context(mk_model *m) {
    if (m->batch != nullptr) {
        llama_batch_ext_free(m->batch);
        m->batch = nullptr;
    }
    if (m->ctx != nullptr) {
        llama_free(m->ctx);
        m->ctx = nullptr;
    }
    m->pinned_head.clear();
    m->pinned_state.clear();
    m->trims = true;
}

// Largest context a request can ask for. A longer prompt is refused.
static const int32_t CONTEXT_MAX = 4096;
static const int32_t BATCH = 256;

// Makes sure the context has room for `needed` tokens. The memory for past
// tokens is sized by the context, so it is kept as small as the prompt
// allows: 512 tokens hold the usual prompt, the longest request in English
// and a full reply. A machine with very many themes, or a request in a
// script that takes several tokens a letter, gets a larger one.
static bool room_for(mk_model *m, int32_t needed) {
    if (m->ctx != nullptr && (uint32_t) needed <= llama_n_ctx(m->ctx)) {
        return true;
    }
    int32_t limit = llama_model_n_ctx_train(m->model);
    limit = limit > 0 && limit < CONTEXT_MAX ? limit : CONTEXT_MAX;
    if (needed > limit) {
        return false;
    }
    int32_t n_ctx = m->n_ctx_min;
    while (n_ctx < needed) {
        n_ctx += BATCH;
    }
    n_ctx = std::min(n_ctx, limit);
    drop_context(m);

    llama_context_params cp = llama_context_default_params();
    cp.n_ctx = (uint32_t) n_ctx;
    cp.n_batch = (uint32_t) std::min(n_ctx, BATCH);
    cp.n_ubatch = cp.n_batch;
    cp.n_seq_max = 1;
    if (m->kv_q8) {
        // One byte a number where the default takes two. A quantized value
        // cache needs flash attention.
        cp.type_k = GGML_TYPE_Q8_0;
        cp.type_v = GGML_TYPE_Q8_0;
        cp.flash_attn_type = LLAMA_FLASH_ATTN_TYPE_ENABLED;
    }
    cp.n_threads = m->n_threads;
    cp.n_threads_batch = m->n_threads;
    cp.no_perf = true;
    m->ctx = llama_init_from_model(m->model, cp);
    if (m->ctx == nullptr) {
        return false;
    }
    m->batch = llama_batch_ext_init(m->ctx);
    return m->batch != nullptr;
}

// Picks the most likely token the grammar allows.
//
// Checking the grammar against every token of a vocabulary of 49,000 or
// more costs more than a forward pass of a small model. A trained model's
// first choice almost always fits, so that one token is checked alone. When
// it does not fit, the 64 most likely are checked, and every token only if
// none of those fits either. The answer is the same each way: the most
// likely token the grammar allows, and the lowest id among equals.
static const int32_t SHORTLIST = 64;

static bool likelier(const llama_token_data &a, const llama_token_data &b) {
    return a.logit > b.logit || (a.logit == b.logit && a.id < b.id);
}

// The likeliest entry the grammar left standing, or -1 if it struck them all.
static llama_token allowed(llama_sampler *grammar, llama_token_data *data, size_t n) {
    llama_token_data_array some = {data, n, -1, false};
    llama_sampler_apply(grammar, &some);
    const llama_token_data *top = nullptr;
    for (size_t i = 0; i < some.size; ++i) {
        if (!std::isinf(some.data[i].logit) && (top == nullptr || likelier(some.data[i], *top))) {
            top = &some.data[i];
        }
    }
    return top == nullptr ? -1 : top->id;
}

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
    llama_token choice = allowed(grammar, &one, 1);
    if (choice < 0) {
        all.resize(n_vocab);
        for (llama_token id = 0; id < n_vocab; ++id) {
            all[id] = {id, logits[id], 0.0f};
        }
        const size_t few = (size_t) std::min(SHORTLIST, n_vocab);
        std::partial_sort(all.begin(), all.begin() + few, all.end(), likelier);
        choice = allowed(grammar, all.data(), few);
        if (choice < 0 && few < all.size()) {
            choice = allowed(grammar, all.data() + few, all.size() - few);
        }
        if (choice < 0) {
            // Nothing fits, which a grammar with an end never says. End the reply.
            return -1;
        }
    }
    llama_sampler_accept(grammar, choice);
    return choice;
}

extern "C" {

// `n_ctx` is the smallest context to make. `kv_q8` keeps the memory for past
// tokens in one byte a number.
mk_model *mk_load(const char *path, int32_t n_ctx, int32_t n_threads, int32_t kv_q8, char *err, size_t err_cap) {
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

    mk_model *m = new mk_model();
    m->model = model;
    m->vocab = llama_model_get_vocab(model);
    m->n_ctx_min = n_ctx;
    m->n_threads = n_threads;
    m->kv_q8 = kv_q8 != 0;
    m->ctx = nullptr;
    m->batch = nullptr;
    m->trims = true;
    return m;
}

void mk_free(mk_model *m) {
    if (m == nullptr) {
        return;
    }
    drop_context(m);
    llama_model_free(m->model);
    delete m;
}

// A whole number the model file carries under `key`, or `fallback` if the
// key is missing or is not one. A model trained for another reply form says
// so here, and every model from before that says nothing.
int32_t mk_meta_u32(mk_model *m, const char *key, int32_t fallback) {
    char text[32];
    const int32_t n = llama_model_meta_val_str(m->model, key, text, sizeof(text));
    if (n <= 0 || n >= (int32_t) sizeof(text)) {
        return fallback;
    }
    char *end = nullptr;
    const long value = strtol(text, &end, 10);
    if (end == text || *end != '\0' || value < 0 || value > 1000000) {
        return fallback;
    }
    return (int32_t) value;
}

// 1 when the grammar lets the model write exactly `text` and stop there, 0
// when it does not, and -1 when the grammar does not parse. No model runs:
// the text is split into this model's tokens and each is shown to the
// grammar in turn. A training answer the grammar refuses is one the model
// could never give, so this is run over the training files.
int32_t mk_accepts(mk_model *m, const char *grammar, const char *text) {
    std::vector<llama_token> ids;
    if (!tokenize(m->vocab, text, false, ids)) {
        return 0;
    }
    llama_sampler *rules = llama_sampler_init_grammar(m->vocab, grammar, "root");
    if (rules == nullptr) {
        return -1;
    }
    ids.push_back(llama_vocab_eos(m->vocab));
    int32_t ok = 1;
    for (size_t at = 0; at < ids.size(); ++at) {
        llama_token_data one = {ids[at], 0.0f, 0.0f};
        llama_token_data_array single = {&one, 1, -1, false};
        llama_sampler_apply(rules, &single);
        if (std::isinf(one.logit)) {
            ok = 0;
            break;
        }
        // The last one is the end mark. Nothing comes after it.
        if (at + 1 < ids.size()) {
            llama_sampler_accept(rules, ids[at]);
        }
    }
    llama_sampler_free(rules);
    return ok;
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
// Its evaluated state is kept in this process and in `state_path`, so later
// calls skip it. With `max_tokens` 0 and no request, only the prefix is read.
// Returns the reply length, or -1 with a message in `err`.
int32_t mk_generate(mk_model *m, const char *prefix, const char *request, const char *suffix, const char *grammar,
                    const char *state_path, int32_t max_tokens, char *out, size_t out_cap, mk_timing *timing,
                    char *err, size_t err_cap) {
    std::vector<llama_token> head;
    std::vector<llama_token> tail;
    const bool only_prefix = max_tokens == 0 && request[0] == '\0';
    if (!tokenize(m->vocab, prefix, true, head) ||
        (!only_prefix && (!tokenize(m->vocab, request, false, tail) || !tokenize(m->vocab, suffix, true, tail)))) {
        fail(err, err_cap, "could not tokenize the request");
        return -1;
    }
    const int32_t n_head = (int32_t) head.size();
    const int32_t n_tail = (int32_t) tail.size();
    if (n_head == 0 || (n_tail == 0 && !only_prefix)) {
        fail(err, err_cap, "the prompt is empty");
        return -1;
    }
    if (!room_for(m, n_head + n_tail + max_tokens)) {
        fail(err, err_cap, m->ctx == nullptr && n_head + n_tail + max_tokens <= CONTEXT_MAX ? "could not start the model" : "the request is too long");
        return -1;
    }

    llama_memory_t memory = llama_get_memory(m->ctx);
    const int64_t t_start = llama_time_us();

    // The prefix may still be in this context from the request before.
    bool cached = false;
    if (m->pinned_head == head) {
        // Drop what came after it. Memory that keeps its state per token can.
        if (m->trims && llama_memory_seq_rm(memory, 0, (llama_pos) n_head, -1)) {
            cached = true;
        } else {
            m->trims = false;
            cached = !m->pinned_state.empty() &&
                     llama_state_set_data(m->ctx, m->pinned_state.data(), m->pinned_state.size()) == m->pinned_state.size();
        }
    }
    if (!cached) {
        m->pinned_head.clear();
        m->pinned_state.clear();
        llama_memory_clear(memory, true);
    }

    // A saved state counts only if it holds exactly this prefix.
    const bool keeps_file = state_path != nullptr && state_path[0] != '\0';
    if (!cached && keeps_file) {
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
        if (process(m, head.data(), n_head, 0) != 0) {
            llama_memory_clear(memory, true);
            fail(err, err_cap, "the model failed on the prompt");
            return -1;
        }
        if (keeps_file) {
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
    if (m->pinned_head != head) {
        m->pinned_head = head;
    }
    if (!m->trims && m->pinned_state.empty()) {
        m->pinned_state.resize(llama_state_get_size(m->ctx));
        m->pinned_state.resize(llama_state_get_data(m->ctx, m->pinned_state.data(), m->pinned_state.size()));
    }
    if (only_prefix) {
        if (timing != nullptr) {
            timing->prompt_tokens = n_head;
            timing->cached_tokens = cached ? n_head : 0;
            timing->output_tokens = 0;
            timing->ended = 0;
            timing->prompt_ms = (llama_time_us() - t_start) / 1000.0;
            timing->decode_ms = 0.0;
        }
        if (out_cap > 0) {
            out[0] = '\0';
        }
        return 0;
    }

    if (process(m, tail.data(), n_tail, n_head) != 0) {
        m->pinned_head.clear();
        fail(err, err_cap, "the model failed on the request");
        return -1;
    }
    const int64_t t_prompt = llama_time_us();

    llama_sampler *rules = nullptr;
    if (grammar != nullptr && grammar[0] != '\0') {
        rules = llama_sampler_init_grammar(m->vocab, grammar, "root");
        if (rules == nullptr) {
            fail(err, err_cap, "the grammar did not parse");
            return -1;
        }
    }
    const int32_t n_vocab = llama_vocab_n_tokens(m->vocab);

    std::string reply;
    int32_t n_out = 0;
    bool ended = false;
    llama_pos pos = n_head + n_tail;
    while (n_out < max_tokens) {
        const float *logits = llama_get_logits_ith(m->ctx, -1);
        if (logits == nullptr) {
            break;
        }
        const llama_token token = pick(rules, logits, n_vocab, m->scratch);
        if (token < 0) {
            break;
        }
        // Under a grammar the end mark can only be picked once a whole reply
        // is written.
        if (llama_vocab_is_eog(m->vocab, token)) {
            ended = true;
            break;
        }
        char piece[256];
        const int32_t n = llama_token_to_piece(m->vocab, token, piece, sizeof(piece), 0, false);
        if (n > 0) {
            reply.append(piece, n);
        }
        ++n_out;
        if (process(m, &token, 1, pos++) != 0) {
            break;
        }
    }
    const int64_t t_end = llama_time_us();
    if (rules != nullptr) {
        llama_sampler_free(rules);
    }

    if (timing != nullptr) {
        timing->prompt_tokens = n_head + n_tail;
        timing->cached_tokens = cached ? n_head : 0;
        timing->output_tokens = n_out;
        timing->ended = ended ? 1 : 0;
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
